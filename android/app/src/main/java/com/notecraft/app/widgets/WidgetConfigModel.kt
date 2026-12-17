package com.notecraft.app.widgets

import com.notecraft.app.shortcuts.ShortcutActions
import org.json.JSONArray
import org.json.JSONObject

enum class WidgetKind(val key: String, val displayName: String) {
    QUICK_BAR("quick_bar", "Workspace Widget"),
    COMPACT("compact", "2x2 Tile Widget"),
    SINGLE_ACTION("single_action", "1x1 Quick Action");

    companion object {
        fun fromKey(raw: String?): WidgetKind =
            entries.firstOrNull { it.key == raw } ?: QUICK_BAR
    }
}

enum class WidgetLayoutStyle(val id: String, val label: String, val description: String) {
    AUTO("auto", "Auto Adaptive", "Matches widget spans from 2x2 up to larger grids"),
    GRID("grid", "Balanced Grid", "Distributes selected actions evenly across rows"),
    FEATURED("featured", "Featured Primary", "Large top action card with secondary row below"),
    LIST("list", "Stacked Rows", "Full-width stacked action cards");

    companion object {
        fun fromId(raw: String?): WidgetLayoutStyle =
            entries.firstOrNull { it.id == raw } ?: AUTO
    }
}

enum class WidgetThemeStyle(val id: String, val label: String) {
    TRANSPARENT("transparent", "Transparent"),
    DARK_SLATE("dark_slate", "NoteCraft Slate"),
    DEEP_FOREST("deep_forest", "Deep Forest"),
    MINIMAL_OUTLINE("minimal_outline", "Minimal Neutral");

    companion object {
        fun fromId(raw: String?): WidgetThemeStyle =
            entries.firstOrNull { it.id == raw } ?: DARK_SLATE
    }
}

data class WidgetActionOption(
    val action: String,
    val label: String,
    val shortLabel: String,
)

object WidgetActionCatalog {
    val ALL: List<WidgetActionOption> = listOf(
        WidgetActionOption(ShortcutActions.ACTION_NEW_NOTE, "New Note", "Note"),
        WidgetActionOption(ShortcutActions.ACTION_DAILY_NOTE, "Daily Note", "Today"),
        WidgetActionOption(ShortcutActions.ACTION_SEARCH, "Search Notes", "Search"),
        WidgetActionOption(ShortcutActions.ACTION_NEW_BOARD, "Whiteboard", "Board"),
        WidgetActionOption(ShortcutActions.ACTION_NEW_DATABASE, "Database", "Database"),
        WidgetActionOption(ShortcutActions.ACTION_NEW_FOLDER, "New Folder", "Folder"),
        WidgetActionOption(ShortcutActions.ACTION_TAGS, "Tags View", "Tags"),
        WidgetActionOption(ShortcutActions.ACTION_OPEN, "Workspace", "Open"),
    )

    fun optionFor(action: String): WidgetActionOption? =
        ALL.firstOrNull { it.action == action }
}

