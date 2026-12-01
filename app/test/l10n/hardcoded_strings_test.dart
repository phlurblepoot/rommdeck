// Guards design 05 §5.10: every user-visible string lives in
// lib/l10n/app_en.arb. This test reads every Dart file under lib/ with the
// Dart parser and fails on a string literal that looks like words a person
// reads, outside the generated code and the short allowlist below.
//
// What counts as user-visible:
// - any literal with letters passed as a parameter that the UI shows
//   ([_shownParams]: `label:`, `title:`, `message:`, `semanticsLabel:`, …) or
//   as the first argument of a text widget ([_textWidgets]: `Text('…')`);
// - anywhere else, a literal that reads like prose: a capitalised word
//   ("Play") or words with spaces between them ("not played").
//
// What does not: identifiers and keys (lower-case, no spaces: 'home',
// 'library/games/12', 'dl:4:move'), paths ('Android/data'), units and
// symbols ('%', '·'), import URIs, annotations, asserts and thrown
// programmer errors, log and debug output (`debugPrint`, `toString`),
// `Key`/`ValueKey`, platform channels, environment switches, comparisons
// and `case` patterns (codes from the core), map keys, and the parameters
// and fields that are ids ([_idParams]).
//
// To show a new string: add a message to app_en.arb and read it with
// `context.l10n` (or a `LocalizedText` where there is no context).
import 'dart:io';

import 'package:analyzer/dart/analysis/utilities.dart';
import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/ast/visitor.dart';
import 'package:analyzer/source/line_info.dart';
import 'package:flutter_test/flutter_test.dart';

/// Generated code: the bridge and the localizations themselves.
const _generated = ['lib/src/rust/', 'lib/l10n/app_localizations'];

/// Literals allowed on purpose. Keep this short, and say why.
const _allowlist = <({String file, String within, String reason})>[
  (
    file: 'lib/main.dart',
    within: '_registerLicences',
    reason:
        'the licence page names the bundled fonts and icon sets as their '
        'authors do',
  ),
  (
    file: 'lib/main.dart',
    within: 'main',
    reason: 'the default library folder\'s path on disk (RommDeck/Library)',
  ),
  (
    file: 'lib/pages/settings_page.dart',
    within: 'kAppVersion',
    reason: 'the version string, the same in every language',
  ),
];

/// Parameters whose string the UI shows.
const _shownParams = {
  'label',
  'title',
  'subtitle',
  'message',
  'hint',
  'hintText',
  'labelText',
  'tooltip',
  'semanticLabel',
  'semanticsLabel',
  'semanticValue',
  'confirmLabel',
  'cancelLabel',
  'barrierLabel',
  'confirmButtonText',
  'navLabel',
  'note',
  'text',
  'trailing',
  'fallbackTitle',
};

/// Widgets whose first argument is shown text.
const _textWidgets = {
  'Text',
  'SelectableText',
  'TextSpan',
  'SectionHeader',
  'InfoChip',
  'StatChip',
  'PanelNote',
  'StepMessage',
  'StepTitle',
  'StepNote',
  'EmptyState',
};

/// Parameters that take ids, keys and other machine strings.
const _idParams = {
  'id',
  'navId',
  'group',
  'idPrefix',
  'scopeId',
  'debugLabel',
  'restorationId',
  'fontFamily',
  'package',
};

/// Calls and constructors whose strings never reach the screen.
const _machineCalls = {
  'debugPrint',
  'print',
  'log',
  'Key',
  'ValueKey',
  'PageStorageKey',
  'GlobalObjectKey',
  'MethodChannel',
  'EventChannel',
  'RegExp',
  'Uri',
  'DateFormat',
  'fromEnvironment',
  'fromAsset',
  'invokeMethod',
  'Expando',
  'FocusNode',
  'UnimplementedError',
  'StateError',
  'ArgumentError',
  'UnsupportedError',
  'FramePageLabel',
  'Process',
  'start',
  'OskSuggestion',
  'insert',
};

final _letters = RegExp(r'[A-Za-z]{2,}');
final _capitalised = RegExp(r'(^|[\s(])[A-Z][a-z]');
final _spacedWord = RegExp(r'[A-Za-z]{2,}\s|\s[A-Za-z]{2,}');

