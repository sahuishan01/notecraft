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
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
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

    private var bubbleView: FrameLayout? = null
    private var bubbleParams: WindowManager.LayoutParams? = null
    private var cardView: LinearLayout? = null
    private var cardParams: WindowManager.LayoutParams? = null
    private var closeTargetView: LinearLayout? = null
    private var closeTargetCircle: TextView? = null
    private var closeTargetHint: TextView? = null

    private var countBadge: TextView? = null
    private var monogramLabel: TextView? = null

    private var snapshot: BubbleSnapshot? = null
    private var selectedNoteId: String? = null
    private var selectedWorkspaceId: String? = null
    private var unauthorized = false
    private var appLocked = false
    private var statusMessage: String = ""
    private var noteEditedDirty = false
    private var suppressWatcher = false

    private var headerWsChip: TextView? = null
    private var chipsContainer: LinearLayout? = null
    private var noteTitleLabel: TextView? = null
    private var noteEditor: EditText? = null
    private var statusTextView: TextView? = null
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
                    BubbleContextStore.recordOpenedNote(targetId)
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

        val closePill = TextView(this).apply {
            background = circleBg("#352322", "#DC8A82", 1)
            setTextColor(Color.parseColor("#DC8A82"))
            text = "✕"
            textSize = 10f
            typeface = Typeface.DEFAULT_BOLD
            gravity = Gravity.CENTER
            contentDescription = "Close bubble"
            setOnClickListener { dismissByUserClose() }
        }
        container.addView(
            closePill,
            FrameLayout.LayoutParams(badgePx, badgePx, Gravity.TOP or Gravity.START),
        )

        val params = WindowManager.LayoutParams(
            sizePx,
            sizePx,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = screenW - sizePx - dp(6)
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
                        // Snap cleanly back onto right screen edge
                        val snapX = resources.displayMetrics.widthPixels - sizePx - dp(6)
                        p.x = snapX
                        runCatching { wm.updateViewLayout(container, p) }
                    } else {
                        toggleExpandedCard()
                    }
                    true
                }
                MotionEvent.ACTION_CANCEL -> {
                    hideCloseTarget()
                    if (moved) {
                        p.x = resources.displayMetrics.widthPixels - sizePx - dp(6)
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
        cardView?.let { runCatching { wm.removeView(it) } }
        cardView = null
        cardParams = null
    }

    private fun showExpandedCard() {
        if (cardView != null) {
            refreshLockAndUi()
            return
        }
        val screenW = resources.displayMetrics.widthPixels
        val cardW = (screenW - dp(28)).coerceAtMost(dp(344))

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = roundedBg("#1D211F", "#38403C", 1, 16)
            elevation = dp(12).toFloat()
            setPadding(dp(12), dp(10), dp(12), dp(12))
        }

        // Top bar
        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(4), dp(2), dp(4), dp(8))
        }
        val brand = TextView(this).apply {
            text = "NoteCraft"
            setTextColor(Color.parseColor("#E8E6DF"))
            textSize = 14f
            typeface = Typeface.DEFAULT_BOLD
        }
        header.addView(brand)

        val wsChip = TextView(this).apply {
            text = "Workspace"
            setTextColor(Color.parseColor("#84AC97"))
            textSize = 11f
            typeface = Typeface.DEFAULT_BOLD
            background = roundedBg("#242926", "#38403C", 1, 8)
            setPadding(dp(8), dp(3), dp(8), dp(3))
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
            setOnClickListener { cycleWorkspace() }
        }
        headerWsChip = wsChip
        header.addView(
            wsChip,
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
                leftMargin = dp(8)
                rightMargin = dp(8)
            },
        )

        val btnNew = pillButton("+ Sticky", "#84AC97", "#16201B") { createStickyInActiveWorkspace() }
        val btnApp = pillButton("App", "#2D3330", "#E8E6DF") { openSelectedNoteInApp() }
        val btnMin = pillButton("●", "#2D3330", "#84AC97") { collapseCard() }
        val btnStop = pillButton("✕ Close", "#352322", "#DC8A82") { dismissByUserClose() }

        listOf(btnNew, btnApp, btnMin, btnStop).forEachIndexed { i, b ->
            header.addView(
                b,
                LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT,
                ).apply { if (i > 0) leftMargin = dp(5) },
            )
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
        root.addView(lockBox)

        // Unlocked content container
        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }
        contentArea = content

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

        val titleTv = TextView(this).apply {
            text = "Select a sticky or opened note"
            setTextColor(Color.parseColor("#E8E6DF"))
            textSize = 13f
            typeface = Typeface.DEFAULT_BOLD
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }
        noteTitleLabel = titleTv
        content.addView(
            titleTv,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ).apply { bottomMargin = dp(6) },
        )

        val editor = EditText(this).apply {
            background = roundedBg("#191D1B", "#38403C", 1, 10)
            setTextColor(Color.parseColor("#E8E6DF"))
            setHintTextColor(Color.parseColor("#A3ABA4"))
            hint = "Write quick sticky note..."
            textSize = 13f
            gravity = Gravity.TOP or Gravity.START
            minLines = 5
            maxLines = 10
            setPadding(dp(10), dp(10), dp(10), dp(10))
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    if (!suppressWatcher) {
                        noteEditedDirty = true
                        statusTextView?.text = "Unsaved changes"
                    }
                }
            })
        }
        noteEditor = editor
        val editorScroll = ScrollView(this).apply {
            addView(editor)
        }
        content.addView(
            editorScroll,
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(164)),
        )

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
        val saveBtn = pillButton("Save", "#84AC97", "#16201B") { saveCurrentNote() }
        saveButton = saveBtn
        footer.addView(saveBtn)
        content.addView(footer)

        root.addView(content)

        val params = WindowManager.LayoutParams(
            cardW,
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL
            y = dp(76)
            softInputMode = WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE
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
                val res = withContext(Dispatchers.IO) {
                    BubbleApiClient.fetchSnapshot(cfg, cookieHeader, prefWs, opened, activeNote)
                }
                if (res.status == BubbleAuthStatus.UNAUTHORIZED) {
                    unauthorized = true
                    snapshot = null
                    statusMessage = "Sign in inside NoteCraft app"
                } else {
                    unauthorized = false
                    snapshot = res.snapshot
                    res.snapshot?.let { snap ->
                        BubbleContextStore.updateSnapshot(snap)
                        if (selectedWorkspaceId == null) {
                            selectedWorkspaceId = snap.activeWorkspaceId
                        }
                        if (selectedNoteId == null || snap.notes.none { it.id == selectedNoteId }) {
                            selectedNoteId = snap.notes.firstOrNull()?.id
                        }
                    }
                    statusMessage = ""
                }
            } catch (e: Exception) {
                statusMessage = e.message ?: "Sync error"
            }
            refreshLockAndUi()
        }
    }

    private fun cycleWorkspace() {
        val snap = snapshot ?: return
        val unlockedWs = snap.workspaces.filter { !it.isLocked || it.isUnlocked }
        if (unlockedWs.isEmpty()) return
        val idx = unlockedWs.indexOfFirst { it.id == selectedWorkspaceId }
        val next = unlockedWs[(idx + 1) % unlockedWs.size]
        selectedWorkspaceId = next.id
        val noteInWs = snap.notes.firstOrNull { it.workspaceId == next.id }
        if (noteInWs != null) {
            selectedNoteId = noteInWs.id
        }
        refreshLockAndUi()
    }

    private fun createStickyInActiveWorkspace() {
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
                BubbleContextStore.recordOpenedNote(created.id)
                noteEditedDirty = false
                refreshSnapshotFromServer()
            } catch (e: Exception) {
                statusMessage = e.message ?: "Create failed"
                refreshLockAndUi()
            }
        }
    }

    private fun saveCurrentNote() {
        val cfg = vault.loadConfig() ?: return
        val note = snapshot?.notes?.firstOrNull { it.id == selectedNoteId } ?: return
        if (note.richReadOnly) return
        val newText = noteEditor?.text?.toString() ?: return
        val cookieHeader = CookieManager.getInstance().getCookie(cfg.serverUrl).orEmpty()
        statusMessage = "Saving..."
        refreshLockAndUi()
        scope.launch {
            try {
                withContext(Dispatchers.IO) {
                    BubbleApiClient.savePlainNote(cfg, cookieHeader, note, newText)
                }
                noteEditedDirty = false
                statusMessage = "Saved"
                refreshSnapshotFromServer()
            } catch (e: Exception) {
                statusMessage = e.message ?: "Save failed"
                refreshLockAndUi()
            }
        }
    }

    private fun openSelectedNoteInApp() {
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
        val noteCount = if (lockedNow) 0 else snap?.notes?.size ?: 0
        countBadge?.apply {
            text = if (noteCount > 9) "9+" else noteCount.toString()
            visibility = if (noteCount > 0 && !lockedNow) View.VISIBLE else View.GONE
        }
        val activeNote = snap?.notes?.firstOrNull { it.id == selectedNoteId }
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

        chipsContainer?.let { row ->
            row.removeAllViews()
            if (snap == null || snap.notes.isEmpty()) {
                val emptyChip = TextView(this).apply {
                    text = if (unauthorized) "Sign in inside NoteCraft" else "No opened or sticky notes yet"
                    setTextColor(Color.parseColor("#A3ABA4"))
                    textSize = 11f
                }
                row.addView(emptyChip)
            } else {
                snap.notes.forEachIndexed { idx, item ->
                    val active = item.id == activeNote?.id
                    val chip = TextView(this).apply {
                        val badgePrefix = if (item.isSticky) "● " else ""
                        text = "$badgePrefix${item.title.take(18)}"
                        setTextColor(Color.parseColor(if (active) "#16201B" else "#E8E6DF"))
                        textSize = 11f
                        typeface = Typeface.DEFAULT_BOLD
                        background = roundedBg(
                            if (active) "#84AC97" else "#2D3330",
                            if (active) null else "#38403C",
                            1,
                            14,
                        )
                        setPadding(dp(10), dp(6), dp(10), dp(6))
                        setOnClickListener {
                            selectedNoteId = item.id
                            noteEditedDirty = false
                            refreshLockAndUi()
                        }
                    }
                    row.addView(
                        chip,
                        LinearLayout.LayoutParams(
                            LinearLayout.LayoutParams.WRAP_CONTENT,
                            LinearLayout.LayoutParams.WRAP_CONTENT,
                        ).apply { if (idx > 0) leftMargin = dp(6) },
                    )
                }
            }
        }

        if (activeNote == null) {
            noteTitleLabel?.text = if (unauthorized) "Session Required" else "Tap + Sticky to capture a note"
            suppressWatcher = true
            noteEditor?.setText("")
            noteEditor?.isEnabled = false
            suppressWatcher = false
            saveButton?.visibility = View.GONE
        } else {
            noteTitleLabel?.text = "${activeNote.title}  ·  ${activeNote.workspaceTitle}"
            if (!noteEditedDirty) {
                suppressWatcher = true
                noteEditor?.setText(activeNote.plainText)
                suppressWatcher = false
            }
            noteEditor?.isEnabled = !activeNote.richReadOnly
            saveButton?.visibility = if (activeNote.richReadOnly) View.GONE else View.VISIBLE
            if (activeNote.richReadOnly) {
                statusTextView?.text = "Rich block preview — tap App to edit"
            } else if (statusMessage.isNotBlank()) {
                statusTextView?.text = statusMessage
            } else {
                statusTextView?.text = if (activeNote.isSticky) "Sticky Note" else "Opened Note"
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
