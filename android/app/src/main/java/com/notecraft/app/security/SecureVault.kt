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
            VaultConfig(
                serverUrl = url,
                spkiPin = pin,
                requireBiometric = obj.optBoolean("requireBiometric", true),
                flagSecure = obj.optBoolean("flagSecure", true),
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
        }
        val plaintext = obj.toString().toByteArray(StandardCharsets.UTF_8)
        val ciphertext = aead.encrypt(plaintext, AAD)
        prefs.edit()
            .putString(KEY_CONFIG_CIPHERTEXT, Base64.encodeToString(ciphertext, Base64.NO_WRAP))
            .apply()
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
        private val AAD = "notecraft-vault-v1".toByteArray(StandardCharsets.UTF_8)
    }
}