void main() {
  test('lib/ shows no string that is not in the ARB files', () {
    final findings = <String>[];
    final files =
        Directory('lib')
            .listSync(recursive: true)
            .whereType<File>()
            .where((f) => f.path.endsWith('.dart'))
            .map((f) => f.path.replaceAll(r'\', '/'))
            .where((p) => !_generated.any(p.startsWith))
            .toList()
          ..sort();
    expect(files, isNotEmpty);
    for (final path in files) {
      final result = parseString(
        content: File(path).readAsStringSync(),
        path: path,
        throwIfDiagnostics: false,
      );
      final finder = _Finder(path, result.lineInfo);
      result.unit.accept(finder);
      findings.addAll(finder.findings);
    }
    expect(
      findings,
      isEmpty,
      reason:
          'User-visible strings belong in lib/l10n/app_en.arb (design 05 '
          '§5.10). Move these there, or, for a string that is not shown, '
          'see the rules at the top of this test.',
    );
  });

  test('the check finds shown strings and leaves machine strings', () {
    const sample = r"""
import 'package:x/x.dart';
Widget a(int n, String s) => Column(children: [
  Text('Hello'),
  Text('ok'),
  Tile(label: 'open'),
  Tile(title: '$n games'),
  Semantics(semanticsLabel: 'Close'),
]);
String b(int s) => switch (s) { 0 => 'Not played', _ => 'never played' };
// Not shown:
void c(String state) {
  debugPrint('Could not load $state');
  const k = ValueKey('Home');
  if (state == 'Failed') return;
  final m = {'Title': 1};
  final id = 'library/games/$state';
  final p = 'Android/data';
  assert(state.isNotEmpty, 'State is empty');
  Tile(id: 'Play', group: 'menu');
}
""";
    final result = parseString(content: sample, throwIfDiagnostics: false);
    final finder = _Finder('sample.dart', result.lineInfo);
    result.unit.accept(finder);
    expect(finder.findings.map((f) => f.split(': ').last), [
      "'Hello'",
      "'ok'",
      "'open'",
      "'\$n games'",
      "'Close'",
      "'Not played'",
      "'never played'",
    ]);
  });

  test('the allowlist only lists places that still exist', () {
    for (final a in _allowlist) {
      final text = File(a.file).readAsStringSync();
      expect(text, contains(a.within), reason: a.reason);
    }
  });
}

class _Finder extends RecursiveAstVisitor<void> {
  _Finder(this.path, this.lines);

  final String path;
  final LineInfo lines;
  final findings = <String>[];

  @override
  void visitSimpleStringLiteral(SimpleStringLiteral node) {
    _check(node, node.value);
    super.visitSimpleStringLiteral(node);
  }

  @override
  void visitStringInterpolation(StringInterpolation node) {
    final text = node.elements
        .map((e) => e is InterpolationString ? e.value : '{}')
        .join();
    _check(node, text);
    // The pieces are checked as a whole, not one by one.
  }

  void _check(StringLiteral node, String text) {
    if (!_letters.hasMatch(text)) return;
    // URLs and paths are data.
    if (text.contains('://') || text.startsWith('/')) return;
    if (text.contains('/') && !text.contains(' ')) return;
    final shown = _shownContext(node);
    if (shown == null) return; // A machine string.
    final prose = _capitalised.hasMatch(text) || _spacedWord.hasMatch(text);
    if (!shown && !prose) return;
    if (_allowed(node)) return;
    final line = lines.getLocation(node.offset).lineNumber;
    findings.add('$path:$line: ${node.toSource()}');
  }

  /// True when the literal is a shown parameter or a text widget's text,
  /// false for any other place, null for places that are never shown.
  bool? _shownContext(AstNode literal) {
    AstNode node = literal;
    // Adjacent strings and parentheses belong to the literal.
    while (node.parent is AdjacentStrings ||
        node.parent is ParenthesizedExpression) {
      node = node.parent!;
    }
    final parent = node.parent;
    if (parent is UriBasedDirective || parent is Annotation) return null;
    if (parent is NamedArgument) {
      final name = parent.name.lexeme;
      if (_idParams.contains(name)) return null;
      final call = _calleeOf(parent.parent?.parent);
      if (call != null && _machineCalls.contains(call)) return null;
      if (_shownParams.contains(name)) return true;
    }
    if (parent is ArgumentList) {
      final call = _calleeOf(parent.parent);
      if (call != null && _machineCalls.contains(call)) return null;
      if (call != null &&
          _textWidgets.contains(call) &&
          parent.arguments.first == node) {
        return true;
      }
    }
    if (parent is MapLiteralEntry && parent.key == node) return null;
    if (parent is BinaryExpression &&
        (parent.operator.lexeme == '==' || parent.operator.lexeme == '!=')) {
      return null;
    }
    if (parent is IndexExpression) return null;
    if (parent is VariableDeclaration &&
        _idParams.contains(parent.name.lexeme)) {
      return null;
    }
    for (AstNode? a = node.parent; a != null; a = a.parent) {
      if (a is AssertStatement ||
          a is AssertInitializer ||
          a is ThrowExpression ||
          a is Annotation ||
          a is ConstantPattern ||
          a is SwitchCase) {
        return null;
      }
      if (a is MethodInvocation && _machineCalls.contains(a.methodName.name)) {
        return null;
      }
      // Debug descriptions.
      if (a is MethodDeclaration && a.name.lexeme == 'toString') return null;
      if (a is InstanceCreationExpression &&
          _machineCalls.contains(a.constructorName.type.name.lexeme)) {
        return null;
      }
      // `String.fromEnvironment(…)` and other named constructors.
      if (a is InstanceCreationExpression &&
          _machineCalls.contains(a.constructorName.name?.name)) {
        return null;
      }
    }
    return false;
  }

  /// The name a call or constructor is known by (`Text`, `debugPrint`).
  static String? _calleeOf(AstNode? node) => switch (node) {
    MethodInvocation(:final methodName) => methodName.name,
    InstanceCreationExpression(:final constructorName) =>
      constructorName.type.name.lexeme,
    FunctionExpressionInvocation(:final function) => function.toSource(),
    _ => null,
  };

  bool _allowed(AstNode node) {
    for (final a in _allowlist) {
      if (!path.endsWith(a.file)) continue;
      for (AstNode? n = node; n != null; n = n.parent) {
        if (n is FunctionDeclaration && n.name.lexeme == a.within) return true;
        if (n is MethodDeclaration && n.name.lexeme == a.within) return true;
        if (n is VariableDeclaration && n.name.lexeme == a.within) return true;
      }
    }
    return false;
  }
}
