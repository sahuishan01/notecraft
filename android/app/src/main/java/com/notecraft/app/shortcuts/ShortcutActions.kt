package com.notecraft.app.shortcuts

import android.content.Context
import android.content.Intent
import com.notecraft.app.MainActivity

object ShortcutActions {
    const val EXTRA_SHORTCUT_ACTION = "com.notecraft.app.EXTRA_SHORTCUT_ACTION"
    const val ACTION_OPEN = "open"
    const val ACTION_NEW_NOTE = "new-note"
    const val ACTION_DAILY_NOTE = "daily-note"
    const val ACTION_SEARCH = "search"

    private val ALLOWED_WEB_ACTIONS = setOf(
        ACTION_NEW_NOTE,
        ACTION_DAILY_NOTE,
        ACTION_SEARCH,
    )

    fun sanitizeAction(raw: String?): String? {
        val value = raw?.trim()?.lowercase() ?: return null
        return if (value in ALLOWED_WEB_ACTIONS) value else null
    }

    fun requestCodeFor(action: String): Int = when (action) {
        ACTION_NEW_NOTE -> 101
        ACTION_DAILY_NOTE -> 102
        ACTION_SEARCH -> 103
        else -> 100
    }

    fun buildLaunchIntent(context: Context, action: String): Intent =
        Intent(context, MainActivity::class.java).apply {
            this.action = "com.notecraft.app.action.$action"
            putExtra(EXTRA_SHORTCUT_ACTION, action)
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or
                Intent.FLAG_ACTIVITY_CLEAR_TOP or
                Intent.FLAG_ACTIVITY_SINGLE_TOP
        }
}