data class WidgetCustomization(
    val title: String = "NoteCraft",
    val subtitle: String = "Quick Capture",
    val showHeader: Boolean = true,
    val showSubtitle: Boolean = false,
    val showLabels: Boolean = true,
    val showCustomizeButton: Boolean = true,
    val highlightFirstAction: Boolean = true,
    val layoutStyle: WidgetLayoutStyle = WidgetLayoutStyle.AUTO,
    val themeStyle: WidgetThemeStyle = WidgetThemeStyle.DARK_SLATE,
    val actions: List<String> = DEFAULT_QUICK_BAR_ACTIONS,
) {
    fun normalized(): WidgetCustomization {
        val cleanTitle = title.trim().take(28).trim().ifBlank { "NoteCraft" }
        val cleanSubtitle = subtitle.trim().take(32).trim()
        val validActions = actions
            .mapNotNull { ShortcutActions.sanitizeAction(it) }
            .distinct()
            .take(MAX_ACTIONS)
            .ifEmpty { DEFAULT_QUICK_BAR_ACTIONS }
        return copy(
            title = cleanTitle,
            subtitle = cleanSubtitle,
            actions = validActions,
        )
    }

    fun toJsonString(): String {
        val clean = normalized()
        val arr = JSONArray().apply {
            clean.actions.forEach { put(it) }
        }
        return JSONObject().apply {
            put("title", clean.title)
            put("subtitle", clean.subtitle)
            put("showHeader", clean.showHeader)
            put("showSubtitle", clean.showSubtitle)
            put("showLabels", clean.showLabels)
            put("showCustomizeButton", clean.showCustomizeButton)
            put("highlightFirstAction", clean.highlightFirstAction)
            put("layoutStyle", clean.layoutStyle.id)
            put("themeStyle", clean.themeStyle.id)
            put("actions", arr)
        }.toString()
    }

    companion object {
        const val MAX_ACTIONS = 6

        val DEFAULT_QUICK_BAR_ACTIONS: List<String> = listOf(
            ShortcutActions.ACTION_NEW_NOTE,
            ShortcutActions.ACTION_DAILY_NOTE,
            ShortcutActions.ACTION_NEW_BOARD,
            ShortcutActions.ACTION_SEARCH,
        )

        val DEFAULT_COMPACT_ACTIONS: List<String> = listOf(
            ShortcutActions.ACTION_NEW_NOTE,
            ShortcutActions.ACTION_DAILY_NOTE,
            ShortcutActions.ACTION_SEARCH,
        )

        fun defaultFor(kind: WidgetKind): WidgetCustomization = when (kind) {
            WidgetKind.QUICK_BAR -> WidgetCustomization(
                title = "NoteCraft",
                subtitle = "Workspace",
                showHeader = true,
                showSubtitle = false,
                showLabels = true,
                showCustomizeButton = true,
                highlightFirstAction = true,
                layoutStyle = WidgetLayoutStyle.AUTO,
                themeStyle = WidgetThemeStyle.DARK_SLATE,
                actions = DEFAULT_QUICK_BAR_ACTIONS,
            )

            WidgetKind.COMPACT -> WidgetCustomization(
                title = "NoteCraft",
                subtitle = "Quick Capture",
                showHeader = true,
                showSubtitle = false,
                showLabels = true,
                showCustomizeButton = true,
                highlightFirstAction = true,
                layoutStyle = WidgetLayoutStyle.FEATURED,
                themeStyle = WidgetThemeStyle.DARK_SLATE,
                actions = DEFAULT_COMPACT_ACTIONS,
            )

            WidgetKind.SINGLE_ACTION -> WidgetCustomization(
                title = "NoteCraft",
                subtitle = "",
                showHeader = false,
                showSubtitle = false,
                showLabels = true,
                showCustomizeButton = false,
                highlightFirstAction = false,
                layoutStyle = WidgetLayoutStyle.GRID,
                themeStyle = WidgetThemeStyle.TRANSPARENT,
                actions = listOf(ShortcutActions.ACTION_NEW_NOTE),
            )
        }

        fun fromJsonString(raw: String?, fallbackKind: WidgetKind = WidgetKind.QUICK_BAR): WidgetCustomization {
            val base = defaultFor(fallbackKind)
            if (raw.isNullOrBlank()) return base
            return try {
                val obj = JSONObject(raw)
                val arr = obj.optJSONArray("actions")
                val parsedActions = buildList {
                    if (arr != null) {
                        for (i in 0 until arr.length()) {
                            ShortcutActions.sanitizeAction(arr.optString(i))?.let { add(it) }
                        }
                    }
                }.distinct().take(MAX_ACTIONS).ifEmpty { base.actions }

                WidgetCustomization(
                    title = obj.optString("title", base.title),
                    subtitle = obj.optString("subtitle", base.subtitle),
                    showHeader = obj.optBoolean("showHeader", base.showHeader),
                    showSubtitle = obj.optBoolean("showSubtitle", base.showSubtitle),
                    showLabels = obj.optBoolean("showLabels", base.showLabels),
                    showCustomizeButton = obj.optBoolean("showCustomizeButton", base.showCustomizeButton),
                    highlightFirstAction = obj.optBoolean("highlightFirstAction", base.highlightFirstAction),
                    layoutStyle = WidgetLayoutStyle.fromId(obj.optString("layoutStyle", base.layoutStyle.id)),
                    themeStyle = WidgetThemeStyle.fromId(obj.optString("themeStyle", base.themeStyle.id)),
                    actions = parsedActions,
                ).normalized()
            } catch (_: Exception) {
                base
            }
        }
    }
}

object WidgetGridPlanner {
    fun planRows(
        customization: WidgetCustomization,
        minWidthDp: Int,
        minHeightDp: Int,
    ): List<List<String>> {
        val actions = customization.normalized().actions
        if (actions.isEmpty()) return emptyList()
        if (actions.size == 1) return listOf(listOf(actions.first()))

        return when (customization.layoutStyle) {
            WidgetLayoutStyle.LIST -> {
                if (actions.size <= 3) {
                    actions.map { listOf(it) }
                } else {
                    actions.chunked(2)
                }
            }

            WidgetLayoutStyle.FEATURED -> {
                val rest = actions.drop(1)
                when {
                    rest.size <= 3 -> listOf(listOf(actions.first()), rest)
                    else -> listOf(listOf(actions.first()), rest.take(2), rest.drop(2))
                }
            }

            WidgetLayoutStyle.GRID -> {
                when {
                    actions.size == 2 -> listOf(actions)
                    actions.size == 3 && minWidthDp < 210 -> listOf(listOf(actions[0]), actions.drop(1))
                    actions.size == 3 -> listOf(actions)
                    actions.size == 4 -> actions.chunked(2)
                    minWidthDp >= 220 -> actions.chunked(3)
                    else -> actions.chunked(2)
                }
            }

            WidgetLayoutStyle.AUTO -> {
                when {
                    actions.size == 2 -> {
                        if (minWidthDp >= 200 && minHeightDp < 150) {
                            listOf(actions)
                        } else {
                            actions.map { listOf(it) }
                        }
                    }

                    actions.size == 3 -> {
                        if (minWidthDp >= 220 && minHeightDp < 150) {
                            listOf(actions)
                        } else {
                            listOf(listOf(actions[0]), actions.drop(1))
                        }
                    }

                    actions.size == 4 -> actions.chunked(2)
                    minWidthDp >= 220 -> actions.chunked(3)
                    else -> actions.chunked(2)
                }
            }
        }
    }
}
