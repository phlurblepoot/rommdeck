import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rommdeck/l10n/l10n.dart';
import 'package:rommdeck/nav/input.dart';
import 'package:rommdeck/nav/nav_widgets.dart';
import 'package:rommdeck/theme/theme.dart';

import '../fakes/fake_bridge.dart';

Widget _app(NavController controller, Widget home) => MaterialApp(
  // Focus visuals draw with the theme's tokens.
  theme: buildTheme(FakeBridge().tokensFor(dark: false)),
  localizationsDelegates: kLocalizationsDelegates,
  supportedLocales: AppLocalizations.supportedLocales,
  builder: (context, child) => NavRoot(
    controller: controller,
    child: NavKeyboardListener(child: child!),
  ),
  home: Material(child: home),
);

/// A 2×3 grid of 100 px tiles; tile ids "t0".."t5".
Widget _grid(
  String scope, {
  List<String> confirmed = const [],
  String? autofocus,
}) => NavScope(
  scopeId: scope,
  child: Wrap(
    spacing: 20,
    runSpacing: 20,
    children: [
      for (var i = 0; i < 6; i++)
        SizedBox(
          width: 100,
          height: 100,
          child: NavFocusable(
            id: 't$i',
            label: 'Tile $i',
            autofocus: autofocus == 't$i',
            onConfirm: () => confirmed.add('t$i'),
            child: const ColoredBox(color: Colors.blue),
          ),
        ),
    ],
  ),
);

Future<void> _key(WidgetTester tester, LogicalKeyboardKey key) async {
  await tester.sendKeyEvent(key);
  await tester.pumpAndSettle();
}

