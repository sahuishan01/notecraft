package com.notecraft.app.bubbles

import com.notecraft.app.security.SecureVault
import com.notecraft.app.security.VaultConfig
import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException

enum class PendingOpKind {
    SAVE_NOTE,
    SET_STICKY,
    TOGGLE_TASK,
}

data class PendingBubbleOp(
    val kind: PendingOpKind,
    val itemId: String,
    val title: String? = null,
    val plainText: String? = null,
    val sticky: Boolean? = null,
    val taskIndex: Int? = null,
    val checked: Boolean? = null,
    val queuedAtMs: Long = System.currentTimeMillis(),
)

data class OfflineFlushResult(
    val syncedCount: Int,
    val remainingCount: Int,
    val unauthorized: Boolean,
)

object BubbleOfflineCodec {
    fun decodeOps(rawJson: String?): List<PendingBubbleOp> {
        if (rawJson.isNullOrBlank()) return emptyList()
        val arr = try {
            JSONArray(rawJson)
        } catch (_: Exception) {
            return emptyList()
        }
        return buildList {
            for (i in 0 until arr.length()) {
                val obj = arr.optJSONObject(i) ?: continue
                val kind = PendingOpKind.entries.firstOrNull { it.name == obj.optString("kind") } ?: continue
                val itemId = obj.optString("itemId", "").trim()
                if (itemId.isEmpty()) continue
                add(
                    PendingBubbleOp(
                        kind = kind,
                        itemId = itemId,
                        title = if (obj.has("title") && !obj.isNull("title")) obj.optString("title") else null,
                        plainText = if (obj.has("plainText") && !obj.isNull("plainText")) obj.optString("plainText") else null,
                        sticky = if (obj.has("sticky") && !obj.isNull("sticky")) obj.optBoolean("sticky") else null,
                        taskIndex = if (obj.has("taskIndex") && !obj.isNull("taskIndex")) obj.optInt("taskIndex") else null,
                        checked = if (obj.has("checked") && !obj.isNull("checked")) obj.optBoolean("checked") else null,
                        queuedAtMs = obj.optLong("queuedAtMs", 0L),
                    ),
                )
            }
        }
    }

    fun encodeOps(ops: List<PendingBubbleOp>): String {
        val arr = JSONArray()
        for (op in ops) {
            arr.put(
                JSONObject().apply {
                    put("kind", op.kind.name)
                    put("itemId", op.itemId)
                    if (op.title != null) put("title", op.title)
                    if (op.plainText != null) put("plainText", op.plainText)
                    if (op.sticky != null) put("sticky", op.sticky)
                    if (op.taskIndex != null) put("taskIndex", op.taskIndex)
                    if (op.checked != null) put("checked", op.checked)
                    put("queuedAtMs", op.queuedAtMs)
                },
            )
        }
        return arr.toString()
    }

    fun mergeEnqueue(existing: List<PendingBubbleOp>, op: PendingBubbleOp): List<PendingBubbleOp> {
        val out = existing.toMutableList()
        when (op.kind) {
            PendingOpKind.SAVE_NOTE -> {
                out.removeAll { it.kind == PendingOpKind.SAVE_NOTE && it.itemId == op.itemId }
                // Pending note content supersedes earlier pending task/sticky tweaks for that same note
                out.removeAll { it.kind == PendingOpKind.TOGGLE_TASK && it.itemId == op.itemId }
                out.add(op)
            }
            PendingOpKind.SET_STICKY -> {
                out.removeAll { it.kind == PendingOpKind.SET_STICKY && it.itemId == op.itemId }
                for (i in out.indices) {
                    if (out[i].kind == PendingOpKind.SAVE_NOTE && out[i].itemId == op.itemId) {
                        out[i] = out[i].copy(sticky = op.sticky)
                    }
                }
                out.add(op)
            }
            PendingOpKind.TOGGLE_TASK -> {
                out.removeAll {
                    it.kind == PendingOpKind.TOGGLE_TASK &&
                        it.itemId == op.itemId &&
                        it.taskIndex == op.taskIndex
                }
                out.add(op)
            }
        }
        return out
    }

