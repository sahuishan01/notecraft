package com.notecraft.app.widgets

import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Context

data class BoundWidgetSummary(
    val appWidgetId: Int,
    val kind: WidgetKind,
    val customization: WidgetCustomization,
)

class WidgetConfigStore(context: Context) {
    private val appContext = context.applicationContext
    private val prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun loadForWidget(appWidgetId: Int, kind: WidgetKind): WidgetCustomization {
        val raw = if (appWidgetId != AppWidgetManager.INVALID_APPWIDGET_ID) {
            prefs.getString(widgetKey(appWidgetId), null)
        } else {
            null
        }
        if (raw != null) {
            return WidgetCustomization.fromJsonString(raw, kind)
        }
        return loadDefault(kind)
    }

    fun loadDefault(kind: WidgetKind): WidgetCustomization {
        val raw = prefs.getString(defaultKey(kind), null)
        return WidgetCustomization.fromJsonString(raw, kind)
    }

    fun saveForWidget(appWidgetId: Int, kind: WidgetKind, customization: WidgetCustomization) {
        val json = customization.normalized().toJsonString()
        val editor = prefs.edit().putString(defaultKey(kind), json)
        if (appWidgetId != AppWidgetManager.INVALID_APPWIDGET_ID) {
            editor.putString(widgetKey(appWidgetId), json)
        }
        editor.apply()
    }

    fun saveDefault(kind: WidgetKind, customization: WidgetCustomization) {
        prefs.edit()
            .putString(defaultKey(kind), customization.normalized().toJsonString())
            .apply()
    }

    fun deleteWidgets(appWidgetIds: IntArray) {
        if (appWidgetIds.isEmpty()) return
        val editor = prefs.edit()
        for (id in appWidgetIds) {
            editor.remove(widgetKey(id))
        }
        editor.apply()
    }

    fun listActiveWidgets(): List<BoundWidgetSummary> {
        val manager = AppWidgetManager.getInstance(appContext)
        val result = mutableListOf<BoundWidgetSummary>()
        val quickIds = manager.getAppWidgetIds(
            ComponentName(appContext, NoteCraftQuickBarWidgetProvider::class.java),
        )
        for (id in quickIds) {
            result.add(BoundWidgetSummary(id, WidgetKind.QUICK_BAR, loadForWidget(id, WidgetKind.QUICK_BAR)))
        }
        val compactIds = manager.getAppWidgetIds(
            ComponentName(appContext, NoteCraftMiniWidgetProvider::class.java),
        )
        for (id in compactIds) {
            result.add(BoundWidgetSummary(id, WidgetKind.COMPACT, loadForWidget(id, WidgetKind.COMPACT)))
        }
        val singleIds = manager.getAppWidgetIds(
            ComponentName(appContext, NoteCraftSingleActionWidgetProvider::class.java),
        )
        for (id in singleIds) {
            result.add(BoundWidgetSummary(id, WidgetKind.SINGLE_ACTION, loadForWidget(id, WidgetKind.SINGLE_ACTION)))
        }
        return result
    }

    fun resolveKindForWidgetId(appWidgetId: Int): WidgetKind {
        if (appWidgetId == AppWidgetManager.INVALID_APPWIDGET_ID) return WidgetKind.QUICK_BAR
        val info = AppWidgetManager.getInstance(appContext).getAppWidgetInfo(appWidgetId)
        return when (info?.provider?.className) {
            NoteCraftMiniWidgetProvider::class.java.name -> WidgetKind.COMPACT
            NoteCraftSingleActionWidgetProvider::class.java.name -> WidgetKind.SINGLE_ACTION
            else -> WidgetKind.QUICK_BAR
        }
    }

    companion object {
        private const val PREFS_NAME = "notecraft_widget_configs"
        private fun widgetKey(id: Int): String = "widget_cfg_$id"
        private fun defaultKey(kind: WidgetKind): String = "widget_default_${kind.key}"
    }
}
