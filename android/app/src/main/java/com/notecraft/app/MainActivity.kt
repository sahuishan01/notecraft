package com.notecraft.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Bundle
import android.os.SystemClock
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import com.notecraft.app.bubbles.BubbleContextStore
import com.notecraft.app.bubbles.BubbleOverlayService
import com.notecraft.app.security.LockMode
import com.notecraft.app.security.LockPolicy
import com.notecraft.app.security.LockSessionState
import com.notecraft.app.security.SecureVault
import com.notecraft.app.security.SecurityGuard
import com.notecraft.app.security.VaultConfig
import com.notecraft.app.shortcuts.ShortcutActions
import com.notecraft.app.shortcuts.ShortcutLaunchRequest
import com.notecraft.app.ui.LockedWebView
import com.notecraft.app.ui.SetupScreen
import com.notecraft.app.widgets.WidgetUpdater

class MainActivity : FragmentActivity() {
    private lateinit var vault: SecureVault
    private var config by mutableStateOf<VaultConfig?>(null)
    private var unlocked by mutableStateOf(false)
    private var editingSettings by mutableStateOf(false)
    private var authError by mutableStateOf<String?>(null)
    private var tamperWarning by mutableStateOf<String?>(null)
    private var pendingShortcutRequest by mutableStateOf<ShortcutLaunchRequest?>(null)
    private var pendingOpenItemId by mutableStateOf<String?>(null)
    private var shortcutNonceCounter = 0L
    private var settingsReturnNonce by mutableIntStateOf(0)

    private var sameProcessUnlocked = false
    private var biometricInFlight = false
    private var promptDismissedByUser = false
    private var screenLockedSinceStop = false
    private var hasSeenStart = false

