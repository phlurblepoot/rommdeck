/// Words for the codes the Rust core returns (design 05 §5.10): the core
/// says *what* happened as a code with values (`Notice`, `LaunchError`,
/// `DownloadFailure`, `DownloadState`, …), and these functions say it in the
/// language shown. Technical details (OS and server errors, file names)
/// are passed through as they are.
library;

import 'dart:io' show Platform;

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show AnyhowException;

import '../core/bridge.dart';
import '../core/format.dart';
import 'l10n.dart';

/// An error's technical detail, without the bridge's wrapper.
String describeError(Object error) =>
    error is AnyhowException ? error.message : '$error';

/// A toast from the core.
String noticeText(AppLocalizations l, Notice notice) => switch (notice) {
  Notice_SaveUploaded() => l.noticeSaveUploaded,
  Notice_SaveDownloaded() => l.noticeSaveDownloaded,
  Notice_SavedOffline() => l.noticeSavedOffline,
  Notice_SignInRefused() => l.noticeSignInRefused,
  Notice_SavesUnreadable(:final reason) => l.noticeSavesUnreadable(reason),
  Notice_DownloadFailed(:final gameName, :final failure) =>
    l.noticeDownloadFailed(gameName, downloadFailureText(l, failure)),
  Notice_DownloadedNeedsEmulator(:final platformName) =>
    l.noticeDownloadedNeedsEmulator(platformName),
  Notice_DownloadedFilesMissing() => l.noticeDownloadedFilesMissing,
  Notice_LaunchFailed(:final error) => launchErrorText(l, error),
  Notice_SessionSaveFailed(:final detail) => l.noticeSessionSaveFailed(detail),
  Notice_RemovalsHeld(:final count) => l.noticeRemovalsHeld(count),
  Notice_KeystoreUnavailable() => l.noticeKeystoreUnavailable,
  Notice_ConflictAnswered(:final choice) => switch (choice) {
    ConflictChoiceDto.keepMine => l.noticeConflictKeptMine,
    ConflictChoiceDto.useTheirs => l.noticeConflictUsedTheirs,
    ConflictChoiceDto.keepBoth => l.noticeConflictKeptBoth,
    ConflictChoiceDto.playWithoutSync => l.noticeConflictPlayedWithoutSync,
  },
  Notice_SyncFinished(:final games) => l.noticeSyncFinished(games),
};

/// Why a game did not start.
String launchErrorText(AppLocalizations l, LaunchError error) =>
    switch (error) {
      LaunchError_AlreadyRunning() => l.launchErrorAlreadyRunning,
      LaunchError_PrivateInstall() => l.launchErrorPrivateInstall,
      LaunchError_WrongInstall(:final emulator) => l.launchErrorWrongInstall(
        emulator,
      ),
      LaunchError_NeedsExtraction(:final player) =>
        l.launchErrorNeedsExtraction(player),
      LaunchError_NeedsPlaylist(:final player) => l.launchErrorNeedsPlaylist(
        player,
      ),
      LaunchError_Setup(:final detail) => l.launchErrorSetup(detail),
      LaunchError_Prepare(:final detail) => l.launchErrorPrepare(detail),
      LaunchError_StartFailed(:final detail) => l.launchErrorStartFailed(
        detail,
      ),
      LaunchError_ConflictNotResolved(:final detail) =>
        l.launchErrorConflictNotResolved(detail),
    };

/// Why a download failed (a short sentence, without the game's name).
String downloadFailureText(AppLocalizations l, DownloadFailure failure) =>
    switch (failure) {
      DownloadFailure_Offline() => l.downloadFailureOffline,
      DownloadFailure_Server(:final detail) => l.downloadFailureServer(detail),
      DownloadFailure_NotOnServer() => l.downloadFailureNotOnServer,
      DownloadFailure_SignInRefused() => l.downloadFailureSignInRefused,
      DownloadFailure_DiskFull() => l.downloadFailureDiskFull,
      DownloadFailure_NotEnoughSpace(:final needed, :final available) =>
        l.downloadFailureNotEnoughSpace(
          formatBytes(l, needed),
          formatBytes(l, available),
        ),
      DownloadFailure_WriteFailed(:final detail) =>
        l.downloadFailureWriteFailed(detail),
      DownloadFailure_Checksum(:final detail) => l.downloadFailureChecksum(
        detail,
      ),
      DownloadFailure_ExtractFailed(:final detail) =>
        l.downloadFailureExtractFailed(detail),
      DownloadFailure_ChangedOnServer(:final file) =>
        l.downloadFailureChangedOnServer(file),
      DownloadFailure_Interrupted(:final detail) =>
        l.downloadFailureInterrupted(detail),
      DownloadFailure_Other(:final detail) =>
        detail.isEmpty ? l.downloadFailureUnknown : detail,
    };