    fun applyOpsToSnapshot(snapshot: BubbleSnapshot, ops: List<PendingBubbleOp>): BubbleSnapshot {
        if (ops.isEmpty()) return snapshot
        fun applyNote(note: BubbleNoteItem): BubbleNoteItem {
            var cur = note
            for (op in ops) {
                if (op.itemId != cur.id) continue
                when (op.kind) {
                    PendingOpKind.SAVE_NOTE -> {
                        val nextText = op.plainText ?: cur.plainText
                        val nextTitle = op.title?.trim()?.ifEmpty { cur.title } ?: cur.title
                        val nextSticky = op.sticky ?: cur.isSticky
                        val nextDoc = if (!cur.richReadOnly) {
                            BubbleDocCodec.buildPlainTextTipTapDoc(nextText)
                        } else {
                            cur.rawContentJson
                        }
                        val nextProps = JSONObject(cur.rawPropertiesJson.toString()).apply {
                            put("sticky", nextSticky)
                        }
                        cur = cur.copy(
                            title = nextTitle,
                            plainText = if (!cur.richReadOnly) nextText else cur.plainText,
                            isSticky = nextSticky,
                            rawContentJson = nextDoc,
                            rawPropertiesJson = nextProps,
                        )
                    }
                    PendingOpKind.SET_STICKY -> {
                        val nextSticky = op.sticky ?: cur.isSticky
                        val nextProps = JSONObject(cur.rawPropertiesJson.toString()).apply {
                            put("sticky", nextSticky)
                        }
                        cur = cur.copy(isSticky = nextSticky, rawPropertiesJson = nextProps)
                    }
                    PendingOpKind.TOGGLE_TASK -> {
                        val idx = op.taskIndex ?: continue
                        val updatedDoc = BubbleDocCodec.toggleTaskInContentJson(
                            cur.rawContentJson,
                            idx,
                            op.checked,
                        ) ?: continue
                        val (nextPlain, _) = BubbleDocCodec.extractEditablePlainText(updatedDoc)
                        cur = cur.copy(
                            plainText = if (!cur.richReadOnly) nextPlain else cur.plainText,
                            rawContentJson = updatedDoc,
                        )
                    }
                }
            }
            return cur
        }

        val updatedAll = snapshot.allNotes.map(::applyNote)
        val byId = updatedAll.associateBy { it.id }
        val updatedTop = snapshot.notes.map { byId[it.id] ?: it }
        return snapshot.copy(notes = updatedTop, allNotes = updatedAll)
    }

    fun isConnectivityError(err: Throwable): Boolean {
        if (err is BubbleHttpException) {
            return err.code >= 500 || err.code == 408 || err.code == 429
        }
        return err is IOException
    }
}

class BubbleOfflineQueue(private val vault: SecureVault) {
    fun listOps(): List<PendingBubbleOp> = synchronized(LOCK) {
        BubbleOfflineCodec.decodeOps(vault.loadEncryptedBlob(PREF_KEY, AAD))
    }

    fun pendingCount(): Int = listOps().size

    fun enqueue(op: PendingBubbleOp): Int = synchronized(LOCK) {
        val next = BubbleOfflineCodec.mergeEnqueue(listOps(), op)
        vault.saveEncryptedBlob(PREF_KEY, AAD, BubbleOfflineCodec.encodeOps(next))
        next.size
    }

    fun clearAll() = synchronized(LOCK) {
        vault.removeEncryptedBlob(PREF_KEY)
    }

    fun applyPendingToSnapshot(snapshot: BubbleSnapshot): BubbleSnapshot {
        val ops = listOps()
        return BubbleOfflineCodec.applyOpsToSnapshot(snapshot, ops)
    }

