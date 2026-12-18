package com.notecraft.app.ui

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.net.http.SslError
import android.os.SystemClock
import android.provider.Settings
import android.view.ViewGroup
import android.webkit.ConsoleMessage
import android.webkit.CookieManager
import android.webkit.JavascriptInterface
import android.webkit.JsResult
import android.webkit.PermissionRequest
import android.webkit.RenderProcessGoneDetail
import android.webkit.SslErrorHandler
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.LifecycleOwner
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import com.notecraft.app.BuildConfig
import com.notecraft.app.R
import com.notecraft.app.bubbles.BubbleApiClient
import com.notecraft.app.bubbles.BubbleAuthStatus
import com.notecraft.app.bubbles.BubbleContextStore
import com.notecraft.app.bubbles.BubbleDocCodec
import com.notecraft.app.bubbles.BubbleNoteItem
import com.notecraft.app.bubbles.BubbleOverlayService
import com.notecraft.app.bubbles.BubbleSnapshot
import java.util.Locale
import kotlin.math.hypot
import kotlin.math.roundToInt
import com.notecraft.app.security.PinVerifyOutcome
import com.notecraft.app.security.TlsPinVerifier
import com.notecraft.app.security.VaultConfig
import com.notecraft.app.shortcuts.ShortcutActions
import com.notecraft.app.shortcuts.ShortcutLaunchRequest
import com.notecraft.app.update.AppUpdater
import com.notecraft.app.update.UpdateInfo
import org.json.JSONObject
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.abs

