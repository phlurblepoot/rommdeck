package dev.rommdeck.app

import android.content.pm.PackageManager
import android.os.Build

/** Package queries for emulator detection (design 04 §4.3). Called by Rust (`AndroidPackageQuery`). */
object Packages {
    /** The subset of [packages] that is installed and enabled, in the same order. */
    @JvmStatic
    fun installed(packages: Array<String>): Array<String> {
        val pm = RommDeckNative.appContext.packageManager
        return packages.filter { isInstalled(pm, it) }.toTypedArray()
    }

    private fun isInstalled(pm: PackageManager, name: String): Boolean = try {
        val info = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            pm.getApplicationInfo(name, PackageManager.ApplicationInfoFlags.of(0))
        } else {
            @Suppress("DEPRECATION")
            pm.getApplicationInfo(name, 0)
        }
        info.enabled
    } catch (e: PackageManager.NameNotFoundException) {
        false
    }
}
