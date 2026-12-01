import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/l10n.dart';
import '../nav/nav_widgets.dart';
import '../theme/tokens.dart';
import '../widgets/glass.dart';
import '../widgets/rd_icon_view.dart';

/// The Select quick menu (design 05 §5.1, §5.3): settings for the page on
/// screen. The current page provides its entries with a [QuickMenuSource]:
/// library pages offer sort, filter and layout, Home offers Edit Home and
/// zoom. A page without entries has no quick menu, and Select then does
/// nothing visible.
///
/// The shell opens it ([openQuickMenu]) when Select is pressed. It slides in
/// from the right over a light scrim, so a change shows on the page behind
/// at once; Select or B closes it.

/// One entry of the quick menu.
sealed class QuickMenuEntry {
  const QuickMenuEntry({required this.id, required this.label, this.icon});

  /// Unique within the menu (its nav id).
  final String id;
  final String label;
  final IconData? icon;
}

/// Runs something. Closes the menu first unless [keepOpen].
class QuickMenuAction extends QuickMenuEntry {
  const QuickMenuAction({
    required super.id,
    required super.label,
    super.icon,
    required this.onSelected,
    this.keepOpen = false,
    this.enabled = true,
  });

  final VoidCallback onSelected;
  final bool keepOpen;
  final bool enabled;
}

/// One option of a [QuickMenuChoice].
@immutable
class QuickMenuOption<T> {
  const QuickMenuOption(this.value, this.label, {this.icon});

  final T value;
  final String label;
  final IconData? icon;
}

/// Pick one of several options (sort field, layout). The menu stays open.
class QuickMenuChoice<T> extends QuickMenuEntry {
  const QuickMenuChoice({
    required super.id,
    required super.label,
    super.icon,
    required this.options,
    required this.selected,
    required this.onSelected,
  });

  final List<QuickMenuOption<T>> options;
  final T selected;
  final ValueChanged<T> onSelected;

  /// Calls [onSelected] with an option's value (from a menu that sees
  /// this as a `QuickMenuChoice<Object?>`).
  void choose(Object? value) => onSelected(value as T);
}

/// On or off (a filter). The menu stays open.
class QuickMenuToggle extends QuickMenuEntry {
  const QuickMenuToggle({
    required super.id,
    required super.label,
    super.icon,
    required this.value,
    required this.onChanged,
  });

  final bool value;
  final ValueChanged<bool> onChanged;
}

/// A titled group of entries.
@immutable
class QuickMenuSection {
  const QuickMenuSection(this.title, this.entries);

  final String title;
  final List<QuickMenuEntry> entries;
}

/// Builds the menu's sections from the page's current state. It runs inside
/// the open menu with the menu's own [WidgetRef], so sections that
/// `ref.watch` the page's state follow it while the menu is open.
typedef QuickMenuBuilder = List<QuickMenuSection> Function(
  BuildContext context,
  WidgetRef ref,
);

class _Registration {
  _Registration(this.title, this.builder);

  String title;
  QuickMenuBuilder builder;
}

/// The pages that offer a quick menu, newest last. The page on screen is
/// the last one registered: a page registers when it is built and leaves
/// when it is disposed, and during a page transition the incoming page
/// registers after the outgoing one.
class QuickMenuRegistry extends ChangeNotifier {
  final List<_Registration> _pages = [];

  /// The menu is on screen.
  bool _open = false;

  _Registration? get _current => _pages.lastOrNull;

  /// The title of the current page's menu, or null when it has none.
  String? get title => _current?.title;

  bool get available => _current != null;

  /// The current page's sections, or none.
  List<QuickMenuSection> build(BuildContext context, WidgetRef ref) =>
      _current?.builder(context, ref) ?? const [];

  _Registration _add(String title, QuickMenuBuilder builder) {
    final r = _Registration(title, builder);
    _pages.add(r);
    notifyListeners();
    return r;
  }

  /// Pages still on screen when the app shuts down leave after the
  /// registry has gone.
  bool _disposed = false;

  void _remove(_Registration r) {
    if (_pages.remove(r) && !_disposed) notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    super.dispose();
  }
}

final quickMenuRegistryProvider = Provider<QuickMenuRegistry>((ref) {
  final registry = QuickMenuRegistry();
  ref.onDispose(registry.dispose);
  return registry;
});

/// Whether the page on screen has a quick menu (for the Select hint).
final quickMenuAvailableProvider = Provider<bool>((ref) {
  final registry = ref.watch(quickMenuRegistryProvider);
  // Pages register while they build and leave while they unmount, when the
  // widget tree is locked; the answer follows once the frame is done.
  var live = true;
  var pending = false;
  void changed() {
    if (pending) return;
    pending = true;
    Future.microtask(() {
      pending = false;
      if (live) ref.invalidateSelf();
    });
  }

  registry.addListener(changed);
  ref.onDispose(() {
    live = false;
    registry.removeListener(changed);
  });
  return registry.available;
});

