package dev.rommdeck.app

import android.app.ActivityManager
import android.app.ActivityOptions
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.util.Log
import androidx.core.content.FileProvider
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.File

/**
 * Starts other apps from a serialised `rd_platform::LaunchSpec::AndroidIntent`
 * (design 04 §4.4). Called by Rust (`rd_platform::android::AndroidLauncher`) on
 * one of its own threads.
 *
 * Two behaviours follow NeoStation's `EmulatorLauncher.kt` (GPL-3.0,
 * https://github.com/misobadev/neostation-frontend): a display launch Android refuses
 * falls back to a plain launch instead of failing the game, and URI read grants
 * are also made explicitly with `grantUriPermission`, which takes effect before
 * `startActivity` returns.
 */
object Launcher {
    private const val TAG = "RommDeckLauncher"

    /** Mirrors `rd_platform::android::FILE_URI_PREFIX`. */
    private const val FILE_PREFIX = "rommdeck-file://"

    private val FLAGS = mapOf(
        "new-task" to Intent.FLAG_ACTIVITY_NEW_TASK,
        "clear-task" to Intent.FLAG_ACTIVITY_CLEAR_TASK,
        "clear-top" to Intent.FLAG_ACTIVITY_CLEAR_TOP,
        "single-top" to Intent.FLAG_ACTIVITY_SINGLE_TOP,
        "no-history" to Intent.FLAG_ACTIVITY_NO_HISTORY,
        "no-animation" to Intent.FLAG_ACTIVITY_NO_ANIMATION,
        "multiple-task" to Intent.FLAG_ACTIVITY_MULTIPLE_TASK,
        "reorder-to-front" to Intent.FLAG_ACTIVITY_REORDER_TO_FRONT,
        "reset-task-if-needed" to Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED,
        "exclude-from-recents" to Intent.FLAG_ACTIVITY_EXCLUDE_FROM_RECENTS,
        "launch-adjacent" to Intent.FLAG_ACTIVITY_LAUNCH_ADJACENT,
        "grant-read-uri" to Intent.FLAG_GRANT_READ_URI_PERMISSION,
        "grant-write-uri" to Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
    )

    private class InvalidSpec(message: String) : Exception(message)

