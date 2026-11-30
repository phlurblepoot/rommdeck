# Applied to release builds (the Flutter Gradle plugin adds this file automatically).

# Rust calls these by name over JNI (core/crates/rd-platform/src/android.rs), and the
# native methods of RommDeckNative are bound by name (core/crates/rd-bridge/src/android.rs).
-keep class dev.rommdeck.app.RommDeckNative { *; }
-keep class dev.rommdeck.app.Launcher { public static *; }
-keep class dev.rommdeck.app.Packages { public static *; }
-keep class dev.rommdeck.app.SecretStore { public static *; }

# rustls-platform-verifier's Kotlin component is only reached from Rust over JNI.
-keep, includedescriptorclasses class org.rustls.platformverifier.** { *; }
