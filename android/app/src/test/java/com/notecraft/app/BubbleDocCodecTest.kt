package com.notecraft.app

import com.notecraft.app.bubbles.BubbleContextStore
import com.notecraft.app.bubbles.BubbleDocCodec
import com.notecraft.app.bubbles.BubbleHttpException
import com.notecraft.app.bubbles.BubbleOfflineCodec
import com.notecraft.app.bubbles.BubblePreviewBlock
import com.notecraft.app.bubbles.PendingBubbleOp
import com.notecraft.app.bubbles.PendingOpKind
import com.notecraft.app.security.VaultConfig
import com.notecraft.app.shortcuts.ShortcutActions
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException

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

        BubbleContextStore.closeNoteInBubble("n-2")
        assertTrue("n-2" in BubbleContextStore.closedInBubbleIds.value)
        assertEquals(listOf("n-1"), BubbleContextStore.context.value.openedNoteIds)

        BubbleContextStore.openNoteInBubble("n-2")
        assertFalse("n-2" in BubbleContextStore.closedInBubbleIds.value)
        assertEquals("n-2", BubbleContextStore.context.value.activeNoteId)

        BubbleContextStore.clearSensitiveMemory()
        assertNull(BubbleContextStore.snapshot.value)
        assertTrue(BubbleContextStore.closedInBubbleIds.value.isEmpty())
        assertTrue(ShortcutActions.ACTION_OPEN == "open")
    }

    @Test
    fun selectOpenBubbleNotesSupportsClosingAndReopeningStickiesAndFolderPaths() {
        val itemsJson = """
            [
              {"id":"ws-1","type":"workspace","title":"Personal","is_archived":false,"updated_at":10},
              {"id":"f-1","type":"folder","title":"Projects","parent_id":"ws-1","is_archived":false,"updated_at":11},
              {"id":"n-1","type":"note","title":"Roadmap","parent_id":"f-1","is_archived":false,"properties":{},"content":{},"updated_at":20},
              {"id":"n-2","type":"note","title":"Scratchpad","parent_id":"ws-1","is_archived":false,"properties":{"sticky":true},"content":{},"updated_at":30}
            ]
        """.trimIndent()
        val snap = BubbleDocCodec.parseSnapshot(
            itemsJson = itemsJson,
            locksJson = """[{"workspace_id":"ws-1","is_locked":false,"is_unlocked":true}]""",
            preferredWsId = "ws-1",
            openedIds = emptyList(),
            activeNoteId = null,
        )
        assertEquals("Projects", snap.allNotes.first { it.id == "n-1" }.folderPath)
        assertEquals(listOf("n-2"), BubbleDocCodec.selectOpenBubbleNotes(snap, emptyList(), emptySet()).map { it.id })
        assertEquals(listOf("n-1", "n-2"), BubbleDocCodec.selectOpenBubbleNotes(snap, listOf("n-1"), emptySet()).map { it.id })
        assertTrue(BubbleDocCodec.selectOpenBubbleNotes(snap, emptyList(), setOf("n-2")).isEmpty())
    }

    @Test
    fun safePreviewBlocksTaskTogglingAndOfflineQueueRoundTripCleanly() {
        val md = "# Title\n[ ] First task\n[x] Done task\n> Quoted\n```\nalert(1)\n```\n---"
        val blocks = BubbleDocCodec.parseSafePreviewBlocks(md)
        assertTrue(blocks[0] is BubblePreviewBlock.Heading)
        assertTrue(blocks[1] is BubblePreviewBlock.TaskItem)
        assertFalse((blocks[1] as BubblePreviewBlock.TaskItem).checked)
        assertTrue(blocks[4] is BubblePreviewBlock.CodeBlock)
        assertTrue(blocks.last() is BubblePreviewBlock.Divider)

        val toggled = BubbleDocCodec.toggleTaskLine(md, 0)
        assertTrue(toggled.contains("[x] First task"))

        val doc = BubbleDocCodec.buildPlainTextTipTapDoc(md)
        val toggledDoc = BubbleDocCodec.toggleTaskInContentJson(doc, 0, true)
        assertNotNull(toggledDoc)
        val (plainAfter, _) = BubbleDocCodec.extractEditablePlainText(toggledDoc)
        assertTrue(plainAfter.contains("[x] First task"))

        val snap = BubbleDocCodec.parseSnapshot(
            itemsJson = """
                [
                  {"id":"ws-1","type":"workspace","title":"Work","is_archived":false,"updated_at":1},
                  {"id":"n-1","type":"note","title":"Checklist","parent_id":"ws-1","is_archived":false,"properties":{"sticky":false},"content":${doc},"updated_at":10}
                ]
            """.trimIndent(),
            locksJson = """[{"workspace_id":"ws-1","is_locked":false,"is_unlocked":true}]""",
            preferredWsId = "ws-1",
            openedIds = listOf("n-1"),
            activeNoteId = "n-1",
        )
        val extractedTasks = BubbleDocCodec.extractTasksFromSnapshot(snap)
        assertEquals(2, extractedTasks.size)
        assertFalse(extractedTasks[0].checked)
        assertEquals("First task", extractedTasks[0].text)

        val merged = BubbleOfflineCodec.mergeEnqueue(
            listOf(PendingBubbleOp(PendingOpKind.SAVE_NOTE, "n-1", title = "Old", plainText = "x", sticky = false)),
            PendingBubbleOp(PendingOpKind.SAVE_NOTE, "n-1", title = "Renamed", plainText = "# Updated\n[ ] Queued", sticky = true),
        )
        val mergedWithPin = BubbleOfflineCodec.mergeEnqueue(
            merged,
            PendingBubbleOp(PendingOpKind.SET_STICKY, "n-1", sticky = false),
        )
        val roundTripped = BubbleOfflineCodec.decodeOps(BubbleOfflineCodec.encodeOps(mergedWithPin))
        assertEquals(2, roundTripped.size)
        val updatedSnap = BubbleOfflineCodec.applyOpsToSnapshot(snap, roundTripped)
        val updatedNote = updatedSnap.allNotes.first { it.id == "n-1" }
        assertEquals("Renamed", updatedNote.title)
        assertFalse(updatedNote.isSticky)
        assertTrue(updatedNote.plainText.contains("Queued"))

        assertTrue(BubbleOfflineCodec.isConnectivityError(IOException("offline")))
        assertFalse(BubbleOfflineCodec.isConnectivityError(BubbleHttpException(423, "Locked")))
        assertFalse(BubbleOfflineCodec.isConnectivityError(BubbleHttpException(401, "Unauthorized")))
    }
}