    /**
     * Starts the activity [json] describes. Never throws; returns JSON that
     * `rd_platform::android` parses:
     * `{"status":"started","package":"…","display_id":1|null}` or
     * `{"status":"failed","code":"activity_not_found|permission_denied|invalid_spec|failed","message":"…"}`.
     */
    @JvmStatic
    fun launch(json: String): String {
        return try {
            val context = RommDeckNative.appContext
            val spec = JSONObject(json)
            if (spec.optString("kind") != "android_intent") throw InvalidSpec("not an android_intent spec")
            val pkg = spec.getString("package")
            val grants = mutableListOf<Uri>()
            val intent = buildIntent(context, spec, pkg, grants)
            if (grants.isNotEmpty()) {
                val mode = intent.flags and
                    (Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
                grants.forEach { context.grantUriPermission(pkg, it, mode) }
            }
            val display = start(context, intent, spec.optIntOrNull("display_id"))
            Log.i(TAG, "Started $pkg" + (display?.let { " on display $it" } ?: ""))
            JSONObject()
                .put("status", "started")
                .put("package", pkg)
                .put("display_id", display ?: JSONObject.NULL)
                .toString()
        } catch (e: InvalidSpec) {
            failed("invalid_spec", e)
        } catch (e: JSONException) {
            failed("invalid_spec", e)
        } catch (e: ActivityNotFoundException) {
            failed("activity_not_found", e)
        } catch (e: SecurityException) {
            failed("permission_denied", e)
        } catch (e: IllegalArgumentException) {
            // FileProvider.getUriForFile: the file is outside every configured root.
            failed("invalid_spec", e)
        } catch (e: Exception) {
            failed("failed", e)
        }
    }

    private fun buildIntent(context: Context, spec: JSONObject, pkg: String, grants: MutableList<Uri>): Intent {
        val activity = spec.optStringOrNull("activity")
        val action = spec.optStringOrNull("action")
        val data = spec.optStringOrNull("data_uri")
        val mime = spec.optStringOrNull("mime_type")

        fun resolve(value: String): String {
            if (!value.startsWith(FILE_PREFIX)) return value
            val uri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.files",
                File(value.removePrefix(FILE_PREFIX)),
            )
            grants += uri
            return uri.toString()
        }

        val intent = if (activity == null && action == null && data == null) {
            // Nothing but a package: open the app the way the launcher would.
            context.packageManager.getLaunchIntentForPackage(pkg)
                ?: throw ActivityNotFoundException("$pkg is not installed or has no launcher activity")
        } else {
            Intent().apply {
                if (activity != null) {
                    component = ComponentName(pkg, if (activity.startsWith(".")) pkg + activity else activity)
                } else {
                    setPackage(pkg)
                }
                this.action = action ?: if (data != null) Intent.ACTION_VIEW else Intent.ACTION_MAIN
            }
        }

        val dataUri = data?.let { Uri.parse(resolve(it)) }
        when {
            dataUri != null && mime != null -> intent.setDataAndType(dataUri, mime)
            dataUri != null -> intent.data = dataUri
            mime != null -> intent.type = mime
        }

        val extras = spec.optJSONArray("extras") ?: JSONArray()
        for (i in 0 until extras.length()) {
            val pair = extras.getJSONArray(i)
            val key = pair.getString(0)
            val extra = pair.getJSONObject(1)
            when (val type = extra.getString("type")) {
                "string" -> intent.putExtra(key, resolve(extra.getString("value")))
                "bool" -> intent.putExtra(key, extra.getBoolean("value"))
                "int" -> intent.putExtra(key, extra.getInt("value"))
                "long" -> intent.putExtra(key, extra.getLong("value"))
                "string_array" -> {
                    val values = extra.getJSONArray("value")
                    intent.putExtra(key, Array(values.length()) { resolve(values.getString(it)) })
                }
                else -> throw InvalidSpec("extra $key has unknown type $type")
            }
        }

        // NEW_TASK is required when starting an activity from the application context.
        var flags = Intent.FLAG_ACTIVITY_NEW_TASK
        val names = spec.optJSONArray("flags") ?: JSONArray()
        for (i in 0 until names.length()) {
            val name = names.getString(i)
            flags = flags or (FLAGS[name] ?: throw InvalidSpec("unknown intent flag $name"))
        }
        if (grants.isNotEmpty()) {
            flags = flags or Intent.FLAG_GRANT_READ_URI_PERMISSION
            intent.clipData = ClipData.newRawUri("", grants[0]).apply {
                grants.drop(1).forEach { addItem(ClipData.Item(it)) }
            }
        }
        intent.addFlags(flags)
        return intent
    }

    /**
     * Starts [intent] on [displayId], or on the default display when that is null or Android
     * refuses the display. Returns the display used, or null for the default one.
     */
    private fun start(context: Context, intent: Intent, displayId: Int?): Int? {
        if (displayId == null) {
            context.startActivity(intent)
            return null
        }
        val am = context.getSystemService(ActivityManager::class.java)
        val allowed = try {
            am.isActivityStartAllowedOnDisplay(context, displayId, intent)
        } catch (e: Exception) {
            Log.w(TAG, "Cannot check display $displayId: ${e.message}")
            false
        }
        if (!allowed) {
            Log.w(TAG, "Launch not allowed on display $displayId; using the default display")
            context.startActivity(intent)
            return null
        }
        return try {
            val options = ActivityOptions.makeBasic().setLaunchDisplayId(displayId)
            context.startActivity(intent, options.toBundle())
            displayId
        } catch (e: ActivityNotFoundException) {
            throw e
        } catch (e: Exception) {
            Log.w(TAG, "Launch on display $displayId failed (${e.message}); using the default display")
            context.startActivity(intent)
            null
        }
    }

    private fun failed(code: String, e: Exception): String {
        Log.w(TAG, "Launch failed ($code)", e)
        return JSONObject()
            .put("status", "failed")
            .put("code", code)
            .put("message", e.message ?: e.javaClass.simpleName)
            .toString()
    }

    private fun JSONObject.optStringOrNull(name: String): String? =
        if (isNull(name)) null else getString(name)

    private fun JSONObject.optIntOrNull(name: String): Int? =
        if (isNull(name)) null else getInt(name)
}
