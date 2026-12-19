# noti-bot

Watches websites for new phone numbers and notifies you on Telegram, Discord, or both, as soon as they appear.
It is one small Rust program: about 8 MB of RAM, no other runtime.

## What you get

- **Telegram:** flag photo, the number, and buttons: tap the number to get it without the country code
  (the message is deleted after 30 s), Settings (stop/start monitoring per site, Single Mode) and a link to the site.
  `/ping` checks the bot is alive.
- **Discord:** the same message with the flag and a "Visit Webpage" link button. Discord webhooks can't have
  interactive buttons, so Settings and number buttons are Telegram only.
- Channels are picked from the credentials you set. Only Telegram's, only Discord's, or both.

## 1. Get the credentials

### Telegram bot token
1. In Telegram, open [@BotFather](https://t.me/BotFather) and send `/newbot`.
2. Pick a name and a username ending in `bot`.
3. Copy the token it gives you (`123456789:AA...`). That is `TELEGRAM_BOT_TOKEN`.

### Telegram chat ID
1. Open your new bot and press **Start** (send it any message).
2. Open `https://api.telegram.org/bot<YOUR_TOKEN>/getUpdates` in a browser.
3. Find `"chat":{"id":123456789,...}`. That number is `CHAT_ID`.
   (For a group, add the bot to the group and send a message there; the ID starts with `-`.)

Alternatively message [@userinfobot](https://t.me/userinfobot) to see your own user ID.

### Discord webhook
1. In Discord open the channel's **Edit Channel** > **Integrations** > **Webhooks** > **New Webhook**.
2. **Copy Webhook URL**. That is `DISCORD_WEBHOOK_URL`.

## 2. Configure

Copy `sample.env` to `config_file.env` and fill it in (or set the same names as environment variables).
Real environment variables win over the file.

| Variable | Description |
|---|---|
| `URL` | Site to watch, or an array: `["https://a.com", "https://b.com"]` (or `URL_1`, `URL_2`, ...) |
| `TELEGRAM_BOT_TOKEN` + `CHAT_ID` | Turn Telegram on (both required) |
| `DISCORD_WEBHOOK_URL` | Turns Discord on |
| `CHECK_INTERVAL` | Seconds between checks, default `5`, minimum `0.5`. Lower is faster but more likely to get blocked by the site. If the site answers 403/429/503 the bot waits (doubling, up to 60 s) before trying again |
| `SINGLE_MODE` | Telegram: one message per new number |
| `URL_SELECTORS` / `URL_N_SELECTORS` | Optional CSS selectors for the numbers, separated by `\|\|`. Unset = auto-detect every phone number on the page (or in a JSON response) |
| `URL_N_TYPE` | `single` or `multiple`; detected if unset |
| `URL_N_NOTIFICATION` | `telegram`, `discord` or `both` for site N; default is every channel with credentials |
| `DEV_MODE` | Verbose logs |

## 3. Run

Locally (needs [Rust](https://rustup.rs)):

    cd engine
    cargo build --release
    ./target/release/noti-engine      # run it from the folder that holds config_file.env

With Docker:

    docker build -t noti-bot .
    docker run --env-file config_file.env noti-bot

On [Railway](https://railway.com): deploy this repository (the `Dockerfile` is picked up automatically)
and add the variables above in the service's **Variables** tab. No port or domain is needed.

State (the last numbers seen) is kept in `website_data.json`; without a volume it resets on each deploy,
and the first check after a restart announces the newest number again.

## Layout

```
engine/src/
├── main.rs      # one watcher task per site, sends to the channels
├── config.rs    # environment variables
├── fetch.rs     # HTTP fetching, ETag / unchanged-page detection, back-off
├── parser.rs    # generic number extraction (HTML or JSON)
├── site.rs      # per-site state, change detection, persistence
├── countries.rs # country code, flag, number formatting
├── names.rs     # text shared by both channels
├── telegram.rs  # Telegram Bot API client
├── bot.rs       # Telegram messages, buttons, menus
└── discord.rs   # Discord webhook
```
