package com.notecraft.app.widgets

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.widget.RemoteViews
import com.notecraft.app.R
import com.notecraft.app.shortcuts.ShortcutActions

private fun pendingShortcut(context: Context, action: String): PendingIntent =
    PendingIntent.getActivity(
        context,
        ShortcutActions.requestCodeFor(action),
        ShortcutActions.buildLaunchIntent(context, action),
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )

class NoteCraftQuickBarWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray,
    ) {
        for (appWidgetId in appWidgetIds) {
            val views = RemoteViews(context.packageName, R.layout.widget_quick_actions).apply {
                setOnClickPendingIntent(
                    R.id.widget_btn_open,
                    pendingShortcut(context, ShortcutActions.ACTION_OPEN),
                )
                setOnClickPendingIntent(
                    R.id.widget_btn_new_note,
                    pendingShortcut(context, ShortcutActions.ACTION_NEW_NOTE),
                )
                setOnClickPendingIntent(
                    R.id.widget_btn_daily,
                    pendingShortcut(context, ShortcutActions.ACTION_DAILY_NOTE),
                )
                setOnClickPendingIntent(
                    R.id.widget_btn_search,
                    pendingShortcut(context, ShortcutActions.ACTION_SEARCH),
                )
            }
            appWidgetManager.updateAppWidget(appWidgetId, views)
        }
    }
}

class NoteCraftMiniWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray,
    ) {
        for (appWidgetId in appWidgetIds) {
            val views = RemoteViews(context.packageName, R.layout.widget_mini_note).apply {
                setOnClickPendingIntent(
                    R.id.widget_mini_root,
                    pendingShortcut(context, ShortcutActions.ACTION_NEW_NOTE),
                )
            }
            appWidgetManager.updateAppWidget(appWidgetId, views)
        }
    }
}
