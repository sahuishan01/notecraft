package com.notecraft.app

import android.os.Bundle
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.fragment.app.FragmentActivity
import com.notecraft.app.security.SecureVault
import com.notecraft.app.security.SecurityGuard
import com.notecraft.app.security.VaultConfig
import com.notecraft.app.ui.LockedWebView
import com.notecraft.app.ui.SetupScreen

class MainActivity : FragmentActivity() {
    private lateinit var vault: SecureVault
    private var config by mutableStateOf<VaultConfig?>(null)
    private var unlocked by mutableStateOf(false)
    private var editingSettings by mutableStateOf(false)
    private var authError by mutableStateOf<String?>(null)
    private var tamperWarning by mutableStateOf<String?>(null)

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

        if (config == null || config?.requireBiometric == false) {
            unlocked = true
        } else {
            triggerBiometric()
        }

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
                    activeConfig == null || editingSettings -> {
                        SetupScreen(
                            initialConfig = activeConfig,
                            tamperWarning = tamperWarning,
                            onSave = { next ->
                                vault.saveConfig(next)
                                config = next
                                SecurityGuard.applyScreenProtection(this@MainActivity, next.flagSecure)
                                editingSettings = false
                                unlocked = true
                            },
                            onCancel = if (activeConfig != null) {
                                { editingSettings = false }
                            } else {
                                null
                            },
                        )
                    }

                    !unlocked -> {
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
                            Text("NoteCraft Locked", color = Color(0xFFE8E6DF), style = MaterialTheme.typography.headlineSmall)
                            if (authError != null) {
                                Text(authError!!, color = Color(0xFFDC8A82))
                            }
                            Button(
                                onClick = { triggerBiometric() },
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
                        LockedWebView(
                            config = activeConfig,
                            onOpenSettings = { editingSettings = true },
                            onLockApp = {
                                unlocked = false
                                triggerBiometric()
                            },
                        )
                    }
                }
            }
        }
    }

    override fun onStop() {
        super.onStop()
        if (config?.requireBiometric == true) {
            unlocked = false
        }
    }

    private fun triggerBiometric() {
        authError = null
        SecurityGuard.promptBiometricUnlock(
            activity = this,
            onSuccess = { unlocked = true },
            onError = { msg -> authError = msg },
        )
    }
}