@SuppressLint("SetJavaScriptEnabled")
@Composable
fun LockedWebView(
    config: VaultConfig,
    pendingShortcut: ShortcutLaunchRequest? = null,
    pendingOpenItemId: String? = null,
    allowBackHandler: Boolean = true,
    updateCheckNonce: Int = 0,
    onActionConsumed: (ShortcutLaunchRequest) -> Unit = {},
    onOpenItemConsumed: (String) -> Unit = {},
    onOpenSettings: () -> Unit,
    onLockApp: () -> Unit,
    onUpdateConfig: (VaultConfig) -> Unit = {},
) {
    var retryNonce by remember { mutableIntStateOf(0) }
    var checkOutcome by remember(config, retryNonce) { mutableStateOf<PinVerifyOutcome?>(null) }
    var blockedNotice by remember { mutableStateOf<String?>(null) }
    var webLoadError by remember { mutableStateOf<String?>(null) }
    var pageProgress by remember { mutableIntStateOf(0) }
    var initialPageLoaded by remember(config, retryNonce) { mutableStateOf(false) }
    var loadedInitialShortcutNonce by remember(config, retryNonce) { mutableLongStateOf(-1L) }
    var webViewRef by remember { mutableStateOf<WebView?>(null) }
    var updateInfo by remember { mutableStateOf<UpdateInfo?>(null) }
    var dismissedVersionCode by remember { mutableStateOf<Long?>(null) }
    var lastUpdateCheckElapsed by remember { mutableLongStateOf(0L) }
    var resumeUpdateNonce by remember { mutableIntStateOf(0) }
    var prevSettingsNonce by remember { mutableIntStateOf(updateCheckNonce) }
    var updating by remember { mutableStateOf(false) }
    var updateError by remember { mutableStateOf<String?>(null) }
    var downloadBytes by remember { mutableLongStateOf(0L) }
    var downloadTotalBytes by remember { mutableLongStateOf(-1L) }
    var updatePhase by remember { mutableStateOf("ready") }
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val latestOnOpenSettings by rememberUpdatedState(onOpenSettings)
    val latestOnLockApp by rememberUpdatedState(onLockApp)
    val latestRequireBiometric by rememberUpdatedState(config.requireBiometric)
    val latestConfig by rememberUpdatedState(config)
    val latestOnUpdateConfig by rememberUpdatedState(onUpdateConfig)

    var pendingFileCallback by remember { mutableStateOf<ValueCallback<Array<Uri>>?>(null) }
    var pendingAudioPermissionRequest by remember { mutableStateOf<PermissionRequest?>(null) }

    val fileChooserLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val callback = pendingFileCallback
        pendingFileCallback = null
        if (callback == null) return@rememberLauncherForActivityResult
        if (result.resultCode != Activity.RESULT_OK) {
            callback.onReceiveValue(null)
            return@rememberLauncherForActivityResult
        }
        val data = result.data
        val clip = data?.clipData
        if (clip != null && clip.itemCount > 0) {
            val uris = Array(clip.itemCount) { i -> clip.getItemAt(i).uri }
            callback.onReceiveValue(uris)
        } else {
            callback.onReceiveValue(WebChromeClient.FileChooserParams.parseResult(result.resultCode, data))
        }
    }

    val recordAudioPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        val req = pendingAudioPermissionRequest
        pendingAudioPermissionRequest = null
        if (req == null) return@rememberLauncherForActivityResult
        if (granted) {
            req.grant(arrayOf(PermissionRequest.RESOURCE_AUDIO_CAPTURE))
        } else {
            req.deny()
            blockedNotice = "Microphone permission is needed to record voice memos."
        }
    }

    LaunchedEffect(config, retryNonce) {
        checkOutcome = null
        webLoadError = null
        initialPageLoaded = false
        pageProgress = 0
        val outcome = withContext(Dispatchers.IO) {
            TlsPinVerifier.verifyPinnedOriginDetailed(config.serverUrl, config.spkiPin)
        }
        checkOutcome = outcome
        if (outcome is PinVerifyOutcome.Verified) {
            lastUpdateCheckElapsed = SystemClock.elapsedRealtime()
            val found = withContext(Dispatchers.IO) {
                AppUpdater.checkForUpdate(config.serverUrl, config.spkiPin)
            }
            if (found?.updateAvailable == true && found.latestVersionCode != dismissedVersionCode) {
                updateInfo = found
            }
        }
    }

    val lifecycleOwner = context as? LifecycleOwner
    DisposableEffect(lifecycleOwner) {
        if (lifecycleOwner == null) return@DisposableEffect onDispose {}
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME &&
                checkOutcome is PinVerifyOutcome.Verified &&
                SystemClock.elapsedRealtime() - lastUpdateCheckElapsed >= 10 * 60_000L
            ) {
                resumeUpdateNonce++
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose {
            lifecycleOwner.lifecycle.removeObserver(observer)
        }
    }

    LaunchedEffect(resumeUpdateNonce, updateCheckNonce) {
        if (resumeUpdateNonce == 0 && updateCheckNonce == prevSettingsNonce) return@LaunchedEffect
        if (checkOutcome !is PinVerifyOutcome.Verified) return@LaunchedEffect
        if (updateCheckNonce != prevSettingsNonce) {
            prevSettingsNonce = updateCheckNonce
            dismissedVersionCode = null
        }
        lastUpdateCheckElapsed = SystemClock.elapsedRealtime()
        val found = withContext(Dispatchers.IO) {
            AppUpdater.checkForUpdate(config.serverUrl, config.spkiPin)
        }
        if (found?.updateAvailable == true && found.latestVersionCode != dismissedVersionCode) {
            updateInfo = found
        }
    }

    LaunchedEffect(pendingShortcut, checkOutcome, initialPageLoaded, webViewRef) {
        val req = pendingShortcut ?: return@LaunchedEffect
        val wv = webViewRef ?: return@LaunchedEffect
        if (checkOutcome !is PinVerifyOutcome.Verified) return@LaunchedEffect
        val safeAction = ShortcutActions.sanitizeAction(req.action) ?: run {
            onActionConsumed(req)
            return@LaunchedEffect
        }
        if (req.nonce == loadedInitialShortcutNonce) {
            onActionConsumed(req)
            return@LaunchedEffect
        }
        if (initialPageLoaded) {
            val quoted = JSONObject.quote(safeAction)
            val script = "(function(){window.__notecraftPendingAction=$quoted;window.dispatchEvent(new CustomEvent('notecraft:shortcut',{detail:{action:$quoted}}));})();"
            wv.evaluateJavascript(script, null)
            onActionConsumed(req)
        } else {
            loadedInitialShortcutNonce = req.nonce
            wv.loadUrl("${config.serverUrl}/?action=$safeAction")
            onActionConsumed(req)
        }
    }

    LaunchedEffect(pendingOpenItemId, checkOutcome, initialPageLoaded, webViewRef) {
        val targetId = pendingOpenItemId ?: return@LaunchedEffect
        val wv = webViewRef ?: return@LaunchedEffect
        if (checkOutcome !is PinVerifyOutcome.Verified) return@LaunchedEffect
        if (initialPageLoaded) {
            val quoted = JSONObject.quote(targetId)
            val script = "(function(){if(typeof window.notecraftOpenItem==='function'){window.notecraftOpenItem($quoted);}else{window.dispatchEvent(new CustomEvent('notecraft:open-item',{detail:{itemId:$quoted}}));}})();"
            wv.evaluateJavascript(script, null)
            onOpenItemConsumed(targetId)
        } else {
            wv.loadUrl("${config.serverUrl}/?item=${Uri.encode(targetId)}")
            onOpenItemConsumed(targetId)
        }
    }

    BackHandler(enabled = allowBackHandler && webViewRef?.canGoBack() == true) {
        webViewRef?.goBack()
    }

    val swipeToSettingsModifier = Modifier.pointerInput(onOpenSettings) {
        var totalDrag = 0f
        var triggered = false
        detectHorizontalDragGestures(
            onDragStart = {
                totalDrag = 0f
                triggered = false
            },
            onHorizontalDrag = { _, dragAmount ->
                totalDrag += dragAmount
                if (!triggered && abs(totalDrag) > 120f) {
                    triggered = true
                    onOpenSettings()
                }
            },
        )
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0xFF1D211F)),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .navigationBarsPadding()
                .imePadding(),
        ) {
        val showNativeToolbar = checkOutcome !is PinVerifyOutcome.Verified || !initialPageLoaded || webLoadError != null
        if (showNativeToolbar) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color(0xFF242926))
                    .then(swipeToSettingsModifier)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier.weight(1f),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Image(
                        painter = painterResource(R.drawable.ic_notecraft_logo),
                        contentDescription = "NoteCraft",
                        modifier = Modifier.size(22.dp),
                    )
                    Text(
                        text = config.serverUrl.removePrefix("https://"),
                        color = Color(0xFFA3ABA4),
                        fontFamily = FontFamily.Monospace,
                        style = MaterialTheme.typography.bodySmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                    TextButton(onClick = {
                        webLoadError = null
                        val wv = webViewRef
                        if (wv != null && checkOutcome is PinVerifyOutcome.Verified) {
                            initialPageLoaded = false
                            pageProgress = 10
                            wv.loadUrl(config.serverUrl)
                        } else {
                            retryNonce += 1
                        }
                    }) {
                        Text("Retry", color = Color(0xFFA3ABA4))
                    }
                    TextButton(onClick = onOpenSettings) {
                        Text("App Settings", color = Color(0xFF84AC97))
                    }
                }
            }
        } else {
            Spacer(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color(0xFF242926))
                    .then(swipeToSettingsModifier)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top)),
            )
        }

        if (checkOutcome is PinVerifyOutcome.Verified && pageProgress in 1..99) {
            LinearProgressIndicator(
                progress = { pageProgress / 100f },
                modifier = Modifier.fillMaxWidth().height(2.dp),
                color = Color(0xFF84AC97),
                trackColor = Color(0xFF242926),
            )
        }

        if (blockedNotice != null) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color(0xFF3A2322))
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = blockedNotice!!,
                    color = Color(0xFFDC8A82),
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = { blockedNotice = null }) {
                    Text("Dismiss", color = Color(0xFFE8E6DF))
                }
            }
        }

        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            when (val outcome = checkOutcome) {
                null -> {
                    WorkspaceLoader(
                        label = "Verifying pinned TLS certificate...",
                        modifier = Modifier.fillMaxSize().then(swipeToSettingsModifier),
                    )
                }

                is PinVerifyOutcome.PinMismatch -> {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .then(swipeToSettingsModifier)
                            .padding(20.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Column(
                            modifier = Modifier
                                .widthIn(max = 420.dp)
                                .fillMaxWidth()
                                .background(Color(0xFF242926), RoundedCornerShape(16.dp))
                                .border(1.dp, Color(0xFF38403C), RoundedCornerShape(16.dp))
                                .padding(20.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            Text(
                                text = "Certificate Pin Mismatch",
                                color = Color(0xFFDC8A82),
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                text = "The server TLS certificate does not match the pinned SPKI fingerprint (${config.spkiPin}). ${outcome.reason}",
                                color = Color(0xFFA3ABA4),
                                style = MaterialTheme.typography.bodySmall,
                            )
                            Button(
                                onClick = onOpenSettings,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = Color(0xFF84AC97),
                                    contentColor = Color(0xFF16201B),
                                ),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text("Review Server & Re-Pin")
                            }
                            OutlinedButton(
                                onClick = {
                                    CookieManager.getInstance().removeAllCookies(null)
                                    webViewRef?.clearCache(true)
                                },
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text("Clear Session Cookies", color = Color(0xFFE8E6DF))
                            }
                        }
                    }
                }

                is PinVerifyOutcome.ConnectionError -> {
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .then(swipeToSettingsModifier)
                            .padding(20.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Column(
                            modifier = Modifier
                                .widthIn(max = 420.dp)
                                .fillMaxWidth()
                                .background(Color(0xFF242926), RoundedCornerShape(16.dp))
                                .border(1.dp, Color(0xFF38403C), RoundedCornerShape(16.dp))
                                .padding(20.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            Text(
                                text = "Server Unreachable",
                                color = Color(0xFFDC8A82),
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                text = outcome.reason,
                                color = Color(0xFFA3ABA4),
                                style = MaterialTheme.typography.bodySmall,
                            )
                            Button(
                                onClick = { retryNonce += 1 },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = Color(0xFF84AC97),
                                    contentColor = Color(0xFF16201B),
                                ),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text("Retry Connection")
                            }
                            OutlinedButton(
                                onClick = onOpenSettings,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text("Server Settings", color = Color(0xFFE8E6DF))
                            }
                        }
                    }
                }

                PinVerifyOutcome.Verified -> {
                    AndroidView(
                        modifier = Modifier.fillMaxSize(),
                        factory = { ctx ->
                            WebView(ctx).apply {
                                layoutParams = ViewGroup.LayoutParams(
                                    ViewGroup.LayoutParams.MATCH_PARENT,
                                    ViewGroup.LayoutParams.MATCH_PARENT,
                                )
                                setBackgroundColor(android.graphics.Color.parseColor("#1D211F"))
                                isFocusable = true
                                isFocusableInTouchMode = true

                                settings.javaScriptEnabled = true
                                settings.domStorageEnabled = true
                                settings.allowFileAccess = false
                                settings.allowContentAccess = false
                                @Suppress("DEPRECATION")
                                settings.allowFileAccessFromFileURLs = false
                                @Suppress("DEPRECATION")
                                settings.allowUniversalAccessFromFileURLs = false
                                settings.javaScriptCanOpenWindowsAutomatically = false
                                settings.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
                                settings.safeBrowsingEnabled = true
                                settings.setSupportMultipleWindows(false)

                                CookieManager.getInstance().setAcceptCookie(true)
                                CookieManager.getInstance().setAcceptThirdPartyCookies(this, false)

                                addJavascriptInterface(
                                    NoteCraftAndroidBridge(
                                        webView = this,
                                        expectedOrigin = config.serverUrl,
                                        canLockProvider = { latestRequireBiometric },
                                        onOpenSettings = { latestOnOpenSettings() },
                                        onLockApp = { latestOnLockApp() },
                                        onReloadPage = {
                                            webLoadError = null
                                            initialPageLoaded = false
                                            pageProgress = 10
                                            loadUrl(config.serverUrl)
                                        },
                                        onSyncBubbleContext = { rawJson ->
                                            BubbleContextStore.updateFromWebJson(rawJson)
                                            if (latestConfig.floatingBubblesEnabled && !BubbleContextStore.overlayDismissedByUser) {
                                                BubbleOverlayService.syncRunningService(context, true)
                                            }
                                        },
                                        onPopOutBubble = { rawItemId ->
                                            val cleanId = rawItemId.trim()
                                            if (cleanId.isNotEmpty()) {
                                                BubbleContextStore.recordOpenedNote(cleanId)
                                            }
                                            BubbleContextStore.overlayDismissedByUser = false
                                            if (Settings.canDrawOverlays(context)) {
                                                if (!latestConfig.floatingBubblesEnabled) {
                                                    latestOnUpdateConfig(latestConfig.copy(floatingBubblesEnabled = true))
                                                }
                                                BubbleOverlayService.expandOverApps(context, cleanId.ifEmpty { null })
                                            } else {
                                                if (!latestConfig.inAppBubbleBarEnabled) {
                                                    latestOnUpdateConfig(latestConfig.copy(inAppBubbleBarEnabled = true))
                                                }
                                                BubbleContextStore.requestInAppBubble(cleanId)
                                            }
                                        },
                                    ),
                                    "NoteCraftAndroid",
                                )

                                webChromeClient = object : WebChromeClient() {
                                    override fun onProgressChanged(view: WebView, newProgress: Int) {
                                        pageProgress = newProgress
                                        if (newProgress >= 95) {
                                            initialPageLoaded = true
                                        }
                                    }

                                    override fun onConsoleMessage(consoleMessage: ConsoleMessage): Boolean {
                                        if (consoleMessage.messageLevel() == ConsoleMessage.MessageLevel.ERROR) {
                                            blockedNotice = "Web console error: ${consoleMessage.message()}"
                                        }
                                        return true
                                    }

                                    override fun onJsAlert(
                                        view: WebView,
                                        url: String,
                                        message: String,
                                        result: JsResult,
                                    ): Boolean {
                                        AlertDialog.Builder(ctx)
                                            .setMessage(message)
                                            .setPositiveButton(android.R.string.ok) { _, _ -> result.confirm() }
                                            .setOnCancelListener { result.cancel() }
                                            .show()
                                        return true
                                    }

                                    override fun onJsConfirm(
                                        view: WebView,
                                        url: String,
                                        message: String,
                                        result: JsResult,
                                    ): Boolean {
                                        AlertDialog.Builder(ctx)
                                            .setMessage(message)
                                            .setPositiveButton(android.R.string.ok) { _, _ -> result.confirm() }
                                            .setNegativeButton(android.R.string.cancel) { _, _ -> result.cancel() }
                                            .setOnCancelListener { result.cancel() }
                                            .show()
                                        return true
                                    }

                                    override fun onShowFileChooser(
                                        webView: WebView,
                                        filePathCallback: ValueCallback<Array<Uri>>,
                                        fileChooserParams: FileChooserParams,
                                    ): Boolean {
                                        pendingFileCallback?.onReceiveValue(null)
                                        pendingFileCallback = filePathCallback
                                        val intent = try {
                                            fileChooserParams.createIntent()
                                        } catch (_: Exception) {
                                            Intent(Intent.ACTION_GET_CONTENT).apply {
                                                addCategory(Intent.CATEGORY_OPENABLE)
                                                type = "*/*"
                                            }
                                        }
                                        return try {
                                            fileChooserLauncher.launch(intent)
                                            true
                                        } catch (_: Exception) {
                                            pendingFileCallback = null
                                            filePathCallback.onReceiveValue(null)
                                            blockedNotice = "No file picker available on this device."
                                            false
                                        }
                                    }

                                    override fun onPermissionRequest(request: PermissionRequest) {
                                        val originUrl = request.origin?.toString() ?: ""
                                        if (!TlsPinVerifier.isSameOriginUrl(originUrl, config.serverUrl)) {
                                            request.deny()
                                            return
                                        }
                                        val wantsAudio = request.resources.contains(PermissionRequest.RESOURCE_AUDIO_CAPTURE)
                                        if (!wantsAudio) {
                                            request.deny()
                                            return
                                        }
                                        val hasMic = ContextCompat.checkSelfPermission(
                                            ctx,
                                            Manifest.permission.RECORD_AUDIO,
                                        ) == PackageManager.PERMISSION_GRANTED
                                        if (hasMic) {
                                            request.grant(arrayOf(PermissionRequest.RESOURCE_AUDIO_CAPTURE))
                                        } else {
                                            pendingAudioPermissionRequest?.deny()
                                            pendingAudioPermissionRequest = request
                                            recordAudioPermissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
                                        }
                                    }

                                    override fun onPermissionRequestCanceled(request: PermissionRequest) {
                                        if (pendingAudioPermissionRequest == request) {
                                            pendingAudioPermissionRequest = null
                                        }
                                    }
                                }

                                webViewClient = object : WebViewClient() {
                                    override fun onPageStarted(
                                        view: WebView,
                                        url: String?,
                                        favicon: android.graphics.Bitmap?,
                                    ) {
                                        webLoadError = null
                                    }

                                    override fun onPageFinished(view: WebView, url: String?) {
                                        initialPageLoaded = true
                                    }

                                    override fun shouldOverrideUrlLoading(
                                        view: WebView,
                                        request: WebResourceRequest,
                                    ): Boolean {
                                        val url = request.url.toString()
                                        if (url == "about:blank" && !request.isForMainFrame) {
                                            return false
                                        }
                                        if (TlsPinVerifier.isSameOriginUrl(url, config.serverUrl)) {
                                            return false
                                        }
                                        blockedNotice = "Blocked external navigation: ${request.url.host ?: url}"
                                        return true
                                    }

                                    override fun onReceivedError(
                                        view: WebView,
                                        request: WebResourceRequest,
                                        error: WebResourceError,
                                    ) {
                                        if (request.isForMainFrame) {
                                            initialPageLoaded = true
                                            webLoadError = "Page load failed (${error.errorCode}): ${error.description}"
                                        }
                                    }

                                    override fun onReceivedHttpError(
                                        view: WebView,
                                        request: WebResourceRequest,
                                        errorResponse: WebResourceResponse,
                                    ) {
                                        if (request.isForMainFrame && errorResponse.statusCode >= 400) {
                                            initialPageLoaded = true
                                            webLoadError = "Server returned HTTP ${errorResponse.statusCode}"
                                        }
                                    }

                                    override fun onReceivedSslError(
                                        view: WebView,
                                        handler: SslErrorHandler,
                                        error: SslError,
                                    ) {
                                        handler.cancel()
                                        initialPageLoaded = true
                                        checkOutcome = PinVerifyOutcome.PinMismatch(
                                            "WebView SSL handshake rejected (code ${error.primaryError}).",
                                        )
                                    }

                                    override fun onRenderProcessGone(
                                        view: WebView,
                                        detail: RenderProcessGoneDetail,
                                    ): Boolean {
                                        initialPageLoaded = true
                                        webLoadError = "Web renderer stopped (crashed=${detail.didCrash()}). Tap Reload."
                                        return true
                                    }
                                }

                                setDownloadListener { url, _, _, _, _ ->
                                    blockedNotice = if (url.startsWith("blob:") || url.startsWith("data:")) {
                                        "Browser file export (${url.substringBefore(':')}) is unsupported in pinned WebView; open in browser to save files."
                                    } else {
                                        "Blocked download outside WebView."
                                    }
                                }

                                val initialReq = pendingShortcut
                                val initialSafeAction = ShortcutActions.sanitizeAction(initialReq?.action)
                                val initialUrl = if (initialReq != null && initialSafeAction != null) {
                                    loadedInitialShortcutNonce = initialReq.nonce
                                    "${config.serverUrl}/?action=$initialSafeAction"
                                } else {
                                    config.serverUrl
                                }
                                loadUrl(initialUrl)
                                webViewRef = this
                            }
                        },
                    )

                    if (!initialPageLoaded && webLoadError == null) {
                        val pct = pageProgress.coerceAtLeast(5)
                        WorkspaceLoader(
                            label = "Loading workspace... ($pct%)",
                            modifier = Modifier.fillMaxSize().then(swipeToSettingsModifier),
                        )
                    }

                    if (webLoadError != null) {
                        Column(
                            modifier = Modifier
                                .fillMaxSize()
                                .background(Color(0xFF1D211F))
                                .then(swipeToSettingsModifier)
                                .padding(24.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            Text(
                                text = "Unable to Load Workspace",
                                color = Color(0xFFDC8A82),
                                style = MaterialTheme.typography.titleMedium,
                            )
                            Text(
                                text = webLoadError!!,
                                color = Color(0xFFA3ABA4),
                                style = MaterialTheme.typography.bodySmall,
                            )
                            Button(
                                onClick = {
                                    webLoadError = null
                                    initialPageLoaded = false
                                    pageProgress = 10
                                    webViewRef?.loadUrl(config.serverUrl)
                                },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = Color(0xFF84AC97),
                                    contentColor = Color(0xFF16201B),
                                ),
                            ) {
                                Text("Reload Page")
                            }
                        }
                    }
                }
            }

            val overlayRunning by BubbleOverlayService.isRunningFlow.collectAsState()
            if (!overlayRunning && config.inAppBubbleBarEnabled && checkOutcome is PinVerifyOutcome.Verified && initialPageLoaded) {
                InAppQuickBubbleOverlay(
                    config = config,
                    onJumpToItem = { itemId ->
                        val quoted = JSONObject.quote(itemId)
                        webViewRef?.evaluateJavascript(
                            "(function(){if(typeof window.notecraftOpenItem==='function'){window.notecraftOpenItem($quoted);}})();",
                            null,
                        )
                    },
                    onOpenOverApps = { activeItemId ->
                        BubbleContextStore.overlayDismissedByUser = false
                        if (!config.floatingBubblesEnabled) {
                            onUpdateConfig(config.copy(floatingBubblesEnabled = true))
                        }
                        if (Settings.canDrawOverlays(context)) {
                            BubbleOverlayService.expandOverApps(context, activeItemId)
                        } else {
                            val intent = Intent(
                                Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                                Uri.parse("package:${context.packageName}"),
                            )
                            runCatching { context.startActivity(intent) }
                        }
                    },
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }
        }

        if (updateInfo != null) {
            val info = updateInfo!!
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color(0xC20E1210))
                    .windowInsetsPadding(WindowInsets.safeDrawing)
                    .padding(20.dp),
                contentAlignment = Alignment.Center,
            ) {
                Column(
                    modifier = Modifier
                        .widthIn(max = 420.dp)
                        .fillMaxWidth()
                        .background(Color(0xFF242926), RoundedCornerShape(14.dp))
                        .border(1.dp, Color(0xFF84AC97), RoundedCornerShape(14.dp))
                        .padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Image(
                            painter = painterResource(R.drawable.ic_notecraft_logo),
                            contentDescription = "NoteCraft",
                            modifier = Modifier.size(30.dp),
                        )
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Update Available: v${info.latestVersionName}",
                                color = Color(0xFFE8E6DF),
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Text(
                                text = "Installed v${BuildConfig.VERSION_NAME} • Verified OTA via pinned TLS",
                                color = Color(0xFFA3ABA4),
                                style = MaterialTheme.typography.bodySmall,
                            )
                        }
                    }

                    if (info.releaseNotes.isNotBlank()) {
                        Text(
                            text = info.releaseNotes,
                            color = Color(0xFFA3ABA4),
                            style = MaterialTheme.typography.bodySmall,
                            maxLines = 4,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }

                    if (updating) {
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            if (updatePhase == "downloading" && downloadTotalBytes > 0L) {
                                val fraction = (downloadBytes.toFloat() / downloadTotalBytes.toFloat()).coerceIn(0f, 1f)
                                val pct = (fraction * 100f).toInt()
                                LinearProgressIndicator(
                                    progress = { fraction },
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(8.dp)
                                        .clip(RoundedCornerShape(4.dp)),
                                    color = Color(0xFF84AC97),
                                    trackColor = Color(0xFF2D3330),
                                )
                                Text(
                                    text = "Downloading APK: ${formatMb(downloadBytes)} / ${formatMb(downloadTotalBytes)} ($pct%)",
                                    color = Color(0xFF84AC97),
                                    fontFamily = FontFamily.Monospace,
                                    style = MaterialTheme.typography.bodySmall,
                                )
                            } else {
                                LinearProgressIndicator(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(8.dp)
                                        .clip(RoundedCornerShape(4.dp)),
                                    color = Color(0xFF84AC97),
                                    trackColor = Color(0xFF2D3330),
                                )
                                val statusText = if (updatePhase == "verifying") {
                                    "Verifying SHA-256 digest & signing certificate..."
                                } else {
                                    "Downloading APK... ${formatMb(downloadBytes)}"
                                }
                                Text(
                                    text = statusText,
                                    color = Color(0xFF84AC97),
                                    fontFamily = FontFamily.Monospace,
                                    style = MaterialTheme.typography.bodySmall,
                                )
                            }
                        }
                    }

                    if (updateError != null) {
                        Text(
                            text = updateError!!,
                            color = Color(0xFFDC8A82),
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Button(
                            enabled = !updating,
                            onClick = {
                                updating = true
                                updateError = null
                                downloadBytes = 0L
                                downloadTotalBytes = -1L
                                updatePhase = "downloading"
                                scope.launch {
                                    try {
                                        val apk = withContext(Dispatchers.IO) {
                                            AppUpdater.downloadAndVerifyApk(
                                                context,
                                                config.serverUrl,
                                                config.spkiPin,
                                                info,
                                                onProgress = { dl, total, phase ->
                                                    scope.launch {
                                                        downloadBytes = dl
                                                        downloadTotalBytes = total
                                                        updatePhase = phase
                                                    }
                                                },
                                            )
                                        }
                                        AppUpdater.installApk(context, apk)
                                    } catch (e: Exception) {
                                        updateError = e.message ?: "Update failed"
                                    } finally {
                                        updating = false
                                    }
                                }
                            },
                            colors = ButtonDefaults.buttonColors(
                                containerColor = Color(0xFF84AC97),
                                contentColor = Color(0xFF16201B),
                            ),
                            modifier = Modifier.weight(1f),
                        ) {
                            Text(if (updating) "Updating..." else "Download & Install")
                        }
                        if (!info.mandatory && !updating) {
                            OutlinedButton(
                                onClick = {
                                    dismissedVersionCode = info.latestVersionCode
                                    updateInfo = null
                                },
                            ) {
                                Text("Later", color = Color(0xFFE8E6DF))
                            }
                        }
                    }
                }
            }
        }
    }
}

