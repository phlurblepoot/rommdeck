import 'package:flutter/foundation.dart';

import '../nav/spatial.dart' show NavDirection;

/// RommDeck's on-screen keyboard (design 05 §5.6): its keys, pages and
/// grid navigation, without any widgets.
///
/// Two pages, letters and symbols, each five rows ten units wide; the
/// bottom row is Shift, the page switch, Space, Backspace and Done. A row
/// of suggestions (recent searches, or address snippets) sits above when
/// there are any. Moving up or down keeps the horizontal position; every
/// direction wraps around.

enum OskKeyKind { char, shift, page, space, backspace, done }

@immutable
class OskKey {
  const OskKey.char(this.lower, [String? upper])
    : upper = upper ?? lower,
      kind = OskKeyKind.char,
      width = 1;

  const OskKey.special(this.kind, this.width) : lower = '', upper = '';

  final OskKeyKind kind;

  /// What it types (letters page, shift off / on).
  final String lower;
  final String upper;

  /// In units; a row is [OskLayout.rowUnits] wide.
  final double width;

  String text({required bool shifted}) => shifted ? upper : lower;
}

enum OskPage { letters, symbols }

/// What the field is for: URLs get `/` and `:` on the letters page.
enum OskVariant { text, url }

/// A suggestion above the keys.
@immutable
class OskSuggestion {
  /// A recent search: choosing it replaces the text.
  const OskSuggestion.replace(this.label) : text = label, replace = true;

  /// A snippet (`https://`, `.local`): choosing it types it at the cursor.
  const OskSuggestion.insert(this.label, [String? text])
    : text = text ?? label,
      replace = false;

  final String label;
  final String text;
  final bool replace;

  @override
  bool operator ==(Object other) =>
      other is OskSuggestion &&
      other.label == label &&
      other.text == text &&
      other.replace == replace;

  @override
  int get hashCode => Object.hash(label, text, replace);
}

/// Snippets offered while typing a server address.
const kUrlSnippets = [
  OskSuggestion.insert('https://'),
  OskSuggestion.insert('http://'),
  OskSuggestion.insert('.local'),
  OskSuggestion.insert(':8080'),
  OskSuggestion.insert('.com'),
  OskSuggestion.insert('/'),
];

abstract final class OskLayout {
  static const double rowUnits = 10;

  static List<OskKey> _chars(String lower, [String? upper]) => [
    for (var i = 0; i < lower.length; i++)
      OskKey.char(lower[i], upper == null ? null : upper[i]),
  ];

  static const _bottom = [
    OskKey.special(OskKeyKind.shift, 1.5),
    OskKey.special(OskKeyKind.page, 1.5),
    OskKey.special(OskKeyKind.space, 4),
    OskKey.special(OskKeyKind.backspace, 1.5),
    OskKey.special(OskKeyKind.done, 1.5),
  ];

  /// The key rows of a page (without the suggestions row).
  static List<List<OskKey>> rows(
    OskPage page, {
    OskVariant variant = OskVariant.text,
  }) {
    final url = variant == OskVariant.url;
    return switch (page) {
      OskPage.letters => [
        _chars('1234567890', '1234567890'),
        _chars('qwertyuiop', 'QWERTYUIOP'),
        url
            ? _chars('asdfghjkl:', 'ASDFGHJKL:')
            : _chars("asdfghjkl'", "ASDFGHJKL'"),
        url
            ? _chars('zxcvbnm./-', 'ZXCVBNM./-')
            : _chars('zxcvbnm,.-', 'ZXCVBNM,.-'),
        _bottom,
      ],
      OskPage.symbols => [
        _chars('1234567890', '1234567890'),
        _chars('!@#\$%^&*()', '!@#\$%^&*()'),
        _chars('-_=+[]{};:', '-_=+[]{};:'),
        _chars('/\\|~`"<>?,', '/\\|~`"<>?,'),
        _bottom,
      ],
    };
  }

  /// Where focus starts: the first letter row's first key (`q`).
  static const OskPos start = OskPos(1, 0);
}

/// A key's place: its row (0 is the suggestions row when there is one) and
/// its index in the row.
@immutable
class OskPos {
  const OskPos(this.row, this.col);

