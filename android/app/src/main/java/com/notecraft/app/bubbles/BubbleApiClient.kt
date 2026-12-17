package com.notecraft.app.bubbles

import com.notecraft.app.security.VaultConfig
import okhttp3.CertificatePinner
import okhttp3.ConnectionSpec
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.util.concurrent.TimeUnit

data class BubbleWorkspace(
    val id: String,
    val title: String,
    val isLocked: Boolean,
    val isUnlocked: Boolean,
)

data class BubbleNoteItem(
    val id: String,
    val title: String,
    val workspaceId: String,
    val workspaceTitle: String,
    val plainText: String,
    val richReadOnly: Boolean,
    val rawContentJson: JSONObject,
    val rawPropertiesJson: JSONObject,
    val updatedAt: Long,
    val isSticky: Boolean,
    val isOpened: Boolean,
)

data class BubbleSnapshot(
    val workspaces: List<BubbleWorkspace>,
    val activeWorkspaceId: String?,
    val notes: List<BubbleNoteItem>,
)

enum class BubbleAuthStatus {
    OK,
    UNAUTHORIZED,
}

data class BubbleFetchResult(
    val status: BubbleAuthStatus,
    val snapshot: BubbleSnapshot?,
)

object BubbleDocCodec {
    private val NON_EDITABLE_NODES = setOf(
        "table",
        "tableRow",
        "tableCell",
        "tableHeader",
        "codeBlock",
        "blockquote",
        "image",
        "horizontalRule",
        "kanban",
        "database",
    )

    fun monogram(title: String): String {
        val words = title.trim()
            .split(Regex("\\s+"))
            .filter { it.any { ch -> ch.isLetterOrDigit() } }
        return when {
            words.isEmpty() -> "NT"
            words.size == 1 -> {
                val clean = words[0].filter { it.isLetterOrDigit() }.uppercase()
                when {
                    clean.length >= 2 -> clean.take(2)
                    clean.length == 1 -> "${clean}N"
                    else -> "NT"
                }
            }
            else -> {
                val a = words[0].firstOrNull { it.isLetterOrDigit() }?.uppercaseChar() ?: 'N'
                val b = words[1].firstOrNull { it.isLetterOrDigit() }?.uppercaseChar() ?: 'T'
                "$a$b"
            }
        }
    }

    fun extractEditablePlainText(contentJson: JSONObject?): Pair<String, Boolean> {
        if (contentJson == null || contentJson.length() == 0) {
            return "" to false
        }
        val lines = mutableListOf<String>()
        var rich = false

        fun extractInline(node: JSONObject): String {
            val type = node.optString("type", "")
            if (type == "text") return node.optString("text", "")
            if (type == "hardBreak") return "\n"
            val children = node.optJSONArray("content") ?: return ""
            val sb = StringBuilder()
            for (i in 0 until children.length()) {
                val child = children.optJSONObject(i) ?: continue
                sb.append(extractInline(child))
            }
            return sb.toString()
        }

        fun visitBlock(node: JSONObject) {
            val type = node.optString("type", "")
            if (type in NON_EDITABLE_NODES) {
                rich = true
            }
            when (type) {
                "doc" -> {
                    val children = node.optJSONArray("content") ?: return
                    for (i in 0 until children.length()) {
                        children.optJSONObject(i)?.let { visitBlock(it) }
                    }
                }
                "paragraph" -> lines.add(extractInline(node))
                "heading" -> {
                    val level = node.optJSONObject("attrs")?.optInt("level", 2)?.coerceIn(1, 3) ?: 2
                    val prefix = "#".repeat(level)
                    lines.add("$prefix ${extractInline(node)}")
                }
                "bulletList" -> {
                    val items = node.optJSONArray("content") ?: return
                    for (i in 0 until items.length()) {
                        val li = items.optJSONObject(i) ?: continue
                        val text = extractInline(li)
                        lines.add("- $text")
                    }
                }
                "orderedList" -> {
                    val items = node.optJSONArray("content") ?: return
                    for (i in 0 until items.length()) {
                        val li = items.optJSONObject(i) ?: continue
                        lines.add("${i + 1}. ${extractInline(li)}")
                    }
                }
                "taskList" -> {
                    val items = node.optJSONArray("content") ?: return
                    for (i in 0 until items.length()) {
                        val ti = items.optJSONObject(i) ?: continue
                        val checked = ti.optJSONObject("attrs")?.optBoolean("checked", false) == true
                        val mark = if (checked) "[x]" else "[ ]"
                        lines.add("$mark ${extractInline(ti)}")
                    }
                }
                else -> {
                    val text = extractInline(node)
                    if (text.isNotBlank()) lines.add(text)
                }
            }
        }

        visitBlock(contentJson)
        return lines.joinToString("\n").trimEnd('\n') to rich
    }