@Suppress("unused")
private class NoteCraftAndroidBridge(
    private val webView: WebView,
    private val expectedOrigin: String,
    private val canLockProvider: () -> Boolean,
    private val onOpenSettings: () -> Unit,
    private val onLockApp: () -> Unit,
    private val onReloadPage: () -> Unit,
    private val onSyncBubbleContext: (String) -> Unit,
    private val onPopOutBubble: (String) -> Unit,
) {
    private inline fun runOnTrustedUiThread(crossinline action: () -> Unit) {
        webView.post {
            val current = webView.url
            if (current == null || TlsPinVerifier.isSameOriginUrl(current, expectedOrigin)) {
                action()
            }
        }
    }

    @JavascriptInterface
    fun openAppSettings() = runOnTrustedUiThread { onOpenSettings() }

    @JavascriptInterface
    fun lockApp() = runOnTrustedUiThread { onLockApp() }

    @JavascriptInterface
    fun reloadPage() = runOnTrustedUiThread { onReloadPage() }

    @JavascriptInterface
    fun canLock(): Boolean = canLockProvider()

    @JavascriptInterface
    fun syncBubbleContext(rawJson: String) = runOnTrustedUiThread {
        onSyncBubbleContext(rawJson)
    }

    @JavascriptInterface
    fun popOutBubble(itemId: String) = runOnTrustedUiThread {
        onPopOutBubble(itemId)
    }
}

