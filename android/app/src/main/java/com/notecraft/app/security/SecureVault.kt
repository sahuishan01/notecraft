package com.notecraft.app.security

import android.content.Context
import android.util.Base64
import com.google.crypto.tink.Aead
import com.google.crypto.tink.aead.AeadConfig
import com.google.crypto.tink.aead.AesGcmKeyManager
import com.google.crypto.tink.integration.android.AndroidKeysetManager
import org.json.JSONObject
import java.nio.charset.StandardCharsets

data class VaultConfig(
    val serverUrl: String,
    val spkiPin: String,
    val requireBiometric: Boolean = true,
    val flagSecure: Boolean = true,
    val lockMode: LockMode = LockMode.IMMEDIATE,
    val lockTimeoutMinutes: Int = 5,
    val floatingBubblesEnabled: Boolean = true,
    val inAppBubbleBarEnabled: Boolean = true,
    val bubbleDockEdge: String = "right",
    val bubbleCardWidthDp: Int = 344,
    val bubbleCardHeightDp: Int = 420,
)

class SecureVault(context: Context) {
    private val appContext = context.applicationContext
    private val prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    private val aead: Aead by lazy {
        AeadConfig.register()
        val keysetHandle = AndroidKeysetManager.Builder()
            .withSharedPref(appContext, KEYSET_NAME, KEYSET_PREFS)
            .withKeyTemplate(AesGcmKeyManager.aes256GcmTemplate())
            .withMasterKeyUri(MASTER_KEY_URI)
            .build()
            .keysetHandle
        keysetHandle.getPrimitive(Aead::class.java)
    }

    fun loadConfig(): VaultConfig? {
        val encoded = prefs.getString(KEY_CONFIG_CIPHERTEXT, null) ?: return null
        return try {
            val ciphertext = Base64.decode(encoded, Base64.NO_WRAP)
            val plaintext = aead.decrypt(ciphertext, AAD)
            val obj = JSONObject(String(plaintext, StandardCharsets.UTF_8))
            val url = obj.optString("serverUrl", "")
            val pin = obj.optString("spkiPin", "")
            if (url.isBlank() || pin.isBlank()) return null
            val rawMode = obj.optString("lockMode", LockMode.IMMEDIATE.name)
            val lockMode = LockMode.entries.firstOrNull { it.name == rawMode } ?: LockMode.IMMEDIATE
            val timeout = LockPolicy.clampTimeoutMinutes(obj.optInt("lockTimeoutMinutes", 5))
            val dockEdge = if (obj.optString("bubbleDockEdge", "right") == "left") "left" else "right"
            val cardW = obj.optInt("bubbleCardWidthDp", 344).coerceIn(256, 720)
            val cardH = obj.optInt("bubbleCardHeightDp", 420).coerceIn(240, 960)
            VaultConfig(
                serverUrl = url,
                spkiPin = pin,
                requireBiometric = obj.optBoolean("requireBiometric", true),
                flagSecure = obj.optBoolean("flagSecure", true),
                lockMode = lockMode,
                lockTimeoutMinutes = timeout,
                floatingBubblesEnabled = obj.optBoolean("floatingBubblesEnabled", true),
                inAppBubbleBarEnabled = obj.optBoolean("inAppBubbleBarEnabled", true),
                bubbleDockEdge = dockEdge,
                bubbleCardWidthDp = cardW,
                bubbleCardHeightDp = cardH,
            )
        } catch (_: Exception) {
            null
        }
    }

