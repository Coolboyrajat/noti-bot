import os
import json
import time
import asyncio
from typing import Dict, List, Optional, Union, Tuple, Any

# Third-party imports
from dotenv import load_dotenv
from aiogram import Bot, Dispatcher
from aiogram.types import Message, InlineKeyboardMarkup, InlineKeyboardButton, CallbackQuery
from aiogram.filters import Command
from aiogram.filters.command import CommandObject
from aiogram.client.default import DefaultBotProperties

# Module-specific common imports
# Config constants used across modules
from bot.config import CHAT_ID, DEV_MODE, debug_print, SINGLE_MODE

# Storage functions used across modules
from bot.storage import storage

# UI and utility functions used across modules
from bot.utils import delete_message_after_delay

# Notification functions used across modules
from bot.notifications import send_notification

# Additional monitoring imports
from bot.monitoring import WebsiteMonitor, monitor_websites, engine

# Handler functions
from bot.handlers import register_handlers, send_startup_message

# Additional config constants
from bot.config import TELEGRAM_BOT_TOKEN
