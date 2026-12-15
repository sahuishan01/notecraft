package com.notecraft.app.ui

import android.annotation.SuppressLint
import android.net.http.SslError
import android.webkit.CookieManager
import android.webkit.SslErrorHandler
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import com.notecraft.app.security.TlsPinVerifier
import com.notecraft.app.security.VaultConfig
import com.notecraft.app.update.AppUpdater
import com.notecraft.app.update.UpdateInfo
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@SuppressLint("SetJavaScriptEnabled")
@Composable
fun LockedWebView(
    config: VaultConfig,
    onOpenSettings: () -> Unit,
    onLockApp: () -> Unit,
) {
    var pinVerified by remember(config) { mutableStateOf<Boolean?>(null) }
    var blockedNotice by remember { mutableStateOf<String?>(null) }
    var webViewRef by remember { mutableStateOf<WebView?>(null) }
    var updateInfo by remember { mutableStateOf<UpdateInfo?>(null) }
    var updating by remember { mutableStateOf(false) }
    var updateError by remember { mutableStateOf<String?>(null) }
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    LaunchedEffect(config) {
        pinVerified = null
        val ok = withContext(Dispatchers.IO) {
            TlsPinVerifier.verifyPinnedOrigin(config.serverUrl, config.spkiPin)
        }
        pinVerified = ok
        if (ok) {
            val found = withContext(Dispatchers.IO) {
                AppUpdater.checkForUpdate(config.serverUrl, config.spkiPin)
            }
            if (found?.updateAvailable == true) {
                updateInfo = found
            }
        }
    }

    BackHandler(enabled = webViewRef?.canGoBack() == true) {
        webViewRef?.goBack()
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0xFF1D211F)),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(Color(0xFF242926))
                .padding(horizontal = 12.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = config.serverUrl.removePrefix("https://"),
                color = Color(0xFFA3ABA4),
                fontFamily = FontFamily.Monospace,
                style = MaterialTheme.typography.bodySmall,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                TextButton(onClick = onOpenSettings) {
                    Text("Server", color = Color(0xFF84AC97))
                }
                if (config.requireBiometric) {
                    TextButton(onClick = onLockApp) {
                        Text("Lock", color = Color(0xFFE8E6DF))
                    }
                }
            }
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

        if (updateInfo != null) {
            val info = updateInfo!!
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Color(0xFF28332D))
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Update available: v${info.latestVersionName}",
                        color = Color(0xFF84AC97),
                        style = MaterialTheme.typography.bodySmall,
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Button(
                            enabled = !updating,
                            onClick = {
                                updating = true
                                updateError = null
                                scope.launch {
                                    try {
                                        val apk = withContext(Dispatchers.IO) {
                                            AppUpdater.downloadAndVerifyApk(
                                                context,
                                                config.serverUrl,
                                                config.spkiPin,
                                                info,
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
                        ) {
                            Text(if (updating) "Verifying..." else "Install")
                        }
                        if (!info.mandatory) {
                            TextButton(onClick = { updateInfo = null }) {
                                Text("Later", color = Color(0xFFA3ABA4))
                            }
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
            }
        }

        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            when (pinVerified) {
                null -> {
                    Text(
                        text = "Verifying pinned TLS certificate...",
                        color = Color(0xFFA3ABA4),
                        modifier = Modifier.align(Alignment.Center),
                    )
                }

                false -> {
                    Column(
                        modifier = Modifier
                            .align(Alignment.Center)
                            .padding(24.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Text(
                            text = "Certificate Pin Mismatch",
                            color = Color(0xFFDC8A82),
                            style = MaterialTheme.typography.titleMedium,
                        )
                        Text(
                            text = "The server TLS certificate does not match the pinned SPKI fingerprint (${config.spkiPin}). Connection refused for safety.",
                            color = Color(0xFFA3ABA4),
                            style = MaterialTheme.typography.bodySmall,
                        )
                        Button(
                            onClick = onOpenSettings,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = Color(0xFF84AC97),
                                contentColor = Color(0xFF16201B),
                            ),
                        ) {
                            Text("Review Server & Re-Pin")
                        }
                        OutlinedButton(onClick = {
                            CookieManager.getInstance().removeAllCookies(null)
                            webViewRef?.clearCache(true)
                        }) {
                            Text("Clear Session Cookies", color = Color(0xFFE8E6DF))
                        }
                    }
                }

                true -> {
                    AndroidView(
                        modifier = Modifier.fillMaxSize(),
                        factory = { ctx ->
                            WebView(ctx).apply {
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

                                webViewClient = object : WebViewClient() {
                                    override fun shouldOverrideUrlLoading(
                                        view: WebView,
                                        request: WebResourceRequest,
                                    ): Boolean {
                                        val url = request.url.toString()
                                        if (TlsPinVerifier.isSameOriginUrl(url, config.serverUrl)) {
                                            return false
                                        }
                                        blockedNotice = "Blocked external navigation: ${request.url.host ?: url}"
                                        return true
                                    }

                                    override fun onReceivedSslError(
                                        view: WebView,
                                        handler: SslErrorHandler,
                                        error: SslError,
                                    ) {
                                        handler.cancel()
                                        pinVerified = false
                                    }
                                }
                                loadUrl(config.serverUrl)
                                webViewRef = this
                            }
                        },
                    )
                }
            }
        }
    }
}
