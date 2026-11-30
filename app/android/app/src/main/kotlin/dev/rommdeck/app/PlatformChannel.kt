package dev.rommdeck.app

import android.Manifest
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.Settings
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

/**
 * `MethodChannel("dev.rommdeck/platform")`: the few platform services the Dart UI
 * asks for directly. Documented in `docs/dev/platform-channel.md`; desktop builds
 * do not register it, so Dart callers catch `MissingPluginException`.
 */
class PlatformChannel(private val activity: Activity) : MethodChannel.MethodCallHandler {
    companion object {
        const val NAME = "dev.rommdeck/platform"
        private const val LEGACY_STORAGE_REQUEST = 4101
    }

    fun register(messenger: BinaryMessenger) {
        MethodChannel(messenger, NAME).setMethodCallHandler(this)
    }

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "hasAllFilesAccess" -> result.success(hasAllFilesAccess())
            "requestAllFilesAccess" -> requestAllFilesAccess(result)
            "deviceName" -> result.success(deviceName())
            "openUrl" -> openUrl(call, result)
            else -> result.notImplemented()
        }
    }

    private fun hasAllFilesAccess(): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            // Android 10: legacy external storage (requestLegacyExternalStorage) with the
            // runtime storage permission.
            activity.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) ==
                PackageManager.PERMISSION_GRANTED
        }

    private fun requestAllFilesAccess(result: MethodChannel.Result) {
        if (hasAllFilesAccess()) {
            result.success(null)
            return
        }
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            activity.requestPermissions(
                arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE),
                LEGACY_STORAGE_REQUEST,
            )
            result.success(null)
            return
        }
        val packageUri = Uri.parse("package:${activity.packageName}")
        // Narrowest first. Some vendor builds lack the per-app screen.
        val candidates = listOf(
            Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, packageUri),
            Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION),
            Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, packageUri),
        )
        for (intent in candidates) {
            try {
                activity.startActivity(intent)
                result.success(null)
                return
            } catch (e: ActivityNotFoundException) {
                continue
            }
        }
        result.error("unavailable", "No settings screen for all-files access", null)
    }

    private fun deviceName(): String {
        val manufacturer = Build.MANUFACTURER.trim().replaceFirstChar { it.uppercaseChar() }
        val model = Build.MODEL.trim()
        return if (model.startsWith(manufacturer, ignoreCase = true)) model else "$manufacturer $model"
    }

    private fun openUrl(call: MethodCall, result: MethodChannel.Result) {
        // Accept a bare string (documented) or {"url": "..."}.
        val url = call.arguments as? String ?: call.argument<String>("url")
        val uri = url?.let(Uri::parse)
        if (uri == null || uri.scheme?.lowercase() !in setOf("http", "https")) {
            result.error("invalid_url", "openUrl takes an http or https URL", null)
            return
        }
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW, uri).addCategory(Intent.CATEGORY_BROWSABLE))
            result.success(null)
        } catch (e: ActivityNotFoundException) {
            result.error("no_activity", "No app can open this URL", null)
        }
    }
}
