package com.notecraft.app.bubbles

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONObject

data class BubbleBridgeContext(
    val workspaceId: String? = null,
    val workspaceTitle: String? = null,
    val activeNoteId: String? = null,
    val openedNoteIds: List<String> = emptyList(),
)

/**
 * In-memory reactive store bridging opened/sticky note IDs from the WebView
 * into the in-app quick bubble and the system-wide floating Chat-Head service.
 * Never persists sensitive note plaintext to unencrypted preferences.
 */
object BubbleContextStore {
    private val _context = MutableStateFlow(BubbleBridgeContext())
    val context: StateFlow<BubbleBridgeContext> = _context.asStateFlow()

    private val _snapshot = MutableStateFlow<BubbleSnapshot?>(null)
    val snapshot: StateFlow<BubbleSnapshot?> = _snapshot.asStateFlow()

    private val _inAppExpandRequest = MutableStateFlow<Pair<String, Long>?>(null)
    val inAppExpandRequest: StateFlow<Pair<String, Long>?> = _inAppExpandRequest.asStateFlow()

    @Volatile
    var overlayDismissedByUser: Boolean = false

    @Volatile
    private var expandNonce: Long = 0L

    fun updateFromWebJson(rawJson: String) {
        val parsed = try {
            val obj = JSONObject(rawJson)
            val wsId = obj.optString("workspaceId", "").trim().ifEmpty { null }
            val wsTitle = obj.optString("workspaceTitle", "").trim().ifEmpty { null }
            val activeId = obj.optString("activeNoteId", "").trim().ifEmpty { null }
            val arr = obj.optJSONArray("openedIds")
            val opened = buildList {
                if (arr != null) {
                    for (i in 0 until arr.length()) {
                        val id = arr.optString(i, "").trim()
                        if (id.isNotEmpty() && id !in this) {
                            add(id)
                        }
                    }
                }
                if (activeId != null && activeId !in this) {
                    add(0, activeId)
                }
            }.take(10)
            BubbleBridgeContext(
                workspaceId = wsId,
                workspaceTitle = wsTitle,
                activeNoteId = activeId,
                openedNoteIds = opened,
            )
        } catch (_: Exception) {
            return
        }
        _context.value = parsed
    }

    fun recordOpenedNote(noteId: String) {
        val clean = noteId.trim()
        if (clean.isEmpty()) return
        val cur = _context.value
        val nextIds = listOf(clean) + cur.openedNoteIds.filter { it != clean }
        _context.value = cur.copy(
            activeNoteId = clean,
            openedNoteIds = nextIds.take(10),
        )
    }

    fun updateSnapshot(snap: BubbleSnapshot?) {
        _snapshot.value = snap
    }

    fun requestInAppBubble(noteId: String) {
        val clean = noteId.trim()
        if (clean.isNotEmpty()) {
            recordOpenedNote(clean)
        }
        expandNonce += 1L
        _inAppExpandRequest.value = clean to expandNonce
    }

    fun clearInAppExpandRequest() {
        _inAppExpandRequest.value = null
    }

    fun clearSensitiveMemory() {
        _snapshot.value = null
        _inAppExpandRequest.value = null
    }
}
