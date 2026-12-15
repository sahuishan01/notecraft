package com.notecraft.app

import com.notecraft.app.security.PinVerifyOutcome
import com.notecraft.app.security.TlsPinVerifier
import okhttp3.CertificatePinner
import okhttp3.OkHttpClient
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.tls.HandshakeCertificates
import okhttp3.tls.HeldCertificate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import javax.net.ssl.X509TrustManager

class SecurityPolicyTest {

    @Test
    fun rejectsCleartextAndUnsafeSchemes() {
        assertThrows(IllegalArgumentException::class.java) {
            TlsPinVerifier.normalizeAndValidateHttpsUrl("http://notes.example.com")
        }
        assertThrows(IllegalArgumentException::class.java) {
            TlsPinVerifier.normalizeAndValidateHttpsUrl("file:///etc/passwd")
        }
        assertThrows(IllegalArgumentException::class.java) {
            TlsPinVerifier.normalizeAndValidateHttpsUrl("javascript:alert(1)")
        }
        assertThrows(IllegalArgumentException::class.java) {
            TlsPinVerifier.normalizeAndValidateHttpsUrl("https://user:pass@notes.example.com")
        }
        assertEquals(
            "https://notes.example.com",
            TlsPinVerifier.normalizeAndValidateHttpsUrl("https://notes.example.com/"),
        )
        assertEquals(
            "https://notes.example.com:8443",
            TlsPinVerifier.normalizeAndValidateHttpsUrl("https://notes.example.com:8443/"),
        )
    }

    @Test
    fun blocksOriginSpoofingAndExternalDomains() {
        val configured = "https://notes.example.com"
        assertTrue(TlsPinVerifier.isSameOriginUrl("https://notes.example.com/share/abc", configured))
        assertFalse(TlsPinVerifier.isSameOriginUrl("https://notes.example.com.evil.com", configured))
        assertFalse(TlsPinVerifier.isSameOriginUrl("http://notes.example.com", configured))
        assertFalse(TlsPinVerifier.isSameOriginUrl("https://notes.example.com:8443", configured))
    }

    @Test
    fun verifiesSpkiPinWithTlsHandshakeAndRejectsMismatch() {
        val heldCert = HeldCertificate.Builder()
            .commonName("localhost")
            .addSubjectAlternativeName("localhost")
            .build()
        val serverCerts = HandshakeCertificates.Builder()
            .heldCertificate(heldCert)
            .build()
        val clientCerts = HandshakeCertificates.Builder()
            .addTrustedCertificate(heldCert.certificate)
            .build()

        val server = MockWebServer()
        server.useHttps(serverCerts.sslSocketFactory(), false)
        server.enqueue(MockResponse().setResponseCode(200).setBody("{\"status\":\"ok\"}"))
        server.enqueue(MockResponse().setResponseCode(525).setBody("Origin SSL Handshake Failed"))
        server.start()

        try {
            val baseUrl = "https://localhost:${server.port}"
            val validPin = CertificatePinner.pin(heldCert.certificate)

            val trustedClient = OkHttpClient.Builder()
                .sslSocketFactory(clientCerts.sslSocketFactory(), clientCerts.trustManager as X509TrustManager)
                .build()

            assertTrue(TlsPinVerifier.verifyPinnedOrigin(baseUrl, validPin, trustedClient))
            assertTrue(
                TlsPinVerifier.verifyPinnedOriginDetailed(
                    baseUrl,
                    "sha256/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
                    trustedClient,
                ) is PinVerifyOutcome.PinMismatch,
            )
            assertTrue(
                TlsPinVerifier.verifyPinnedOriginDetailed(
                    baseUrl,
                    validPin,
                    trustedClient,
                ) is PinVerifyOutcome.ConnectionError,
            )
        } finally {
            server.shutdown()
        }
    }

    @Test
    fun verifiesUpdateSha256AndParsesServerUpdatePayload() {
        val payload = """
            {
              "update_available": true,
              "mode": "github_releases",
              "latest_version_name": "0.2.0",
              "latest_version_code": 42,
              "sha256": "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
              "release_notes": "VersionCode: 42",
              "mandatory": true,
              "download_path": "/api/v1/app/update/download"
            }
        """.trimIndent()
        val parsed = com.notecraft.app.update.AppUpdater.parseUpdateJson(payload)
        assertTrue(parsed.updateAvailable)
        assertEquals(42L, parsed.latestVersionCode)
        assertTrue(parsed.mandatory)

        val actual = com.notecraft.app.update.AppUpdater.computeSha256("hello".byteInputStream())
        assertEquals(parsed.sha256, actual)
        com.notecraft.app.update.AppUpdater.verifySha256Match(actual, parsed.sha256)

        assertThrows(SecurityException::class.java) {
            com.notecraft.app.update.AppUpdater.verifySha256Match(actual, "0".repeat(64))
        }
    }
}
