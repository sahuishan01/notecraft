package com.notecraft.app.widgets

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.View
import android.widget.RemoteViews
import com.notecraft.app.R
import com.notecraft.app.shortcuts.ShortcutActions

private const val COLOR_INK_DARK = 0xFF16201B.toInt()
private const val COLOR_INK_LIGHT = 0xFFE8E6DF.toInt()
private const val COLOR_INK_WHITE = 0xFFFFFFFF.toInt()
private const val COLOR_INK_SAGE = 0xFF84AC97.toInt()

object WidgetRenderer {
    private val rowIds = intArrayOf(
        R.id.widget_row_0,
        R.id.widget_row_1,
        R.id.widget_row_2,
    )

    private val cellIds = arrayOf(
        intArrayOf(R.id.widget_cell_r0_c0, R.id.widget_cell_r0_c1, R.id.widget_cell_r0_c2),
        intArrayOf(R.id.widget_cell_r1_c0, R.id.widget_cell_r1_c1, R.id.widget_cell_r1_c2),
        intArrayOf(R.id.widget_cell_r2_c0, R.id.widget_cell_r2_c1, R.id.widget_cell_r2_c2),
    )

    private val slotIds = arrayOf(
        intArrayOf(R.id.widget_slot_r0_c0, R.id.widget_slot_r0_c1, R.id.widget_slot_r0_c2),
        intArrayOf(R.id.widget_slot_r1_c0, R.id.widget_slot_r1_c1, R.id.widget_slot_r1_c2),
        intArrayOf(R.id.widget_slot_r2_c0, R.id.widget_slot_r2_c1, R.id.widget_slot_r2_c2),
    )

    private val iconIds = arrayOf(
        intArrayOf(R.id.widget_icon_r0_c0, R.id.widget_icon_r0_c1, R.id.widget_icon_r0_c2),
        intArrayOf(R.id.widget_icon_r1_c0, R.id.widget_icon_r1_c1, R.id.widget_icon_r1_c2),
        intArrayOf(R.id.widget_icon_r2_c0, R.id.widget_icon_r2_c1, R.id.widget_icon_r2_c2),
    )

    private val labelIds = arrayOf(
        intArrayOf(R.id.widget_label_r0_c0, R.id.widget_label_r0_c1, R.id.widget_label_r0_c2),
        intArrayOf(R.id.widget_label_r1_c0, R.id.widget_label_r1_c1, R.id.widget_label_r1_c2),
        intArrayOf(R.id.widget_label_r2_c0, R.id.widget_label_r2_c1, R.id.widget_label_r2_c2),
    )

    private fun pendingShortcut(
        context: Context,
        action: String,
        slotSalt: Int,
    ): PendingIntent = PendingIntent.getActivity(
        context,
        ShortcutActions.requestCodeFor(action, slotSalt),
        ShortcutActions.buildLaunchIntent(context, action, slotSalt),
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )

