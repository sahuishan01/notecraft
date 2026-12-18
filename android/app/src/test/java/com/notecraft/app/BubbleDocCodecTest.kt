package com.notecraft.app

import com.notecraft.app.bubbles.BubbleContextStore
import com.notecraft.app.bubbles.BubbleDocCodec
import com.notecraft.app.security.VaultConfig
import com.notecraft.app.shortcuts.ShortcutActions
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BubbleDocCodecTest {

    @Test
    fun monogramGeneratesCleanInitials() {
        assertEquals("QN", BubbleDocCodec.monogram("Quick Note"))
        assertEquals("DA", BubbleDocCodec.monogram("Daily"))
        assertEquals("NT", BubbleDocCodec.monogram("   "))
        assertEquals("AN", BubbleDocCodec.monogram("a"))
    }

    @Test
    fun roundTripsPlainTextAndMarksRichBlocksReadOnly() {
        val sample = "# Heading 1\nBody line\n[ ] Todo 1\n[x] Done 2"
        val doc = BubbleDocCodec.buildPlainTextTipTapDoc(sample)
        val (extracted, rich) = BubbleDocCodec.extractEditablePlainText(doc)
        assertFalse(rich)
        assertEquals("# Heading 1\nBody line\n[ ] Todo 1\n[x] Done 2", extracted)

        val richDoc = org.json.JSONObject(
            """{"type":"doc","content":[{"type":"table","content":[{"type":"tableRow","content":[{"type":"tableCell","content":[{"type":"paragraph","content":[{"type":"text","text":"Cell"}]}]}]}]}]}""",
        )
        val (richText, isRich) = BubbleDocCodec.extractEditablePlainText(richDoc)
        assertTrue(isRich)
        assertEquals("Cell", richText)
    }

    @Test
    fun parseSnapshotHidesLockedWorkspaceNotesAndPrioritizesOpenedAndSticky() {
        val itemsJson = """
            [
              {"id":"ws-open","type":"workspace","title":"Work","is_archived":false,"updated_at":10},
              {"id":"ws-secret","type":"workspace","title":"Private","is_archived":false,"updated_at":10},
              {"id":"n-secret","type":"note","title":"Vault Pin","parent_id":"ws-secret","is_archived":false,"properties":{"sticky":true},"content":{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Secret123"}]}]},"updated_at":500},
              {"id":"n-normal","type":"note","title":"Backlog","parent_id":"ws-open","is_archived":false,"properties":{},"content":{},"updated_at":200},
              {"id":"n-sticky","type":"note","title":"Quick Pad","parent_id":"ws-open","is_archived":false,"properties":{"sticky":true},"content":{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Call Alex"}]}]},"updated_at":100},
              {"id":"n-opened","type":"note","title":"Sprint Plan","parent_id":"ws-open","is_archived":false,"properties":{},"content":{},"updated_at":50}
            ]
        """.trimIndent()

        val locksJson = """
            [
              {"workspace_id":"ws-open","is_locked":false,"is_unlocked":true},
              {"workspace_id":"ws-secret","is_locked":true,"is_unlocked":false}
            ]
        """.trimIndent()

        val snap = BubbleDocCodec.parseSnapshot(
            itemsJson = itemsJson,
            locksJson = locksJson,
            preferredWsId = "ws-secret",
            openedIds = listOf("n-opened"),
            activeNoteId = null,
        )

        assertEquals("ws-open", snap.activeWorkspaceId)
        assertTrue(snap.notes.none { it.id == "n-secret" })
        assertEquals(listOf("n-opened", "n-sticky", "n-normal"), snap.notes.map { it.id })
        assertEquals("Call Alex", snap.notes.first { it.id == "n-sticky" }.plainText)
        assertTrue(snap.notes.first { it.id == "n-opened" }.isOpened)
    }

    @Test
    fun bubbleContextStoreAndVaultConfigDefaultsWorkCleanly() {
        val cfg = VaultConfig(serverUrl = "https://notes.example.com", spkiPin = "sha256/abc=")
        assertTrue(cfg.floatingBubblesEnabled)
        assertTrue(cfg.inAppBubbleBarEnabled)

        BubbleContextStore.updateFromWebJson(
            """{"workspaceId":"ws-1","workspaceTitle":"Dev","activeNoteId":"n-2","openedIds":["n-1","n-2","n-1"]}""",
        )
        val ctx = BubbleContextStore.context.value
        assertEquals("ws-1", ctx.workspaceId)
        assertEquals("Dev", ctx.workspaceTitle)
        assertEquals("n-2", ctx.activeNoteId)
        assertEquals(listOf("n-1", "n-2"), ctx.openedNoteIds)

        BubbleContextStore.requestInAppBubble("n-2")
        assertEquals("n-2", BubbleContextStore.inAppExpandRequest.value?.first)
        BubbleContextStore.clearInAppExpandRequest()
        assertNull(BubbleContextStore.inAppExpandRequest.value)

        BubbleContextStore.clearSensitiveMemory()
        assertNull(BubbleContextStore.snapshot.value)
        assertTrue(ShortcutActions.ACTION_OPEN == "open")
    }
}
