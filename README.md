# noti-bot

Watches websites for new phone numbers and notifies you instantly on Telegram, Discord, or both.
One small Rust binary (`engine/`), no other runtime.

```
engine/src/
├── main.rs      # wiring: one watcher task per site, dispatch to channels
├── config.rs    # environment variables
├── fetch.rs     # HTTP fetching with retries, site JSON API
├── parser.rs    # number extraction strategies
├── site.rs      # per-site state, change detection, persistence
├── countries.rs # country code / flag / number formatting
├── telegram.rs  # Telegram Bot API client
├── bot.rs       # Telegram messages, buttons, settings menus
└── discord.rs   # Discord webhook
```

## Configuration

Notifications go to every channel whose credentials are set. Set Telegram's, Discord's, or both.

| Variable | Example | Description |
|---|---|---|
| `URL` | `https://your-webpage.com` or `["https://a.com", "https://b.com"]` | Site(s) to watch (or `URL_1`, `URL_2`, ...) |
| `TELEGRAM_BOT_TOKEN` + `CHAT_ID` | | Enable Telegram (both are needed) |
| `DISCORD_WEBHOOK_URL` | `https://discord.com/api/webhooks/...` | Enable Discord |
| `URL_N_NOTIFICATION` | `discord` / `telegram` / `both` | *(optional)* Narrow the channels for site N |
| `CHECK_INTERVAL` | `5` | *(optional)* Seconds between checks, decimals allowed (min 0.5) |
| `URL_SELECTORS` | `sel1\|\|sel2` | *(optional)* CSS selectors for the numbers; for site N use `URL_N_SELECTORS` |
| `URL_N_TYPE` | `single` / `multiple` | *(optional)* Force the site type; detected otherwise |
| `SINGLE_MODE` | `true` | *(optional)* Telegram: one message per new number |
| `API_KEY`, `DEV_MODE` | | *(optional)* Site API key; verbose logs |

Variables can also be put in a `config_file.env` file (real environment variables win).

## Telegram

Each notification has the number as a button (tap to get it without the country code, deleted after 30 s),
a Settings button (stop/start monitoring per site, Single Mode) and a link to the site. `/ping` checks the bot is alive.
Only the chat in `CHAT_ID` can use the buttons.

## Run

    cd engine && cargo build --release && ./target/release/noti-engine

or `docker build .` (the `Dockerfile` builds the binary).
