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
    val folderPath: String = "",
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
    val allNotes: List<BubbleNoteItem> = notes,
)

data class BubbleTaskEntry(
    val itemId: String,
    val noteTitle: String,
    val workspaceId: String,
    val workspaceTitle: String,
    val taskIndex: Int,
    val text: String,
    val checked: Boolean,
    val isRichReadOnly: Boolean,
)

sealed class BubblePreviewBlock {
    data class Heading(val level: Int, val text: String) : BubblePreviewBlock()
    data class TaskItem(val taskIndex: Int, val checked: Boolean, val text: String) : BubblePreviewBlock()
    data class BulletItem(val text: String) : BubblePreviewBlock()
    data class OrderedItem(val marker: String, val text: String) : BubblePreviewBlock()
    data class Quote(val text: String) : BubblePreviewBlock()
    data class CodeBlock(val lang: String, val code: String) : BubblePreviewBlock()
    data object Divider : BubblePreviewBlock()
    data class Paragraph(val text: String) : BubblePreviewBlock()
}

class BubbleHttpException(val code: Int, message: String) : IOException(message)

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

        fun resolveWorkspaceAndFolderPath(itemId: String): Pair<String, String>? {
            var curId: String? = itemId
            val visited = HashSet<String>()
            val folders = mutableListOf<String>()
            while (curId != null && visited.add(curId)) {
                val obj = itemById[curId] ?: return null
                val itemType = obj.optString("type", "")
                if (itemType == "workspace") {
                    val wsId = obj.optString("id", "")
                    return wsId to folders.asReversed().joinToString(" / ")
                }
                if (curId != itemId && itemType == "folder") {
                    val fname = obj.optString("title", "").trim().ifEmpty { "Folder" }
                    folders.add(fname)
                }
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
            val (wsId, folderPath) = resolveWorkspaceAndFolderPath(id) ?: continue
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
                    folderPath = folderPath,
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

        val sortedAll = notes.sortedWith(
            compareByDescending<BubbleNoteItem> { it.id == activeNoteId }
                .thenBy { openedRank[it.id] ?: Int.MAX_VALUE }
                .thenByDescending { it.isSticky }
                .thenByDescending { it.workspaceId == activeWsId }
                .thenByDescending { it.updatedAt },
        )

        return BubbleSnapshot(
            workspaces = workspaces,
            activeWorkspaceId = activeWsId,
            notes = sortedAll.take(12),
            allNotes = sortedAll,
        )
    }

    fun selectOpenBubbleNotes(
        snapshot: BubbleSnapshot,
        openedIds: List<String>,
        closedIds: Set<String>,
    ): List<BubbleNoteItem> {
        val rank = openedIds.withIndex().associate { it.value to it.index }
        return snapshot.allNotes
            .filter { item ->
                item.id !in closedIds && (rank.containsKey(item.id) || item.isSticky)
            }
            .sortedWith(
                compareBy<BubbleNoteItem> { rank[it.id] ?: Int.MAX_VALUE }
                    .thenByDescending { it.isSticky }
                    .thenByDescending { it.updatedAt },
            )
    }

    fun sanitizeSafeDisplayText(raw: String): String {
        val sb = StringBuilder(raw.length)
        for (ch in raw) {
            if (ch == '\u0000' || ch in '\u202A'..'\u202E' || ch in '\u2066'..'\u2069') continue
            sb.append(ch)
        }
        return sb.toString()
    }

    fun parseSafePreviewBlocks(plainText: String): List<BubblePreviewBlock> {
        val clean = sanitizeSafeDisplayText(plainText).replace("\r\n", "\n")
        if (clean.isBlank()) return emptyList()
        val lines = clean.split("\n")
        val out = mutableListOf<BubblePreviewBlock>()
        var taskIdx = 0
        var i = 0
        while (i < lines.size) {
            val line = lines[i]
            val trimmed = line.trim()
            when {
                trimmed.startsWith("```") -> {
                    val lang = trimmed.removePrefix("```").trim()
                    val codeLines = mutableListOf<String>()
                    i += 1
                    while (i < lines.size && !lines[i].trim().startsWith("```")) {
                        codeLines.add(lines[i])
                        i += 1
                    }
                    if (i < lines.size) i += 1
                    out.add(BubblePreviewBlock.CodeBlock(lang, codeLines.joinToString("\n")))
                }
                trimmed == "---" || trimmed == "***" -> {
                    out.add(BubblePreviewBlock.Divider)
                    i += 1
                }
                trimmed.startsWith("### ") -> {
                    out.add(BubblePreviewBlock.Heading(3, trimmed.removePrefix("### ")))
                    i += 1
                }
                trimmed.startsWith("## ") -> {
                    out.add(BubblePreviewBlock.Heading(2, trimmed.removePrefix("## ")))
                    i += 1
                }
                trimmed.startsWith("# ") -> {
                    out.add(BubblePreviewBlock.Heading(1, trimmed.removePrefix("# ")))
                    i += 1
                }
                parseTaskSyntax(line) != null -> {
                    val (checked, body) = parseTaskSyntax(line)!!
                    out.add(BubblePreviewBlock.TaskItem(taskIdx, checked, body))
                    taskIdx += 1
                    i += 1
                }
                line.startsWith("> ") -> {
                    out.add(BubblePreviewBlock.Quote(line.removePrefix("> ")))
                    i += 1
                }
                line.startsWith("- ") || line.startsWith("* ") -> {
                    out.add(BubblePreviewBlock.BulletItem(line.drop(2)))
                    i += 1
                }
                else -> {
                    val dotIdx = line.indexOf(". ")
                    val numPrefix = if (dotIdx in 1..3) line.substring(0, dotIdx) else ""
                    if (numPrefix.isNotEmpty() && numPrefix.all { it.isDigit() }) {
                        out.add(BubblePreviewBlock.OrderedItem("$numPrefix.", line.substring(dotIdx + 2)))
                    } else if (trimmed.isNotEmpty()) {
                        out.add(BubblePreviewBlock.Paragraph(line))
                    }
                    i += 1
                }
            }
        }
        return out
    }

    private fun parseTaskSyntax(line: String): Pair<Boolean, String>? {
        val t = line.trimStart()
        return when {
            t.startsWith("[ ] ") -> false to t.drop(4)
            t.startsWith("[x] ") || t.startsWith("[X] ") -> true to t.drop(4)
            t.startsWith("- [ ] ") -> false to t.drop(6)
            t.startsWith("- [x] ") || t.startsWith("- [X] ") -> true to t.drop(6)
            else -> null
        }
    }

    fun toggleTaskLine(plainText: String, targetTaskIndex: Int): String {
        val lines = plainText.replace("\r\n", "\n").split("\n").toMutableList()
        var idx = 0
        for (i in lines.indices) {
            val t = lines[i].trimStart()
            val indentLen = lines[i].length - t.length
            val indent = lines[i].substring(0, indentLen)
            val parsed = parseTaskSyntax(lines[i]) ?: continue
            if (idx == targetTaskIndex) {
                val (checked, body) = parsed
                val prefix = if (t.startsWith("- ")) "- " else ""
                val mark = if (checked) "[ ]" else "[x]"
                lines[i] = "$indent$prefix$mark $body"
                return lines.joinToString("\n")
            }
            idx += 1
        }
        return plainText
    }

    fun toggleTaskInContentJson(
        contentJson: JSONObject,
        targetTaskIndex: Int,
        forcedChecked: Boolean? = null,
    ): JSONObject? {
        val rootCopy = JSONObject(contentJson.toString())
        var seen = 0
        var changed = false

        fun walk(node: JSONObject) {
            if (node.optString("type", "") == "taskItem") {
                if (seen == targetTaskIndex) {
                    val attrs = node.optJSONObject("attrs") ?: JSONObject().also { node.put("attrs", it) }
                    val cur = attrs.optBoolean("checked", false)
                    attrs.put("checked", forcedChecked ?: !cur)
                    changed = true
                }
                seen += 1
            }
            val arr = node.optJSONArray("content") ?: return
            for (i in 0 until arr.length()) {
                arr.optJSONObject(i)?.let { walk(it) }
            }
        }

        walk(rootCopy)
        return if (changed) rootCopy else null
    }

    fun extractTasksFromSnapshot(snapshot: BubbleSnapshot): List<BubbleTaskEntry> {
        val out = mutableListOf<BubbleTaskEntry>()
        for (note in snapshot.allNotes) {
            var idx = 0
            fun inlineText(node: JSONObject): String {
                val type = node.optString("type", "")
                if (type == "text") return node.optString("text", "")
                if (type == "hardBreak") return " "
                val children = node.optJSONArray("content") ?: return ""
                val sb = StringBuilder()
                for (i in 0 until children.length()) {
                    children.optJSONObject(i)?.let { sb.append(inlineText(it)) }
                }
                return sb.toString()
            }

            fun walk(node: JSONObject) {
                if (node.optString("type", "") == "taskItem") {
                    val checked = node.optJSONObject("attrs")?.optBoolean("checked", false) == true
                    val txt = sanitizeSafeDisplayText(inlineText(node)).replace(Regex("\\s+"), " ").trim()
                        .ifEmpty { "(Untitled task)" }
                    out.add(
                        BubbleTaskEntry(
                            itemId = note.id,
                            noteTitle = note.title,
                            workspaceId = note.workspaceId,
                            workspaceTitle = note.workspaceTitle,
                            taskIndex = idx,
                            text = txt,
                            checked = checked,
                            isRichReadOnly = note.richReadOnly,
                        ),
                    )
                    idx += 1
                }
                val arr = node.optJSONArray("content") ?: return
                for (i in 0 until arr.length()) {
                    arr.optJSONObject(i)?.let { walk(it) }
                }
            }
            walk(note.rawContentJson)
        }
        return out.sortedBy { it.checked }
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
                throw BubbleHttpException(resp.code, "Server returned HTTP ${resp.code}")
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
        newTitle: String? = null,
        stickyOverride: Boolean? = null,
    ): BubbleNoteItem {
        val client = buildPinnedClient(config)
        val doc = BubbleDocCodec.buildPlainTextTipTapDoc(newText)
        val effectiveSticky = stickyOverride ?: note.isSticky
        val effectiveTitle = newTitle?.trim()?.ifEmpty { note.title } ?: note.title
        val props = JSONObject(note.rawPropertiesJson.toString()).apply {
            put("sticky", effectiveSticky)
        }
        val bodyJson = JSONObject().apply {
            put("title", effectiveTitle)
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
                throw BubbleHttpException(resp.code, "Save failed (HTTP ${resp.code})")
            }
        }
        return note.copy(
            title = effectiveTitle,
            plainText = newText,
            rawContentJson = doc,
            rawPropertiesJson = props,
            isSticky = effectiveSticky,
        )
    }

    fun setNoteSticky(
        config: VaultConfig,
        cookieHeader: String,
        note: BubbleNoteItem,
        sticky: Boolean,
    ): BubbleNoteItem {
        val client = buildPinnedClient(config)
        val props = JSONObject(note.rawPropertiesJson.toString()).apply {
            put("sticky", sticky)
        }
        val bodyJson = JSONObject().apply {
            put("properties", props)
        }
        val req = Request.Builder()
            .url("${config.serverUrl}/api/v1/items/${note.id}")
            .header("Cookie", cookieHeader)
            .patch(bodyJson.toString().toRequestBody(JSON_MEDIA))
            .build()

        client.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw BubbleHttpException(resp.code, "Pin update failed (HTTP ${resp.code})")
            }
        }
        return note.copy(isSticky = sticky, rawPropertiesJson = props)
    }

    fun patchContentJson(
        config: VaultConfig,
        cookieHeader: String,
        itemId: String,
        contentJson: JSONObject,
    ) {
        val client = buildPinnedClient(config)
        val (plain, _) = BubbleDocCodec.extractEditablePlainText(contentJson)
        val bodyJson = JSONObject().apply {
            put("content", contentJson)
            put("search_text", plain)
        }
        val req = Request.Builder()
            .url("${config.serverUrl}/api/v1/items/$itemId")
            .header("Cookie", cookieHeader)
            .patch(bodyJson.toString().toRequestBody(JSON_MEDIA))
            .build()

        client.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw BubbleHttpException(resp.code, "Task update failed (HTTP ${resp.code})")
            }
        }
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
                throw BubbleHttpException(resp.code, "Create sticky failed (HTTP ${resp.code})")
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