    fun buildPlainTextTipTapDoc(plainText: String): JSONObject {
        val nodes = JSONArray()
        val rawLines = plainText.replace("\r\n", "\n").split("\n")
        var idx = 0
        while (idx < rawLines.size) {
            val line = rawLines[idx]
            when {
                line.startsWith("[ ] ") || line.startsWith("[x] ") || line.startsWith("[X] ") -> {
                    val tasks = JSONArray()
                    while (idx < rawLines.size) {
                        val cur = rawLines[idx]
                        val isUnchecked = cur.startsWith("[ ] ")
                        val isChecked = cur.startsWith("[x] ") || cur.startsWith("[X] ")
                        if (!isUnchecked && !isChecked) break
                        val body = cur.drop(4)
                        val p = JSONObject().apply {
                            put("type", "paragraph")
                            if (body.isNotEmpty()) {
                                put("content", JSONArray().put(JSONObject().put("type", "text").put("text", body)))
                            }
                        }
                        tasks.put(
                            JSONObject().apply {
                                put("type", "taskItem")
                                put("attrs", JSONObject().put("checked", isChecked))
                                put("content", JSONArray().put(p))
                            },
                        )
                        idx += 1
                    }
                    nodes.put(JSONObject().put("type", "taskList").put("content", tasks))
                }
                line.startsWith("### ") -> {
                    nodes.put(headingNode(3, line.removePrefix("### ")))
                    idx += 1
                }
                line.startsWith("## ") -> {
                    nodes.put(headingNode(2, line.removePrefix("## ")))
                    idx += 1
                }
                line.startsWith("# ") -> {
                    nodes.put(headingNode(1, line.removePrefix("# ")))
                    idx += 1
                }
                else -> {
                    val p = JSONObject().apply {
                        put("type", "paragraph")
                        if (line.isNotEmpty()) {
                            put("content", JSONArray().put(JSONObject().put("type", "text").put("text", line)))
                        }
                    }
                    nodes.put(p)
                    idx += 1
                }
            }
        }
        if (nodes.length() == 0) {
            nodes.put(JSONObject().put("type", "paragraph"))
        }
        return JSONObject().put("type", "doc").put("content", nodes)
    }

    private fun headingNode(level: Int, text: String): JSONObject =
        JSONObject().apply {
            put("type", "heading")
            put("attrs", JSONObject().put("level", level))
            if (text.isNotEmpty()) {
                put("content", JSONArray().put(JSONObject().put("type", "text").put("text", text)))
            }
        }

