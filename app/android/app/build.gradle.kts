plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    namespace = "dev.rommdeck.app"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        // TODO: Specify your own unique Application ID (https://developer.android.com/studio/build/application-id.html).
        applicationId = "dev.rommdeck.app"
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        minSdk = 29
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    // Release builds must all be signed with one key, or Android refuses to
    // update one with another (design 08, Android). CI passes the owner's
    // keystore through these variables (from GitHub Actions secrets). Without
    // them, release builds fall back to the debug key, which differs per
    // machine: fine for local testing, but such builds cannot update each other.
    val releaseKeystore = System.getenv("ROMMDECK_KEYSTORE_FILE")?.takeIf { it.isNotBlank() }
    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = System.getenv("ROMMDECK_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ROMMDECK_KEY_ALIAS")
                keyPassword = System.getenv("ROMMDECK_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.getByName(if (releaseKeystore != null) "release" else "debug")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

// ---------- rustls-platform-verifier's Kotlin component ----------
// The Rust core checks TLS certificates with Android's trust manager through
// rustls-platform-verifier (design 01 §1.7), which needs this AAR in the app and
// is initialised from RommDeckNative.init. Set up as the crate's README describes:
// the AAR version must equal the version of the rustls-platform-verifier-android
// crate in core/Cargo.lock. (The README's dependency line says group "rustls"; the
// published group is "org.rustls".)
repositories {
    // Offline or sandboxed builds can use a local copy of the Maven repository: a checkout
    // of the crate repository's maven-archive branch, directory android-release-support/maven,
    // given as -PrustlsPlatformVerifierMaven=<dir> or RUSTLS_PLATFORM_VERIFIER_MAVEN=<dir>.
    val localVerifierMaven = providers.gradleProperty("rustlsPlatformVerifierMaven")
        .orElse(providers.environmentVariable("RUSTLS_PLATFORM_VERIFIER_MAVEN"))
        .orNull
    if (localVerifierMaven != null) {
        maven {
            url = uri(localVerifierMaven)
            content { includeGroup("org.rustls") }
        }
    }
    maven {
        url = uri("https://github.com/rustls/rustls-platform-verifier/raw/maven-archive/android-release-support/maven/")
        content { includeGroup("org.rustls") }
    }
}

abstract class RustlsVersion : ValueSource<String, RustlsVersion.Params> {
    interface Params : ValueSourceParameters {
        val lockFile: RegularFileProperty
    }

    companion object {
        const val CRATE_NAME = "rustls-platform-verifier-android"
    }

    override fun obtain(): String {
        val version = parameters.lockFile.get().asFile.readLines().let { lines ->
            val nameIdx = lines.indexOfFirst { it.trim() == "name = \"$CRATE_NAME\"" }
            if (nameIdx < 0) {
                null
            } else {
                lines.drop(nameIdx + 1)
                    .firstOrNull { it.trimStart().startsWith("version = ") }
                    ?.substringAfter('"', "")
                    ?.substringBefore('"', "")
                    ?.takeIf { it.isNotEmpty() }
            }
        }
        return version ?: error("$CRATE_NAME not found in Cargo.lock")
    }
}

val rustlsPlatformVerifierVersion = providers.of(RustlsVersion::class.java) {
    parameters.lockFile.set(layout.projectDirectory.file("../../../core/Cargo.lock"))
}

configurations.configureEach {
    resolutionStrategy.eachDependency {
        if (requested.group == "org.rustls" && requested.name == "rustls-platform-verifier") {
            useVersion(rustlsPlatformVerifierVersion.get())
            because("native component version must be identical to version of ${RustlsVersion.CRATE_NAME}")
        }
    }
}

dependencies {
    // Unversioned on purpose: the version comes from core/Cargo.lock (above).
    implementation("org.rustls:rustls-platform-verifier")
    // FileProvider, for the content:// URIs handed to emulators (Launcher.kt).
    implementation("androidx.core:core:1.13.1")
}