/// A download's state, as the queue shows it.
String downloadStateText(AppLocalizations l, DownloadState state) =>
    switch (state) {
      DownloadState.queued => l.downloadStateQueued,
      DownloadState.downloading => l.downloadStateDownloading,
      DownloadState.paused => l.downloadStatePaused,
      DownloadState.verifying => l.downloadStateVerifying,
      DownloadState.extracting => l.downloadStateExtracting,
      DownloadState.failed => l.downloadStateFailed,
    };

/// A game's install state in a few words.
String installLabel(AppLocalizations l, InstallStatus s) => switch (s) {
  InstallStatus_Installed() => l.installInstalled,
  InstallStatus_Downloading(:final progress) => l.installDownloading(
    (progress * 100).round(),
  ),
  InstallStatus_Paused() => l.installPaused,
  InstallStatus_Queued() => l.installQueued,
  InstallStatus_Failed() => l.installFailed,
  InstallStatus_Missing() => l.installMissing,
  InstallStatus_Orphaned() => l.installOrphaned,
  InstallStatus_NotInstalled() => l.installNotInstalled,
};

String saveStatusLabel(AppLocalizations l, SyncBadge b) => switch (b) {
  SyncBadge.synced => l.saveStatusSynced,
  SyncBadge.pending => l.saveStatusPending,
  SyncBadge.conflict => l.saveStatusConflict,
  SyncBadge.offline => l.saveStatusOffline,
  SyncBadge.none => l.saveStatusNone,
};

/// Parts of a screen-reader label, joined as the language lists things
/// ("Lantern Keep, Nintendo Entertainment System, installed").
String a11yList(AppLocalizations l, Iterable<String?> parts) => parts
    .whereType<String>()
    .where((p) => p.isNotEmpty)
    .reduce((a, b) => l.a11yJoin(a, b));

/// What a screen reader says about a game tile: its name, platform,
/// install state, and favourite and save state when they matter
/// ("Lantern Keep, Nintendo Entertainment System, installed, favourite").
/// [progress] is the live download progress, when known.
String gameSemanticLabel(
  AppLocalizations l,
  GameTile tile, {
  double? progress,
  bool platform = true,
}) {
  final percent = ((progress ?? 0) * 100).round();
  final install = switch (tile.install) {
    InstallStatus_Installed() => l.a11yInstalled,
    InstallStatus_Downloading(:final progress) => l.a11yDownloading(
      progress == 0 ? percent : (progress * 100).round(),
    ),
    InstallStatus_Paused(:final progress) => l.a11yPaused(
      (progress * 100).round(),
    ),
    InstallStatus_Queued() => l.a11yQueued,
    InstallStatus_Failed() => l.a11yDownloadFailed,
    InstallStatus_Missing() => l.a11yFilesMissing,
    InstallStatus_Orphaned() => l.a11yRemovedFromRomm,
    InstallStatus_NotInstalled() => l.a11yNotDownloaded,
  };
  return a11yList(l, [
    tile.name,
    if (platform) tile.platformName,
    install,
    if (tile.favorite) l.a11yFavourite,
    switch (tile.sync_) {
      SyncBadge.conflict => l.a11ySaveConflict,
      SyncBadge.pending => l.a11ySaveWaiting,
      _ => null,
    },
  ]);
}

/// Why a game's saves wait to sync (`SyncWaitReason`), with the core's
/// technical detail when it gives one.
String syncWaitReasonText(
  AppLocalizations l,
  SyncWaitReason reason,
  String? detail,
) => switch (reason) {
  SyncWaitReason.upload => l.syncStateWaiting,
  SyncWaitReason.offline => l.syncWaitOffline,
  SyncWaitReason.retry =>
    detail == null ? l.syncWaitRetry : l.syncWaitRetryDetail(detail),
  SyncWaitReason.reconnect => l.syncWaitReconnect,
  SyncWaitReason.unreadable =>
    detail == null ? l.syncWaitUnreadable : l.syncWaitUnreadableDetail(detail),
};

/// A library folder's name: its volume when the core knows it, else its
/// path.
String storageRootName(AppLocalizations l, StorageRoot r) => switch (r.volume) {
  StorageVolume.internal => l.storageInternal,
  StorageVolume.sdCard => l.storageSdCard,
  null => r.root.path,
};

/// Why a folder cannot hold the library (`RootProblemKind`).
String rootProblemText(AppLocalizations l, RootProblemKind kind) =>
    switch (kind) {
      RootProblemKind.empty => l.rootProblemEmpty,
      RootProblemKind.hiddenFromEmulators => l.rootProblemHidden,
      RootProblemKind.needsAccess => l.rootProblemNeedsAccess,
      RootProblemKind.notAFolder => l.rootProblemNotAFolder,
      RootProblemKind.notWritable =>
        Platform.isAndroid
            ? l.rootProblemNotWritableAndroid
            : l.rootProblemNotWritable,
    };