    private val screenOffReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action != Intent.ACTION_SCREEN_OFF) return
            screenLockedSinceStop = true
            val currentCfg = config ?: return
            val existing = vault.loadLockSession()
            val lockNow = currentCfg.requireBiometric && (
                currentCfg.lockMode == LockMode.IMMEDIATE ||
                    currentCfg.lockMode == LockMode.ON_PHONE_LOCK
                )
            if (lockNow) {
                unlocked = false
                sameProcessUnlocked = false
                BubbleContextStore.clearSensitiveMemory()
            }
            vault.saveLockSession(
                existing.copy(
                    unlocked = if (lockNow) false else existing.unlocked,
                    screenLockedDuringBackground = true,
                ),
            )
            if (currentCfg.floatingBubblesEnabled) {
                BubbleOverlayService.syncRunningService(this@MainActivity, true)
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        super.onCreate(savedInstanceState)

        vault = SecureVault(this)
        config = vault.loadConfig()
        tamperWarning = SecurityGuard.checkRuntimeTamper(this)
        SecurityGuard.applyScreenProtection(this, config?.flagSecure ?: true)
        captureShortcutIntent(intent)

        ContextCompat.registerReceiver(
            this,
            screenOffReceiver,
            IntentFilter(Intent.ACTION_SCREEN_OFF),
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )

        evaluateLockStateOnForeground()
        WidgetUpdater.refreshAllWidgets(this)
        BubbleOverlayService.syncRunningService(this, config?.floatingBubblesEnabled == true)

        setContent {
            MaterialTheme(
                colorScheme = darkColorScheme(
                    primary = Color(0xFF84AC97),
                    onPrimary = Color(0xFF16201B),
                    background = Color(0xFF1D211F),
                    surface = Color(0xFF242926),
                    onBackground = Color(0xFFE8E6DF),
                    onSurface = Color(0xFFE8E6DF),
                ),
            ) {
                val activeConfig = config
                when {
                    activeConfig == null -> {
                        SetupScreen(
                            initialConfig = null,
                            tamperWarning = tamperWarning,
                            onSave = { next ->
                                vault.saveConfig(next)
                                config = next
                                SecurityGuard.applyScreenProtection(this@MainActivity, next.flagSecure)
                                editingSettings = false
                                markUnlockedSession(next)
                            },
                            onCancel = null,
                        )
                    }

                    activeConfig.requireBiometric && !unlocked -> {
                        Column(
                            modifier = Modifier
                                .fillMaxSize()
                                .background(Color(0xFF1D211F))
                                .windowInsetsPadding(WindowInsets.safeDrawing)
                                .padding(24.dp),
                            verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            Image(
                                painter = painterResource(R.drawable.ic_notecraft_logo),
                                contentDescription = "NoteCraft",
                                modifier = Modifier.size(64.dp),
                            )
                            Text(
                                text = "NoteCraft Locked",
                                color = Color(0xFFE8E6DF),
                                style = MaterialTheme.typography.headlineSmall,
                            )
                            if (authError != null) {
                                Text(authError!!, color = Color(0xFFDC8A82))
                            }
                            Button(
                                onClick = {
                                    promptDismissedByUser = false
                                    triggerBiometric()
                                },
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = Color(0xFF84AC97),
                                    contentColor = Color(0xFF16201B),
                                ),
                            ) {
                                Text("Unlock")
                            }
                        }
                    }

                    else -> {
                        Box(modifier = Modifier.fillMaxSize()) {
                            key(activeConfig.serverUrl, activeConfig.spkiPin) {
                                LockedWebView(
                                    config = activeConfig,
                                    pendingShortcut = pendingShortcutRequest,
                                    pendingOpenItemId = pendingOpenItemId,
                                    allowBackHandler = !editingSettings,
                                    updateCheckNonce = settingsReturnNonce,
                                    onActionConsumed = { consumed ->
                                        if (pendingShortcutRequest?.nonce == consumed.nonce) {
                                            pendingShortcutRequest = null
                                        }
                                    },
                                    onOpenItemConsumed = { consumedId ->
                                        if (pendingOpenItemId == consumedId) {
                                            pendingOpenItemId = null
                                        }
                                    },
                                    onOpenSettings = { editingSettings = true },
                                    onLockApp = {
                                        lockNowAndPrompt()
                                    },
                                    onUpdateConfig = { next ->
                                        vault.saveConfig(next)
                                        config = next
                                    },
                                )
                            }
                            if (editingSettings) {
                                SetupScreen(
                                    initialConfig = activeConfig,
                                    tamperWarning = tamperWarning,
                                    onSave = { next ->
                                        vault.saveConfig(next)
                                        config = next
                                        SecurityGuard.applyScreenProtection(this@MainActivity, next.flagSecure)
                                        if (next.floatingBubblesEnabled) {
                                            BubbleContextStore.overlayDismissedByUser = false
                                        }
                                        BubbleOverlayService.syncRunningService(
                                            this@MainActivity,
                                            next.floatingBubblesEnabled && !BubbleContextStore.overlayDismissedByUser,
                                        )
                                        editingSettings = false
                                        settingsReturnNonce++
                                        markUnlockedSession(next)
                                    },
                                    onCancel = {
                                        editingSettings = false
                                        settingsReturnNonce++
                                    },
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        captureShortcutIntent(intent)
    }

    override fun onStart() {
        super.onStart()
        if (hasSeenStart) {
            evaluateLockStateOnForeground()
        WidgetUpdater.refreshAllWidgets(this)
        BubbleOverlayService.syncRunningService(
            this,
            config?.floatingBubblesEnabled == true && !BubbleContextStore.overlayDismissedByUser,
        )
        }
        hasSeenStart = true
    }

    override fun onResume() {
        super.onResume()
        vault.loadConfig()?.let { persisted ->
            config = persisted
        }
        val activeConfig = config
        if (activeConfig != null && activeConfig.floatingBubblesEnabled && !BubbleContextStore.overlayDismissedByUser) {
            BubbleOverlayService.syncRunningService(this, true)
        }
        if (
            activeConfig != null &&
            activeConfig.requireBiometric &&
            !unlocked &&
            !editingSettings &&
            !biometricInFlight &&
            !promptDismissedByUser
        ) {
            window.decorView.post {
                val cfg = config
                if (cfg != null && cfg.requireBiometric && !unlocked && !biometricInFlight && !promptDismissedByUser) {
                    triggerBiometric()
                }
            }
        }
    }

    override fun onStop() {
        super.onStop()
        val activeConfig = config
        if (!isChangingConfigurations && activeConfig != null) {
            val lockedNow = SecurityGuard.isDeviceScreenLocked(this)
            val bootCount = SecurityGuard.getCurrentBootCount(this)
            val existing = vault.loadLockSession()
            val remainUnlocked = unlocked && activeConfig.lockMode != LockMode.IMMEDIATE
            if (activeConfig.lockMode == LockMode.IMMEDIATE && activeConfig.requireBiometric) {
                unlocked = false
                sameProcessUnlocked = false
                BubbleContextStore.clearSensitiveMemory()
            }
            vault.saveLockSession(
                LockSessionState(
                    unlocked = remainUnlocked,
                    backgroundedElapsedMs = SystemClock.elapsedRealtime(),
                    bootCount = bootCount,
                    screenLockedDuringBackground = existing.screenLockedDuringBackground || screenLockedSinceStop || lockedNow,
                ),
            )
            if (activeConfig.floatingBubblesEnabled && !BubbleContextStore.overlayDismissedByUser) {
                BubbleOverlayService.notifyRefreshIfRunning()
            }
            promptDismissedByUser = false
        }
    }

    override fun onDestroy() {
        try {
            unregisterReceiver(screenOffReceiver)
        } catch (_: Exception) {
            // receiver already unregistered
        }
        super.onDestroy()
    }

    private fun captureShortcutIntent(intent: Intent?) {
        val action = ShortcutActions.parseActionFromIntent(intent)
        if (action != null) {
            shortcutNonceCounter += 1L
            pendingShortcutRequest = ShortcutLaunchRequest(
                action = action,
                nonce = shortcutNonceCounter,
            )
        }
        val itemId = ShortcutActions.parseItemIdFromIntent(intent)
        if (itemId != null) {
            pendingOpenItemId = itemId
            BubbleContextStore.recordOpenedNote(itemId)
        }
    }

    private fun evaluateLockStateOnForeground() {
        val activeConfig = config
        if (activeConfig == null || !activeConfig.requireBiometric) {
            unlocked = true
            return
        }

        val session = vault.loadLockSession()
        val shouldLock = LockPolicy.shouldLockOnResume(
            config = activeConfig,
            session = session,
            nowElapsedMs = SystemClock.elapsedRealtime(),
            currentBootCount = SecurityGuard.getCurrentBootCount(this),
            sameProcessUnlocked = sameProcessUnlocked,
            deviceCurrentlyLocked = screenLockedSinceStop || SecurityGuard.isDeviceScreenLocked(this),
        )

        if (shouldLock) {
            unlocked = false
            sameProcessUnlocked = false
        } else {
            unlocked = true
            screenLockedSinceStop = false
            vault.saveLockSession(
                LockSessionState(
                    unlocked = true,
                    backgroundedElapsedMs = -1L,
                    bootCount = SecurityGuard.getCurrentBootCount(this),
                    screenLockedDuringBackground = false,
                ),
            )
        }
    }

    private fun markUnlockedSession(activeConfig: VaultConfig) {
        unlocked = true
        sameProcessUnlocked = true
        screenLockedSinceStop = false
        promptDismissedByUser = false
        authError = null
        vault.saveLockSession(
            LockSessionState(
                unlocked = true,
                backgroundedElapsedMs = -1L,
                bootCount = SecurityGuard.getCurrentBootCount(this),
                screenLockedDuringBackground = false,
            ),
        )
        if (!activeConfig.requireBiometric) {
            editingSettings = false
        }
        if (activeConfig.floatingBubblesEnabled && !BubbleContextStore.overlayDismissedByUser) {
            BubbleOverlayService.syncRunningService(this, true)
        }
    }

    private fun lockNowAndPrompt() {
        unlocked = false
        sameProcessUnlocked = false
        promptDismissedByUser = false
        BubbleContextStore.clearSensitiveMemory()
        vault.saveLockSession(
            LockSessionState(
                unlocked = false,
                backgroundedElapsedMs = SystemClock.elapsedRealtime(),
                bootCount = SecurityGuard.getCurrentBootCount(this),
                screenLockedDuringBackground = false,
            ),
        )
        if (config?.floatingBubblesEnabled == true && !BubbleContextStore.overlayDismissedByUser) {
            BubbleOverlayService.notifyRefreshIfRunning()
        }
        triggerBiometric()
    }

    private fun triggerBiometric() {
        if (biometricInFlight) return
        authError = null
        biometricInFlight = true
        SecurityGuard.promptBiometricUnlock(
            activity = this,
            onSuccess = {
                biometricInFlight = false
                config?.let { markUnlockedSession(it) } ?: run { unlocked = true }
            },
            onError = { msg ->
                biometricInFlight = false
                promptDismissedByUser = true
                authError = msg
            },
        )
    }
}