    fun saveConfig(config: VaultConfig) {
        val obj = JSONObject().apply {
            put("serverUrl", config.serverUrl)
            put("spkiPin", config.spkiPin)
            put("requireBiometric", config.requireBiometric)
            put("flagSecure", config.flagSecure)
            put("lockMode", config.lockMode.name)
            put("lockTimeoutMinutes", LockPolicy.clampTimeoutMinutes(config.lockTimeoutMinutes))
            put("floatingBubblesEnabled", config.floatingBubblesEnabled)
            put("inAppBubbleBarEnabled", config.inAppBubbleBarEnabled)
            put("bubbleDockEdge", if (config.bubbleDockEdge == "left") "left" else "right")
            put("bubbleCardWidthDp", config.bubbleCardWidthDp.coerceIn(256, 720))
            put("bubbleCardHeightDp", config.bubbleCardHeightDp.coerceIn(240, 960))
        }
        val plaintext = obj.toString().toByteArray(StandardCharsets.UTF_8)
        val ciphertext = aead.encrypt(plaintext, AAD)
        prefs.edit()
            .putString(KEY_CONFIG_CIPHERTEXT, Base64.encodeToString(ciphertext, Base64.NO_WRAP))
            .apply()
    }

    fun loadLockSession(): LockSessionState {
        val encoded = prefs.getString(KEY_LOCK_STATE_CIPHERTEXT, null) ?: return LockSessionState()
        return try {
            val ciphertext = Base64.decode(encoded, Base64.NO_WRAP)
            val plaintext = aead.decrypt(ciphertext, LOCK_AAD)
            val obj = JSONObject(String(plaintext, StandardCharsets.UTF_8))
            LockSessionState(
                unlocked = obj.optBoolean("unlocked", false),
                backgroundedElapsedMs = obj.optLong("backgroundedElapsedMs", -1L),
                bootCount = obj.optInt("bootCount", -1),
                screenLockedDuringBackground = obj.optBoolean("screenLockedDuringBackground", false),
            )
        } catch (_: Exception) {
            LockSessionState()
        }
    }

    fun saveLockSession(state: LockSessionState) {
        val obj = JSONObject().apply {
            put("unlocked", state.unlocked)
            put("backgroundedElapsedMs", state.backgroundedElapsedMs)
            put("bootCount", state.bootCount)
            put("screenLockedDuringBackground", state.screenLockedDuringBackground)
        }
        val plaintext = obj.toString().toByteArray(StandardCharsets.UTF_8)
        val ciphertext = aead.encrypt(plaintext, LOCK_AAD)
        prefs.edit()
            .putString(KEY_LOCK_STATE_CIPHERTEXT, Base64.encodeToString(ciphertext, Base64.NO_WRAP))
            .apply()
    }

    fun saveEncryptedBlob(prefKey: String, aad: String, value: String) {
        val ciphertext = aead.encrypt(
            value.toByteArray(StandardCharsets.UTF_8),
            aad.toByteArray(StandardCharsets.UTF_8),
        )
        prefs.edit()
            .putString(prefKey, Base64.encodeToString(ciphertext, Base64.NO_WRAP))
            .apply()
    }

    fun loadEncryptedBlob(prefKey: String, aad: String): String? {
        val encoded = prefs.getString(prefKey, null) ?: return null
        return try {
            val ciphertext = Base64.decode(encoded, Base64.NO_WRAP)
            val plaintext = aead.decrypt(ciphertext, aad.toByteArray(StandardCharsets.UTF_8))
            String(plaintext, StandardCharsets.UTF_8)
        } catch (_: Exception) {
            null
        }
    }

    fun removeEncryptedBlob(prefKey: String) {
        prefs.edit().remove(prefKey).apply()
    }

    fun clear() {
        prefs.edit().clear().apply()
    }

    companion object {
        private const val PREFS_NAME = "notecraft_secure_vault"
        private const val KEYSET_NAME = "notecraft_tink_keyset"
        private const val KEYSET_PREFS = "notecraft_tink_prefs"
        private const val MASTER_KEY_URI = "android-keystore://notecraft_master_key"
        private const val KEY_CONFIG_CIPHERTEXT = "vault_config_v1"
        private const val KEY_LOCK_STATE_CIPHERTEXT = "vault_lock_state_v1"
        private val AAD = "notecraft-vault-v1".toByteArray(StandardCharsets.UTF_8)
        private val LOCK_AAD = "notecraft-lock-state-v1".toByteArray(StandardCharsets.UTF_8)
    }
}