    private fun pendingConfigure(context: Context, appWidgetId: Int): PendingIntent {
        val intent = Intent(context, WidgetConfigActivity::class.java).apply {
            action = AppWidgetManager.ACTION_APPWIDGET_CONFIGURE
            data = Uri.Builder()
                .scheme("notecraft")
                .authority("widget")
                .appendPath("configure")
                .appendQueryParameter("id", appWidgetId.toString())
                .build()
            putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, appWidgetId)
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        return PendingIntent.getActivity(
            context,
            5000 + appWidgetId,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }

    private fun iconResForAction(action: String): Int = when (action) {
        ShortcutActions.ACTION_NEW_NOTE -> R.drawable.ic_qs_note
        ShortcutActions.ACTION_DAILY_NOTE -> R.drawable.ic_qs_daily
        ShortcutActions.ACTION_SEARCH -> R.drawable.ic_qs_search
        ShortcutActions.ACTION_NEW_BOARD -> R.drawable.ic_qs_board
        ShortcutActions.ACTION_NEW_DATABASE -> R.drawable.ic_qs_database
        ShortcutActions.ACTION_NEW_FOLDER -> R.drawable.ic_qs_folder
        ShortcutActions.ACTION_TAGS -> R.drawable.ic_qs_tags
        ShortcutActions.ACTION_OPEN -> R.drawable.ic_qs_home
        else -> R.drawable.ic_qs_home
    }

    private fun containerBgRes(theme: WidgetThemeStyle): Int = when (theme) {
        WidgetThemeStyle.TRANSPARENT -> R.drawable.widget_bg_transparent
        WidgetThemeStyle.DARK_SLATE -> R.drawable.widget_bg
        WidgetThemeStyle.DEEP_FOREST -> R.drawable.widget_bg_forest
        WidgetThemeStyle.MINIMAL_OUTLINE -> R.drawable.widget_bg_minimal
    }

    private fun pillBgRes(theme: WidgetThemeStyle): Int = when (theme) {
        WidgetThemeStyle.TRANSPARENT -> R.drawable.widget_pill_bg
        WidgetThemeStyle.DARK_SLATE -> R.drawable.widget_pill_bg
        WidgetThemeStyle.DEEP_FOREST -> R.drawable.widget_pill_forest_bg
        WidgetThemeStyle.MINIMAL_OUTLINE -> R.drawable.widget_pill_minimal_bg
    }

    private fun buildSingleActionRemoteViews(
        context: Context,
        appWidgetId: Int,
        config: WidgetCustomization,
    ): RemoteViews {
        val action = config.actions.firstOrNull() ?: ShortcutActions.ACTION_NEW_NOTE
        val option = WidgetActionCatalog.optionFor(action)
        val isTransparent = config.themeStyle == WidgetThemeStyle.TRANSPARENT
        val iconColor = when {
            isTransparent && config.highlightFirstAction -> COLOR_INK_SAGE
            isTransparent -> COLOR_INK_WHITE
            config.highlightFirstAction -> COLOR_INK_DARK
            else -> COLOR_INK_SAGE
        }
        val badgeBgRes = when {
            isTransparent -> R.drawable.widget_bg_transparent
            config.highlightFirstAction -> R.drawable.widget_accent_bg
            else -> pillBgRes(config.themeStyle)
        }
        val labelColor = if (isTransparent) COLOR_INK_WHITE else COLOR_INK_LIGHT

        return RemoteViews(context.packageName, R.layout.widget_single_action).apply {
            setInt(R.id.widget_single_root, "setBackgroundResource", containerBgRes(config.themeStyle))
            setInt(R.id.widget_single_badge, "setBackgroundResource", badgeBgRes)
            setImageViewResource(R.id.widget_single_icon, iconResForAction(action))
            setInt(R.id.widget_single_icon, "setColorFilter", iconColor)
            setContentDescription(R.id.widget_single_icon, option?.label ?: action)
            setViewVisibility(R.id.widget_single_label, if (config.showLabels) View.VISIBLE else View.GONE)
            setTextViewText(R.id.widget_single_label, option?.shortLabel ?: action)
            setTextColor(R.id.widget_single_label, labelColor)
            setOnClickPendingIntent(
                R.id.widget_single_root,
                pendingShortcut(context, action, appWidgetId * 32),
            )
        }
    }

    fun buildRemoteViews(
        context: Context,
        appWidgetId: Int,
        kind: WidgetKind,
        options: Bundle?,
    ): RemoteViews {
        val store = WidgetConfigStore(context)
        val config = store.loadForWidget(appWidgetId, kind).normalized()
        if (kind == WidgetKind.SINGLE_ACTION) {
            return buildSingleActionRemoteViews(context, appWidgetId, config)
        }

        val layoutRes = when (kind) {
            WidgetKind.QUICK_BAR -> R.layout.widget_quick_actions
            WidgetKind.COMPACT -> R.layout.widget_mini_note
            WidgetKind.SINGLE_ACTION -> R.layout.widget_single_action
        }
        val minWidthDp = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 140)
            ?.takeIf { it > 0 } ?: if (kind == WidgetKind.QUICK_BAR) 250 else 120
        val minHeightDp = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 140)
            ?.takeIf { it > 0 } ?: 140
        val rows = WidgetGridPlanner.planRows(config, minWidthDp, minHeightDp)
        val pillBg = pillBgRes(config.themeStyle)

        val views = RemoteViews(context.packageName, layoutRes)
        views.setInt(R.id.widget_root, "setBackgroundResource", containerBgRes(config.themeStyle))

        views.setViewVisibility(R.id.widget_header, if (config.showHeader) View.VISIBLE else View.GONE)
        views.setTextViewText(R.id.widget_title, config.title)
        val showSub = config.showHeader && config.showSubtitle && config.subtitle.isNotBlank()
        views.setViewVisibility(R.id.widget_subtitle, if (showSub) View.VISIBLE else View.GONE)
        views.setTextViewText(R.id.widget_subtitle, config.subtitle)
        views.setOnClickPendingIntent(
            R.id.widget_btn_open,
            pendingShortcut(context, ShortcutActions.ACTION_OPEN, appWidgetId * 32 + 99),
        )
        views.setViewVisibility(
            R.id.widget_btn_customize,
            if (config.showHeader && config.showCustomizeButton) View.VISIBLE else View.GONE,
        )
        views.setOnClickPendingIntent(
            R.id.widget_btn_customize,
            pendingConfigure(context, appWidgetId),
        )