@Composable
private fun InAppQuickBubbleOverlay(
    config: VaultConfig,
    onJumpToItem: (String) -> Unit,
    onOpenOverApps: (String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()
    val bridgeCtx by BubbleContextStore.context.collectAsState()
    val expandReq by BubbleContextStore.inAppExpandRequest.collectAsState()
    var dismissedInApp by remember { mutableStateOf(false) }
    var expanded by remember { mutableStateOf(false) }
    var offsetX by remember { mutableFloatStateOf(0f) }
    var offsetY by remember { mutableFloatStateOf(0f) }
    var isDragging by remember { mutableStateOf(false) }
    var containerW by remember { mutableIntStateOf(0) }
    var containerH by remember { mutableIntStateOf(0) }
    var insideCloseZone by remember { mutableStateOf(false) }
    var snap by remember { mutableStateOf<BubbleSnapshot?>(null) }
    var selectedId by remember { mutableStateOf<String?>(null) }
    var editorText by remember { mutableStateOf("") }
    var isDirty by remember { mutableStateOf(false) }
    var statusLabel by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }

    fun reloadFromServer() {
        val cookieHeader = CookieManager.getInstance().getCookie(config.serverUrl).orEmpty()
        if (cookieHeader.isBlank()) return
        scope.launch {
            busy = true
            try {
                val res = withContext(Dispatchers.IO) {
                    BubbleApiClient.fetchSnapshot(
                        config = config,
                        cookieHeader = cookieHeader,
                        preferredWsId = bridgeCtx.workspaceId,
                        openedIds = bridgeCtx.openedNoteIds,
                        activeNoteId = selectedId ?: bridgeCtx.activeNoteId,
                    )
                }
                if (res.status == BubbleAuthStatus.OK) {
                    snap = res.snapshot
                    BubbleContextStore.updateSnapshot(res.snapshot)
                    val target = res.snapshot?.notes?.firstOrNull { it.id == selectedId }
                        ?: res.snapshot?.notes?.firstOrNull()
                    if (target != null && !isDirty) {
                        selectedId = target.id
                        editorText = target.plainText
                    }
                    statusLabel = null
                } else {
                    statusLabel = "Sign in to sync bubbles"
                }
            } catch (e: Exception) {
                statusLabel = e.message ?: "Bubble sync failed"
            } finally {
                busy = false
            }
        }
    }

    LaunchedEffect(expandReq) {
        val req = expandReq ?: return@LaunchedEffect
        dismissedInApp = false
        expanded = true
        if (req.first.isNotEmpty()) {
            selectedId = req.first
        }
        isDirty = false
        BubbleContextStore.clearInAppExpandRequest()
        reloadFromServer()
    }

    LaunchedEffect(expanded, bridgeCtx.openedNoteIds, bridgeCtx.workspaceId) {
        if (expanded) {
            reloadFromServer()
        }
    }

    if (dismissedInApp) return

    Box(
        modifier = modifier.onSizeChanged { sz ->
            containerW = sz.width
            containerH = sz.height
        },
    ) {
        if (!expanded) {
            val activeNote = snap?.notes?.firstOrNull { it.id == (selectedId ?: bridgeCtx.activeNoteId) }
            val mono = activeNote?.let { BubbleDocCodec.monogram(it.title) } ?: "N"
            val count = bridgeCtx.openedNoteIds.size.coerceAtLeast(snap?.notes?.size ?: 0)
            val bubbleSizePx = with(density) { 58.dp.toPx() }
            val dropTargetCenterYOffset = with(density) { 64.dp.toPx() }
            val dropRadiusPx = with(density) { 72.dp.toPx() }

            if (isDragging) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .padding(bottom = 26.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(58.dp)
                                .graphicsLayer {
                                    scaleX = if (insideCloseZone) 1.15f else 1f
                                    scaleY = if (insideCloseZone) 1.15f else 1f
                                }
                                .clip(CircleShape)
                                .background(if (insideCloseZone) Color(0xFFDC8A82) else Color(0xFF352322))
                                .border(
                                    2.dp,
                                    if (insideCloseZone) Color(0xFFE8E6DF) else Color(0xFFDC8A82),
                                    CircleShape,
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = "✕",
                                color = if (insideCloseZone) Color(0xFF16201B) else Color(0xFFDC8A82),
                                fontSize = 20.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                        Text(
                            text = if (insideCloseZone) "Release to close" else "Drop to close",
                            color = if (insideCloseZone) Color(0xFFDC8A82) else Color(0xFFE8E6DF),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier
                                .background(Color(0xE61D211F), RoundedCornerShape(8.dp))
                                .border(
                                    1.dp,
                                    if (insideCloseZone) Color(0xFFDC8A82) else Color(0xFF38403C),
                                    RoundedCornerShape(8.dp),
                                )
                                .padding(horizontal = 8.dp, vertical = 2.dp),
                        )
                    }
                }
            }

            Box(
                modifier = Modifier
                    .align(Alignment.CenterEnd)
                    .offset { IntOffset(offsetX.roundToInt(), offsetY.roundToInt()) }
                    .padding(end = 6.dp)
                    .size(58.dp)
                    .pointerInput(containerW, containerH) {
                        detectDragGestures(
                            onDragStart = {
                                isDragging = true
                                insideCloseZone = false
                            },
                            onDrag = { change, dragAmount ->
                                change.consume()
                                val maxLeft = -(containerW - bubbleSizePx).coerceAtLeast(0f)
                                val halfH = ((containerH - bubbleSizePx) / 2f).coerceAtLeast(100f)
                                offsetX = (offsetX + dragAmount.x).coerceIn(maxLeft, 0f)
                                offsetY = (offsetY + dragAmount.y).coerceIn(-halfH, halfH)
                                if (containerW > 0 && containerH > 0) {
                                    val bx = containerW - bubbleSizePx / 2f + offsetX
                                    val by = containerH / 2f + offsetY
                                    val tx = containerW / 2f
                                    val ty = containerH - dropTargetCenterYOffset
                                    insideCloseZone = hypot((bx - tx).toDouble(), (by - ty).toDouble()) <= dropRadiusPx
                                }
                            },
                            onDragEnd = {
                                val shouldClose = insideCloseZone
                                isDragging = false
                                insideCloseZone = false
                                if (shouldClose) {
                                    dismissedInApp = true
                                } else {
                                    offsetX = 0f
                                }
                            },
                            onDragCancel = {
                                isDragging = false
                                insideCloseZone = false
                                offsetX = 0f
                            },
                        )
                    }
                    .clickable { expanded = true },
            ) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(end = 2.dp, bottom = 2.dp)
                        .size(46.dp)
                        .shadow(8.dp, CircleShape)
                        .clip(CircleShape)
                        .background(Color(0xFF242926))
                        .border(1.5.dp, Color(0xFF84AC97), CircleShape),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = mono,
                        color = Color(0xFF84AC97),
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
                Box(
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .size(18.dp)
                        .clip(CircleShape)
                        .background(Color(0xFF352322))
                        .border(1.dp, Color(0xFFDC8A82), CircleShape)
                        .clickable { dismissedInApp = true },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "✕",
                        color = Color(0xFFDC8A82),
                        fontSize = 9.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
                if (count > 0) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .size(18.dp)
                            .clip(CircleShape)
                            .background(Color(0xFF84AC97))
                            .border(1.dp, Color(0xFF1D211F), CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = if (count > 9) "9+" else count.toString(),
                            color = Color(0xFF16201B),
                            fontSize = 9.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                }
            }
        }

        AnimatedVisibility(
            visible = expanded,
            enter = fadeIn() + scaleIn(initialScale = 0.92f),
            exit = fadeOut() + scaleOut(targetScale = 0.92f),
            modifier = Modifier
                .align(Alignment.CenterEnd)
                .padding(horizontal = 12.dp, vertical = 16.dp),
        ) {
            val activeNote: BubbleNoteItem? = snap?.notes?.firstOrNull { it.id == selectedId }
                ?: snap?.notes?.firstOrNull()
            val activeWsId = bridgeCtx.workspaceId ?: snap?.activeWorkspaceId
            val activeWsTitle = snap?.workspaces?.firstOrNull { it.id == activeWsId }?.title
                ?: bridgeCtx.workspaceTitle
                ?: "Workspace"

            Column(
                modifier = Modifier
                    .widthIn(max = 340.dp)
                    .fillMaxWidth()
                    .shadow(14.dp, RoundedCornerShape(16.dp))
                    .clip(RoundedCornerShape(16.dp))
                    .background(Color(0xFF1D211F))
                    .border(1.dp, Color(0xFF84AC97), RoundedCornerShape(16.dp))
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Sticky & Note Bubbles",
                            color = Color(0xFFE8E6DF),
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = activeWsTitle,
                            color = Color(0xFF84AC97),
                            style = MaterialTheme.typography.labelSmall,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        TextButton(
                            enabled = !busy && activeWsId != null,
                            onClick = {
                                val wsId = activeWsId ?: return@TextButton
                                val cookie = CookieManager.getInstance().getCookie(config.serverUrl).orEmpty()
                                scope.launch {
                                    busy = true
                                    try {
                                        val created = withContext(Dispatchers.IO) {
                                            BubbleApiClient.createStickyInWorkspace(
                                                config,
                                                cookie,
                                                wsId,
                                                "Quick Sticky",
                                                "",
                                            )
                                        }
                                        selectedId = created.id
                                        isDirty = false
                                        editorText = ""
                                        BubbleContextStore.recordOpenedNote(created.id)
                                        reloadFromServer()
                                    } catch (e: Exception) {
                                        statusLabel = e.message ?: "Create failed"
                                    } finally {
                                        busy = false
                                    }
                                }
                            },
                        ) {
                            Text("+ Sticky", color = Color(0xFF84AC97), fontSize = 12.sp)
                        }
                        TextButton(onClick = { expanded = false }) {
                            Text("●", color = Color(0xFFA3ABA4), fontSize = 14.sp)
                        }
                        TextButton(onClick = {
                            expanded = false
                            dismissedInApp = true
                        }) {
                            Text("✕", color = Color(0xFFDC8A82), fontSize = 14.sp)
                        }
                    }
                }

                if (!Settings.canDrawOverlays(context)) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(Color(0xFF242926))
                            .border(1.dp, Color(0xFF38403C), RoundedCornerShape(10.dp))
                            .clickable { onOpenOverApps(activeNote?.id) }
                            .padding(horizontal = 10.dp, vertical = 7.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Keep bubble over apps when minimized",
                            color = Color(0xFFA3ABA4),
                            fontSize = 11.sp,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            text = "Enable",
                            color = Color(0xFF84AC97),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                }

                val noteList = snap?.notes.orEmpty()
                if (noteList.isEmpty()) {
                    Text(
                        text = statusLabel ?: if (busy) "Loading notes..." else "Open a note or tap + Sticky",
                        color = Color(0xFFA3ABA4),
                        style = MaterialTheme.typography.bodySmall,
                    )
                } else {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        noteList.forEach { item ->
                            val isSel = item.id == activeNote?.id
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(if (isSel) Color(0xFF84AC97) else Color(0xFF2D3330))
                                    .border(
                                        1.dp,
                                        if (isSel) Color(0xFF84AC97) else Color(0xFF38403C),
                                        RoundedCornerShape(14.dp),
                                    )
                                    .clickable {
                                        selectedId = item.id
                                        isDirty = false
                                        editorText = item.plainText
                                    }
                                    .padding(horizontal = 10.dp, vertical = 6.dp),
                            ) {
                                val prefix = if (item.isSticky) "● " else ""
                                Text(
                                    text = "$prefix${item.title.take(18)}",
                                    color = if (isSel) Color(0xFF16201B) else Color(0xFFE8E6DF),
                                    fontSize = 11.sp,
                                    fontWeight = FontWeight.Medium,
                                    maxLines = 1,
                                )
                            }
                        }
                    }
                }

                if (activeNote != null) {
                    Text(
                        text = "${activeNote.title} · ${activeNote.workspaceTitle}",
                        color = Color(0xFFE8E6DF),
                        style = MaterialTheme.typography.bodySmall,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    OutlinedTextField(
                        value = editorText,
                        onValueChange = {
                            editorText = it
                            isDirty = true
                        },
                        enabled = !activeNote.richReadOnly && !busy,
                        minLines = 3,
                        maxLines = 6,
                        placeholder = {
                            Text(
                                if (activeNote.richReadOnly) {
                                    "Rich blocks inside — tap Open Note"
                                } else {
                                    "Quick sticky text..."
                                },
                                color = Color(0xFFA3ABA4),
                                fontSize = 12.sp,
                            )
                        },
                        colors = OutlinedTextFieldDefaults.colors(
                            focusedTextColor = Color(0xFFE8E6DF),
                            unfocusedTextColor = Color(0xFFE8E6DF),
                            focusedContainerColor = Color(0xFF191D1B),
                            unfocusedContainerColor = Color(0xFF191D1B),
                            focusedBorderColor = Color(0xFF84AC97),
                            unfocusedBorderColor = Color(0xFF38403C),
                            cursorColor = Color(0xFF84AC97),
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                if (statusLabel != null) {
                    Text(
                        text = statusLabel!!,
                        color = Color(0xFF84AC97),
                        style = MaterialTheme.typography.labelSmall,
                    )
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    if (activeNote != null && !activeNote.richReadOnly) {
                        Button(
                            enabled = !busy,
                            onClick = {
                                val cookie = CookieManager.getInstance().getCookie(config.serverUrl).orEmpty()
                                scope.launch {
                                    busy = true
                                    try {
                                        withContext(Dispatchers.IO) {
                                            BubbleApiClient.savePlainNote(config, cookie, activeNote, editorText)
                                        }
                                        isDirty = false
                                        statusLabel = "Saved"
                                        reloadFromServer()
                                    } catch (e: Exception) {
                                        statusLabel = e.message ?: "Save failed"
                                    } finally {
                                        busy = false
                                    }
                                }
                            },
                            colors = ButtonDefaults.buttonColors(
                                containerColor = Color(0xFF84AC97),
                                contentColor = Color(0xFF16201B),
                            ),
                            modifier = Modifier.weight(1f),
                        ) {
                            Text("Save", fontSize = 12.sp)
                        }
                    }
                    if (activeNote != null) {
                        OutlinedButton(
                            onClick = {
                                expanded = false
                                onJumpToItem(activeNote.id)
                            },
                        ) {
                            Text("Open", color = Color(0xFFE8E6DF), fontSize = 12.sp)
                        }
                    }
                    OutlinedButton(
                        onClick = { onOpenOverApps(activeNote?.id) },
                    ) {
                        Text(
                            if (Settings.canDrawOverlays(context)) "Float" else "Overlay",
                            color = Color(0xFF84AC97),
                            fontSize = 12.sp,
                        )
                    }
                }
            }
        }
    }
}

private fun formatMb(bytes: Long): String =
    String.format(Locale.US, "%.2f MB", bytes.coerceAtLeast(0L) / (1024.0 * 1024.0))

@Composable
private fun WorkspaceLoader(
    label: String,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .background(Color(0xFF1D211F))
            .padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Image(
            painter = painterResource(R.drawable.ic_notecraft_logo),
            contentDescription = "NoteCraft",
            modifier = Modifier.size(52.dp),
        )
        CircularProgressIndicator(
            color = Color(0xFF84AC97),
            trackColor = Color(0xFF2D3330),
            strokeWidth = 3.dp,
            modifier = Modifier.size(30.dp),
        )
        Text(
            text = label,
            color = Color(0xFFA3ABA4),
            style = MaterialTheme.typography.bodyMedium,
        )
    }
}
