package com.notecraft.app.ui

import android.app.StatusBarManager
import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon as AndroidIcon
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.LifecycleOwner
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.notecraft.app.BuildConfig
import com.notecraft.app.R
import com.notecraft.app.security.LockMode
import com.notecraft.app.security.LockPolicy
import com.notecraft.app.security.ServerProbeResult
import com.notecraft.app.security.TlsPinVerifier
import com.notecraft.app.security.VaultConfig
import com.notecraft.app.shortcuts.DailyNoteTileService
import com.notecraft.app.shortcuts.QuickNoteTileService
import com.notecraft.app.shortcuts.SearchNoteTileService
import com.notecraft.app.update.AppUpdater
import com.notecraft.app.widgets.BoundWidgetSummary
import com.notecraft.app.widgets.NoteCraftMiniWidgetProvider
import com.notecraft.app.widgets.NoteCraftQuickBarWidgetProvider
import com.notecraft.app.widgets.NoteCraftSingleActionWidgetProvider
import com.notecraft.app.widgets.WidgetActionCatalog
import com.notecraft.app.widgets.WidgetConfigStore
import com.notecraft.app.widgets.WidgetCustomizerEditor
import com.notecraft.app.widgets.WidgetKind
import com.notecraft.app.widgets.WidgetUpdater
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private val SlateBg = Color(0xFF1D211F)
private val SlateSurface = Color(0xFF242926)
private val SlateSurface2 = Color(0xFF2D3330)
private val SlateInputBg = Color(0xFF191D1B)
private val SlateBorder = Color(0xFF38403C)
private val AlabasterText = Color(0xFFE8E6DF)
private val MutedText = Color(0xFFA3ABA4)
private val SageAccent = Color(0xFF84AC97)
private val SageContrast = Color(0xFF16201B)
private val CoralDanger = Color(0xFFDC8A82)

private fun requestPinAppWidget(context: Context, cls: Class<*>, label: String): String {
    val manager = AppWidgetManager.getInstance(context)
    if (!manager.isRequestPinAppWidgetSupported) {
        return "Home screen pinning is unavailable on this launcher; add \"$label\" from your launcher's Widgets menu."
    }
    val ok = manager.requestPinAppWidget(ComponentName(context, cls), null, null)
    return if (ok) {
        "Requested launcher to pin \"$label\" widget."
    } else {
        "Add \"$label\" from your home screen Widgets picker."
    }
}

