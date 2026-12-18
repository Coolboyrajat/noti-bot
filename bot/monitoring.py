"""Python side of the Rust monitoring engine (engine/).

The engine (noti-engine) fetches and parses the websites, detects changes and
persists state. It talks to us over stdio with JSON lines:
  engine -> bot: {"event": "ready", "sites": [...]}, {"event": "notify", "data": {...}}
  bot -> engine: {"cmd": "set_enabled", "site_id": ..., "enabled": ...}
This module mirrors the engine's per-site state for the Telegram UI.
"""
import asyncio
import json
import os
import shutil
import sys
from typing import Any, Dict, Optional

from bot.config import debug_print
from bot.storage import storage


class WebsiteMonitor:
    """Read-only mirror of a site's state, kept in sync from engine events."""

    def __init__(self, site_id: str, config: Dict[str, Any]):
        self.site_id = site_id
        self.url = config["url"]
        self.type = config.get("type")
        self.enabled = config.get("enabled", True)
        self.position = config.get("position", 1)
        self.is_initial_run = True
        self.latest_numbers = []
        self.last_number = None
        self.previous_last_number = None
        self.flag_url = None
        self.keyboard_state = {
            "numbers": [],
            "is_initial_run": True,
            "single_mode": False,
            "buttons": None,
        }

    def update_keyboard_state(self, numbers=None, is_initial_run=None, single_mode=None):
        if numbers is not None:
            self.keyboard_state["numbers"] = numbers
        if is_initial_run is not None:
            self.keyboard_state["is_initial_run"] = is_initial_run
        if single_mode is not None:
            self.keyboard_state["single_mode"] = single_mode

    def get_keyboard_state(self):
        return self.keyboard_state

    def set_keyboard_buttons(self, buttons):
        self.keyboard_state["buttons"] = buttons

    def apply_event(self, data: Dict[str, Any]) -> None:
        self.type = data.get("type") or self.type
        self.is_initial_run = data.get("is_initial_run", self.is_initial_run)
        self.last_number = data.get("last_number")
        self.previous_last_number = data.get("previous_last_number")
        self.flag_url = data.get("flag_url")
        if "numbers" in data:
            self.latest_numbers = data["numbers"]


def engine_binary() -> str:
    path = os.getenv("ENGINE_BIN")
    if path:
        return path
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    for rel in ("engine/target/release/noti-engine", "engine/target/debug/noti-engine"):
        candidate = os.path.join(root, rel)
        if os.path.exists(candidate):
            return candidate
    found = shutil.which("noti-engine")
    if found:
        return found
    raise FileNotFoundError("noti-engine binary not found; run `cargo build --release` in engine/ or set ENGINE_BIN")


class EngineClient:
    def __init__(self):
        self.proc: Optional[asyncio.subprocess.Process] = None

    async def start(self) -> Dict[str, Dict[str, Any]]:
        """Spawn the engine and return the configured sites from its ready event."""
        self.proc = await asyncio.create_subprocess_exec(
            engine_binary(),
            stdin=asyncio.subprocess.PIPE,
            stdout=asyncio.subprocess.PIPE,
            stderr=None,  # engine logs go straight to our stderr
        )
        while True:
            msg = await self._read()
            if msg is None:
                raise RuntimeError("engine exited before becoming ready")
            if msg.get("event") == "ready":
                return {s["site_id"]: s for s in msg["sites"]}

    async def _read(self) -> Optional[Dict[str, Any]]:
        while True:
            line = await self.proc.stdout.readline()
            if not line:
                return None
            try:
                return json.loads(line)
            except json.JSONDecodeError:
                debug_print(f"[engine] unparseable line: {line!r}")

    async def events(self):
        while True:
            msg = await self._read()
            if msg is None:
                return
            yield msg

    async def set_enabled(self, site_id: str, enabled: bool) -> None:
        if not self.proc or self.proc.stdin is None or self.proc.returncode is not None:
            return
        cmd = {"cmd": "set_enabled", "site_id": site_id, "enabled": enabled}
        self.proc.stdin.write((json.dumps(cmd) + "\n").encode())
        await self.proc.stdin.drain()


engine = EngineClient()


async def monitor_websites(bot, send_notification_func):
    """Run the Rust engine and forward its notifications to Telegram."""
    while True:
        try:
            sites = await engine.start()
            for site_id, info in sites.items():
                existing = storage["websites"].get(site_id)
                if existing is None:
                    storage["websites"][site_id] = WebsiteMonitor(site_id, info)
                else:
                    # Restart: re-apply monitoring toggles made via the bot.
                    existing.url = info["url"]
                    if not existing.enabled:
                        await engine.set_enabled(site_id, False)
            print(f"Engine started, monitoring {len(sites)} websites")

            async for msg in engine.events():
                if msg.get("event") != "notify":
                    continue
                data = msg["data"]
                website = storage["websites"].get(data.get("site_id"))
                if not website:
                    continue
                website.apply_event(data)
                # Per-site channel selection is decided by the engine.
                if send_notification_func and "telegram" in data.get("channels", ["telegram"]):
                    await send_notification_func(data)
            print("[ERROR] Engine exited; restarting in 5s", file=sys.stderr)
        except Exception as e:
            print(f"[ERROR] Engine error: {e}", file=sys.stderr)
        await asyncio.sleep(5)
