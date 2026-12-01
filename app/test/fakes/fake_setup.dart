import 'package:rommdeck/core/bridge.dart';

/// Search and setup in the fake core (`api::search`, `api::setup`), shaped
/// like the demo: a name search ranked exact, prefix, then the rest; a
/// recent-search list; the wizard's resume rule; the library-folder checks
/// (Android's app-private folders refused); RetroArch's save folder unknown
/// until confirmed; and the device's name.
mixin FakeSetup {
  // Provided by FakeBridge.
  List<String> get calls;
  List<GameTile> get games;
  bool get paired;
  List<GameTile> select(LibraryQuery query);
  Future<List<PlatformTile>> platforms();
  Future<LibraryFolders> libraryFolders();

  List<String> recentSearches = ['harbor'];

  /// The wizard finished (the fake starts at Home when paired).
  bool onboardingDone = true;
  int firstSyncPolls = 0;

  /// First-sync polls until the library is ready.
  int firstSyncAfter = 2;

  String deviceName = 'Test device';
  bool renameReachesServer = true;
  List<LibraryRootInfo> roots = [
    LibraryRootInfo(
      id: 1,
      path: '/storage/emulated/0/RommDeck/Library',
      freeBytes: BigInt.from(96) << 30,
      usedByGames: BigInt.from(3) << 30,
    ),
  ];
  int? defaultRoot = 1;
  String proposedRoot = '/storage/emulated/0/RommDeck/Library';
  bool retroarchConfirmed = false;

  /// The fake is a desktop: nothing to check unless a test says so.
  RetroArchSaveStatus retroarchStatus = const RetroArchSaveStatus.notNeeded();

  // ---------- Search ----------

  static int _rank(String name, String q) {
    final n = name.toLowerCase();
    if (n == q) return 0;
    if (n.startsWith(q)) return 1;
    return 2;
  }

  Future<SearchResults> search(
    String text,
    SearchFilters filters, {
    int offset = 0,
    int limit = 48,
  }) async {
    calls.add(
      'search "$text" ${filters.platformId} ${filters.installedOnly} '
      '${filters.favoritesOnly} $offset',
    );
    final q = text.trim().toLowerCase();
    if (q.isEmpty) {
      return SearchResults(
        games: const [],
        matches: const [],
        total: 0,
        offset: offset,
        platforms: const [],
        collections: const [],
        tookMicros: BigInt.zero,
      );
    }
    final found =
        select(
              LibraryQuery(
                platformId: filters.platformId,
                installedOnly: filters.installedOnly,
                favoritesOnly: filters.favoritesOnly,
                sort: LibrarySort.name,
                reverse: false,
              ),
            )
            .where(
              (g) => '${g.name} ${g.platformName}'.toLowerCase().contains(q),
            )
            .toList()
          ..sort((a, b) {
            final r = _rank(a.name, q).compareTo(_rank(b.name, q));
            return r != 0 ? r : a.name.compareTo(b.name);
          });
    final page = found.skip(offset).take(limit).toList();
    final first = offset == 0;
    final platformHits = first && filters.platformId == null
        ? (await platforms()).where(
            (p) => p.name.toLowerCase().contains(q) || p.slug == q,
          )
        : const <PlatformTile>[];
    final collections = first
        ? (await libraryFolders()).collections.where(
            (c) => (c.name ?? '').toLowerCase().contains(q),
          )
        : const <LibraryFolder>[];
    return SearchResults(
      games: page,
      matches: [
        for (final g in page)
          switch (_rank(g.name, q)) {
            0 => SearchMatch.exact,
            1 => SearchMatch.prefix,
            _ => SearchMatch.inOrder,
          },
      ],
      total: found.length,
      offset: offset,
      platforms: platformHits.toList(),
      collections: collections.toList(),
      tookMicros: BigInt.from(120),
    );
  }

  Future<List<String>> searchRecent() async => List.of(recentSearches);

  Future<List<String>> searchRemember(String text) async {
    calls.add('searchRemember $text');
    final t = text.trim();
    if (t.isNotEmpty) {
      recentSearches = [
        t,
        ...recentSearches.where((r) => r.toLowerCase() != t.toLowerCase()),
      ].take(8).toList();
    }
    return List.of(recentSearches);
  }

  Future<void> searchClearRecent() async {
    calls.add('searchClearRecent');
    recentSearches = [];
  }

  // ---------- Onboarding ----------

  List<OnboardingStep> onboardingSteps() => OnboardingStep.values;

  Future<OnboardingStatus> onboardingStatus() async => OnboardingStatus(
    resume: !paired
        ? OnboardingStep.welcome
        : (onboardingDone ? null : OnboardingStep.libraryFolder),
    completed: onboardingDone,
  );

  Future<void> onboardingFinish() async {
    calls.add('onboardingFinish');
    onboardingDone = true;
  }

  Future<FirstSyncStatus> firstSyncStatus() async {
    firstSyncPolls++;
    final ready = onboardingDone || firstSyncPolls > firstSyncAfter;
    return FirstSyncStatus(
      ready: ready,
      syncing: !ready,
      online: true,
      progress: ready
          ? null
          : SyncProgress(
              done: firstSyncPolls * 10,
              total: 40,
              label: 'Super Nintendo',
            ),
    );
  }

  Future<bool> pairCancel() async {
    calls.add('pairCancel');
    return true;
  }

  // ---------- Library folders ----------

  RootCheckInfo _check(String path, bool? access) {
    final p = path.trim();
    final RootProblemKind? problem = p.isEmpty
        ? RootProblemKind.empty
        : (p.startsWith('/data/') || p.contains('/Android/data/'))
        ? RootProblemKind.hiddenFromEmulators
        : (p.startsWith('/storage') && access == false)
        ? RootProblemKind.needsAccess
        : null;
    final id = roots.where((r) => r.path == p).firstOrNull?.id;
    return RootCheckInfo(
      path: p,
      exists: id != null,
      freeBytes: p.isEmpty ? null : BigInt.from(96) << 30,
      lowSpace: false,
      problem: problem,
      message: switch (problem) {
        null => null,
        RootProblemKind.empty => 'Choose a folder.',
        RootProblemKind.hiddenFromEmulators =>
          "Emulators can't open games in this folder.",
        RootProblemKind.needsAccess =>
          'RommDeck needs "All files access" to keep games in shared storage.',
        _ => "RommDeck can't write to this folder.",
      },
      needsAllFilesAccess: p.startsWith('/storage'),
      rootId: id,
      isDefault: id != null && id == defaultRoot,
    );
  }

  Future<RootCheckInfo> libraryRootProposal({bool? allFilesAccess}) async =>
      _check(proposedRoot, allFilesAccess);

  Future<RootCheckInfo> checkLibraryRoot(
    String path, {
    bool? allFilesAccess,
  }) async {
    calls.add('checkLibraryRoot $path');
    return _check(path, allFilesAccess);
  }

  Future<RootCheckInfo> useLibraryRoot(
    String path, {
    bool? allFilesAccess,
  }) async {
    calls.add('useLibraryRoot $path');
    final check = _check(path, allFilesAccess);
    if (check.message != null) throw check.message!;
    var id = check.rootId;
    if (id == null) {
      id = roots.length + 1;
      roots = [
        ...roots,
        LibraryRootInfo(
          id: id,
          path: check.path,
          freeBytes: BigInt.from(96) << 30,
          usedByGames: BigInt.zero,
        ),
      ];
    }
    defaultRoot = id;
    return _check(path, allFilesAccess);
  }

  Future<int?> defaultLibraryRoot() async => defaultRoot;

  Future<void> setDefaultLibraryRoot(int rootId) async {
    calls.add('setDefaultLibraryRoot $rootId');
    defaultRoot = rootId;
  }

  // ---------- RetroArch (P11) ----------

  RetroArchCheckInfo _retroarch() => RetroArchCheckInfo(
    status: retroarchConfirmed
        ? const RetroArchSaveStatus.confirmed()
        : retroarchStatus,
    suggestedSaves: '/storage/emulated/0/RetroArch/saves',
    suggestedStates: '/storage/emulated/0/RetroArch/states',
  );

  Future<RetroArchCheckInfo> retroarchCheck() async => _retroarch();

  Future<RetroArchCheckInfo> retroarchConfirmSaves() async {
    calls.add('retroarchConfirmSaves');
    retroarchConfirmed = true;
    return _retroarch();
  }

  // ---------- This device ----------

  Future<RenameResult> renameDevice(String name) async {
    calls.add('renameDevice $name');
    deviceName = name.trim();
    return RenameResult(
      name: deviceName,
      onServer: renameReachesServer,
      message: renameReachesServer
          ? null
          : 'Saved on this device. RomM gets the new name the next time this '
                'device pairs.',
    );
  }
}
