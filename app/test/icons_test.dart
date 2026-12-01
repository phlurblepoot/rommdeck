import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rommdeck/widgets/rd_icon_view.dart';

/// The icon sets the looks name (docs/design/looks/*.json), by look.
Map<String, String> _lookSets() {
  final dir = Directory('../docs/design/looks');
  return {
    for (final f in dir.listSync().whereType<File>())
      if (f.path.endsWith('.json'))
        f.uri.pathSegments.last.replaceAll('.json', ''):
            (jsonDecode(f.readAsStringSync())
                    as Map<String, dynamic>)['look']['icons']['set']
                as String,
  };
}

/// Icons a set draws from Tabler instead of its own glyphs.
Set<RdIcon> _fallbacks(String set) => {
  for (final icon in RdIcon.values)
    if (!iconAsset(set, icon).startsWith('assets/icons/$set/')) icon,
};

void main() {
  test('Tabler, the default set, draws the whole vocabulary', () {
    expect(_fallbacks(kDefaultIconSet), isEmpty);
    for (final icon in RdIcon.values) {
      final file = File(iconAsset(kDefaultIconSet, icon));
      expect(file.existsSync(), isTrue, reason: '${file.path} is missing');
      expect(file.readAsStringSync(), contains('<svg'));
    }
    expect(File('assets/icons/tabler/LICENSE').existsSync(), isTrue);
  });

  test('every look names a set; the sets not bundled yet fall back whole', () {
    // Bundled sets and the icons each draws from Tabler. A set added by
    // tool/icons/extract_icons.py moves from `notYetBundled` to here with
    // its fallbacks listed.
    const bundled = <String, Set<RdIcon>>{'tabler': {}};
    // TODO(M2): extract these sets (tool/icons/extract_icons.py, SETS).
    const notYetBundled = {
      'lucide',
      'phosphor',
      'iconoir',
      'remix',
      'pixelarticons',
      'ionicons',
      'bootstrap',
      'mingcute',
      'carbon',
    };
    final sets = _lookSets();
    expect(sets, hasLength(13));
    expect(sets['frost'], kDefaultIconSet);
    for (final set in sets.values.toSet()) {
      if (bundled.containsKey(set)) {
        expect(_fallbacks(set), bundled[set], reason: set);
      } else {
        expect(notYetBundled, contains(set), reason: '$set is not listed');
        expect(_fallbacks(set), RdIcon.values.toSet(), reason: set);
      }
    }
    expect(kIconSubsets.keys.toSet(), bundled.keys.toSet());
  });

  test('vocabulary icons travel as IconData and come back', () {
    // (key, vocabulary icon): the first, a middle one and the last.
    final table = [
      (RdIcons.home, RdIcon.home),
      (RdIcons.heart, RdIcon.heart),
      (RdIcons.refresh, RdIcon.refresh),
    ];
    for (final (data, icon) in table) {
      expect(rdIconOf(data), icon);
    }
    expect(RdIcon.values.last, RdIcon.refresh);
    expect(rdIconOf(Icons.add), isNull, reason: 'Material icons draw as fonts');
  });
}
