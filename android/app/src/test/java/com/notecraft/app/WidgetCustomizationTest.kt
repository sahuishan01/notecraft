package com.notecraft.app

import com.notecraft.app.shortcuts.ShortcutActions
import com.notecraft.app.widgets.WidgetActionCatalog
import com.notecraft.app.widgets.WidgetCustomization
import com.notecraft.app.widgets.WidgetGridPlanner
import com.notecraft.app.widgets.WidgetKind
import com.notecraft.app.widgets.WidgetLayoutStyle
import com.notecraft.app.widgets.WidgetThemeStyle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

class WidgetCustomizationTest {

    @Test
    fun supportsExpandedWidgetShortcutAllowlistAndUniqueSlotRequestCodes() {
        val valid = listOf(
            "open",
            "new-note",
            "daily-note",
            "search",
            "new-board",
            "new-database",
            "new-folder",
            "tags",
        )
        valid.forEach { action ->
            assertEquals(action, ShortcutActions.sanitizeAction("  ${action.uppercase()}  "))
            assertTrue(WidgetActionCatalog.optionFor(action) != null)
        }
        assertNull(ShortcutActions.sanitizeAction("../secret"))
        assertNull(ShortcutActions.sanitizeAction("javascript:alert(1)"))

        assertNotEquals(
            ShortcutActions.requestCodeFor(ShortcutActions.ACTION_NEW_NOTE, 0),
            ShortcutActions.requestCodeFor(ShortcutActions.ACTION_NEW_NOTE, 1),
        )
        assertNotEquals(
            ShortcutActions.requestCodeFor(ShortcutActions.ACTION_NEW_NOTE, 0),
            ShortcutActions.requestCodeFor(ShortcutActions.ACTION_DAILY_NOTE, 0),
        )
    }

    @Test
    fun normalizesAndRoundTripsWidgetCustomizationJson() {
        val raw = WidgetCustomization(
            title = "   ",
            subtitle = "  Personal Knowledge Base Capture Line Exceeding Limit ",
            showHeader = false,
            showSubtitle = true,
            showLabels = false,
            showCustomizeButton = false,
            highlightFirstAction = false,
            layoutStyle = WidgetLayoutStyle.FEATURED,
            themeStyle = WidgetThemeStyle.DEEP_FOREST,
            actions = listOf(
                "NEW-BOARD",
                "new-board",
                "invalid-xss",
                "daily-note",
                "new-database",
                "tags",
                "new-folder",
                "search",
                "open",
            ),
        )
        val json = raw.toJsonString()
        val restored = WidgetCustomization.fromJsonString(json, WidgetKind.COMPACT)

        assertEquals("NoteCraft", restored.title)
        assertEquals("Personal Knowledge Base Capture", restored.subtitle)
        assertFalse(restored.showHeader)
        assertTrue(restored.showSubtitle)
        assertFalse(restored.showLabels)
        assertFalse(restored.showCustomizeButton)
        assertFalse(restored.highlightFirstAction)
        assertEquals(WidgetLayoutStyle.FEATURED, restored.layoutStyle)
        assertEquals(WidgetThemeStyle.DEEP_FOREST, restored.themeStyle)
        assertEquals(
            listOf("new-board", "daily-note", "new-database", "tags", "new-folder", "search"),
            restored.actions,
        )

        val fallback = WidgetCustomization.fromJsonString("{broken json", WidgetKind.COMPACT)
        assertEquals(WidgetKind.COMPACT.let { WidgetCustomization.defaultFor(it).actions }, fallback.actions)
    }

    @Test
    fun plansResponsiveRowsFor2x2AndLargerGridsWithoutDroppingActions() {
        val fourActions = WidgetCustomization(
            layoutStyle = WidgetLayoutStyle.AUTO,
            actions = listOf("new-note", "daily-note", "new-board", "search"),
        )
        assertEquals(
            listOf(listOf("new-note", "daily-note"), listOf("new-board", "search")),
            WidgetGridPlanner.planRows(fourActions, minWidthDp = 120, minHeightDp = 120),
        )

        val featuredThree = WidgetCustomization(
            layoutStyle = WidgetLayoutStyle.FEATURED,
            actions = listOf("new-note", "daily-note", "search"),
        )
        assertEquals(
            listOf(listOf("new-note"), listOf("daily-note", "search")),
            WidgetGridPlanner.planRows(featuredThree, minWidthDp = 120, minHeightDp = 120),
        )

        val sixActions = WidgetCustomization(
            layoutStyle = WidgetLayoutStyle.GRID,
            actions = listOf("new-note", "daily-note", "search", "new-board", "new-database", "tags"),
        )
        // Narrow 2x2 packs 6 actions into 3 rows x 2 cols; wide 4x2 packs into 2 rows x 3 cols
        assertEquals(
            listOf(
                listOf("new-note", "daily-note"),
                listOf("search", "new-board"),
                listOf("new-database", "tags"),
            ),
            WidgetGridPlanner.planRows(sixActions, minWidthDp = 140, minHeightDp = 140),
        )
        assertEquals(
            listOf(
                listOf("new-note", "daily-note", "search"),
                listOf("new-board", "new-database", "tags"),
            ),
            WidgetGridPlanner.planRows(sixActions, minWidthDp = 250, minHeightDp = 140),
        )

        val stackedList = WidgetCustomization(
            layoutStyle = WidgetLayoutStyle.LIST,
            actions = listOf("new-note", "daily-note", "search"),
        )
        assertEquals(
            listOf(listOf("new-note"), listOf("daily-note"), listOf("search")),
            WidgetGridPlanner.planRows(stackedList, minWidthDp = 140, minHeightDp = 140),
        )

        val singleDefault = WidgetCustomization.defaultFor(WidgetKind.SINGLE_ACTION)
        assertFalse(singleDefault.showHeader)
        assertFalse(singleDefault.highlightFirstAction)
        assertEquals(WidgetThemeStyle.TRANSPARENT, singleDefault.themeStyle)
        assertEquals(listOf("new-note"), singleDefault.actions)
        assertEquals(
            WidgetThemeStyle.TRANSPARENT,
            WidgetCustomization.fromJsonString(singleDefault.toJsonString(), WidgetKind.SINGLE_ACTION).themeStyle,
        )
    }

    @Test
    fun widgetLayoutsContainOnlyRemoteViewAllowedTags() {
        val allowedTags = setOf("LinearLayout", "FrameLayout", "RelativeLayout", "ImageView", "TextView")
        val candidates = listOf(
            File("src/main/res/layout"),
            File("app/src/main/res/layout"),
        )
        val layoutDir = candidates.firstOrNull { it.isDirectory }
        assertTrue("Expected res/layout directory", layoutDir != null)
        val widgetFiles = layoutDir!!.listFiles { f -> f.name.startsWith("widget_") && f.name.endsWith(".xml") }
        assertTrue("Expected widget_*.xml layouts", !widgetFiles.isNullOrEmpty())

        val dbf = DocumentBuilderFactory.newInstance().apply {
            setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
        }
        widgetFiles!!.forEach { file ->
            val doc = dbf.newDocumentBuilder().parse(file)
            val allNodes = doc.getElementsByTagName("*")
            for (i in 0 until allNodes.length) {
                val tag = allNodes.item(i).nodeName
                assertTrue(
                    "Disallowed RemoteViews tag <$tag> in ${file.name}",
                    tag in allowedTags,
                )
            }
        }
    }
}