    fun flushPending(
        config: VaultConfig,
        cookieHeader: String,
        latestSnapshot: BubbleSnapshot?,
    ): OfflineFlushResult = synchronized(LOCK) {
        if (config.requireBiometric && !vault.loadLockSession().unlocked) {
            return OfflineFlushResult(syncedCount = 0, remainingCount = listOps().size, unauthorized = false)
        }
        if (cookieHeader.isBlank()) {
            return OfflineFlushResult(syncedCount = 0, remainingCount = listOps().size, unauthorized = true)
        }
        val queue = listOps().toMutableList()
        if (queue.isEmpty()) {
            return OfflineFlushResult(syncedCount = 0, remainingCount = 0, unauthorized = false)
        }
        var synced = 0
        val notesById = latestSnapshot?.allNotes?.associateBy { it.id }.orEmpty().toMutableMap()
        val iterator = queue.listIterator()
        while (iterator.hasNext()) {
            val op = iterator.next()
            try {
                when (op.kind) {
                    PendingOpKind.SAVE_NOTE -> {
                        val base = notesById[op.itemId]
                        if (base == null) {
                            iterator.remove()
                            continue
                        }
                        val updated = BubbleApiClient.savePlainNote(
                            config = config,
                            cookieHeader = cookieHeader,
                            note = base,
                            newText = op.plainText ?: base.plainText,
                            newTitle = op.title,
                            stickyOverride = op.sticky,
                        )
                        notesById[op.itemId] = updated
                        iterator.remove()
                        synced += 1
                    }
                    PendingOpKind.SET_STICKY -> {
                        val base = notesById[op.itemId]
                        if (base == null) {
                            iterator.remove()
                            continue
                        }
                        val updated = BubbleApiClient.setNoteSticky(
                            config = config,
                            cookieHeader = cookieHeader,
                            note = base,
                            sticky = op.sticky ?: base.isSticky,
                        )
                        notesById[op.itemId] = updated
                        iterator.remove()
                        synced += 1
                    }
                    PendingOpKind.TOGGLE_TASK -> {
                        val base = notesById[op.itemId]
                        val taskIdx = op.taskIndex
                        if (base == null || taskIdx == null) {
                            iterator.remove()
                            continue
                        }
                        val toggledDoc = BubbleDocCodec.toggleTaskInContentJson(
                            base.rawContentJson,
                            taskIdx,
                            op.checked,
                        )
                        if (toggledDoc == null) {
                            iterator.remove()
                            continue
                        }
                        BubbleApiClient.patchContentJson(config, cookieHeader, base.id, toggledDoc)
                        val (nextPlain, _) = BubbleDocCodec.extractEditablePlainText(toggledDoc)
                        notesById[op.itemId] = base.copy(
                            rawContentJson = toggledDoc,
                            plainText = if (!base.richReadOnly) nextPlain else base.plainText,
                        )
                        iterator.remove()
                        synced += 1
                    }
                }
            } catch (e: BubbleHttpException) {
                if (e.code == 401 || e.code == 403) {
                    vault.saveEncryptedBlob(PREF_KEY, AAD, BubbleOfflineCodec.encodeOps(queue))
                    return OfflineFlushResult(synced, queue.size, unauthorized = true)
                }
                if (e.code == 404 || e.code == 423) {
                    // Drop locked/missing note mutation rather than retrying against locked vault
                    iterator.remove()
                    continue
                }
                break
            } catch (e: Exception) {
                if (BubbleOfflineCodec.isConnectivityError(e)) {
                    break
                }
                iterator.remove()
            }
        }
        if (queue.isEmpty()) {
            vault.removeEncryptedBlob(PREF_KEY)
        } else {
            vault.saveEncryptedBlob(PREF_KEY, AAD, BubbleOfflineCodec.encodeOps(queue))
        }
        OfflineFlushResult(syncedCount = synced, remainingCount = queue.size, unauthorized = false)
    }

    companion object {
        private val LOCK = Any()
        private const val PREF_KEY = "bubble_offline_queue_v1"
        private const val AAD = "notecraft-bubble-queue-v1"
    }
}
