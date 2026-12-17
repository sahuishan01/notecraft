package com.notecraft.app.shortcuts

import android.content.Context
import android.content.Intent
import android.net.Uri
import com.notecraft.app.MainActivity

data class ShortcutLaunchRequest(
    val action: String,
    val nonce: Long,
)

object ShortcutActions {
    const val EXTRA_SHORTCUT_ACTION = "com.notecraft.app.EXTRA_SHORTCUT_ACTION"
    const val EXTRA_OPEN_ITEM_ID = "com.notecraft.app.EXTRA_OPEN_ITEM_ID"
    const val ACTION_OPEN = "open"
    const val ACTION_NEW_NOTE = "new-note"
    const val ACTION_DAILY_NOTE = "daily-note"
    const val ACTION_SEARCH = "search"
    const val ACTION_NEW_BOARD = "new-board"
    const val ACTION_NEW_DATABASE = "new-database"
    const val ACTION_NEW_FOLDER = "new-folder"
    const val ACTION_TAGS = "tags"

    private const val ACTION_PREFIX = "com.notecraft.app.action."

    val ALLOWED_ACTIONS: Set<String> = setOf(
        ACTION_OPEN,
        ACTION_NEW_NOTE,
        ACTION_DAILY_NOTE,
        ACTION_SEARCH,
        ACTION_NEW_BOARD,
        ACTION_NEW_DATABASE,
        ACTION_NEW_FOLDER,
        ACTION_TAGS,
    )

    fun sanitizeAction(raw: String?): String? {
        val value = raw?.trim()?.lowercase() ?: return null
        return if (value in ALLOWED_ACTIONS) value else null
    }

    fun parseActionFromIntent(intent: Intent?): String? {
        if (intent == null) return null
        val fromExtra = sanitizeAction(intent.getStringExtra(EXTRA_SHORTCUT_ACTION))
        if (fromExtra != null) return fromExtra
        val fromData = sanitizeAction(intent.data?.getQueryParameter("action"))
        if (fromData != null) return fromData
        val rawAction = intent.action
        if (rawAction != null && rawAction.startsWith(ACTION_PREFIX)) {
            return sanitizeAction(rawAction.removePrefix(ACTION_PREFIX))
        }
        return null
    }

    fun parseItemIdFromIntent(intent: Intent?): String? {
        if (intent == null) return null
        val fromExtra = intent.getStringExtra(EXTRA_OPEN_ITEM_ID)?.trim()?.takeIf { it.isNotEmpty() }
        if (fromExtra != null) return fromExtra
        val fromData = intent.data?.getQueryParameter("item")?.trim()?.takeIf { it.isNotEmpty() }
        return fromData
    }

    fun buildOpenItemIntent(context: Context, itemId: String): Intent {
        return Intent(context, MainActivity::class.java).apply {
            action = "${ACTION_PREFIX}open-item"
            data = Uri.Builder()
                .scheme("notecraft")
                .authority("item")
                .appendQueryParameter("item", itemId)
                .build()
            putExtra(EXTRA_OPEN_ITEM_ID, itemId)
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or
                Intent.FLAG_ACTIVITY_CLEAR_TOP or
                Intent.FLAG_ACTIVITY_SINGLE_TOP
        }
    }

    fun requestCodeFor(action: String, slotSalt: Int = 0): Int {
        val base = when (action) {
            ACTION_NEW_NOTE -> 101
            ACTION_DAILY_NOTE -> 102
            ACTION_SEARCH -> 103
            ACTION_NEW_BOARD -> 104
            ACTION_NEW_DATABASE -> 105
            ACTION_NEW_FOLDER -> 106
            ACTION_TAGS -> 107
            ACTION_OPEN -> 108
            else -> 100
        }
        return base + slotSalt * 16
    }

    fun buildLaunchIntent(context: Context, action: String, slotSalt: Int = 0): Intent {
        val safeAction = sanitizeAction(action) ?: ACTION_OPEN
        return Intent(context, MainActivity::class.java).apply {
            this.action = "$ACTION_PREFIX$safeAction"
            this.data = Uri.Builder()
                .scheme("notecraft")
                .authority("shortcut")
                .appendQueryParameter("action", safeAction)
                .appendQueryParameter("slot", slotSalt.toString())
                .build()
            putExtra(EXTRA_SHORTCUT_ACTION, safeAction)
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or
                Intent.FLAG_ACTIVITY_CLEAR_TOP or
                Intent.FLAG_ACTIVITY_SINGLE_TOP
        }
    }
}
