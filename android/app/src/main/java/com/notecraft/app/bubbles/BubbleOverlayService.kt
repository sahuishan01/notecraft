package com.notecraft.app.bubbles

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.IBinder
import android.provider.Settings
import android.text.Editable
import android.text.TextWatcher
import android.text.TextUtils
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.webkit.CookieManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import com.notecraft.app.MainActivity
import com.notecraft.app.R
import com.notecraft.app.security.SecureVault
import com.notecraft.app.shortcuts.ShortcutActions
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.abs
import kotlin.math.hypot

class BubbleOverlayService : Service() {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private lateinit var wm: WindowManager
    private lateinit var vault: SecureVault
    private lateinit var offlineQueue: BubbleOfflineQueue

    private var bubbleView: FrameLayout? = null
    private var bubbleParams: WindowManager.LayoutParams? = null
    private var cardView: LinearLayout? = null
    private var cardParams: WindowManager.LayoutParams? = null
    private var closeTargetView: LinearLayout? = null
    private var closeTargetCircle: TextView? = null
    private var closeTargetHint: TextView? = null

    private var countBadge: TextView? = null
    private var monogramLabel: TextView? = null

    private enum class OverlayPaneMode {
        EDITOR,
        PICKER,
        TASKS,
    }

    private var snapshot: BubbleSnapshot? = null
    private var selectedNoteId: String? = null
    private var selectedWorkspaceId: String? = null
    private var unauthorized = false
    private var appLocked = false
    private var statusMessage: String = ""
    private var noteEditedDirty = false
    private var suppressWatcher = false
    private var paneMode = OverlayPaneMode.EDITOR
    private var previewMode = false
    private var pickerQuery: String = ""
    private var pickerFilterAllWs = true
    private var taskQuery: String = ""
    private var taskShowCompleted = false
    private var autoSaveJob: Job? = null

    private var savedCardWidthPx: Int = 0
    private var savedCardHeightPx: Int = 0
    private var savedCardX: Int = Int.MIN_VALUE
    private var savedCardY: Int = Int.MIN_VALUE

    private var headerWsChip: TextView? = null
    private var btnBrowseNotes: TextView? = null
    private var btnTasksTab: TextView? = null
    private var chipsContainer: LinearLayout? = null
    private var editorPanel: LinearLayout? = null
    private var emptyOpenPanel: LinearLayout? = null
    private var pickerPanel: LinearLayout? = null
    private var pickerListContainer: LinearLayout? = null
    private var pickerWsChip: TextView? = null
    private var tasksPanel: LinearLayout? = null
    private var tasksListContainer: LinearLayout? = null
    private var tasksFilterBtn: TextView? = null
    private var noteTitleInput: EditText? = null
    private var btnStickyPin: TextView? = null
    private var btnViewEditMode: TextView? = null
    private var editorScrollView: ScrollView? = null
    private var previewScrollView: ScrollView? = null
    private var previewContainer: LinearLayout? = null
    private var noteEditor: EditText? = null
    private var statusTextView: TextView? = null
    private var syncQueueButton: TextView? = null
    private var saveButton: TextView? = null
    private var contentArea: LinearLayout? = null
    private var lockedBanner: LinearLayout? = null

