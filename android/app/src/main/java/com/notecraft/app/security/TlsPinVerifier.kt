package com.notecraft.app.security

import okhttp3.CertificatePinner
import okhttp3.ConnectionSpec
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject
import java.io.IOException
import java.security.cert.X509Certificate
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLException
import javax.net.ssl.SSLPeerUnverifiedException

data class ServerProbeResult(
    val normalizedUrl: String,
    val spkiPin: String,
    val healthy: Boolean,
)

sealed class PinVerifyOutcome {
    data object Verified : PinVerifyOutcome()
    data class PinMismatch(val reason: String) : PinVerifyOutcome()
    data class ConnectionError(val reason: String) : PinVerifyOutcome()
}

object TlsPinVerifier {

    fun normalizeAndValidateHttpsUrl(rawInput: String): String {
        val trimmed = rawInput.trim().trimEnd('/')
        require(trimmed.startsWith("https://", ignoreCase = true)) {
            "Only https:// URLs are permitted."
        }
        val parsed = trimmed.toHttpUrlOrNull()
            ?: throw IllegalArgumentException("Invalid HTTPS URL.")
        require(parsed.scheme == "https") { "Scheme must be https." }
        require(parsed.host.isNotBlank()) { "Host cannot be empty." }
        require(parsed.username.isEmpty() && parsed.password.isEmpty()) {
            "Embedded URL credentials are not allowed."
        }
        val defaultPort = parsed.port == 443
        val portSuffix = if (defaultPort) "" else ":${parsed.port}"
        return "https://${parsed.host}$portSuffix"
    }

    fun isSameOriginUrl(candidateUrl: String, configuredOriginUrl: String): Boolean {
        val candidate = candidateUrl.toHttpUrlOrNull() ?: return false
        val expected = configuredOriginUrl.toHttpUrlOrNull() ?: return false
        return candidate.scheme == "https" &&
            candidate.host.equals(expected.host, ignoreCase = true) &&
            candidate.port == expected.port
    }

    fun probeAndExtractPin(rawUrl: String): ServerProbeResult {
        val normalized = normalizeAndValidateHttpsUrl(rawUrl)
        val client = OkHttpClient.Builder()
            .connectionSpecs(listOf(ConnectionSpec.RESTRICTED_TLS, ConnectionSpec.MODERN_TLS))
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(10, TimeUnit.SECONDS)
            .followRedirects(false)
            .followSslRedirects(false)
            .build()

        val req = Request.Builder()
            .url("$normalized/api/v1/health")
            .get()
            .build()

        client.newCall(req).execute().use { resp ->
            val certs = resp.handshake?.peerCertificates.orEmpty()
            val leaf = certs.firstOrNull() as? X509Certificate
                ?: throw IllegalStateException("Server presented no X.509 TLS certificate.")
            val pin = CertificatePinner.pin(leaf)
            val bodyStr = resp.body?.string().orEmpty()
            val ok = resp.isSuccessful && try {
                JSONObject(bodyStr).optString("status") == "ok"
            } catch (_: Exception) {
                false
            }
            return ServerProbeResult(
                normalizedUrl = normalized,
                spkiPin = pin,
                healthy = ok,
            )
        }
    }

    fun verifyPinnedOriginDetailed(
        originUrl: String,
        expectedPin: String,
        customClient: OkHttpClient? = null,
    ): PinVerifyOutcome {
        val parsed = originUrl.toHttpUrlOrNull()
            ?: return PinVerifyOutcome.ConnectionError("Invalid server URL.")
        if (parsed.scheme != "https") {
            return PinVerifyOutcome.PinMismatch("Only https:// origins are permitted.")
        }

        val pinner = CertificatePinner.Builder()
            .add(parsed.host, expectedPin)
            .build()

        val base = customClient ?: OkHttpClient.Builder()
            .connectionSpecs(listOf(ConnectionSpec.RESTRICTED_TLS, ConnectionSpec.MODERN_TLS))
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(10, TimeUnit.SECONDS)
            .followRedirects(false)
            .followSslRedirects(false)
            .build()

        val pinnedClient = base.newBuilder()
            .certificatePinner(pinner)
            .build()

        val req = Request.Builder()
            .url("${originUrl.trimEnd('/')}/api/v1/health")
            .get()
            .build()

        return try {
            pinnedClient.newCall(req).execute().use { resp ->
                if (resp.isSuccessful) {
                    PinVerifyOutcome.Verified
                } else {
                    PinVerifyOutcome.ConnectionError("Server returned HTTP ${resp.code}")
                }
            }
        } catch (e: SSLPeerUnverifiedException) {
            PinVerifyOutcome.PinMismatch(e.message ?: "SPKI pin mismatch")
        } catch (e: SSLException) {
            PinVerifyOutcome.PinMismatch(e.message ?: "TLS verification failed")
        } catch (e: IOException) {
            PinVerifyOutcome.ConnectionError(e.message ?: "Network connection error")
        } catch (e: Exception) {
            PinVerifyOutcome.ConnectionError(e.message ?: "Connection failed")
        }
    }

    fun verifyPinnedOrigin(
        originUrl: String,
        expectedPin: String,
        customClient: OkHttpClient? = null,
    ): Boolean = verifyPinnedOriginDetailed(originUrl, expectedPin, customClient) is PinVerifyOutcome.Verified
}
