import 'package:flutter/services.dart';

/// Small platform calls that are not part of the Rust core.
abstract interface class PlatformServices {
  /// Whether the app may read and write shared storage (Android's "All files
  /// access"). Null when the platform has no such permission (desktop).
  Future<bool?> hasAllFilesAccess();

  /// Opens the system screen that grants all-files access.
  Future<void> requestAllFilesAccess();
}

/// Talks to the Android glue over `dev.rommdeck/platform`. On platforms where
/// the channel is not implemented every call reports "not applicable".
class ChannelPlatformServices implements PlatformServices {
  const ChannelPlatformServices();

  static const _channel = MethodChannel('dev.rommdeck/platform');

  @override
  Future<bool?> hasAllFilesAccess() async {
    try {
      return await _channel.invokeMethod<bool>('hasAllFilesAccess');
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  @override
  Future<void> requestAllFilesAccess() async {
    try {
      await _channel.invokeMethod<void>('requestAllFilesAccess');
    } on MissingPluginException {
      // Desktop: nothing to ask for.
    } on PlatformException {
      // The settings screen could not be opened; the onboarding step lets the
      // user retry or skip.
    }
  }
}