    fun parseSnapshot(
        itemsJson: String,
        locksJson: String,
        preferredWsId: String?,
        openedIds: List<String>,
        activeNoteId: String?,
    ): BubbleSnapshot {
        val rawItems = JSONArray(itemsJson)
        val rawLocks = try {
            JSONArray(locksJson)
        } catch (_: Exception) {
            JSONArray()
        }

        val locksByWs = mutableMapOf<String, Pair<Boolean, Boolean>>()
        for (i in 0 until rawLocks.length()) {
            val l = rawLocks.optJSONObject(i) ?: continue
            val wsId = l.optString("workspace_id", "")
            if (wsId.isNotEmpty()) {
                locksByWs[wsId] = l.optBoolean("is_locked", false) to l.optBoolean("is_unlocked", true)
            }
        }

        val itemById = mutableMapOf<String, JSONObject>()
        val workspaces = mutableListOf<BubbleWorkspace>()
        for (i in 0 until rawItems.length()) {
            val obj = rawItems.optJSONObject(i) ?: continue
            val id = obj.optString("id", "")
            if (id.isEmpty() || obj.optBoolean("is_archived", false)) continue
            itemById[id] = obj
            if (obj.optString("type", "") == "workspace") {
                val (isLocked, isUnlocked) = locksByWs[id] ?: (false to true)
                val title = obj.optString("title", "").trim().ifEmpty { "Workspace" }
                workspaces.add(BubbleWorkspace(id = id, title = title, isLocked = isLocked, isUnlocked = isUnlocked))
            }
        }

        fun resolveRootWorkspaceId(itemId: String): String? {
            var curId: String? = itemId
            val visited = HashSet<String>()
            while (curId != null && visited.add(curId)) {
                val obj = itemById[curId] ?: return null
                if (obj.optString("type", "") == "workspace") return obj.optString("id", "")
                val parent = obj.optString("parent_id", "").trim()
                curId = parent.ifEmpty { null }
            }
            return null
        }

        val wsMap = workspaces.associateBy { it.id }
        val activeWsId = preferredWsId?.takeIf { id ->
            val ws = wsMap[id]
            ws != null && (!ws.isLocked || ws.isUnlocked)
        } ?: workspaces.firstOrNull { !it.isLocked || it.isUnlocked }?.id

        val openedRank = openedIds.withIndex().associate { it.value to it.index }
        val notes = mutableListOf<BubbleNoteItem>()
        for ((id, obj) in itemById) {
            val type = obj.optString("type", "")
            if (type == "workspace" || type == "folder") continue
            val wsId = resolveRootWorkspaceId(id) ?: continue
            val ws = wsMap[wsId] ?: continue
            if (ws.isLocked && !ws.isUnlocked) continue

            val props = obj.optJSONObject("properties") ?: JSONObject()
            val content = obj.optJSONObject("content") ?: JSONObject()
            val (plain, rich) = extractEditablePlainText(content)
            val isSticky = props.optBoolean("sticky", false)
            val isOpened = id == activeNoteId || openedRank.containsKey(id)
            notes.add(
                BubbleNoteItem(
                    id = id,
                    title = obj.optString("title", "").trim().ifEmpty { "Untitled Note" },
                    workspaceId = wsId,
                    workspaceTitle = ws.title,
                    plainText = plain,
                    richReadOnly = rich,
                    rawContentJson = content,
                    rawPropertiesJson = props,
                    updatedAt = obj.optLong("updated_at", 0L),
                    isSticky = isSticky,
                    isOpened = isOpened,
                ),
            )
        }

        val sorted = notes.sortedWith(
            compareByDescending<BubbleNoteItem> { it.id == activeNoteId }
                .thenBy { openedRank[it.id] ?: Int.MAX_VALUE }
                .thenByDescending { it.isSticky }
                .thenByDescending { it.workspaceId == activeWsId }
                .thenByDescending { it.updatedAt },
        ).take(12)

        return BubbleSnapshot(
            workspaces = workspaces,
            activeWorkspaceId = activeWsId,
            notes = sorted,
        )
    }
}

object BubbleApiClient {
    private val JSON_MEDIA = "application/json; charset=utf-8".toMediaType()

    private fun buildPinnedClient(config: VaultConfig): OkHttpClient {
        val parsed = config.serverUrl.toHttpUrlOrNull()
            ?: throw IllegalArgumentException("Invalid server URL")
        val pinner = CertificatePinner.Builder()
            .add(parsed.host, config.spkiPin)
            .build()
        return OkHttpClient.Builder()
            .certificatePinner(pinner)
            .connectionSpecs(listOf(ConnectionSpec.RESTRICTED_TLS, ConnectionSpec.MODERN_TLS))
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(12, TimeUnit.SECONDS)
            .followRedirects(false)
            .followSslRedirects(false)
            .build()
    }