void main() {
  setUp(() {});

  testWidgets('arrow keys move focus spatially and Enter confirms', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(400, 600);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final nav = NavController();
    final confirmed = <String>[];
    await tester.pumpWidget(_app(nav, _grid('grid', confirmed: confirmed)));
    await tester.pumpAndSettle();

    // Reading order: the top-left tile gets focus first.
    expect(nav.focusedNode?.id, 't0');
    expect(nav.focusInfo.value.label, 'Tile 0');

    await _key(tester, LogicalKeyboardKey.arrowRight);
    expect(nav.focusedNode?.id, 't1');
    await _key(tester, LogicalKeyboardKey.arrowDown);
    expect(nav.focusedNode?.id, 't4');
    await _key(tester, LogicalKeyboardKey.arrowLeft);
    expect(nav.focusedNode?.id, 't3');
    expect(nav.focusInfo.value.label, 'Tile 3');

    await _key(tester, LogicalKeyboardKey.enter);
    expect(confirmed, ['t3']);
  });

  testWidgets(
    'autofocus wins over reading order even when it registers later',
    (tester) async {
      final nav = NavController();
      final late = ValueNotifier(false);
      await tester.pumpWidget(
        _app(
          nav,
          NavScope(
            scopeId: 'page',
            child: ValueListenableBuilder<bool>(
              valueListenable: late,
              builder: (context, show, _) => Column(
                children: [
                  const NavFocusable(
                    id: 'toolbar',
                    child: SizedBox(width: 50, height: 50),
                  ),
                  if (show)
                    const NavFocusable(
                      id: 'first-tile',
                      autofocus: true,
                      child: SizedBox(width: 50, height: 50),
                    ),
                ],
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(nav.focusedNode?.id, 'toolbar');
      late.value = true;
      await tester.pumpAndSettle();
      expect(nav.focusedNode?.id, 'first-tile');
    },
  );

  testWidgets('each page remembers its last focus', (tester) async {
    final nav = NavController();
    final page = ValueNotifier('a');
    await tester.pumpWidget(
      _app(
        nav,
        ValueListenableBuilder<String>(
          valueListenable: page,
          builder: (context, p, _) =>
              KeyedSubtree(key: ValueKey(p), child: _grid(p)),
        ),
      ),
    );
    await tester.pumpAndSettle();
    await _key(tester, LogicalKeyboardKey.arrowRight);
    await _key(tester, LogicalKeyboardKey.arrowRight);
    expect(nav.focusedNode?.id, 't2');

    page.value = 'b';
    await tester.pumpAndSettle();
    expect(nav.activeLayer?.scopeId, 'b');
    expect(nav.focusedNode?.id, 't0');

    page.value = 'a';
    await tester.pumpAndSettle();
    expect(nav.activeLayer?.scopeId, 'a');
    expect(nav.focusedNode?.id, 't2');
  });

  testWidgets(
    'a modal layer traps navigation and hands focus back when it closes',
    (tester) async {
      final nav = NavController();
      final open = ValueNotifier(false);
      await tester.pumpWidget(
        _app(
          nav,
          Stack(
            children: [
              _grid('page'),
              ValueListenableBuilder<bool>(
                valueListenable: open,
                builder: (context, show, _) => AnimatedSwitcher(
                  duration: const Duration(milliseconds: 300),
                  child: show
                      ? NavScope(
                          key: const ValueKey('overlay'),
                          scopeId: 'overlay',
                          modal: true,
                          remember: false,
                          onCommand: (c) {
                            if (c == NavCommand.back) open.value = false;
                            return c == NavCommand.back;
                          },
                          child: const Center(
                            child: NavFocusable(
                              id: 'hide',
                              label: 'Hide',
                              child: SizedBox(width: 80, height: 40),
                            ),
                          ),
                        )
                      : const SizedBox.shrink(key: ValueKey('none')),
                ),
              ),
            ],
          ),
        ),
      );
      await tester.pumpAndSettle();
      await _key(tester, LogicalKeyboardKey.arrowRight);
      expect(nav.focusedNode?.id, 't1');

      open.value = true;
      await tester.pumpAndSettle();
      expect(nav.activeLayer?.scopeId, 'overlay');
      expect(nav.focusInfo.value.label, 'Hide');
      expect(nav.focusInfo.value.modal, isTrue);

      // Tab switching is swallowed by the modal layer.
      var rootCalls = 0;
      bool root(NavCommand c) {
        rootCalls++;
        return true;
      }

      nav.addRootHandler(root);
      await _key(tester, LogicalKeyboardKey.keyE);
      expect(rootCalls, 0);

      // Back closes it; focus and the status label return to the page.
      await _key(tester, LogicalKeyboardKey.escape);
      expect(nav.activeLayer?.scopeId, 'page');
      expect(nav.focusedNode?.id, 't1');
      expect(nav.focusInfo.value.label, 'Tile 1');
      expect(nav.focusInfo.value.modal, isFalse);

      // Closing it from outside (like a session ending) behaves the same.
      open.value = true;
      await tester.pumpAndSettle();
      expect(nav.activeLayer?.scopeId, 'overlay');
      open.value = false;
      await tester.pumpAndSettle();
      expect(nav.activeLayer?.scopeId, 'page');
      expect(nav.focusInfo.value.label, 'Tile 1');
      await _key(tester, LogicalKeyboardKey.keyE);
      expect(rootCalls, 1);
      nav.removeRootHandler(root);
    },
  );

  testWidgets('the raised copy stays over its item when something else moves '
      'it, in the very next frame', (tester) async {
    // A tall window and a centred dialog. The focused button moves without
    // being laid out again (its own constraints never change): content
    // grows above it, its list scrolls, or a translation moves it at paint.
    tester.view.physicalSize = const Size(600, 1600);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    const key = ValueKey('button-face');

    // The item is drawn twice while focused: hidden in place, and raised
    // (grown on the focus spring, about its centre) in the overlay.
    void expectRaisedOverItem(String reason) {
      final copies = find.byKey(key);
      expect(copies, findsNWidgets(2), reason: reason);
      final rects = [tester.getRect(copies.first), tester.getRect(copies.last)]
        ..sort((a, b) => a.width.compareTo(b.width));
      final [inPlace, raised] = rects;
      expect(raised.width, greaterThan(inPlace.width), reason: reason);
      expect(
        raised.center.dx,
        moreOrLessEquals(inPlace.center.dx),
        reason: reason,
      );
      expect(
        raised.center.dy,
        moreOrLessEquals(inPlace.center.dy),
        reason: reason,
      );
    }

    // (what moves the button, how far down it moves at least)
    final table = <(String, double)>[
      ('content grows above it', 200),
      ('its list scrolls', 100),
      ('a translation at paint', 150),
    ];
    for (final (mover, distance) in table) {
      final nav = NavController();
      final moved = ValueNotifier(false);
      final scroll = ScrollController();
      await tester.pumpWidget(
        _app(
          nav,
          NavScope(
            scopeId: 'dialog',
            child: Center(
              child: ValueListenableBuilder<bool>(
                valueListenable: moved,
                builder: (context, moved, _) => Transform.translate(
                  offset: Offset(
                    0,
                    moved && mover.startsWith('a tr') ? 150 : 0,
                  ),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      SizedBox(
                        width: 200,
                        height: moved && mover.startsWith('content')
                            ? 600
                            : 100,
                      ),
                      SizedBox(
                        width: 200,
                        height: 300,
                        child: ListView(
                          controller: scroll,
                          children: const [
                            SizedBox(height: 200),
                            Center(
                              child: NavFocusable(
                                id: 'ok',
                                label: 'OK',
                                autofocus: true,
                                child: SizedBox(
                                  key: key,
                                  width: 120,
                                  height: 48,
                                  child: ColoredBox(color: Colors.teal),
                                ),
                              ),
                            ),
                            SizedBox(height: 600),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      if (mover.startsWith('its list')) {
        scroll.jumpTo(150);
        await tester.pumpAndSettle();
      }
      expect(nav.focusedNode?.id, 'ok', reason: mover);
      expectRaisedOverItem('$mover: before');

      final before = tester.getRect(find.byKey(key).first).center;
      if (mover.startsWith('its list')) {
        scroll.jumpTo(0);
      } else {
        moved.value = true;
      }
      await tester.pump();
      final after = tester.getRect(find.byKey(key).first).center;
      expect(
        (after.dy - before.dy).abs(),
        greaterThanOrEqualTo(distance),
        reason: '$mover: it moved',
      );
      expectRaisedOverItem(mover);
      await tester.pumpWidget(const SizedBox());
      moved.dispose();
      scroll.dispose();
    }
  });

  testWidgets(
    'text fields: Enter starts typing, Escape leaves, Down moves on',
    (tester) async {
      final nav = NavController();
      final text = TextEditingController();
      final submitted = <String>[];
      await tester.pumpWidget(
        _app(
          nav,
          NavScope(
            scopeId: 'form',
            child: Column(
              children: [
                SizedBox(
                  width: 300,
                  child: _TextFieldHost(
                    controller: text,
                    onSubmitted: submitted.add,
                  ),
                ),
                const SizedBox(height: 20),
                const NavFocusable(
                  id: 'below',
                  label: 'Below',
                  child: SizedBox(width: 100, height: 40),
                ),
              ],
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(nav.focusedNode?.id, 'field');
      expect(NavController.isEditingText, isFalse);

      await _key(tester, LogicalKeyboardKey.enter);
      expect(NavController.isEditingText, isTrue);
      await tester.enterText(find.byType(TextField), 'q and e');
      await tester.pump();
      // Q and E type instead of switching tabs.
      expect(text.text, 'q and e');

      await _key(tester, LogicalKeyboardKey.escape);
      expect(NavController.isEditingText, isFalse);
      expect(nav.focusedNode?.id, 'field');

      await _key(tester, LogicalKeyboardKey.arrowDown);
      expect(nav.focusedNode?.id, 'below');
    },
  );
}

class _TextFieldHost extends StatelessWidget {
  const _TextFieldHost({required this.controller, required this.onSubmitted});

  final TextEditingController controller;
  final ValueChanged<String> onSubmitted;

  @override
  Widget build(BuildContext context) {
    return _Field(controller: controller, onSubmitted: onSubmitted);
  }
}

class _Field extends StatefulWidget {
  const _Field({required this.controller, required this.onSubmitted});

  final TextEditingController controller;
  final ValueChanged<String> onSubmitted;

  @override
  State<_Field> createState() => _FieldState();
}

class _FieldState extends State<_Field> {
  final FocusNode _focus = FocusNode();

  @override
  void dispose() {
    _focus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => NavFocusable(
    id: 'field',
    textFocus: _focus,
    raise: false,
    handleTaps: false,
    child: TextField(
      controller: widget.controller,
      focusNode: _focus,
      onSubmitted: widget.onSubmitted,
    ),
  );
}
