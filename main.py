import asyncio
import os
from bot.imports import (
    Bot, Dispatcher, TELEGRAM_BOT_TOKEN, DefaultBotProperties, 
    storage, 
    SINGLE_MODE, register_handlers, send_startup_message, 
    monitor_websites, send_notification, DEV_MODE, debug_print
)

async def main():
    # Initialize bot with minimal memory footprint
    bot = Bot(token=TELEGRAM_BOT_TOKEN, default=DefaultBotProperties(parse_mode="HTML"))
    dp = Dispatcher()

    # Register handlers
    register_handlers(dp)

    print(f"✅ Bot is live in {'development' if DEV_MODE else 'production'} mode! I am now online 🌐")
    if DEV_MODE:
        debug_print("DEBUG logging is enabled - detailed logs will be displayed")

    # Start the bot
    dp_task = asyncio.create_task(dp.start_polling(bot, allowed_updates=["message", "callback_query"]))

    # Send startup message
    await send_startup_message(bot)

    # Start the Rust engine; its notify events are forwarded to Telegram
    monitor_task = asyncio.create_task(monitor_websites(bot, lambda data: send_notification(bot, data)))

    print(f"Single mode status: {'Enabled' if SINGLE_MODE else 'Disabled'}")

    # Wait for both tasks to complete (they should run indefinitely)
    await asyncio.gather(dp_task, monitor_task)

if __name__ == "__main__":
    asyncio.run(main())
