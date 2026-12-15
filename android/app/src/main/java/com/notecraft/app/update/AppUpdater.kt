package com.notecraft.app.update

import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import com.notecraft.app.BuildConfig
import okhttp3.CertificatePinner
import okhttp3.ConnectionSpec
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.io.InputStream
import java.security.MessageDigest
import java.util.concurrent.TimeUnit

data class UpdateInfo(
    val updateAvailable: Boolean,
    val mode: String,
    val latestVersionName: String,
    val latestVersionCode: Long,
    val sha256: String,
    val releaseNotes: String,
    val mandatory: Boolean,
    val downloadPath: String,
)

object AppUpdater {

    fun parseUpdateJson(jsonStr: String): UpdateInfo {
        val obj = JSONObject(jsonStr)
        return UpdateInfo(
            updateAvailable = obj.optBoolean("update_available", false),
            mode = obj.optString("mode", "disabled"),
            latestVersionName = obj.optString("latest_version_name", ""),
            latestVersionCode = obj.optLong("latest_version_code", 0L),
            sha256 = obj.optString("sha256", "").trim().lowercase(),
            releaseNotes = obj.optString("release_notes", ""),
            mandatory = obj.optBoolean("mandatory", false),
            downloadPath = obj.optString("download_path", "/api/v1/app/update/download"),
        )
    }

    fun computeSha256(input: InputStream): String {
        val digest = MessageDigest.getInstance("SHA-256")
        val buf = ByteArray(8192)
        while (true) {
            val n = input.read(buf)
            if (n <= 0) break
            digest.update(buf, 0, n)
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }

    fun verifySha256Match(actualHex: String, expectedHex: String) {
        val expected = expectedHex.trim().lowercase()
        if (expected.isNotEmpty() && actualHex.lowercase() != expected) {
            throw SecurityException("APK SHA-256 mismatch: expected $expected, got $actualHex")
        }
    }

    private fun buildPinnedClient(serverUrl: String, spkiPin: String): OkHttpClient {
        val parsed = serverUrl.toHttpUrlOrNull()
            ?: throw IllegalArgumentException("Invalid server URL")
        require(parsed.scheme == "https") { "Updates require https://" }
        val pinner = CertificatePinner.Builder()
            .add(parsed.host, spkiPin)
            .build()
        return OkHttpClient.Builder()
            .connectionSpecs(listOf(ConnectionSpec.RESTRICTED_TLS, ConnectionSpec.MODERN_TLS))
            .certificatePinner(pinner)
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(60, TimeUnit.SECONDS)
            .followRedirects(false)
            .followSslRedirects(false)
            .build()
    }

    fun checkForUpdate(
        serverUrl: String,
        spkiPin: String,
        currentVersionCode: Int = BuildConfig.VERSION_CODE,
        customClient: OkHttpClient? = null,
    ): UpdateInfo? {
        val client = customClient ?: buildPinnedClient(serverUrl, spkiPin)
        val url = "${serverUrl.trimEnd('/')}/api/v1/app/update?version_code=$currentVersionCode"
        val req = Request.Builder().url(url).get().build()

        return try {
            client.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return null
                val body = resp.body?.string() ?: return null
                parseUpdateJson(body)
            }
        } catch (_: Exception) {
            null
        }
    }

    @Suppress("DEPRECATION")
    private fun extractSignerDigests(info: PackageInfo?): Set<String> {
        if (info == null) return emptySet()
        val digest = MessageDigest.getInstance("SHA-256")
        val sigs = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            val signingInfo = info.signingInfo ?: return emptySet()
            if (signingInfo.hasMultipleSigners()) signingInfo.apkContentsSigners else signingInfo.signingCertificateHistory
        } else {
            info.signatures ?: emptyArray()
        }
        return sigs.map { sig ->
            digest.reset()
            digest.digest(sig.toByteArray()).joinToString("") { "%02x".format(it) }
        }.toSet()
    }

    @Suppress("DEPRECATION")
    private fun verifyApkMatchesInstalledSigner(context: Context, apkFile: File) {
        val pm = context.packageManager
        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            PackageManager.GET_SIGNING_CERTIFICATES
        } else {
            PackageManager.GET_SIGNATURES
        }
        val installedInfo = pm.getPackageInfo(context.packageName, flags)
        val archiveInfo = pm.getPackageArchiveInfo(apkFile.absolutePath, flags)
            ?: throw SecurityException("Downloaded file is not a valid Android APK.")

        if (archiveInfo.packageName != context.packageName) {
            throw SecurityException("Update APK package name mismatch: ${archiveInfo.packageName}")
        }

        val installedSigners = extractSignerDigests(installedInfo)
        val archiveSigners = extractSignerDigests(archiveInfo)
        if (installedSigners.isEmpty() || archiveSigners.intersect(installedSigners).isEmpty()) {
            throw SecurityException("Update APK signing certificate does not match the installed app.")
        }
    }

    fun downloadAndVerifyApk(
        context: Context,
        serverUrl: String,
        spkiPin: String,
        info: UpdateInfo,
        onProgress: (downloadedBytes: Long, totalBytes: Long, phase: String) -> Unit = { _, _, _ -> },
    ): File {
        val client = buildPinnedClient(serverUrl, spkiPin)
        val safePath = if (info.downloadPath.startsWith("/")) info.downloadPath else "/api/v1/app/update/download"
        val url = "${serverUrl.trimEnd('/')}$safePath"
        val req = Request.Builder().url(url).get().build()

        val updatesDir = File(context.cacheDir, "updates").apply { mkdirs() }
        val targetFile = File(updatesDir, "notecraft-update.apk")
        if (targetFile.exists()) targetFile.delete()

        try {
            client.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    throw IllegalStateException("Download failed with HTTP ${resp.statusCodeSafe()}")
                }
                val body = resp.body ?: throw IllegalStateException("Empty update response")
                val totalBytes = body.contentLength()
                var downloaded = 0L
                var lastReported = 0L
                onProgress(0L, totalBytes, "downloading")

                body.byteStream().use { input ->
                    FileOutputStream(targetFile).use { out ->
                        val buf = ByteArray(16 * 1024)
                        while (true) {
                            val read = input.read(buf)
                            if (read <= 0) break
                            out.write(buf, 0, read)
                            downloaded += read
                            if (downloaded - lastReported >= 32 * 1024L || (totalBytes > 0 && downloaded == totalBytes)) {
                                lastReported = downloaded
                                onProgress(downloaded, totalBytes, "downloading")
                            }
                        }
                    }
                }
                onProgress(downloaded, totalBytes, "verifying")
            }

            val actualSha = targetFile.inputStream().use { computeSha256(it) }
            verifySha256Match(actualSha, info.sha256)
            verifyApkMatchesInstalledSigner(context, targetFile)
            return targetFile
        } catch (e: Exception) {
            targetFile.delete()
            throw e
        }
    }

    private fun okhttp3.Response.statusCodeSafe(): Int = this.code

    fun installApk(context: Context, apkFile: File) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            !context.packageManager.canRequestPackageInstalls()
        ) {
            val permIntent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${context.packageName}"),
            ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            context.startActivity(permIntent)
            return
        }

        val uri = FileProvider.getUriForFile(
            context,
            "${BuildConfig.APPLICATION_ID}.fileprovider",
            apkFile,
        )
        val installIntent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(installIntent)
    }
}