        var flatIndex = 0
        for (r in 0 until 3) {
            val rowActions = rows.getOrNull(r)
            val rowVisible = !rowActions.isNullOrEmpty()
            views.setViewVisibility(rowIds[r], if (rowVisible) View.VISIBLE else View.GONE)
            for (c in 0 until 3) {
                val action = rowActions?.getOrNull(c)
                if (action == null) {
                    views.setViewVisibility(cellIds[r][c], View.GONE)
                    continue
                }
                val isPrimary = flatIndex == 0 && config.highlightFirstAction
                val option = WidgetActionCatalog.optionFor(action)
                val labelText = if (minWidthDp < 190 && rowActions.size >= 2) {
                    option?.shortLabel ?: action
                } else {
                    option?.label ?: action
                }
                val iconColor = if (isPrimary) COLOR_INK_DARK else COLOR_INK_LIGHT
                val slotBg = if (isPrimary) R.drawable.widget_accent_bg else pillBg

                views.setViewVisibility(cellIds[r][c], View.VISIBLE)
                views.setInt(slotIds[r][c], "setBackgroundResource", slotBg)
                views.setImageViewResource(iconIds[r][c], iconResForAction(action))
                views.setInt(iconIds[r][c], "setColorFilter", iconColor)
                views.setContentDescription(iconIds[r][c], option?.label ?: action)

                views.setViewVisibility(labelIds[r][c], if (config.showLabels) View.VISIBLE else View.GONE)
                views.setTextViewText(labelIds[r][c], labelText)
                views.setTextColor(labelIds[r][c], iconColor)
                views.setOnClickPendingIntent(
                    slotIds[r][c],
                    pendingShortcut(context, action, appWidgetId * 32 + flatIndex),
                )
                flatIndex += 1
            }
        }
        return views
    }
}

object WidgetUpdater {
    fun refreshWidget(context: Context, appWidgetId: Int, kind: WidgetKind) {
        if (appWidgetId == AppWidgetManager.INVALID_APPWIDGET_ID) return
        val manager = AppWidgetManager.getInstance(context)
        val options = manager.getAppWidgetOptions(appWidgetId)
        val views = WidgetRenderer.buildRemoteViews(context, appWidgetId, kind, options)
        manager.updateAppWidget(appWidgetId, views)
    }

    fun refreshAllWidgets(context: Context) {
        val manager = AppWidgetManager.getInstance(context)
        val providers = listOf(
            NoteCraftQuickBarWidgetProvider::class.java to WidgetKind.QUICK_BAR,
            NoteCraftMiniWidgetProvider::class.java to WidgetKind.COMPACT,
            NoteCraftSingleActionWidgetProvider::class.java to WidgetKind.SINGLE_ACTION,
        )
        for ((cls, kind) in providers) {
            val ids = manager.getAppWidgetIds(ComponentName(context, cls))
            for (id in ids) {
                refreshWidget(context, id, kind)
            }
        }
    }
}

abstract class BaseNoteCraftWidgetProvider(
    private val kind: WidgetKind,
) : AppWidgetProvider() {

    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray,
    ) {
        for (appWidgetId in appWidgetIds) {
            val options = appWidgetManager.getAppWidgetOptions(appWidgetId)
            val views = WidgetRenderer.buildRemoteViews(context, appWidgetId, kind, options)
            appWidgetManager.updateAppWidget(appWidgetId, views)
        }
    }

    override fun onAppWidgetOptionsChanged(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetId: Int,
        newOptions: Bundle,
    ) {
        val views = WidgetRenderer.buildRemoteViews(context, appWidgetId, kind, newOptions)
        appWidgetManager.updateAppWidget(appWidgetId, views)
    }

    override fun onDeleted(context: Context, appWidgetIds: IntArray) {
        WidgetConfigStore(context).deleteWidgets(appWidgetIds)
    }

    override fun onRestored(context: Context, oldWidgetIds: IntArray?, newWidgetIds: IntArray?) {
        if (oldWidgetIds != null && newWidgetIds != null) {
            val store = WidgetConfigStore(context)
            val count = minOf(oldWidgetIds.size, newWidgetIds.size)
            for (i in 0 until count) {
                val cfg = store.loadForWidget(oldWidgetIds[i], kind)
                store.saveForWidget(newWidgetIds[i], kind, cfg)
            }
            store.deleteWidgets(oldWidgetIds)
        }
        WidgetUpdater.refreshAllWidgets(context)
    }
}

class NoteCraftQuickBarWidgetProvider : BaseNoteCraftWidgetProvider(WidgetKind.QUICK_BAR)

class NoteCraftMiniWidgetProvider : BaseNoteCraftWidgetProvider(WidgetKind.COMPACT)

class NoteCraftSingleActionWidgetProvider : BaseNoteCraftWidgetProvider(WidgetKind.SINGLE_ACTION)
