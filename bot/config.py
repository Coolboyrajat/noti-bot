import os
from dotenv import load_dotenv

# Configuration
CONFIG_FILE = "config_file.env"
if os.path.exists(CONFIG_FILE):
    load_dotenv(CONFIG_FILE)

TELEGRAM_BOT_TOKEN = os.getenv("TELEGRAM_BOT_TOKEN")
CHAT_ID = os.getenv("CHAT_ID")

# Optional configuration
# Site/URL parsing, CHECK_INTERVAL and API_KEY are read by the Rust engine (engine/).
SINGLE_MODE = os.getenv("SINGLE_MODE", "false").lower() == "true"

# Development mode - controls whether debug messages are printed
# Set to True via environment variable to enable debug prints
DEV_MODE = os.getenv("DEV_MODE", "False").lower() == "true"

# Custom debug print function that only prints when DEV_MODE is True
def debug_print(*args, **kwargs):
    """Print debug messages only when DEV_MODE is enabled"""
    if DEV_MODE:
        print(*args, **kwargs)