/// Offers [builder]'s entries as the quick menu while this page is shown.
class QuickMenuSource extends ConsumerStatefulWidget {
  const QuickMenuSource({
    super.key,
    required this.title,
    required this.builder,
    required this.child,
  });

  /// Shown at the top of the menu (usually the page's name).
  final String title;
  final QuickMenuBuilder builder;
  final Widget child;

  @override
  ConsumerState<QuickMenuSource> createState() => _QuickMenuSourceState();
}

class _QuickMenuSourceState extends ConsumerState<QuickMenuSource> {
  late final QuickMenuRegistry _registry = ref.read(quickMenuRegistryProvider);
  late final _Registration _registration = _registry._add(
    widget.title,
    widget.builder,
  );

  @override
  void initState() {
    super.initState();
    _registration;
  }

  @override
  void didUpdateWidget(QuickMenuSource oldWidget) {
    super.didUpdateWidget(oldWidget);
    _registration
      ..title = widget.title
      ..builder = widget.builder;
  }

  @override
  void dispose() {
    _registry._remove(_registration);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

/// Opens the current page's quick menu (Select). Returns false, showing
/// nothing, when the page has none. Select again closes it.
bool openQuickMenu(BuildContext context, WidgetRef ref) {
  final registry = ref.read(quickMenuRegistryProvider);
  if (!registry.available || registry._open) return false;
  final sections = registry.build(context, ref);
  if (sections.every((s) => s.entries.isEmpty)) return false;
  registry._open = true;
  final navigator = Navigator.of(context, rootNavigator: true);
  showGeneralDialog<void>(
    context: navigator.context,
    barrierDismissible: true,
    barrierLabel: context.l10n.hintClose,
    barrierColor: context.rd.scrim.withValues(alpha: context.rd.scrim.a * 0.4),
    transitionDuration: context.motion.medium,
    pageBuilder: (dialogContext, _, _) {
      void close() {
        if (Navigator.of(dialogContext).canPop()) {
          Navigator.of(dialogContext).pop();
        }
      }

      return NavScope(
        scopeId: 'dialog/quick-menu',
        modal: true,
        remember: false,
        groups: const {_entryGroup: NavGroupRules()},
        onCommand: (command) {
          if (command == NavCommand.back || command == NavCommand.select) {
            close();
            return true;
          }
          return false;
        },
        child: _QuickMenuPanel(close: close),
      );
    },
    transitionBuilder: (context, animation, _, child) {
      final curved = CurvedAnimation(
        parent: animation,
        curve: Curves.easeOutCubic,
        reverseCurve: Curves.easeInCubic,
      );
      return FadeTransition(
        opacity: animation,
        child: SlideTransition(
          position: Tween(
            begin: context.reduceMotion ? Offset.zero : const Offset(0.08, 0),
            end: Offset.zero,
          ).animate(curved),
          child: child,
        ),
      );
    },
  ).whenComplete(() => registry._open = false);
  return true;
}

const _entryGroup = 'quick-menu';

class _QuickMenuPanel extends ConsumerWidget {
  const _QuickMenuPanel({required this.close});

  final VoidCallback close;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final registry = ref.watch(quickMenuRegistryProvider);
    final sections = registry
        .build(context, ref)
        .where((s) => s.entries.isNotEmpty)
        .toList();
    final c = context.rd;
    final firstId = sections.firstOrNull?.entries.firstOrNull?.id;
    return SafeArea(
      child: Align(
        alignment: Alignment.centerRight,
        child: Padding(
          padding: const EdgeInsets.all(RdSpace.lg),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 400),
            child: GlassPanel(
              strong: true,
              radius: context.radii.xl,
              padding: const EdgeInsets.fromLTRB(
                RdSpace.xl,
                RdSpace.xl,
                RdSpace.xl,
                RdSpace.lg,
              ),
              child: Material(
                type: MaterialType.transparency,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Row(
                      children: [
                        RdIconView(RdIcons.tune, color: c.accentColor),
                        const SizedBox(width: RdSpace.sm),
                        Expanded(
                          child: Text(
                            registry.title ?? context.l10n.hintQuickMenu,
                            style: context.text.headlineSmall,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: RdSpace.md),
                    Flexible(
                      child: SingleChildScrollView(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            for (final s in sections) ...[
                              Padding(
                                padding: const EdgeInsets.only(
                                  top: RdSpace.md,
                                  bottom: RdSpace.sm,
                                ),
                                child: Text(
                                  s.title.toUpperCase(),
                                  style: context.text.labelMedium?.copyWith(
                                    color: c.textMuted,
                                    letterSpacing: 1.1,
                                  ),
                                ),
                              ),
                              for (final e in s.entries)
                                Padding(
                                  padding: const EdgeInsets.only(
                                    bottom: RdSpace.sm,
                                  ),
                                  child: _entry(e, autofocus: e.id == firstId),
                                ),
                            ],
                          ],
                        ),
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
  }

  Widget _entry(QuickMenuEntry e, {required bool autofocus}) => switch (e) {
    QuickMenuAction() => _ActionRow(
      entry: e,
      autofocus: autofocus,
      close: close,
    ),
    QuickMenuToggle() => _ToggleRow(entry: e, autofocus: autofocus),
    QuickMenuChoice() => _ChoiceRow(entry: e, autofocus: autofocus),
  };
}

/// A full-width row: icon, label and a trailing mark.
class _Row extends StatelessWidget {
  const _Row({
    required this.id,
    required this.label,
    required this.icon,
    required this.onConfirm,
    required this.confirmLabel,
    this.trailing,
    this.selected = false,
    this.semanticSelected,
    this.semanticToggled,
    this.autofocus = false,
    this.compact = false,
  });

  final String id;
  final String label;
  final IconData? icon;
  final VoidCallback? onConfirm;
  final String confirmLabel;
  final Widget? trailing;
  final bool selected;

  /// Screen readers: a choice (selected or not) or a toggle (on or off).
  final bool? semanticSelected;
  final bool? semanticToggled;
  final bool autofocus;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    final fg = selected
        ? c.onAccent
        : (onConfirm == null ? c.textFaint : c.text);
    final radius = context.radii.md;
    return NavFocusable(
      id: id,
      group: _entryGroup,
      label: label,
      selected: semanticSelected,
      toggled: semanticToggled,
      confirmLabel: confirmLabel,
      onConfirm: onConfirm,
      autofocus: autofocus,
      radius: radius,
      focusScale: 1.03,
      child: AnimatedContainer(
        duration: context.motion.fast,
        // Grows with the text scale (05 §5.10).
        constraints: BoxConstraints(minHeight: compact ? 40 : 46),
        alignment: Alignment.centerLeft,
        padding: const EdgeInsets.symmetric(horizontal: RdSpace.md),
        decoration: BoxDecoration(
          gradient: selected ? c.accent : null,
          color: selected ? null : c.chip,
          borderRadius: BorderRadius.circular(radius),
        ),
        child: Row(
          mainAxisSize: compact ? MainAxisSize.min : MainAxisSize.max,
          children: [
            if (icon != null) ...[
              RdIconView(icon, size: 18, color: fg),
              const SizedBox(width: RdSpace.sm),
            ],
            if (compact)
              Text(label, style: context.text.labelLarge?.copyWith(color: fg))
            else
              Expanded(
                child: Text(
                  label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: context.text.titleSmall?.copyWith(color: fg),
                ),
              ),
            ?trailing,
          ],
        ),
      ),
    );
  }
}

class _ActionRow extends StatelessWidget {
  const _ActionRow({
    required this.entry,
    required this.autofocus,
    required this.close,
  });

  final QuickMenuAction entry;
  final bool autofocus;
  final VoidCallback close;

  @override
  Widget build(BuildContext context) => _Row(
    id: entry.id,
    label: entry.label,
    icon: entry.icon,
    confirmLabel: entry.label,
    autofocus: autofocus,
    onConfirm: entry.enabled
        ? () {
            if (!entry.keepOpen) close();
            entry.onSelected();
          }
        : null,
    trailing: entry.keepOpen
        ? null
        : RdIconView(RdIcons.forward, size: 16, color: context.rd.textMuted),
  );
}

class _ToggleRow extends StatelessWidget {
  const _ToggleRow({required this.entry, required this.autofocus});

  final QuickMenuToggle entry;
  final bool autofocus;

  @override
  Widget build(BuildContext context) {
    final c = context.rd;
    return _Row(
      id: entry.id,
      label: entry.label,
      icon: entry.icon,
      selected: entry.value,
      semanticToggled: entry.value,
      autofocus: autofocus,
      confirmLabel: entry.value
          ? context.l10n.hintTurnOff
          : context.l10n.hintTurnOn,
      onConfirm: () => entry.onChanged(!entry.value),
      trailing: entry.value
          ? RdIconView(RdIcons.check, size: 18, color: c.onAccent)
          : null,
    );
  }
}

class _ChoiceRow extends StatelessWidget {
  const _ChoiceRow({required this.entry, required this.autofocus});

  final QuickMenuChoice<Object?> entry;
  final bool autofocus;

  @override
  Widget build(BuildContext context) {
    final options = entry.options;
    return Wrap(
      spacing: RdSpace.sm,
      runSpacing: RdSpace.sm,
      children: [
        for (final (i, o) in options.indexed)
          _Row(
            id: '${entry.id}:${o.value}',
            label: o.label,
            icon: o.icon,
            compact: true,
            selected: o.value == entry.selected,
            semanticSelected: o.value == entry.selected,
            autofocus: autofocus && i == 0,
            confirmLabel: context.l10n.hintChoose,
            onConfirm: () => entry.choose(o.value),
          ),
      ],
    );
  }
}
