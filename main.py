import asyncio
from bot.imports import (
    Bot, Dispatcher, TELEGRAM_BOT_TOKEN, DefaultBotProperties,
    SINGLE_MODE, register_handlers, send_startup_message,
    monitor_websites, send_notification, DEV_MODE, debug_print
)

async def main():
    print(f"✅ Bot is live in {'development' if DEV_MODE else 'production'} mode! I am now online 🌐")
    if DEV_MODE:
        debug_print("DEBUG logging is enabled - detailed logs will be displayed")

    if not TELEGRAM_BOT_TOKEN:
        # Telegram is optional: without a token, only the engine runs and
        # notifications go to the other configured channels (Discord).
        print("TELEGRAM_BOT_TOKEN not set - Telegram disabled")
        await monitor_websites(None, None)
        return

    # Initialize bot with minimal memory footprint
    bot = Bot(token=TELEGRAM_BOT_TOKEN, default=DefaultBotProperties(parse_mode="HTML"))
    dp = Dispatcher()
    register_handlers(dp)

    # Start the bot
    dp_task = asyncio.create_task(dp.start_polling(bot, allowed_updates=["message", "callback_query"]))
    await send_startup_message(bot)

    # Start the Rust engine; its notify events are forwarded to Telegram
    monitor_task = asyncio.create_task(monitor_websites(bot, lambda data: send_notification(bot, data)))

    print(f"Single mode status: {'Enabled' if SINGLE_MODE else 'Disabled'}")
    await asyncio.gather(dp_task, monitor_task)

if __name__ == "__main__":
    asyncio.run(main())