private fun requestAddQsTile(
    context: Context,
    serviceCls: Class<*>,
    label: String,
    iconRes: Int,
    onResult: (String) -> Unit,
) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
        onResult("Pull down Quick Settings -> Edit -> drag \"$label\" into active tiles.")
        return
    }
    val sbm = context.getSystemService(StatusBarManager::class.java)
    if (sbm == null) {
        onResult("StatusBarManager unavailable; drag \"$label\" from Quick Settings Edit.")
        return
    }
    sbm.requestAddTileService(
        ComponentName(context, serviceCls),
        label,
        AndroidIcon.createWithResource(context, iconRes),
        ContextCompat.getMainExecutor(context),
    ) { resultCode ->
        val msg = when (resultCode) {
            StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_ADDED -> "Added \"$label\" Quick Settings tile."
            StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_ALREADY_ADDED -> "\"$label\" Quick Settings tile is already added."
            else -> "Tile request dismissed or unavailable; you can add \"$label\" from Quick Settings Edit."
        }
        onResult(msg)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SetupScreen(
    initialConfig: VaultConfig?,
    tamperWarning: String?,
    onSave: (VaultConfig) -> Unit,
    onCancel: (() -> Unit)? = null,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val isSettingsMode = initialConfig != null
    var editingWidget by remember { mutableStateOf<BoundWidgetSummary?>(null) }
    var widgetRefreshKey by remember { mutableIntStateOf(0) }
    BackHandler(enabled = onCancel != null && editingWidget == null) {
        onCancel?.invoke()
    }
    var urlInput by remember { mutableStateOf(initialConfig?.serverUrl ?: "https://") }
    var requireBiometric by remember { mutableStateOf(initialConfig?.requireBiometric ?: true) }
    var flagSecure by remember { mutableStateOf(initialConfig?.flagSecure ?: true) }
    var lockMode by remember { mutableStateOf(initialConfig?.lockMode ?: LockMode.IMMEDIATE) }
    var timeoutText by remember {
        mutableStateOf((initialConfig?.lockTimeoutMinutes ?: 5).toString())
    }
    var inAppBubbleBarEnabled by remember {
        mutableStateOf(initialConfig?.inAppBubbleBarEnabled ?: true)
    }
    var floatingBubblesEnabled by remember {
        mutableStateOf(initialConfig?.floatingBubblesEnabled ?: true)
    }
    var hasOverlayPermission by remember { mutableStateOf(Settings.canDrawOverlays(context)) }
    var probing by remember { mutableStateOf(false) }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var shortcutStatus by remember { mutableStateOf<String?>(null) }
    var checkingUpdate by remember { mutableStateOf(false) }
    var updateStatusText by remember { mutableStateOf<String?>(null) }
    val widgetStore = remember(context) { WidgetConfigStore(context) }
    val activeWidgets = remember(widgetRefreshKey) { widgetStore.listActiveWidgets() }
    val fieldColors = OutlinedTextFieldDefaults.colors(
        focusedTextColor = AlabasterText,
        unfocusedTextColor = AlabasterText,
        focusedContainerColor = SlateInputBg,
        unfocusedContainerColor = SlateInputBg,
        focusedBorderColor = SageAccent,
        unfocusedBorderColor = SlateBorder,
        focusedLabelColor = SageAccent,
        unfocusedLabelColor = MutedText,
        cursorColor = SageAccent,
    )
    val switchColors = SwitchDefaults.colors(
        checkedThumbColor = SageContrast,
        checkedTrackColor = SageAccent,
        uncheckedThumbColor = MutedText,
        uncheckedTrackColor = SlateSurface2,
        uncheckedBorderColor = SlateBorder,
    )
    val lifecycleOwner = context as? LifecycleOwner
    DisposableEffect(lifecycleOwner) {
        if (lifecycleOwner == null) return@DisposableEffect onDispose {}
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                widgetRefreshKey += 1
                hasOverlayPermission = Settings.canDrawOverlays(context)
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose {
            lifecycleOwner.lifecycle.removeObserver(observer)
        }
    }
    var probeResult by remember {
        mutableStateOf(
            initialConfig?.let {
                ServerProbeResult(it.serverUrl, it.spkiPin, healthy = true)
            },
        )
    }

    val serverCard: @Composable () -> Unit = {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(SlateSurface, RoundedCornerShape(10.dp))
                .border(1.dp, SlateBorder, RoundedCornerShape(10.dp))
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = "Server Connection & TLS Certificate Pin",
                color = AlabasterText,
                fontWeight = FontWeight.SemiBold,
            )
            OutlinedTextField(
                value = urlInput,
                onValueChange = {
                    urlInput = it
                    probeResult = null
                    errorMsg = null
                },
                label = { Text("Server HTTPS URL") },
                placeholder = { Text("https://notes.example.com") },
                singleLine = true,
                colors = fieldColors,
                modifier = Modifier.fillMaxWidth(),
            )

            Button(
                onClick = {
                    probing = true
                    errorMsg = null
                    scope.launch {
                        try {
                            val result = withContext(Dispatchers.IO) {
                                TlsPinVerifier.probeAndExtractPin(urlInput)
                            }
                            probeResult = result
                            urlInput = result.normalizedUrl
                        } catch (e: Exception) {
                            errorMsg = e.message ?: "TLS verification failed"
                        } finally {
                            probing = false
                        }
                    }
                },
                enabled = !probing,
                colors = ButtonDefaults.buttonColors(
                    containerColor = SageAccent,
                    contentColor = SageContrast,
                ),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(if (probing) "Verifying TLS certificate..." else "Verify HTTPS & Inspect Pin")
            }

            if (errorMsg != null) {
                Text(text = errorMsg!!, color = CoralDanger)
            }

            if (probeResult != null) {
                val res = probeResult!!
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(SlateBg, RoundedCornerShape(8.dp))
                        .border(1.dp, SageAccent, RoundedCornerShape(8.dp))
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = if (res.healthy) "Server Verified (/api/v1/health ok)" else "TLS Verified (unexpected health response)",
                        color = SageAccent,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = "SPKI Pin: ${res.spkiPin}",
                        color = AlabasterText,
                        fontFamily = FontFamily.Monospace,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
        }
    }

    val lockCard: @Composable () -> Unit = {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(SlateSurface, RoundedCornerShape(10.dp))
                .border(1.dp, SlateBorder, RoundedCornerShape(10.dp))
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = "Lock & Device Security",
                color = AlabasterText,
                fontWeight = FontWeight.SemiBold,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Biometric / Device Lock", color = AlabasterText, fontWeight = FontWeight.Medium)
                    Text("Auto-prompt authentication when locked", color = MutedText, style = MaterialTheme.typography.bodySmall)
                }
                Switch(
                    checked = requireBiometric,
                    onCheckedChange = { requireBiometric = it },
                    colors = switchColors,
                )
            }

            if (requireBiometric) {
                Text(
                    text = "Auto-Lock Policy",
                    color = SageAccent,
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.SemiBold,
                )

                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    LockMode.entries.forEach { mode ->
                        val selected = lockMode == mode
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .background(
                                    if (selected) Color(0xFF28332D) else SlateBg,
                                    RoundedCornerShape(8.dp),
                                )
                                .border(
                                    1.dp,
                                    if (selected) SageAccent else SlateBorder,
                                    RoundedCornerShape(8.dp),
                                )
                                .clickable { lockMode = mode }
                                .padding(horizontal = 10.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            RadioButton(
                                selected = selected,
                                onClick = { lockMode = mode },
                                colors = RadioButtonDefaults.colors(
                                    selectedColor = SageAccent,
                                    unselectedColor = MutedText,
                                ),
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(mode.title, color = AlabasterText, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                                Text(mode.description, color = MutedText, style = MaterialTheme.typography.bodySmall)
                            }
                        }
                    }
                }

                if (lockMode == LockMode.AFTER_TIMEOUT) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(SlateBg, RoundedCornerShape(8.dp))
                            .border(1.dp, SlateBorder, RoundedCornerShape(8.dp))
                            .padding(10.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = "Lock delay (minutes after leaving app)",
                            color = AlabasterText,
                            style = MaterialTheme.typography.bodySmall,
                        )
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            listOf(1, 5, 15, 30, 60).forEach { mins ->
                                val active = timeoutText.toIntOrNull() == mins
                                OutlinedButton(
                                    onClick = { timeoutText = mins.toString() },
                                    colors = if (active) {
                                        ButtonDefaults.outlinedButtonColors(
                                            containerColor = SageAccent,
                                            contentColor = SageContrast,
                                        )
                                    } else {
                                        ButtonDefaults.outlinedButtonColors(contentColor = AlabasterText)
                                    },
                                ) {
                                    Text("${mins}m")
                                }
                            }
                        }
                        OutlinedTextField(
                            value = timeoutText,
                            onValueChange = { raw ->
                                timeoutText = raw.filter { it.isDigit() }.take(4)
                            },
                            label = { Text("Custom minutes (1 - 1440)") },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            colors = fieldColors,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Block Screenshots (FLAG_SECURE)", color = AlabasterText, fontWeight = FontWeight.Medium)
                    Text("Hide screen from recordings & recents preview", color = MutedText, style = MaterialTheme.typography.bodySmall)
                }
                Switch(
                    checked = flagSecure,
                    onCheckedChange = { flagSecure = it },
                    colors = switchColors,
                )
            }
        }
    }

    val openOverlaySettings = {
        val intent = Intent(
            Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
            Uri.parse("package:${context.packageName}"),
        )
        runCatching { context.startActivity(intent) }
        Unit
    }

    val bubblesCard: @Composable () -> Unit = {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(SlateSurface, RoundedCornerShape(10.dp))
                .border(1.dp, SlateBorder, RoundedCornerShape(10.dp))
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = "Floating Note & Sticky Bubbles",
                color = AlabasterText,
                fontWeight = FontWeight.SemiBold,
            )
            Text(
                text = "Keep active sticky notes and opened workspace notes docked on the right side of your screen.",
                color = MutedText,
                style = MaterialTheme.typography.bodySmall,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Right-Edge Bubble (In-App)", color = AlabasterText, fontWeight = FontWeight.Medium)
                    Text("Quick-switch opened notes & stickies inside NoteCraft", color = MutedText, style = MaterialTheme.typography.bodySmall)
                }
                Switch(
                    checked = inAppBubbleBarEnabled,
                    onCheckedChange = { inAppBubbleBarEnabled = it },
                    colors = switchColors,
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Floating Chat Bubble (Over Apps)", color = AlabasterText, fontWeight = FontWeight.Medium)
                    Text("Always-on right-edge bubble over any Android app", color = MutedText, style = MaterialTheme.typography.bodySmall)
                }
                Switch(
                    checked = floatingBubblesEnabled,
                    onCheckedChange = { enabled ->
                        floatingBubblesEnabled = enabled
                        if (enabled && !Settings.canDrawOverlays(context)) {
                            openOverlaySettings()
                        }
                    },
                    colors = switchColors,
                )
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(SlateBg, RoundedCornerShape(8.dp))
                    .border(
                        1.dp,
                        if (hasOverlayPermission) SageAccent else SlateBorder,
                        RoundedCornerShape(8.dp),
                    )
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = if (hasOverlayPermission) {
                        "Display over other apps: Granted"
                    } else {
                        "Display over other apps: Permission required"
                    },
                    color = if (hasOverlayPermission) SageAccent else MutedText,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.weight(1f),
                )
                if (!hasOverlayPermission) {
                    OutlinedButton(onClick = { openOverlaySettings() }) {
                        Text("Grant", color = SageAccent)
                    }
                }
            }
        }
    }

    val shortcutsAndUpdatesCard: @Composable () -> Unit = {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(SlateSurface, RoundedCornerShape(10.dp))
                .border(1.dp, SlateBorder, RoundedCornerShape(10.dp))
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = "Widgets, Quick Tiles & App Updates",
                color = AlabasterText,
                fontWeight = FontWeight.SemiBold,
            )
            Text(
                text = "App version v${BuildConfig.VERSION_NAME} (code ${BuildConfig.VERSION_CODE}). Pin widgets, add status bar tiles, or check for updates.",
                color = MutedText,
                style = MaterialTheme.typography.bodySmall,
            )

            if (probeResult != null) {
                OutlinedButton(
                    enabled = !checkingUpdate,
                    onClick = {
                        val pin = probeResult ?: return@OutlinedButton
                        checkingUpdate = true
                        updateStatusText = null
                        scope.launch {
                            val res = withContext(Dispatchers.IO) {
                                AppUpdater.checkForUpdate(pin.normalizedUrl, pin.spkiPin)
                            }
                            checkingUpdate = false
                            updateStatusText = when {
                                res == null -> "Unable to reach update endpoint on server."
                                res.updateAvailable -> "Update available: v${res.latestVersionName} (close settings to install)."
                                else -> "You are on the latest version (v${BuildConfig.VERSION_NAME})."
                            }
                        }
                    },
                ) {
                    Text(
                        if (checkingUpdate) "Checking for Updates..." else "Check for App Update",
                        color = SageAccent,
                    )
                }
                if (updateStatusText != null) {
                    Text(
                        text = updateStatusText!!,
                        color = SageAccent,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }

            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OutlinedButton(
                    onClick = {
                        shortcutStatus = requestPinAppWidget(
                            context,
                            NoteCraftQuickBarWidgetProvider::class.java,
                            "NoteCraft Workspace Widget",
                        )
                    },
                ) {
                    Text("Pin Workspace Widget (2x2+)", color = SageAccent)
                }
                OutlinedButton(
                    onClick = {
                        shortcutStatus = requestPinAppWidget(
                            context,
                            NoteCraftMiniWidgetProvider::class.java,
                            "NoteCraft 2x2 Tile Widget",
                        )
                    },
                ) {
                    Text("Pin 2x2 Tile Widget", color = SageAccent)
                }
                OutlinedButton(
                    onClick = {
                        shortcutStatus = requestPinAppWidget(
                            context,
                            NoteCraftSingleActionWidgetProvider::class.java,
                            "NoteCraft 1x1 Quick Action",
                        )
                    },
                ) {
                    Text("Pin 1x1 Quick Action", color = SageAccent)
                }
                OutlinedButton(
                    onClick = {
                        editingWidget = BoundWidgetSummary(
                            appWidgetId = AppWidgetManager.INVALID_APPWIDGET_ID,
                            kind = WidgetKind.QUICK_BAR,
                            customization = widgetStore.loadDefault(WidgetKind.QUICK_BAR),
                        )
                    },
                ) {
                    Text("Customize Workspace Layout", color = AlabasterText)
                }
                OutlinedButton(
                    onClick = {
                        editingWidget = BoundWidgetSummary(
                            appWidgetId = AppWidgetManager.INVALID_APPWIDGET_ID,
                            kind = WidgetKind.COMPACT,
                            customization = widgetStore.loadDefault(WidgetKind.COMPACT),
                        )
                    },
                ) {
                    Text("Customize 2x2 Tile Layout", color = AlabasterText)
                }
                OutlinedButton(
                    onClick = {
                        editingWidget = BoundWidgetSummary(
                            appWidgetId = AppWidgetManager.INVALID_APPWIDGET_ID,
                            kind = WidgetKind.SINGLE_ACTION,
                            customization = widgetStore.loadDefault(WidgetKind.SINGLE_ACTION),
                        )
                    },
                ) {
                    Text("Customize 1x1 Action", color = AlabasterText)
                }
                OutlinedButton(
                    onClick = {
                        requestAddQsTile(
                            context,
                            QuickNoteTileService::class.java,
                            "New Note",
                            R.drawable.ic_qs_note,
                        ) { shortcutStatus = it }
                    },
                ) {
                    Text("Add Tile: New Note", color = AlabasterText)
                }
                OutlinedButton(
                    onClick = {
                        requestAddQsTile(
                            context,
                            DailyNoteTileService::class.java,
                            "Daily Note",
                            R.drawable.ic_qs_daily,
                        ) { shortcutStatus = it }
                    },
                ) {
                    Text("Add Tile: Daily Note", color = AlabasterText)
                }
                OutlinedButton(
                    onClick = {
                        requestAddQsTile(
                            context,
                            SearchNoteTileService::class.java,
                            "Search Notes",
                            R.drawable.ic_qs_search,
                        ) { shortcutStatus = it }
                    },
                ) {
                    Text("Add Tile: Search", color = AlabasterText)
                }
            }
            if (activeWidgets.isNotEmpty()) {
                Text(
                    text = "Pinned Home Screen Widgets (${activeWidgets.size})",
                    color = SageAccent,
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = FontWeight.SemiBold,
                )
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    activeWidgets.forEach { bound ->
                        val summaryLabels = bound.customization.actions.joinToString(", ") { act ->
                            WidgetActionCatalog.optionFor(act)?.shortLabel ?: act
                        }
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .background(SlateBg, RoundedCornerShape(8.dp))
                                .border(1.dp, SlateBorder, RoundedCornerShape(8.dp))
                                .padding(horizontal = 10.dp, vertical = 8.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = "${bound.kind.displayName} #${bound.appWidgetId}",
                                    color = AlabasterText,
                                    style = MaterialTheme.typography.bodyMedium,
                                    fontWeight = FontWeight.Medium,
                                )
                                Text(
                                    text = summaryLabels,
                                    color = MutedText,
                                    style = MaterialTheme.typography.bodySmall,
                                )
                            }
                            OutlinedButton(onClick = { editingWidget = bound }) {
                                Text("Customize", color = SageAccent)
                            }
                        }
                    }
                }
            }
            if (shortcutStatus != null) {
                Text(
                    text = shortcutStatus!!,
                    color = SageAccent,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }

    val targetWidget = editingWidget
    if (targetWidget != null) {
        val headerLabel = if (targetWidget.appWidgetId != AppWidgetManager.INVALID_APPWIDGET_ID) {
            "Customize ${targetWidget.kind.displayName} #${targetWidget.appWidgetId}"
        } else {
            "Customize Default ${targetWidget.kind.displayName}"
        }
        WidgetCustomizerEditor(
            titleText = headerLabel,
            kind = targetWidget.kind,
            initial = targetWidget.customization,
            onSave = { updated ->
                if (targetWidget.appWidgetId != AppWidgetManager.INVALID_APPWIDGET_ID) {
                    widgetStore.saveForWidget(targetWidget.appWidgetId, targetWidget.kind, updated)
                    WidgetUpdater.refreshWidget(context, targetWidget.appWidgetId, targetWidget.kind)
                    shortcutStatus = "Updated widget #${targetWidget.appWidgetId}."
                } else {
                    widgetStore.saveDefault(targetWidget.kind, updated)
                    WidgetUpdater.refreshAllWidgets(context)
                    shortcutStatus = "Saved default ${targetWidget.kind.displayName} layout."
                }
                editingWidget = null
                widgetRefreshKey += 1
            },
            onCancel = { editingWidget = null },
        )
        return
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(SlateBg)
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Image(
                painter = painterResource(R.drawable.ic_notecraft_logo),
                contentDescription = "NoteCraft",
                modifier = Modifier.size(36.dp),
            )
            Text(
                text = if (isSettingsMode) "NoteCraft App Settings" else "NoteCraft Secure Shell",
                style = MaterialTheme.typography.headlineSmall,
                color = AlabasterText,
                fontWeight = FontWeight.Bold,
            )
        }
        Text(
            text = if (isSettingsMode) {
                "Configure lock rules, screenshot protection, widgets, Quick Settings tiles, updates, and server TLS pinning."
            } else {
                "Connect to your self-hosted NoteCraft HTTPS server with hardware-backed SPKI certificate pinning."
            },
            color = MutedText,
            style = MaterialTheme.typography.bodyMedium,
        )

        if (tamperWarning != null) {
            Text(
                text = tamperWarning,
                color = CoralDanger,
                modifier = Modifier
                    .fillMaxWidth()
                    .border(1.dp, CoralDanger, RoundedCornerShape(8.dp))
                    .padding(12.dp),
            )
        }

        if (isSettingsMode) {
            bubblesCard()
            lockCard()
            shortcutsAndUpdatesCard()
            serverCard()
        } else {
            serverCard()
            bubblesCard()
            lockCard()
            shortcutsAndUpdatesCard()
        }

        Spacer(modifier = Modifier.height(4.dp))

        Button(
            onClick = {
                val res = probeResult ?: return@Button
                val clampedMins = LockPolicy.clampTimeoutMinutes(timeoutText.toIntOrNull() ?: 5)
                onSave(
                    VaultConfig(
                        serverUrl = res.normalizedUrl,
                        spkiPin = res.spkiPin,
                        requireBiometric = requireBiometric,
                        flagSecure = flagSecure,
                        lockMode = lockMode,
                        lockTimeoutMinutes = clampedMins,
                        floatingBubblesEnabled = floatingBubblesEnabled,
                        inAppBubbleBarEnabled = inAppBubbleBarEnabled,
                        bubbleDockEdge = initialConfig?.bubbleDockEdge ?: "right",
                        bubbleCardWidthDp = initialConfig?.bubbleCardWidthDp ?: 344,
                        bubbleCardHeightDp = initialConfig?.bubbleCardHeightDp ?: 420,
                    ),
                )
            },
            enabled = probeResult != null,
            colors = ButtonDefaults.buttonColors(
                containerColor = SageAccent,
                contentColor = SageContrast,
            ),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text(if (initialConfig == null) "Trust Pin & Open Workspace" else "Save App Settings")
        }

        if (onCancel != null) {
            OutlinedButton(
                onClick = onCancel,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("Back to Workspace", color = AlabasterText)
            }
        }
    }
}
