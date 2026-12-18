# noti-bot
```
├── bot/
│   ├── __init__.py
│   ├── api.py             # Handle API calls
│   ├── config.py          # Configuration loading
│   ├── handlers.py        # Bot command handlers
│   ├── monitoring.py      # Website monitoring logic
│   ├── notifications.py   # Notification sending logic
│   ├── storage.py         # Data storage operations
│   └── utils.py           # Helper functions
├── engine/                # Rust core: fetching, parsing, change detection, state
│   └── src/               # main, config, fetch, parser, site, countries
├── main.py                # Entry point (simplified)
```

| Secret Name        | Value Example                | Description                                  |
|--------------------|------------------------------|----------------------------------------------|
| TELEGRAM_BOT_TOKEN | your-telegram-bot-token      | Your Telegram bot's API token (optional if you only use Discord) |
| URL                | https://your-webpage.com <br> or <br> ["https://your-webpage.com", "https://your-webpage.com"]| The base URL for your website. <br> For Multiple Site Monitoring pass the URL as an array with single or double quotes               |
| CHAT_ID            | your-telegram-chat-id        | Your Telegram chat ID for notifications      |
| DISCORD_WEBHOOK_URL | https://discord.com/api/webhooks/... | *(optional)* Also send each notification to a Discord channel |
| NOTIFY_CHANNELS    | `telegram`, `discord` or `both` | *(optional)* Where notifications go. Default: every channel whose credentials are set |
| URL_N_CHANNELS     | `discord`                    | *(optional)* Override the channels for site N only |
| CHECK_INTERVAL     | 5                            | *(optional)* Seconds between checks          |
| URL_SELECTORS      | `sel1\|\|sel2`                | *(optional)* CSS selectors for the numbers, separated by `\|\|`. For site N use `URL_N_SELECTORS` |

<br>

    pip install -r requirements.txt
    cd engine && cargo build --release   # builds the Rust monitoring engine
    # or set ENGINE_BIN to a prebuilt noti-engine binary
<br>

## Architecture

- **Rust engine (`engine/`)** fetches each site, extracts the numbers, detects changes, saves state to `website_data.json` and posts Discord notifications.
- **Python bot (`bot/`)** starts the engine and sends Telegram notifications, with the buttons and settings menus.

The two talk over stdio as JSON lines. Build the engine with `cd engine && cargo build --release` (the `Dockerfile` does this for you).

### Choosing where notifications go

- Both at once: `NOTIFY_CHANNELS=both` (or set both `TELEGRAM_BOT_TOKEN` and `DISCORD_WEBHOOK_URL` and leave it unset).
- Discord only: `NOTIFY_CHANNELS=discord`; no Telegram token is needed.
- Per site: `URL=["https://a.com","https://b.com"]`, `URL_1_CHANNELS=discord`, `URL_2_CHANNELS=both`.

A site that selects a channel without credentials logs a warning and skips it.

### Selectors

By default the engine tries a list of known selectors and uses the first that matches. Some sites need several at once: for `esimplus.me/temporary-numbers` both `[class*="_numberInfo"] span` and `[class*="_number"]:not([class*="_numberInfo"])` are read together and merged in page order. Set `URL_SELECTORS` (or `URL_N_SELECTORS`) to override.

### Discord

Create a webhook in your channel (Channel settings, Integrations, Webhooks), then set `DISCORD_WEBHOOK_URL`. Notifications are sent by the engine itself with the country flag; no Discord bot is needed. 

## Hosting Options Comparison

| Platform | Free Hours/Month | Always-On | Credit Card Required | Additional Notes |
|----------|-----------------|-----------|---------------------|------------------|
| Railway | 720 | ✅ Yes* | ❌ No | *Until hours are exhausted |
| Replit | Limited | ❌ No | ❌ No | Good for testing purpose only |
| Fly.io | Unknown | ✅ Yes | ✅ Yes | Requires Repl Boosts |
| Heroku | 500 | ❌ No | ✅ Yes | - |
| Google Cloud Run | - | - | - | 1 GB RAM included |
| AWS | 750 | - | ✅ Yes | Free for 12 months only |
| PythonAnywhere | - | - | - | - |
| Oracle Cloud | - | - | - | - |
| CodeSpace | - | - | - | - |

> Note: "-" indicates information not provided in original documentation

### Key Features to Consider:
- **Hours/Month**: Amount of free compute time
- **Always-On**: Whether the service keeps running continuously
- **Credit Card**: Whether a credit card is required for registration
- **Additional Notes**: Special conditions or limitations

<br>

<!-- # Platform specific Secrets -->


# Commands for Manual Deployment
```
pip install -r requirements.txt
```

- These will download all the deplendencies required for the project to get it `LIVE`

```
python main.py
```
- To Run


## For Firebase Studio
Run the following commands in the terminal

STEP 1:
```
curl https://bootstrap.pypa.io/get-pip.py -o get-pip.py
```
STEP 2:
```
python3 -m venv .venv
```
STEP 3:
```
source .venv/bin/activate
```
STEP 4:
```
pip install -r requirements.txt
```

or merge the `STEP 3` and `STEP 4`
```
source .venv/bin/activate && pip install -r requirements.txt
```

or combine the `STEP 2`, `STEP 3` and `STEP 4`
```
python3 -m venv .venv && source .venv/bin/activate && pip install -r requirements.txt
```