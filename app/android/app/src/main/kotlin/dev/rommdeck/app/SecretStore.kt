package dev.rommdeck.app

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import android.util.Log
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Secret storage for `rd_platform::CredentialStore` on Android. Called by Rust
 * (`AndroidCredentialStore`) from its own threads.
 *
 * Each secret is encrypted with AES-256-GCM under a key that never leaves the
 * Android Keystore, with the entry name as associated data, and stored in
 * app-private SharedPreferences as Base64 of `version(1) || iv(12) || ciphertext+tag`.
 * An entry that no longer decrypts (the Keystore key was lost, for example after a
 * backup was restored to another device) reads as absent and is removed.
 */
object SecretStore {
    private const val TAG = "RommDeckSecrets"
    private const val KEYSTORE = "AndroidKeyStore"
    private const val KEY_ALIAS = "dev.rommdeck.secrets.v1"
    private const val PREFS = "rommdeck_secrets"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val FORMAT_VERSION: Byte = 1
    private const val IV_BYTES = 12
    private const val TAG_BITS = 128

    private var cachedKey: SecretKey? = null

    @JvmStatic
    @Synchronized
    fun get(key: String): String? {
        val stored = prefs().getString(key, null) ?: return null
        return try {
            decrypt(key, stored)
        } catch (e: GeneralSecurityException) {
            discard(key, e)
        } catch (e: IllegalArgumentException) {
            discard(key, e)
        }
    }

    @JvmStatic
    @Synchronized
    fun set(key: String, secret: String) {
        val encrypted = encrypt(key, secret)
        check(prefs().edit().putString(key, encrypted).commit()) { "could not write the secret" }
    }

    @JvmStatic
    @Synchronized
    fun delete(key: String) {
        check(prefs().edit().remove(key).commit()) { "could not delete the secret" }
    }

    private fun prefs(): SharedPreferences =
        RommDeckNative.appContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    private fun discard(key: String, e: Exception): String? {
        // Entry names can contain server addresses, so they stay out of the log.
        Log.w(TAG, "A stored secret no longer decrypts; removing it (${e.javaClass.simpleName})")
        prefs().edit().remove(key).commit()
        return null
    }

    private fun secretKey(): SecretKey {
        cachedKey?.let { return it }
        val keyStore = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        val key = (keyStore.getKey(KEY_ALIAS, null) as? SecretKey) ?: run {
            val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
            generator.init(
                KeyGenParameterSpec.Builder(
                    KEY_ALIAS,
                    KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
                )
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256)
                    .build(),
            )
            generator.generateKey()
        }
        cachedKey = key
        return key
    }

    private fun encrypt(name: String, secret: String): String {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        // The Keystore picks a random IV; supplying one is not allowed.
        cipher.init(Cipher.ENCRYPT_MODE, secretKey())
        cipher.updateAAD(name.toByteArray(Charsets.UTF_8))
        val iv = cipher.iv
        check(iv.size == IV_BYTES) { "unexpected GCM IV length ${iv.size}" }
        val sealed = cipher.doFinal(secret.toByteArray(Charsets.UTF_8))
        val out = ByteArray(1 + IV_BYTES + sealed.size)
        out[0] = FORMAT_VERSION
        iv.copyInto(out, 1)
        sealed.copyInto(out, 1 + IV_BYTES)
        return Base64.encodeToString(out, Base64.NO_WRAP)
    }

    private fun decrypt(name: String, stored: String): String {
        val bytes = Base64.decode(stored, Base64.NO_WRAP)
        require(bytes.size > 1 + IV_BYTES && bytes[0] == FORMAT_VERSION) { "unknown secret format" }
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(
            Cipher.DECRYPT_MODE,
            secretKey(),
            GCMParameterSpec(TAG_BITS, bytes, 1, IV_BYTES),
        )
        cipher.updateAAD(name.toByteArray(Charsets.UTF_8))
        val plain = cipher.doFinal(bytes, 1 + IV_BYTES, bytes.size - 1 - IV_BYTES)
        return String(plain, Charsets.UTF_8)
    }
}