  final int row;
  final int col;

  @override
  bool operator ==(Object other) =>
      other is OskPos && other.row == row && other.col == col;

  @override
  int get hashCode => Object.hash(row, col);

  @override
  String toString() => 'OskPos($row, $col)';
}

/// Grid navigation over rows of keys of different widths. Each row is a
/// list of widths that sum to the same total.
class OskGrid {
  OskGrid(this.rows) : assert(rows.isNotEmpty);

  /// Each row's key widths.
  final List<List<double>> rows;

  /// The keyboard's rows as widths, with a suggestions row of [suggestions]
  /// equal-width chips on top when there are any.
  factory OskGrid.of(List<List<OskKey>> keys, {int suggestions = 0}) =>
      OskGrid([
        if (suggestions > 0)
          List.filled(suggestions, OskLayout.rowUnits / suggestions),
        for (final row in keys) [for (final k in row) k.width],
      ]);

  double _centre(int row, int col) {
    var x = 0.0;
    for (var i = 0; i < col; i++) {
      x += rows[row][i];
    }
    return x + rows[row][col] / 2;
  }

  int _colAt(int row, double x) {
    var left = 0.0;
    for (var i = 0; i < rows[row].length; i++) {
      final right = left + rows[row][i];
      if (x < right) return i;
      left = right;
    }
    return rows[row].length - 1;
  }

  /// A valid position near [p] (after the rows changed, e.g. the
  /// suggestions row appeared).
  OskPos clamp(OskPos p) {
    final row = p.row.clamp(0, rows.length - 1);
    return OskPos(row, p.col.clamp(0, rows[row].length - 1));
  }

  /// One step in [dir], wrapping at every edge.
  OskPos move(OskPos from, NavDirection dir) {
    final p = clamp(from);
    final n = rows[p.row].length;
    switch (dir) {
      case NavDirection.left:
        return OskPos(p.row, (p.col - 1 + n) % n);
      case NavDirection.right:
        return OskPos(p.row, (p.col + 1) % n);
      case NavDirection.up || NavDirection.down:
        final step = dir == NavDirection.up ? -1 : 1;
        final row = (p.row + step + rows.length) % rows.length;
        return OskPos(row, _colAt(row, _centre(p.row, p.col)));
    }
  }
}

/// The text after a keyboard edit, and where the cursor is.
@immutable
class OskEdit {
  const OskEdit(this.text, this.cursor);

  final String text;
  final int cursor;

  @override
  bool operator ==(Object other) =>
      other is OskEdit && other.text == text && other.cursor == cursor;

  @override
  int get hashCode => Object.hash(text, cursor);

  @override
  String toString() => 'OskEdit("$text", $cursor)';

  /// Types [s] at the cursor (replacing a selection from [selStart]).
  static OskEdit insert(String text, int selStart, int selEnd, String s) {
    final (a, b) = _range(text, selStart, selEnd);
    return OskEdit(text.replaceRange(a, b, s), a + s.length);
  }

  /// Deletes the selection, or the character before the cursor.
  static OskEdit backspace(String text, int selStart, int selEnd) {
    final (a, b) = _range(text, selStart, selEnd);
    if (a != b) return OskEdit(text.replaceRange(a, b, ''), a);
    if (a == 0) return OskEdit(text, 0);
    // One user-perceived character back (keeps surrogate pairs whole).
    final before = text.substring(0, a).characters;
    final cut = before.isEmpty ? 0 : a - before.last.length;
    return OskEdit(text.replaceRange(cut, a, ''), cut);
  }

  static (int, int) _range(String text, int s, int e) {
    final len = text.length;
    var a = s < 0 ? len : s.clamp(0, len);
    var b = e < 0 ? len : e.clamp(0, len);
    if (a > b) (a, b) = (b, a);
    return (a, b);
  }
}

extension on String {
  _Chars get characters => _Chars(this);
}

/// Just enough of `characters` to step back one code point.
class _Chars {
  _Chars(this.s);

  final String s;

  bool get isEmpty => s.isEmpty;

  String get last {
    final runes = s.runes.toList();
    return String.fromCharCode(runes.last);
  }
}
