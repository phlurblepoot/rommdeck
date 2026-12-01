import 'dart:io' show Platform;

import 'package:file_selector_platform_interface/file_selector_platform_interface.dart';
import 'package:flutter/services.dart';
import 'package:path_provider/path_provider.dart';

/// Small platform calls that are not part of the Rust core.
abstract interface class PlatformServices {
  /// Whether the app may read and write shared storage (Android's "All files
  /// access"). Null when the platform has no such permission (desktop).
  Future<bool?> hasAllFilesAccess();

  /// Opens the system screen that grants all-files access.
  Future<void> requestAllFilesAccess();

  /// Whether the OS has a folder picker RommDeck can show (desktop). Android
  /// has none: files RommDeck saves for the user go to a fixed folder there.
  bool get hasFolderPicker;

  /// Asks the user for a folder with the OS dialog, starting in Downloads.
  /// Null when cancelled.
  Future<String?> pickFolder({required String confirmButtonText});

  /// Android: the app's own folder in shared storage
  /// (`Android/data/<app>/files`), which a computer can reach over USB. Null
  /// elsewhere, or when shared storage is not available.
  Future<String?> appFilesFolder();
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

  @override
  bool get hasFolderPicker =>
      Platform.isWindows || Platform.isLinux || Platform.isMacOS;

  /// The desktop file_selector implementation (the app depends on the
  /// desktop plugins only: see pubspec.yaml).
  @override
  Future<String?> pickFolder({required String confirmButtonText}) async {
    String? downloads;
    try {
      downloads = (await getDownloadsDirectory())?.path;
    } on Object {
      // No Downloads folder: the dialog opens wherever the OS chooses.
    }
    return FileSelectorPlatform.instance.getDirectoryPathWithOptions(
      FileDialogOptions(
        initialDirectory: downloads,
        confirmButtonText: confirmButtonText,
        canCreateDirectories: true,
      ),
    );
  }

  @override
  Future<String?> appFilesFolder() async {
    if (!Platform.isAndroid) return null;
    try {
      return (await getExternalStorageDirectory())?.path;
    } on Object {
      return null;
    }
  }
}
