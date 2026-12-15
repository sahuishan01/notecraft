package com.notecraft.app.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.notecraft.app.R
import com.notecraft.app.security.ServerProbeResult
import com.notecraft.app.security.TlsPinVerifier
import com.notecraft.app.security.VaultConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private val SlateBg = Color(0xFF1D211F)
private val SlateSurface = Color(0xFF242926)
private val SlateBorder = Color(0xFF38403C)
private val AlabasterText = Color(0xFFE8E6DF)
private val MutedText = Color(0xFFA3ABA4)
private val SageAccent = Color(0xFF84AC97)
private val SageContrast = Color(0xFF16201B)
private val CoralDanger = Color(0xFFDC8A82)

@Composable
fun SetupScreen(
    initialConfig: VaultConfig?,
    tamperWarning: String?,
    onSave: (VaultConfig) -> Unit,
    onCancel: (() -> Unit)? = null,
) {
    val scope = rememberCoroutineScope()
    var urlInput by remember { mutableStateOf(initialConfig?.serverUrl ?: "https://") }
    var requireBiometric by remember { mutableStateOf(initialConfig?.requireBiometric ?: true) }
    var flagSecure by remember { mutableStateOf(initialConfig?.flagSecure ?: true) }
    var probing by remember { mutableStateOf(false) }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var probeResult by remember {
        mutableStateOf(
            initialConfig?.let {
                ServerProbeResult(it.serverUrl, it.spkiPin, healthy = true)
            },
        )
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
                text = "NoteCraft Secure Shell",
                style = MaterialTheme.typography.headlineSmall,
                color = AlabasterText,
                fontWeight = FontWeight.Bold,
            )
        }
        Text(
            text = "Connect to your self-hosted NoteCraft HTTPS server with hardware-backed SPKI certificate pinning.",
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

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(SlateSurface, RoundedCornerShape(10.dp))
                .border(1.dp, SlateBorder, RoundedCornerShape(10.dp))
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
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

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(SlateSurface, RoundedCornerShape(10.dp))
                .border(1.dp, SlateBorder, RoundedCornerShape(10.dp))
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Biometric / Device Lock", color = AlabasterText, fontWeight = FontWeight.Medium)
                    Text("Require authentication when opening NoteCraft", color = MutedText, style = MaterialTheme.typography.bodySmall)
                }
                Switch(checked = requireBiometric, onCheckedChange = { requireBiometric = it })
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
                Switch(checked = flagSecure, onCheckedChange = { flagSecure = it })
            }
        }

        Spacer(modifier = Modifier.height(4.dp))

        Button(
            onClick = {
                val res = probeResult ?: return@Button
                onSave(
                    VaultConfig(
                        serverUrl = res.normalizedUrl,
                        spkiPin = res.spkiPin,
                        requireBiometric = requireBiometric,
                        flagSecure = flagSecure,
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
            Text("Trust Pin & Open Workspace")
        }

        if (onCancel != null) {
            OutlinedButton(
                onClick = onCancel,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("Cancel", color = AlabasterText)
            }
        }
    }
}
