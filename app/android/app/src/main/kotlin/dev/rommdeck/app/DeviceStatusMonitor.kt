package dev.rommdeck.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.BatteryManager

/**
 * Reports the battery and the network to Rust for the status bar (design 05 §5.1). Both are
 * pushed when they change, never polled: the battery from the sticky `ACTION_BATTERY_CHANGED`
 * broadcast, the network from [ConnectivityManager]'s default-network callback. Rust keeps the
 * last report (`rd_platform::device`) and forwards changes to Flutter as an app event.
 *
 * The network codes match `rd_platform::device::network_code`. Main thread only.
 */
class DeviceStatusMonitor(context: Context) {
    private val app = context.applicationContext
    private val connectivity = app.getSystemService(ConnectivityManager::class.java)

    private var batteryLevel = -1
    private var plugged = false
    private var network = NETWORK_UNKNOWN
    private var started = false

    private val batteryReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = onBattery(intent)
    }

    private val networkCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onCapabilitiesChanged(net: Network, caps: NetworkCapabilities) {
            setNetwork(networkCode(caps))
        }

        override fun onLost(net: Network) {
            setNetwork(NETWORK_NONE)
        }
    }

    fun start() {
        if (started) return
        started = true
        // Sticky: the current state comes back at once.
        app.registerReceiver(batteryReceiver, IntentFilter(Intent.ACTION_BATTERY_CHANGED))?.let(::onBattery)
        val caps = connectivity?.activeNetwork?.let { connectivity.getNetworkCapabilities(it) }
        setNetwork(if (caps == null) NETWORK_NONE else networkCode(caps))
        try {
            connectivity?.registerDefaultNetworkCallback(networkCallback)
        } catch (e: RuntimeException) {
            // Too many callbacks registered, or no permission: the icon stays as first read.
        }
    }

    fun stop() {
        if (!started) return
        started = false
        try {
            app.unregisterReceiver(batteryReceiver)
        } catch (e: IllegalArgumentException) {
            // Not registered.
        }
        try {
            connectivity?.unregisterNetworkCallback(networkCallback)
        } catch (e: IllegalArgumentException) {
            // Not registered.
        }
    }

    private fun onBattery(intent: Intent) {
        val present = intent.getBooleanExtra(BatteryManager.EXTRA_PRESENT, true)
        val level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, -1)
        val percent = if (!present || level < 0 || scale <= 0) -1 else level * 100 / scale
        setBattery(percent, intent.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0)
    }

    // The battery broadcast also fires for temperature and voltage: only real changes go to
    // Rust. The network callback runs on another thread, hence the lock.
    @Synchronized
    private fun setBattery(level: Int, plugged: Boolean) {
        if (level == batteryLevel && plugged == this.plugged) return
        batteryLevel = level
        this.plugged = plugged
        send()
    }

    @Synchronized
    private fun setNetwork(code: Int) {
        if (code == network) return
        network = code
        send()
    }

    private fun send() {
        if (RommDeckNative.isReady) RommDeckNative.deviceStatus(batteryLevel, plugged, network)
    }

    private fun networkCode(caps: NetworkCapabilities): Int = when {
        caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) -> NETWORK_ETHERNET
        caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> NETWORK_WIFI
        caps.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> NETWORK_CELLULAR
        else -> NETWORK_OTHER
    }

    private companion object {
        const val NETWORK_UNKNOWN = -1
        const val NETWORK_NONE = 0
        const val NETWORK_WIFI = 1
        const val NETWORK_ETHERNET = 2
        const val NETWORK_CELLULAR = 3
        const val NETWORK_OTHER = 4
    }
}