    private val screenReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == Intent.ACTION_SCREEN_OFF) {
                BubbleContextStore.clearSensitiveMemory()
                snapshot = null
                refreshLockAndUi()
            }
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        wm = getSystemService(WindowManager::class.java)
        vault = SecureVault(this)
        offlineQueue = BubbleOfflineQueue(vault)
        vault.loadConfig()?.let { cfg ->
            savedCardWidthPx = dp(cfg.bubbleCardWidthDp)
            savedCardHeightPx = dp(cfg.bubbleCardHeightDp)
        }

        if (!Settings.canDrawOverlays(this)) {
            stopSelf()
            return
        }

        activeInstance = this
        _isRunning.value = true
        BubbleContextStore.overlayDismissedByUser = false
        startMinimalForeground()
        ContextCompat.registerReceiver(
            this,
            screenReceiver,
            IntentFilter(Intent.ACTION_SCREEN_OFF),
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )

        attachCollapsedBubble()
        refreshSnapshotFromServer()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> {
                dismissByUserClose()
                return START_NOT_STICKY
            }
            ACTION_REFRESH -> refreshSnapshotFromServer()
            ACTION_EXPAND -> {
                BubbleContextStore.overlayDismissedByUser = false
                val targetId = intent.getStringExtra(EXTRA_NOTE_ID)
                if (!targetId.isNullOrBlank()) {
                    selectedNoteId = targetId
                    paneMode = OverlayPaneMode.EDITOR
                    noteEditedDirty = false
                    BubbleContextStore.openNoteInBubble(targetId)
                }
                showExpandedCard()
                refreshSnapshotFromServer()
            }
        }
        return START_STICKY
    }

    override fun onDestroy() {
        if (activeInstance === this) {
            activeInstance = null
        }
        _isRunning.value = false
        try {
            unregisterReceiver(screenReceiver)
        } catch (_: Exception) {
        }
        detachAllViews()
        scope.cancel()
        super.onDestroy()
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

    private fun roundedBg(
        fillHex: String,
        strokeHex: String? = null,
        strokeDp: Int = 1,
        radiusDp: Int = 10,
    ): GradientDrawable = GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dp(radiusDp).toFloat()
        setColor(Color.parseColor(fillHex))
        if (strokeHex != null) {
            setStroke(dp(strokeDp), Color.parseColor(strokeHex))
        }
    }

    private fun circleBg(fillHex: String, strokeHex: String? = null, strokeDp: Int = 2): GradientDrawable =
        GradientDrawable().apply {
            shape = GradientDrawable.OVAL
            setColor(Color.parseColor(fillHex))
            if (strokeHex != null) {
                setStroke(dp(strokeDp), Color.parseColor(strokeHex))
            }
        }

    private fun startMinimalForeground() {
        val nm = getSystemService(NotificationManager::class.java)
        val ch = NotificationChannel(
            CHANNEL_ID,
            "NoteCraft Floating Bubbles",
            NotificationManager.IMPORTANCE_MIN,
        ).apply {
            description = "Keeps your right-edge sticky note bubble accessible over apps."
            setShowBadge(false)
        }
        nm.createNotificationChannel(ch)

        val openAppIntent = PendingIntent.getActivity(
            this,
            10,
            Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val stopIntent = PendingIntent.getService(
            this,
            11,
            Intent(this, BubbleOverlayService::class.java).apply { action = ACTION_STOP },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val notif: Notification = NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_qs_note)
            .setContentTitle("NoteCraft Bubble Active")
            .setContentText("Tap right-edge bubble to open or edit sticky notes.")
            .setOngoing(true)
            .setPriority(NotificationCompat.PRIORITY_MIN)
            .setContentIntent(openAppIntent)
            .addAction(0, "Stop Bubble", stopIntent)
            .build()

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            ServiceCompat.startForeground(
                this,
                NOTIF_ID,
                notif,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE,
            )
        } else {
            startForeground(NOTIF_ID, notif)
        }
    }

    private fun detachAllViews() {
        hideCloseTarget()
        bubbleView?.let { runCatching { wm.removeView(it) } }
        cardView?.let { runCatching { wm.removeView(it) } }
        bubbleView = null
        cardView = null
    }

    private fun dismissByUserClose() {
        BubbleContextStore.overlayDismissedByUser = true
        detachAllViews()
        stopSelf()
    }

    private fun closeTargetCenter(): Pair<Float, Float> {
        val screenW = resources.displayMetrics.widthPixels
        val screenH = resources.displayMetrics.heightPixels
        return (screenW / 2f) to (screenH - dp(86)).toFloat()
    }

    private fun showOrUpdateCloseTarget(highlighted: Boolean) {
        if (closeTargetView == null) {
            val circle = TextView(this).apply {
                text = "✕"
                textSize = 20f
                typeface = Typeface.DEFAULT_BOLD
                gravity = Gravity.CENTER
            }
            val hint = TextView(this).apply {
                textSize = 11f
                typeface = Typeface.DEFAULT_BOLD
                gravity = Gravity.CENTER
                setPadding(dp(8), dp(2), dp(8), dp(2))
            }
            val box = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                addView(circle, LinearLayout.LayoutParams(dp(58), dp(58)))
                addView(
                    hint,
                    LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                    ).apply { topMargin = dp(6) },
                )
            }
            val params = WindowManager.LayoutParams(
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                    WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE or
                    WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
                PixelFormat.TRANSLUCENT,
            ).apply {
                gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
                y = dp(42)
            }
            closeTargetCircle = circle
            closeTargetHint = hint
            closeTargetView = box
            runCatching { wm.addView(box, params) }
        }

        closeTargetCircle?.apply {
            background = if (highlighted) {
                circleBg("#DC8A82", "#E8E6DF", 2)
            } else {
                circleBg("#352322", "#DC8A82", 2)
            }
            setTextColor(Color.parseColor(if (highlighted) "#16201B" else "#DC8A82"))
            scaleX = if (highlighted) 1.15f else 1f
            scaleY = if (highlighted) 1.15f else 1f
        }
        closeTargetHint?.apply {
            text = if (highlighted) "Release to close" else "Drop to close"
            setTextColor(Color.parseColor(if (highlighted) "#DC8A82" else "#E8E6DF"))
            background = roundedBg("#E61D211F", if (highlighted) "#DC8A82" else "#38403C", 1, 8)
        }
    }

    private fun hideCloseTarget() {
        closeTargetView?.let { runCatching { wm.removeView(it) } }
        closeTargetView = null
        closeTargetCircle = null
        closeTargetHint = null
    }

    private fun attachCollapsedBubble() {
        if (bubbleView != null) return
        val sizePx = dp(62)
        val badgePx = dp(18)
        val screenW = resources.displayMetrics.widthPixels
        val screenH = resources.displayMetrics.heightPixels

        val container = FrameLayout(this)

        val disc = FrameLayout(this).apply {
            background = circleBg("#242926", "#84AC97", 2)
            elevation = dp(6).toFloat()
        }
        val mono = TextView(this).apply {
            text = "N"
            setTextColor(Color.parseColor("#84AC97"))
            textSize = 16f
            typeface = Typeface.DEFAULT_BOLD
            gravity = Gravity.CENTER
        }
        monogramLabel = mono
        disc.addView(
            mono,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT,
            ),
        )
        container.addView(
            disc,
            FrameLayout.LayoutParams(dp(48), dp(48), Gravity.BOTTOM or Gravity.END).apply {
                rightMargin = dp(4)
                bottomMargin = dp(4)
            },
        )

        val badge = TextView(this).apply {
            background = circleBg("#84AC97", "#1D211F", 1)
            setTextColor(Color.parseColor("#16201B"))
            textSize = 10f
            typeface = Typeface.DEFAULT_BOLD
            gravity = Gravity.CENTER
            text = "0"
            visibility = View.GONE
        }
        countBadge = badge
        container.addView(
            badge,
            FrameLayout.LayoutParams(badgePx, badgePx, Gravity.TOP or Gravity.END),
        )

        val initialEdge = vault.loadConfig()?.bubbleDockEdge ?: "right"
        val params = WindowManager.LayoutParams(
            sizePx,
            sizePx,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = if (initialEdge == "left") dp(6) else screenW - sizePx - dp(6)
            y = (screenH / 3).coerceIn(dp(72), screenH - sizePx - dp(96))
        }

        var downRawX = 0f
        var downRawY = 0f
        var startX = 0
        var startY = 0
        var moved = false
        var insideCloseZone = false

        container.setOnTouchListener { _, ev ->
            val p = bubbleParams ?: return@setOnTouchListener false
            when (ev.action) {
                MotionEvent.ACTION_DOWN -> {
                    downRawX = ev.rawX
                    downRawY = ev.rawY
                    startX = p.x
                    startY = p.y
                    moved = false
                    insideCloseZone = false
                    true
                }
                MotionEvent.ACTION_MOVE -> {
                    val dx = (ev.rawX - downRawX).toInt()
                    val dy = (ev.rawY - downRawY).toInt()
                    if (abs(dx) > 10 || abs(dy) > 10) moved = true
                    val maxW = resources.displayMetrics.widthPixels - sizePx
                    val maxH = resources.displayMetrics.heightPixels - sizePx - dp(16)
                    p.x = (startX + dx).coerceIn(dp(4), maxW)
                    p.y = (startY + dy).coerceIn(dp(48), maxH.coerceAtLeast(dp(64)))
                    runCatching { wm.updateViewLayout(container, p) }
                    if (moved) {
                        val (tx, ty) = closeTargetCenter()
                        val bx = p.x + sizePx / 2f
                        val by = p.y + sizePx / 2f
                        insideCloseZone = hypot((bx - tx).toDouble(), (by - ty).toDouble()) <= dp(68)
                        showOrUpdateCloseTarget(insideCloseZone)
                    }
                    true
                }
                MotionEvent.ACTION_UP -> {
                    hideCloseTarget()
                    if (moved && insideCloseZone) {
                        dismissByUserClose()
                    } else if (moved) {
                        val curW = resources.displayMetrics.widthPixels
                        val bx = p.x + sizePx / 2f
                        val snapLeft = bx < (curW / 2f)
                        p.x = if (snapLeft) dp(6) else curW - sizePx - dp(6)
                        runCatching { wm.updateViewLayout(container, p) }
                        vault.loadConfig()?.let { cfg ->
                            vault.saveConfig(cfg.copy(bubbleDockEdge = if (snapLeft) "left" else "right"))
                        }
                    } else {
                        toggleExpandedCard()
                    }
                    true
                }
                MotionEvent.ACTION_CANCEL -> {
                    hideCloseTarget()
                    if (moved) {
                        val curW = resources.displayMetrics.widthPixels
                        val snapLeft = (vault.loadConfig()?.bubbleDockEdge ?: "right") == "left"
                        p.x = if (snapLeft) dp(6) else curW - sizePx - dp(6)
                        runCatching { wm.updateViewLayout(container, p) }
                    }
                    true
                }
                else -> false
            }
        }

        bubbleView = container
        bubbleParams = params
        wm.addView(container, params)
    }

    private fun toggleExpandedCard() {
        if (cardView != null) {
            collapseCard()
        } else {
            showExpandedCard()
        }
    }

    private fun collapseCard() {
        flushDirtyBeforeSwitch()
        cardView?.let { runCatching { wm.removeView(it) } }
        cardView = null
        cardParams = null
        headerWsChip = null
        btnBrowseNotes = null
        btnTasksTab = null
        chipsContainer = null
        editorPanel = null
        emptyOpenPanel = null
        pickerPanel = null
        pickerListContainer = null
        pickerWsChip = null
        tasksPanel = null
        tasksListContainer = null
        tasksFilterBtn = null
        noteTitleInput = null
        btnStickyPin = null
        btnViewEditMode = null
        editorScrollView = null
        previewScrollView = null
        previewContainer = null
        noteEditor = null
        statusTextView = null
        syncQueueButton = null
        saveButton = null
        contentArea = null
        lockedBanner = null
    }

    private fun showExpandedCard() {
        if (cardView != null) {
            refreshLockAndUi()
            return
        }
        val persistedCfg = vault.loadConfig()
        val screenW = resources.displayMetrics.widthPixels
        val screenH = resources.displayMetrics.heightPixels
        val minW = dp(256)
        val maxW = (screenW - dp(16)).coerceAtLeast(minW)
        val minH = dp(250)
        val maxH = (screenH - dp(72)).coerceAtLeast(minH)
        val defaultW = dp(persistedCfg?.bubbleCardWidthDp ?: 344)
        val defaultH = dp(persistedCfg?.bubbleCardHeightDp ?: 420)
        val cardW = (if (savedCardWidthPx > 0) savedCardWidthPx else defaultW).coerceIn(minW, maxW)
        val cardH = (if (savedCardHeightPx > 0) savedCardHeightPx else defaultH).coerceIn(minH, maxH)
        savedCardWidthPx = cardW
        savedCardHeightPx = cardH

        val initialX = if (savedCardX != Int.MIN_VALUE) savedCardX else ((screenW - cardW) / 2)
        val initialY = if (savedCardY != Int.MIN_VALUE) savedCardY else dp(64)
        savedCardX = initialX.coerceIn(dp(4), (screenW - cardW - dp(4)).coerceAtLeast(dp(4)))
        savedCardY = initialY.coerceIn(dp(32), (screenH - cardH - dp(24)).coerceAtLeast(dp(32)))

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = roundedBg("#1D211F", "#38403C", 1, 16)
            elevation = dp(12).toFloat()
            setPadding(dp(12), dp(10), dp(12), dp(10))
        }

        // Draggable Top bar
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(4), dp(2), dp(4), dp(8))
        }
        val brand = TextView(this).apply {
            text = "≡"
            setTextColor(Color.parseColor("#84AC97"))
            textSize = 15f
            typeface = Typeface.DEFAULT_BOLD
            setPadding(0, 0, dp(4), 0)
        }
        header.addView(brand)

        val wsChip = TextView(this).apply {
            text = "Workspace"
            setTextColor(Color.parseColor("#84AC97"))
            textSize = 11f
            typeface = Typeface.DEFAULT_BOLD
            background = roundedBg("#242926", "#38403C", 1, 8)
            setPadding(dp(7), dp(3), dp(7), dp(3))
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
            setOnClickListener { cycleWorkspace() }
        }
        headerWsChip = wsChip
        header.addView(
            wsChip,
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
                leftMargin = dp(4)
                rightMargin = dp(5)
            },
        )

        val btnOpenList = pillButton("Open", "#2D3330", "#84AC97") {
            paneMode = if (paneMode == OverlayPaneMode.PICKER) OverlayPaneMode.EDITOR else OverlayPaneMode.PICKER
            refreshLockAndUi()
        }
        btnBrowseNotes = btnOpenList
        val btnTasks = pillButton("Tasks", "#2D3330", "#84AC97") {
            paneMode = if (paneMode == OverlayPaneMode.TASKS) OverlayPaneMode.EDITOR else OverlayPaneMode.TASKS
            refreshLockAndUi()
        }
        btnTasksTab = btnTasks
        val btnNew = pillButton("+ Sticky", "#84AC97", "#16201B") { createStickyInActiveWorkspace() }
        val btnApp = pillButton("App", "#2D3330", "#E8E6DF") { openSelectedNoteInApp() }
        val btnMin = pillButton("●", "#2D3330", "#84AC97") { collapseCard() }

        listOf(btnOpenList, btnTasks, btnNew, btnApp, btnMin).forEachIndexed { i, b ->
            header.addView(
                b,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { if (i > 0) leftMargin = dp(4) },
            )
        }
        var dragCardStartX = 0
        var dragCardStartY = 0
        var dragTouchStartX = 0f
        var dragTouchStartY = 0f
        brand.setOnTouchListener { _, ev ->
            val p = cardParams ?: return@setOnTouchListener false
            when (ev.action) {
                MotionEvent.ACTION_DOWN -> {
                    dragCardStartX = p.x
                    dragCardStartY = p.y
                    dragTouchStartX = ev.rawX
                    dragTouchStartY = ev.rawY
                    true
                }
                MotionEvent.ACTION_MOVE -> {
                    val curScreenW = resources.displayMetrics.widthPixels
                    val curScreenH = resources.displayMetrics.heightPixels
                    p.x = (dragCardStartX + (ev.rawX - dragTouchStartX).toInt())
                        .coerceIn(dp(4), (curScreenW - p.width - dp(4)).coerceAtLeast(dp(4)))
                    p.y = (dragCardStartY + (ev.rawY - dragTouchStartY).toInt())
                        .coerceIn(dp(32), (curScreenH - p.height - dp(24)).coerceAtLeast(dp(32)))
                    savedCardX = p.x
                    savedCardY = p.y
                    runCatching { wm.updateViewLayout(root, p) }
                    true
                }
                else -> false
            }
        }
        root.addView(header)

        // Lock shield (when app lock engaged)
        val lockBox = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            background = roundedBg("#242926", "#38403C", 1, 12)
            setPadding(dp(16), dp(20), dp(16), dp(20))
            visibility = View.GONE
        }
        val lockTitle = TextView(this).apply {
            text = "NoteCraft Locked"
            setTextColor(Color.parseColor("#E8E6DF"))
            textSize = 15f
            typeface = Typeface.DEFAULT_BOLD
        }
        val lockSub = TextView(this).apply {
            text = "Protected sticky notes stay hidden until you unlock the app."
            setTextColor(Color.parseColor("#A3ABA4"))
            textSize = 12f
            gravity = Gravity.CENTER
            setPadding(0, dp(6), 0, dp(12))
        }
        val unlockBtn = pillButton("Open NoteCraft & Unlock", "#84AC97", "#16201B") {
            val open = Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
            }
            startActivity(open)
            collapseCard()
        }
        lockBox.addView(lockTitle)
        lockBox.addView(lockSub)
        lockBox.addView(unlockBtn)
        lockedBanner = lockBox
        root.addView(
            lockBox,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )

        // Unlocked content container
        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }
        contentArea = content
        root.addView(
            content,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )

        val chipRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        chipsContainer = chipRow
        val hScroll = HorizontalScrollView(this).apply {
            isHorizontalScrollBarEnabled = false
            addView(chipRow)
        }
        content.addView(
            hScroll,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { bottomMargin = dp(8) },
        )

        // Editor panel (shown when a note is active and picker/tasks closed)
        val edPanel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }
        editorPanel = edPanel

        val titleBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, 0, 0, dp(6))
        }
        val titleInput = EditText(this).apply {
            background = roundedBg("#242926", "#38403C", 1, 8)
            setTextColor(Color.parseColor("#E8E6DF"))
            setHintTextColor(Color.parseColor("#A3ABA4"))
            hint = "Note title"
            textSize = 12.5f
            typeface = Typeface.DEFAULT_BOLD
            setSingleLine(true)
            setPadding(dp(8), dp(5), dp(8), dp(5))
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    if (!suppressWatcher) {
                        noteEditedDirty = true
                        statusTextView?.text = "Editing..."
                        scheduleAutoSave()
                    }
                }
            })
        }
        noteTitleInput = titleInput
        titleBar.addView(
            titleInput,
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
        )

        val stickyPin = pillButton("☆ Pin", "#2D3330", "#A3ABA4") { toggleStickyOnCurrentNote() }
        btnStickyPin = stickyPin
        titleBar.addView(
            stickyPin,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { leftMargin = dp(5) },
        )

        val modeToggle = pillButton("View", "#2D3330", "#84AC97") {
            previewMode = !previewMode
            refreshLockAndUi()
        }
        btnViewEditMode = modeToggle
        titleBar.addView(
            modeToggle,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { leftMargin = dp(4) },
        )
        edPanel.addView(titleBar)

        val editor = EditText(this).apply {
            background = roundedBg("#191D1B", "#38403C", 1, 10)
            setTextColor(Color.parseColor("#E8E6DF"))
            setHintTextColor(Color.parseColor("#A3ABA4"))
            hint = "Write quick sticky note (# heading, [ ] task)..."
            textSize = 13f
            gravity = Gravity.TOP or Gravity.START
            minLines = 3
            maxLines = Int.MAX_VALUE
            setPadding(dp(10), dp(10), dp(10), dp(10))
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    if (!suppressWatcher) {
                        noteEditedDirty = true
                        statusTextView?.text = "Editing..."
                        scheduleAutoSave()
                    }
                }
            })
        }
        noteEditor = editor
        val editorScroll = ScrollView(this).apply {
            isFillViewport = true
            addView(
                editor,
                android.view.ViewGroup.LayoutParams(
                    android.view.ViewGroup.LayoutParams.MATCH_PARENT,
                    android.view.ViewGroup.LayoutParams.WRAP_CONTENT,
                ),
            )
        }
        editorScrollView = editorScroll
        edPanel.addView(
            editorScroll,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )

        val prevList = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(10), dp(10), dp(10), dp(10))
        }
        previewContainer = prevList
        val prevScroll = ScrollView(this).apply {
            background = roundedBg("#191D1B", "#38403C", 1, 10)
            visibility = View.GONE
            addView(prevList)
        }
        previewScrollView = prevScroll
        edPanel.addView(
            prevScroll,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )
        content.addView(
            edPanel,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )

        // Empty open tabs panel (when user closes all notes inside the bubble)
        val emptyPanel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            background = roundedBg("#242926", "#38403C", 1, 12)
            setPadding(dp(16), dp(18), dp(16), dp(18))
            visibility = View.GONE
        }
        val emptyMsg = TextView(this).apply {
            text = "No notes open in bubble"
            setTextColor(Color.parseColor("#E8E6DF"))
            textSize = 13f
            typeface = Typeface.DEFAULT_BOLD
            gravity = Gravity.CENTER
        }
        val emptySub = TextView(this).apply {
            text = "Open an existing note, check tasks, or create a quick sticky."
            setTextColor(Color.parseColor("#A3ABA4"))
            textSize = 11f
            gravity = Gravity.CENTER
            setPadding(0, dp(4), 0, dp(12))
        }
        val emptyBtns = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
        }
        emptyBtns.addView(
            pillButton("Open Note", "#84AC97", "#16201B") {
                paneMode = OverlayPaneMode.PICKER
                refreshLockAndUi()
            },
        )
        emptyBtns.addView(
            pillButton("Tasks", "#2D3330", "#84AC97") {
                paneMode = OverlayPaneMode.TASKS
                refreshLockAndUi()
            },
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { leftMargin = dp(6) },
        )
        emptyBtns.addView(
            pillButton("+ Sticky", "#2D3330", "#E8E6DF") { createStickyInActiveWorkspace() },
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { leftMargin = dp(6) },
        )
        emptyPanel.addView(emptyMsg)
        emptyPanel.addView(emptySub)
        emptyPanel.addView(emptyBtns)
        emptyOpenPanel = emptyPanel
        content.addView(
            emptyPanel,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )

        // In-bubble Note Picker / Manager panel
        val pPanel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            visibility = View.GONE
        }
        pickerPanel = pPanel

        val searchRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, 0, 0, dp(8))
        }
        val searchBox = EditText(this).apply {
            background = roundedBg("#191D1B", "#38403C", 1, 8)
            setTextColor(Color.parseColor("#E8E6DF"))
            setHintTextColor(Color.parseColor("#A3ABA4"))
            hint = "Search notes, stickies, folders..."
            textSize = 12f
            setSingleLine(true)
            setPadding(dp(10), dp(6), dp(10), dp(6))
            setText(pickerQuery)
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    pickerQuery = s?.toString().orEmpty()
                    rebuildPickerRows()
                }
            })
        }
        searchRow.addView(
            searchBox,
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
        )
        val wsScopeBtn = pillButton(if (pickerFilterAllWs) "All WS" else "Active WS", "#242926", "#84AC97") {
            pickerFilterAllWs = !pickerFilterAllWs
            pickerWsChip?.text = if (pickerFilterAllWs) "All WS" else "Active WS"
            rebuildPickerRows()
        }
        pickerWsChip = wsScopeBtn
        searchRow.addView(
            wsScopeBtn,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { leftMargin = dp(6) },
        )
        pPanel.addView(searchRow)

        val pList = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }
        pickerListContainer = pList
        val pScroll = ScrollView(this).apply {
            addView(pList)
        }
        pPanel.addView(
            pScroll,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )
        content.addView(
            pPanel,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )

        // Global My Tasks panel inside bubble
        val tPanel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            visibility = View.GONE
        }
        tasksPanel = tPanel

        val taskFilterRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, 0, 0, dp(8))
        }
        val taskSearchBox = EditText(this).apply {
            background = roundedBg("#191D1B", "#38403C", 1, 8)
            setTextColor(Color.parseColor("#E8E6DF"))
            setHintTextColor(Color.parseColor("#A3ABA4"))
            hint = "Filter tasks across unlocked notes..."
            textSize = 12f
            setSingleLine(true)
            setPadding(dp(10), dp(6), dp(10), dp(6))
            setText(taskQuery)
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    taskQuery = s?.toString().orEmpty()
                    rebuildTaskRows()
                }
            })
        }
        taskFilterRow.addView(
            taskSearchBox,
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
        )
        val tToggle = pillButton(if (taskShowCompleted) "All" else "Open", "#242926", "#84AC97") {
            taskShowCompleted = !taskShowCompleted
            tasksFilterBtn?.text = if (taskShowCompleted) "All" else "Open"
            rebuildTaskRows()
        }
        tasksFilterBtn = tToggle
        taskFilterRow.addView(
            tToggle,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { leftMargin = dp(6) },
        )
        tPanel.addView(taskFilterRow)

        val tList = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }
        tasksListContainer = tList
        val tScroll = ScrollView(this).apply {
            addView(tList)
        }
        tPanel.addView(
            tScroll,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )
        content.addView(
            tPanel,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f),
        )

        // Shared footer with status, queued Sync pill, Save, and bottom-right resize grip
        val footer = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, dp(8), 0, 0)
        }
        val statusTv = TextView(this).apply {
            text = ""
            setTextColor(Color.parseColor("#A3ABA4"))
            textSize = 11f
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }
        statusTextView = statusTv
        footer.addView(
            statusTv,
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
        )
        val syncBtn = pillButton("Sync", "#352322", "#D4A359") {
            refreshSnapshotFromServer()
        }.apply {
            visibility = View.GONE
        }
        syncQueueButton = syncBtn
        footer.addView(
            syncBtn,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { rightMargin = dp(5) },
        )
        val saveBtn = pillButton("Save", "#84AC97", "#16201B") { saveCurrentNote(silent = false) }
        saveButton = saveBtn
        footer.addView(saveBtn)

        val resizeGrip = TextView(this).apply {
            text = "◢"
            setTextColor(Color.parseColor("#84AC97"))
            textSize = 13f
            gravity = Gravity.CENTER
            background = roundedBg("#242926", "#38403C", 1, 7)
            setPadding(dp(8), dp(4), dp(8), dp(4))
            contentDescription = "Drag to resize bubble window"
        }
        var resizeStartW = 0
        var resizeStartH = 0
        var resizeStartX = 0f
        var resizeStartY = 0f
        resizeGrip.setOnTouchListener { _, ev ->
            val p = cardParams ?: return@setOnTouchListener false
            when (ev.action) {
                MotionEvent.ACTION_DOWN -> {
                    resizeStartW = p.width
                    resizeStartH = p.height
                    resizeStartX = ev.rawX
                    resizeStartY = ev.rawY
                    true
                }
                MotionEvent.ACTION_MOVE -> {
                    val curScreenW = resources.displayMetrics.widthPixels
                    val curScreenH = resources.displayMetrics.heightPixels
                    val dx = (ev.rawX - resizeStartX).toInt()
                    val dy = (ev.rawY - resizeStartY).toInt()
                    val curMaxW = (curScreenW - p.x - dp(6)).coerceAtLeast(minW)
                    val curMaxH = (curScreenH - p.y - dp(20)).coerceAtLeast(minH)
                    p.width = (resizeStartW + dx).coerceIn(minW, curMaxW)
                    p.height = (resizeStartH + dy).coerceIn(minH, curMaxH)
                    savedCardWidthPx = p.width
                    savedCardHeightPx = p.height
                    runCatching { wm.updateViewLayout(root, p) }
                    true
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    val density = resources.displayMetrics.density.coerceAtLeast(1f)
                    val wDp = (p.width / density).toInt().coerceIn(256, 720)
                    val hDp = (p.height / density).toInt().coerceIn(240, 960)
                    vault.loadConfig()?.let { cfg ->
                        vault.saveConfig(cfg.copy(bubbleCardWidthDp = wDp, bubbleCardHeightDp = hDp))
                    }
                    true
                }
                else -> false
            }
        }
        footer.addView(
            resizeGrip,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { leftMargin = dp(6) },
        )
        content.addView(footer)

        val params = WindowManager.LayoutParams(
            cardW,
            cardH,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = savedCardX
            y = savedCardY
            softInputMode = WindowManager.LayoutParams.SOFT_INPUT_STATE_HIDDEN
        }

        cardView = root
        cardParams = params
        wm.addView(root, params)
        refreshSnapshotFromServer()
        refreshLockAndUi()
    }

    private fun pillButton(
        label: String,
        bgHex: String,
        fgHex: String,
        onClick: () -> Unit,
    ): TextView = TextView(this).apply {
        text = label
        setTextColor(Color.parseColor(fgHex))
        textSize = 11f
        typeface = Typeface.DEFAULT_BOLD
        background = roundedBg(bgHex, null, 0, 7)
        setPadding(dp(8), dp(5), dp(8), dp(5))
        setOnClickListener { onClick() }
    }

    private fun refreshSnapshotFromServer() {
        val cfg = vault.loadConfig() ?: return
        val lockSession = vault.loadLockSession()
        if (cfg.requireBiometric && !lockSession.unlocked) {
            appLocked = true
            BubbleContextStore.clearSensitiveMemory()
            snapshot = null
            refreshLockAndUi()
            return
        }
        appLocked = false

        val ctx = BubbleContextStore.context.value
        val prefWs = selectedWorkspaceId ?: ctx.workspaceId
        val opened = ctx.openedNoteIds
        val activeNote = selectedNoteId ?: ctx.activeNoteId
        val cookieHeader = CookieManager.getInstance().getCookie(cfg.serverUrl).orEmpty()

        scope.launch {
            try {
                if (offlineQueue.pendingCount() > 0 && snapshot != null) {
                    withContext(Dispatchers.IO) {
                        offlineQueue.flushPending(cfg, cookieHeader, snapshot)
                    }
                }
                val res = withContext(Dispatchers.IO) {
                    BubbleApiClient.fetchSnapshot(cfg, cookieHeader, prefWs, opened, activeNote)
                }
                if (res.status == BubbleAuthStatus.UNAUTHORIZED) {
                    unauthorized = true
                    snapshot = null
                    statusMessage = "Sign in inside NoteCraft app"
                } else {
                    unauthorized = false
                    var loadedSnap = res.snapshot
                    if (loadedSnap != null && offlineQueue.pendingCount() > 0) {
                        val flush = withContext(Dispatchers.IO) {
                            offlineQueue.flushPending(cfg, cookieHeader, loadedSnap)
                        }
                        loadedSnap = offlineQueue.applyPendingToSnapshot(loadedSnap)
                        if (flush.syncedCount > 0 && flush.remainingCount == 0) {
                            statusMessage = "Synced ${flush.syncedCount} queued edit(s)"
                        } else if (flush.remainingCount > 0) {
                            statusMessage = "Queued (${flush.remainingCount})"
                        }
                    } else {
                        statusMessage = ""
                    }
                    snapshot = loadedSnap
                    loadedSnap?.let { snap ->
                        BubbleContextStore.updateSnapshot(snap)
                        if (selectedWorkspaceId == null) {
                            selectedWorkspaceId = snap.activeWorkspaceId
                        }
                        val closedIds = BubbleContextStore.closedInBubbleIds.value
                        val openTabs = BubbleDocCodec.selectOpenBubbleNotes(snap, ctx.openedNoteIds, closedIds)
                        if (selectedNoteId == null || openTabs.none { it.id == selectedNoteId }) {
                            selectedNoteId = openTabs.firstOrNull()?.id
                        }
                    }
                }
            } catch (e: Exception) {
                val pending = offlineQueue.pendingCount()
                statusMessage = if (BubbleOfflineCodec.isConnectivityError(e) && pending > 0) {
                    "Offline · $pending queued"
                } else {
                    e.message ?: "Sync error"
                }
            }
            refreshLockAndUi()
        }
    }

    private fun cycleWorkspace() {
        flushDirtyBeforeSwitch()
        val snap = snapshot ?: return
        val unlockedWs = snap.workspaces.filter { !it.isLocked || it.isUnlocked }
        if (unlockedWs.isEmpty()) return
        val idx = unlockedWs.indexOfFirst { it.id == selectedWorkspaceId }
        val next = unlockedWs[(idx + 1) % unlockedWs.size]
        selectedWorkspaceId = next.id
        val closedIds = BubbleContextStore.closedInBubbleIds.value
        val openTabs = BubbleDocCodec.selectOpenBubbleNotes(snap, BubbleContextStore.context.value.openedNoteIds, closedIds)
        val noteInWs = openTabs.firstOrNull { it.workspaceId == next.id }
        if (noteInWs != null) {
            selectedNoteId = noteInWs.id
            noteEditedDirty = false
        }
        refreshLockAndUi()
    }

    private fun openNoteInsideBubble(item: BubbleNoteItem) {
        flushDirtyBeforeSwitch()
        BubbleContextStore.openNoteInBubble(item.id)
        selectedNoteId = item.id
        selectedWorkspaceId = item.workspaceId
        paneMode = OverlayPaneMode.EDITOR
        previewMode = !item.richReadOnly && item.plainText.isNotBlank()
        noteEditedDirty = false
        statusMessage = ""
        refreshLockAndUi()
    }

    private fun closeNoteInsideBubble(noteId: String) {
        if (selectedNoteId == noteId) {
            flushDirtyBeforeSwitch()
        }
        BubbleContextStore.closeNoteInBubble(noteId)
        if (selectedNoteId == noteId) {
            val snap = snapshot
            val ctx = BubbleContextStore.context.value
            val closedIds = BubbleContextStore.closedInBubbleIds.value
            val remaining = if (snap != null) {
                BubbleDocCodec.selectOpenBubbleNotes(snap, ctx.openedNoteIds, closedIds)
            } else {
                emptyList()
            }
            selectedNoteId = remaining.firstOrNull()?.id
            noteEditedDirty = false
        }
        statusMessage = ""
        refreshLockAndUi()
    }

    private fun rebuildPickerRows() {
        val listBox = pickerListContainer ?: return
        listBox.removeAllViews()
        val snap = snapshot
        if (snap == null) {
            listBox.addView(
                TextView(this).apply {
                    text = if (unauthorized) "Sign in inside NoteCraft" else "Loading notes..."
                    setTextColor(Color.parseColor("#A3ABA4"))
                    textSize = 12f
                    setPadding(dp(4), dp(8), dp(4), dp(8))
                },
            )
            return
        }
        val ctx = BubbleContextStore.context.value
        val closedIds = BubbleContextStore.closedInBubbleIds.value
        val openSet = BubbleDocCodec.selectOpenBubbleNotes(snap, ctx.openedNoteIds, closedIds).map { it.id }.toSet()
        val q = pickerQuery.trim().lowercase()
        val activeWs = selectedWorkspaceId ?: snap.activeWorkspaceId
        val items = snap.allNotes.filter { item ->
            (pickerFilterAllWs || activeWs == null || item.workspaceId == activeWs) &&
                (q.isEmpty() ||
                    item.title.lowercase().contains(q) ||
                    item.workspaceTitle.lowercase().contains(q) ||
                    item.folderPath.lowercase().contains(q))
        }
        if (items.isEmpty()) {
            listBox.addView(
                TextView(this).apply {
                    text = if (q.isEmpty()) "No unlocked notes found" else "No matching notes"
                    setTextColor(Color.parseColor("#A3ABA4"))
                    textSize = 12f
                    setPadding(dp(4), dp(12), dp(4), dp(12))
                },
            )
            return
        }
        items.forEachIndexed { idx, item ->
            val isOpen = item.id in openSet
            val row = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                background = roundedBg("#242926", if (isOpen) "#84AC97" else "#38403C", 1, 10)
                setPadding(dp(10), dp(8), dp(10), dp(8))
                setOnClickListener { openNoteInsideBubble(item) }
            }
            val metaCol = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
            }
            val tLabel = TextView(this).apply {
                val star = if (item.isSticky) "★ " else ""
                text = "$star${item.title}"
                setTextColor(Color.parseColor("#E8E6DF"))
                textSize = 12f
                typeface = Typeface.DEFAULT_BOLD
                maxLines = 1
                ellipsize = TextUtils.TruncateAt.END
            }
            val locText = buildString {
                append(item.workspaceTitle)
                if (item.folderPath.isNotEmpty()) append(" / ${item.folderPath}")
                if (isOpen) append(" · Open")
            }
            val subLabel = TextView(this).apply {
                text = locText
                setTextColor(Color.parseColor("#A3ABA4"))
                textSize = 10f
                maxLines = 1
                ellipsize = TextUtils.TruncateAt.END
            }
            metaCol.addView(tLabel)
            metaCol.addView(subLabel)
            row.addView(metaCol, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))

            if (isOpen) {
                row.addView(
                    pillButton("Close", "#352322", "#DC8A82") { closeNoteInsideBubble(item.id) },
                    LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                    ).apply { leftMargin = dp(6) },
                )
            } else {
                row.addView(
                    pillButton("Open", "#84AC97", "#16201B") { openNoteInsideBubble(item) },
                    LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                    ).apply { leftMargin = dp(6) },
                )
            }

            listBox.addView(
                row,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { if (idx > 0) topMargin = dp(6) },
            )
        }
    }

    private fun rebuildTaskRows() {
        val listBox = tasksListContainer ?: return
        listBox.removeAllViews()
        val snap = snapshot
        if (snap == null) {
            listBox.addView(
                TextView(this).apply {
                    text = if (unauthorized) "Sign in inside NoteCraft" else "Loading tasks..."
                    setTextColor(Color.parseColor("#A3ABA4"))
                    textSize = 12f
                    setPadding(dp(4), dp(8), dp(4), dp(8))
                },
            )
            return
        }
        val q = taskQuery.trim().lowercase()
        val allTasks = BubbleDocCodec.extractTasksFromSnapshot(snap).filter { task ->
            (taskShowCompleted || !task.checked) &&
                (q.isEmpty() ||
                    task.text.lowercase().contains(q) ||
                    task.noteTitle.lowercase().contains(q) ||
                    task.workspaceTitle.lowercase().contains(q))
        }
        if (allTasks.isEmpty()) {
            listBox.addView(
                TextView(this).apply {
                    text = if (q.isEmpty()) "No tasks in unlocked notes." else "No matching tasks."
                    setTextColor(Color.parseColor("#A3ABA4"))
                    textSize = 12f
                    setPadding(dp(4), dp(12), dp(4), dp(12))
                },
            )
            return
        }
        allTasks.forEachIndexed { idx, task ->
            val row = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                background = roundedBg("#242926", "#38403C", 1, 10)
                setPadding(dp(8), dp(7), dp(8), dp(7))
            }
            val checkPill = pillButton(
                if (task.checked) "☑" else "☐",
                if (task.checked) "#2D3330" else "#84AC97",
                if (task.checked) "#84AC97" else "#16201B",
            ) {
                toggleGlobalTask(task)
            }
            row.addView(checkPill)

            val metaCol = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(8), 0, 0, 0)
                setOnClickListener {
                    snap.allNotes.firstOrNull { it.id == task.itemId }?.let { openNoteInsideBubble(it) }
                }
            }
            metaCol.addView(
                TextView(this).apply {
                    text = task.text
                    setTextColor(Color.parseColor(if (task.checked) "#A3ABA4" else "#E8E6DF"))
                    textSize = 12f
                    maxLines = 2
                    ellipsize = TextUtils.TruncateAt.END
                },
            )
            metaCol.addView(
                TextView(this).apply {
                    text = "${task.noteTitle} · ${task.workspaceTitle}"
                    setTextColor(Color.parseColor("#84AC97"))
                    textSize = 10f
                    maxLines = 1
                    ellipsize = TextUtils.TruncateAt.END
                },
            )
            row.addView(metaCol, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
            listBox.addView(
                row,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { if (idx > 0) topMargin = dp(6) },
            )
        }
    }

    private fun toggleGlobalTask(task: BubbleTaskEntry) {
        val cfg = vault.loadConfig() ?: return
        val note = snapshot?.allNotes?.firstOrNull { it.id == task.itemId } ?: return
        val nextChecked = !task.checked
        val nextDoc = BubbleDocCodec.toggleTaskInContentJson(note.rawContentJson, task.taskIndex, nextChecked)
            ?: return
        val (nextPlain, _) = BubbleDocCodec.extractEditablePlainText(nextDoc)
        val cookieHeader = CookieManager.getInstance().getCookie(cfg.serverUrl).orEmpty()

        // Optimistically reflect change in memory immediately
        snapshot = snapshot?.let { cur ->
            val updatedNote = note.copy(
                rawContentJson = nextDoc,
                plainText = if (!note.richReadOnly) nextPlain else note.plainText,
            )
            cur.copy(
                notes = cur.notes.map { if (it.id == note.id) updatedNote else it },
                allNotes = cur.allNotes.map { if (it.id == note.id) updatedNote else it },
            )
        }
        if (selectedNoteId == note.id && !noteEditedDirty) {
            suppressWatcher = true
            noteEditor?.setText(nextPlain)
            suppressWatcher = false
        }
        refreshLockAndUi()

        scope.launch {
            try {
                withContext(Dispatchers.IO) {
                    BubbleApiClient.patchContentJson(cfg, cookieHeader, note.id, nextDoc)
                }
                statusMessage = "Task updated"
            } catch (e: Exception) {
                if (BubbleOfflineCodec.isConnectivityError(e)) {
                    val qCount = offlineQueue.enqueue(
                        PendingBubbleOp(
                            kind = PendingOpKind.TOGGLE_TASK,
                            itemId = note.id,
                            taskIndex = task.taskIndex,
                            checked = nextChecked,
                        ),
                    )
                    statusMessage = "Saved offline · $qCount queued"
                } else {
                    statusMessage = e.message ?: "Task update failed"
                }
            }
            refreshLockAndUi()
        }
    }

    private fun rebuildPreviewBlocks(plainText: String) {
        val box = previewContainer ?: return
        box.removeAllViews()
        val blocks = BubbleDocCodec.parseSafePreviewBlocks(plainText)
        if (blocks.isEmpty()) {
            box.addView(
                TextView(this).apply {
                    text = "Empty note — tap Edit to write"
                    setTextColor(Color.parseColor("#A3ABA4"))
                    textSize = 12f
                },
            )
            return
        }
        blocks.forEachIndexed { idx, block ->
            val view: View = when (block) {
                is BubblePreviewBlock.Heading -> TextView(this).apply {
                    text = block.text
                    setTextColor(Color.parseColor(if (block.level == 1) "#84AC97" else "#E8E6DF"))
                    textSize = when (block.level) {
                        1 -> 16f
                        2 -> 14.5f
                        else -> 13.5f
                    }
                    typeface = Typeface.DEFAULT_BOLD
                }
                is BubblePreviewBlock.TaskItem -> LinearLayout(this).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                    background = roundedBg("#242926", "#38403C", 1, 7)
                    setPadding(dp(8), dp(5), dp(8), dp(5))
                    setOnClickListener { toggleCheckboxInCurrentNote(block.taskIndex) }
                    addView(
                        TextView(this@BubbleOverlayService).apply {
                            text = if (block.checked) "☑" else "☐"
                            setTextColor(Color.parseColor(if (block.checked) "#84AC97" else "#E8E6DF"))
                            textSize = 14f
                            setPadding(0, 0, dp(8), 0)
                        },
                    )
                    addView(
                        TextView(this@BubbleOverlayService).apply {
                            text = block.text
                            setTextColor(Color.parseColor(if (block.checked) "#A3ABA4" else "#E8E6DF"))
                            textSize = 12.5f
                        },
                        LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
                    )
                }
                is BubblePreviewBlock.CodeBlock -> LinearLayout(this).apply {
                    orientation = LinearLayout.VERTICAL
                    background = roundedBg("#151917", "#38403C", 1, 8)
                    setPadding(dp(8), dp(6), dp(8), dp(6))
                    addView(
                        TextView(this@BubbleOverlayService).apply {
                            text = if (block.lang.isNotEmpty()) "${block.lang} · read-only" else "code · read-only"
                            setTextColor(Color.parseColor("#84AC97"))
                            textSize = 10f
                        },
                    )
                    addView(
                        TextView(this@BubbleOverlayService).apply {
                            text = block.code
                            setTextColor(Color.parseColor("#E8E6DF"))
                            textSize = 11.5f
                            typeface = Typeface.MONOSPACE
                        },
                    )
                }
                is BubblePreviewBlock.Quote -> TextView(this).apply {
                    text = "▎ ${block.text}"
                    setTextColor(Color.parseColor("#A3ABA4"))
                    textSize = 12.5f
                }
                is BubblePreviewBlock.BulletItem -> TextView(this).apply {
                    text = "•  ${block.text}"
                    setTextColor(Color.parseColor("#E8E6DF"))
                    textSize = 12.5f
                }
                is BubblePreviewBlock.OrderedItem -> TextView(this).apply {
                    text = "${block.marker}  ${block.text}"
                    setTextColor(Color.parseColor("#E8E6DF"))
                    textSize = 12.5f
                }
                is BubblePreviewBlock.Divider -> View(this).apply {
                    setBackgroundColor(Color.parseColor("#38403C"))
                }
                is BubblePreviewBlock.Paragraph -> TextView(this).apply {
                    text = block.text
                    setTextColor(Color.parseColor("#E8E6DF"))
                    textSize = 12.5f
                }
            }
            val lp = if (block is BubblePreviewBlock.Divider) {
                LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(1)).apply {
                    topMargin = if (idx > 0) dp(6) else 0
                    bottomMargin = dp(2)
                }
            } else {
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { if (idx > 0) topMargin = dp(5) }
            }
            box.addView(view, lp)
        }
    }

    private fun toggleCheckboxInCurrentNote(taskIndex: Int) {
        val note = snapshot?.allNotes?.firstOrNull { it.id == selectedNoteId } ?: return
        if (note.richReadOnly) return
        val cur = noteEditor?.text?.toString() ?: note.plainText
        val toggled = BubbleDocCodec.toggleTaskLine(cur, taskIndex)
        if (toggled == cur) return
        suppressWatcher = true
        noteEditor?.setText(toggled)
        suppressWatcher = false
        noteEditedDirty = true
        rebuildPreviewBlocks(toggled)
        scheduleAutoSave()
    }

    private fun toggleStickyOnCurrentNote() {
        val cfg = vault.loadConfig() ?: return
        val note = snapshot?.allNotes?.firstOrNull { it.id == selectedNoteId } ?: return
        val nextSticky = !note.isSticky
        val cookieHeader = CookieManager.getInstance().getCookie(cfg.serverUrl).orEmpty()
        snapshot = snapshot?.let { cur ->
            val updated = note.copy(isSticky = nextSticky)
            cur.copy(
                notes = cur.notes.map { if (it.id == note.id) updated else it },
                allNotes = cur.allNotes.map { if (it.id == note.id) updated else it },
            )
        }
        refreshLockAndUi()
        scope.launch {
            try {
                withContext(Dispatchers.IO) {
                    BubbleApiClient.setNoteSticky(cfg, cookieHeader, note, nextSticky)
                }
                statusMessage = if (nextSticky) "Pinned as Sticky" else "Unpinned from Sticky"
            } catch (e: Exception) {
                if (BubbleOfflineCodec.isConnectivityError(e)) {
                    val qCount = offlineQueue.enqueue(
                        PendingBubbleOp(
                            kind = PendingOpKind.SET_STICKY,
                            itemId = note.id,
                            sticky = nextSticky,
                        ),
                    )
                    statusMessage = "Pin queued offline ($qCount)"
                } else {
                    statusMessage = e.message ?: "Pin update failed"
                }
            }
            refreshLockAndUi()
        }
    }

    private fun scheduleAutoSave() {
        autoSaveJob?.cancel()
        autoSaveJob = scope.launch {
            delay(1500L)
            if (noteEditedDirty) {
                saveCurrentNote(silent = true)
            }
        }
    }

    private fun flushDirtyBeforeSwitch() {
        autoSaveJob?.cancel()
        autoSaveJob = null
        if (noteEditedDirty) {
            saveCurrentNote(silent = true)
        }
    }

    private fun createStickyInActiveWorkspace() {
        flushDirtyBeforeSwitch()
        val cfg = vault.loadConfig() ?: return
        val wsId = selectedWorkspaceId ?: snapshot?.activeWorkspaceId
        if (wsId.isNullOrBlank()) {
            statusMessage = "Unlock or create a workspace first"
            refreshLockAndUi()
            return
        }
        val cookieHeader = CookieManager.getInstance().getCookie(cfg.serverUrl).orEmpty()
        statusMessage = "Creating sticky..."
        refreshLockAndUi()
        scope.launch {
            try {
                val created = withContext(Dispatchers.IO) {
                    BubbleApiClient.createStickyInWorkspace(
                        cfg,
                        cookieHeader,
                        wsId,
                        "Quick Sticky",
                        "",
                    )
                }
                selectedNoteId = created.id
                paneMode = OverlayPaneMode.EDITOR
                previewMode = false
                BubbleContextStore.openNoteInBubble(created.id)
                noteEditedDirty = false
                refreshSnapshotFromServer()
            } catch (e: Exception) {
                statusMessage = e.message ?: "Create failed"
                refreshLockAndUi()
            }
        }
    }

    private fun saveCurrentNote(silent: Boolean) {
        autoSaveJob?.cancel()
        val cfg = vault.loadConfig() ?: return
        val note = snapshot?.allNotes?.firstOrNull { it.id == selectedNoteId } ?: return
        if (note.richReadOnly) return
        val newText = noteEditor?.text?.toString() ?: return
        val newTitle = noteTitleInput?.text?.toString()?.trim()?.ifEmpty { note.title } ?: note.title
        val cookieHeader = CookieManager.getInstance().getCookie(cfg.serverUrl).orEmpty()
        statusMessage = if (silent) "Auto-saving..." else "Saving..."
        if (cardView != null) {
            statusTextView?.text = statusMessage
        }
        scope.launch {
            try {
                val updated = withContext(Dispatchers.IO) {
                    BubbleApiClient.savePlainNote(cfg, cookieHeader, note, newText, newTitle = newTitle)
                }
                noteEditedDirty = false
                snapshot = snapshot?.let { cur ->
                    cur.copy(
                        notes = cur.notes.map { if (it.id == updated.id) updated else it },
                        allNotes = cur.allNotes.map { if (it.id == updated.id) updated else it },
                    )
                }
                statusMessage = "Saved"
                refreshLockAndUi()
            } catch (e: Exception) {
                if (BubbleOfflineCodec.isConnectivityError(e)) {
                    val qCount = offlineQueue.enqueue(
                        PendingBubbleOp(
                            kind = PendingOpKind.SAVE_NOTE,
                            itemId = note.id,
                            title = newTitle,
                            plainText = newText,
                            sticky = note.isSticky,
                        ),
                    )
                    noteEditedDirty = false
                    snapshot = snapshot?.let { offlineQueue.applyPendingToSnapshot(it) }
                    statusMessage = "Saved offline · $qCount queued"
                } else {
                    statusMessage = e.message ?: "Save failed"
                }
                refreshLockAndUi()
            }
        }
    }

    private fun openSelectedNoteInApp() {
        flushDirtyBeforeSwitch()
        val targetId = selectedNoteId
        val intent = if (!targetId.isNullOrBlank()) {
            ShortcutActions.buildOpenItemIntent(this, targetId)
        } else {
            Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
            }
        }
        startActivity(intent)
        collapseCard()
    }

    private fun refreshLockAndUi() {
        val cfg = vault.loadConfig()
        val lockedNow = cfg?.requireBiometric == true && !vault.loadLockSession().unlocked
        appLocked = lockedNow

        val snap = snapshot
        val ctx = BubbleContextStore.context.value
        val closedIds = BubbleContextStore.closedInBubbleIds.value
        val openTabs = if (!lockedNow && snap != null) {
            BubbleDocCodec.selectOpenBubbleNotes(snap, ctx.openedNoteIds, closedIds)
        } else {
            emptyList()
        }
        val noteCount = if (lockedNow) 0 else openTabs.size
        countBadge?.apply {
            text = if (noteCount > 9) "9+" else noteCount.toString()
            visibility = if (noteCount > 0 && !lockedNow) View.VISIBLE else View.GONE
        }
        val activeNote = openTabs.firstOrNull { it.id == selectedNoteId } ?: openTabs.firstOrNull()
        if (activeNote != null && selectedNoteId != activeNote.id) {
            selectedNoteId = activeNote.id
        }
        monogramLabel?.text = if (lockedNow) {
            "L"
        } else if (activeNote != null) {
            BubbleDocCodec.monogram(activeNote.title)
        } else {
            "N"
        }

        if (cardView == null) return

        if (lockedNow) {
            lockedBanner?.visibility = View.VISIBLE
            contentArea?.visibility = View.GONE
            return
        }
        lockedBanner?.visibility = View.GONE
        contentArea?.visibility = View.VISIBLE

        val wsTitle = snap?.workspaces?.firstOrNull { it.id == (selectedWorkspaceId ?: snap.activeWorkspaceId) }?.title
            ?: "No Workspace"
        headerWsChip?.text = wsTitle
        btnBrowseNotes?.apply {
            val active = paneMode == OverlayPaneMode.PICKER
            text = if (active) "Editor" else "Open"
            background = roundedBg(if (active) "#84AC97" else "#2D3330", null, 0, 7)
            setTextColor(Color.parseColor(if (active) "#16201B" else "#84AC97"))
        }
        btnTasksTab?.apply {
            val active = paneMode == OverlayPaneMode.TASKS
            val openTaskCnt = snap?.let { s -> BubbleDocCodec.extractTasksFromSnapshot(s).count { !it.checked } } ?: 0
            text = if (openTaskCnt > 0) "Tasks ($openTaskCnt)" else "Tasks"
            background = roundedBg(if (active) "#84AC97" else "#2D3330", null, 0, 7)
            setTextColor(Color.parseColor(if (active) "#16201B" else "#84AC97"))
        }

        val pendingCount = offlineQueue.pendingCount()
        syncQueueButton?.apply {
            visibility = if (pendingCount > 0) View.VISIBLE else View.GONE
            text = "Sync ($pendingCount)"
        }

        chipsContainer?.let { row ->
            row.removeAllViews()
            if (openTabs.isEmpty()) {
                val emptyChip = TextView(this).apply {
                    text = if (unauthorized) "Sign in inside NoteCraft" else "No open notes — tap Open, Tasks, or + Sticky"
                    setTextColor(Color.parseColor("#A3ABA4"))
                    textSize = 11f
                }
                row.addView(emptyChip)
            } else {
                openTabs.forEachIndexed { idx, item ->
                    val active = item.id == activeNote?.id && paneMode == OverlayPaneMode.EDITOR
                    val tabPill = LinearLayout(this).apply {
                        orientation = LinearLayout.HORIZONTAL
                        gravity = Gravity.CENTER_VERTICAL
                        background = roundedBg(
                            if (active) "#84AC97" else "#2D3330",
                            if (active) null else "#38403C",
                            1,
                            14,
                        )
                        setPadding(dp(10), dp(5), dp(6), dp(5))
                    }
                    val titleBtn = TextView(this).apply {
                        val badgePrefix = if (item.isSticky) "★ " else ""
                        text = "$badgePrefix${item.title.take(16)}"
                        setTextColor(Color.parseColor(if (active) "#16201B" else "#E8E6DF"))
                        textSize = 11f
                        typeface = Typeface.DEFAULT_BOLD
                        setOnClickListener {
                            flushDirtyBeforeSwitch()
                            selectedNoteId = item.id
                            paneMode = OverlayPaneMode.EDITOR
                            previewMode = !item.richReadOnly && item.plainText.isNotBlank()
                            noteEditedDirty = false
                            statusMessage = ""
                            refreshLockAndUi()
                        }
                    }
                    val closeTabBtn = TextView(this).apply {
                        text = "×"
                        setTextColor(Color.parseColor(if (active) "#16201B" else "#DC8A82"))
                        textSize = 12f
                        typeface = Typeface.DEFAULT_BOLD
                        gravity = Gravity.CENTER
                        setPadding(dp(6), 0, dp(2), 0)
                        contentDescription = "Close note in bubble"
                        setOnClickListener { closeNoteInsideBubble(item.id) }
                    }
                    tabPill.addView(titleBtn)
                    tabPill.addView(closeTabBtn)
                    row.addView(
                        tabPill,
                        LinearLayout.LayoutParams(
                            LinearLayout.LayoutParams.WRAP_CONTENT,
                            LinearLayout.LayoutParams.WRAP_CONTENT,
                        ).apply { if (idx > 0) leftMargin = dp(6) },
                    )
                }
            }
        }

        when {
            paneMode == OverlayPaneMode.PICKER -> {
                pickerPanel?.visibility = View.VISIBLE
                tasksPanel?.visibility = View.GONE
                editorPanel?.visibility = View.GONE
                emptyOpenPanel?.visibility = View.GONE
                saveButton?.visibility = View.GONE
                statusTextView?.text = "Open or close notes in bubble"
                rebuildPickerRows()
            }
            paneMode == OverlayPaneMode.TASKS -> {
                pickerPanel?.visibility = View.GONE
                tasksPanel?.visibility = View.VISIBLE
                editorPanel?.visibility = View.GONE
                emptyOpenPanel?.visibility = View.GONE
                saveButton?.visibility = View.GONE
                statusTextView?.text = if (pendingCount > 0) "Offline queue: $pendingCount" else "My Tasks across unlocked workspaces"
                rebuildTaskRows()
            }
            activeNote == null -> {
                pickerPanel?.visibility = View.GONE
                tasksPanel?.visibility = View.GONE
                editorPanel?.visibility = View.GONE
                emptyOpenPanel?.visibility = View.VISIBLE
                saveButton?.visibility = View.GONE
                statusTextView?.text = if (unauthorized) "Session Required" else "Bubble ready"
                suppressWatcher = true
                noteTitleInput?.setText("")
                noteTitleInput?.isEnabled = false
                noteEditor?.setText("")
                noteEditor?.isEnabled = false
                suppressWatcher = false
            }
            else -> {
                pickerPanel?.visibility = View.GONE
                tasksPanel?.visibility = View.GONE
                emptyOpenPanel?.visibility = View.GONE
                editorPanel?.visibility = View.VISIBLE
                if (!noteEditedDirty) {
                    suppressWatcher = true
                    noteTitleInput?.setText(activeNote.title)
                    noteEditor?.setText(activeNote.plainText)
                    suppressWatcher = false
                }
                noteTitleInput?.isEnabled = !activeNote.richReadOnly
                btnStickyPin?.apply {
                    text = if (activeNote.isSticky) "★ Sticky" else "☆ Pin"
                    background = roundedBg(if (activeNote.isSticky) "#84AC97" else "#2D3330", null, 0, 7)
                    setTextColor(Color.parseColor(if (activeNote.isSticky) "#16201B" else "#A3ABA4"))
                }
                val showPreview = activeNote.richReadOnly || previewMode
                btnViewEditMode?.apply {
                    visibility = if (activeNote.richReadOnly) View.GONE else View.VISIBLE
                    text = if (showPreview) "Edit" else "View"
                }
                if (showPreview) {
                    editorScrollView?.visibility = View.GONE
                    previewScrollView?.visibility = View.VISIBLE
                    val displayText = if (noteEditedDirty) {
                        noteEditor?.text?.toString() ?: activeNote.plainText
                    } else {
                        activeNote.plainText
                    }
                    rebuildPreviewBlocks(displayText)
                } else {
                    previewScrollView?.visibility = View.GONE
                    editorScrollView?.visibility = View.VISIBLE
                }
                noteEditor?.isEnabled = !activeNote.richReadOnly
                saveButton?.visibility = if (activeNote.richReadOnly) View.GONE else View.VISIBLE
                if (activeNote.richReadOnly) {
                    statusTextView?.text = "Rich block preview — tap App to edit"
                } else if (statusMessage.isNotBlank()) {
                    statusTextView?.text = statusMessage
                } else if (pendingCount > 0) {
                    statusTextView?.text = "Offline · $pendingCount queued"
                } else {
                    statusTextView?.text = if (activeNote.isSticky) "Sticky Note · Auto-save on" else "Opened Note · Auto-save on"
                }
            }
        }
    }

    companion object {
        const val ACTION_REFRESH = "com.notecraft.app.bubbles.REFRESH"
        const val ACTION_EXPAND = "com.notecraft.app.bubbles.EXPAND"
        const val ACTION_STOP = "com.notecraft.app.bubbles.STOP"
        const val EXTRA_NOTE_ID = "note_id"
        private const val CHANNEL_ID = "notecraft_bubbles"
        private const val NOTIF_ID = 7041

        @Volatile
        private var activeInstance: BubbleOverlayService? = null

        private val _isRunning = MutableStateFlow(false)
        val isRunningFlow: StateFlow<Boolean> = _isRunning.asStateFlow()

        fun notifyRefreshIfRunning() {
            activeInstance?.let { svc ->
                svc.scope.launch(Dispatchers.Main) {
                    svc.refreshSnapshotFromServer()
                }
            }
        }

        fun syncRunningService(context: Context, enabled: Boolean) {
            if (enabled && Settings.canDrawOverlays(context)) {
                val running = activeInstance
                if (running != null) {
                    notifyRefreshIfRunning()
                } else {
                    val i = Intent(context, BubbleOverlayService::class.java).apply {
                        action = ACTION_REFRESH
                    }
                    runCatching { context.startForegroundService(i) }
                }
            } else {
                val i = Intent(context, BubbleOverlayService::class.java)
                runCatching { context.stopService(i) }
            }
        }

        fun expandOverApps(context: Context, noteId: String?) {
            if (!Settings.canDrawOverlays(context)) return
            BubbleContextStore.overlayDismissedByUser = false
            val i = Intent(context, BubbleOverlayService::class.java).apply {
                action = ACTION_EXPAND
                if (!noteId.isNullOrBlank()) putExtra(EXTRA_NOTE_ID, noteId)
            }
            runCatching { context.startForegroundService(i) }
        }
    }
}