    fun fetchSnapshot(
        config: VaultConfig,
        cookieHeader: String,
        preferredWsId: String?,
        openedIds: List<String>,
        activeNoteId: String?,
    ): BubbleFetchResult {
        if (cookieHeader.isBlank()) {
            return BubbleFetchResult(BubbleAuthStatus.UNAUTHORIZED, null)
        }
        val client = buildPinnedClient(config)
        val itemsReq = Request.Builder()
            .url("${config.serverUrl}/api/v1/items")
            .header("Cookie", cookieHeader)
            .get()
            .build()

        val itemsBody = client.newCall(itemsReq).execute().use { resp ->
            if (resp.code == 401 || resp.code == 403) {
                return BubbleFetchResult(BubbleAuthStatus.UNAUTHORIZED, null)
            }
            if (!resp.isSuccessful) {
                throw IOException("Server returned HTTP ${resp.code}")
            }
            resp.body?.string() ?: "[]"
        }

        val locksReq = Request.Builder()
            .url("${config.serverUrl}/api/v1/workspaces/locks")
            .header("Cookie", cookieHeader)
            .get()
            .build()

        val locksBody = client.newCall(locksReq).execute().use { resp ->
            if (resp.isSuccessful) resp.body?.string() ?: "[]" else "[]"
        }

        val snap = BubbleDocCodec.parseSnapshot(
            itemsJson = itemsBody,
            locksJson = locksBody,
            preferredWsId = preferredWsId,
            openedIds = openedIds,
            activeNoteId = activeNoteId,
        )
        return BubbleFetchResult(BubbleAuthStatus.OK, snap)
    }

    fun savePlainNote(
        config: VaultConfig,
        cookieHeader: String,
        note: BubbleNoteItem,
        newText: String,
    ): BubbleNoteItem {
        val client = buildPinnedClient(config)
        val doc = BubbleDocCodec.buildPlainTextTipTapDoc(newText)
        val props = JSONObject(note.rawPropertiesJson.toString()).apply {
            put("sticky", true)
        }
        val bodyJson = JSONObject().apply {
            put("content", doc)
            put("properties", props)
            put("search_text", newText)
        }
        val req = Request.Builder()
            .url("${config.serverUrl}/api/v1/items/${note.id}")
            .header("Cookie", cookieHeader)
            .patch(bodyJson.toString().toRequestBody(JSON_MEDIA))
            .build()

        client.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw IOException("Save failed (HTTP ${resp.code})")
            }
        }
        return note.copy(
            plainText = newText,
            rawContentJson = doc,
            rawPropertiesJson = props,
            isSticky = true,
        )
    }

    fun createStickyInWorkspace(
        config: VaultConfig,
        cookieHeader: String,
        workspaceId: String,
        title: String,
        initialText: String,
    ): BubbleNoteItem {
        require(workspaceId.isNotBlank()) { "Select an unlocked workspace first." }
        val client = buildPinnedClient(config)
        val cleanTitle = title.trim().ifEmpty { "Quick Sticky" }
        val doc = BubbleDocCodec.buildPlainTextTipTapDoc(initialText)
        val props = JSONObject().put("sticky", true)
        val bodyJson = JSONObject().apply {
            put("type", "note")
            put("title", cleanTitle)
            put("parent_id", workspaceId)
            put("properties", props)
            put("content", doc)
        }
        val req = Request.Builder()
            .url("${config.serverUrl}/api/v1/items")
            .header("Cookie", cookieHeader)
            .post(bodyJson.toString().toRequestBody(JSON_MEDIA))
            .build()

        val respBody = client.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw IOException("Create sticky failed (HTTP ${resp.code})")
            }
            resp.body?.string() ?: "{}"
        }
        val created = JSONObject(respBody)
        return BubbleNoteItem(
            id = created.optString("id"),
            title = created.optString("title", cleanTitle),
            workspaceId = workspaceId,
            workspaceTitle = "",
            plainText = initialText,
            richReadOnly = false,
            rawContentJson = doc,
            rawPropertiesJson = props,
            updatedAt = created.optLong("updated_at", System.currentTimeMillis() / 1000L),
            isSticky = true,
            isOpened = true,
        )
    }
}
