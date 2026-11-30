import 'dart:ui' show Offset, Rect;

/// Pure spatial-navigation geometry (design 05 §5.6). No Flutter widgets here:
/// the controller feeds it rectangles and it answers "which one next?".
///
/// The scoring follows the classic beam approach used by TV platforms:
/// candidates must lie in the direction of travel; candidates that overlap the
/// source's "beam" (its extent on the cross axis) beat those that do not, up to
/// a point; otherwise the nearest wins, weighting distance along the direction
/// of travel more heavily than sideways drift.
enum NavDirection {
  up,
  down,
  left,
  right;

  bool get isHorizontal => this == left || this == right;
  bool get isVertical => !isHorizontal;

  NavDirection get opposite => switch (this) {
    up => down,
    down => up,
    left => right,
    right => left,
  };
}

/// How moves behave inside a group of focusables.
class NavGroupRules {
  const NavGroupRules({
    this.stayHorizontal = false,
    this.stayVertical = false,
    this.wrap = false,
    this.rememberFocus = true,
  });

  /// A row: left/right never leave the group.
  const NavGroupRules.row({this.wrap = false, this.rememberFocus = true})
    : stayHorizontal = true,
      stayVertical = false;

  /// A column: up/down never leave the group.
  const NavGroupRules.column({this.wrap = false, this.rememberFocus = true})
    : stayHorizontal = false,
      stayVertical = true;

  /// Left/right stay inside the group.
  final bool stayHorizontal;

  /// Up/down stay inside the group.
  final bool stayVertical;

  /// At the edge of a "stay" axis, wrap around to the other end.
  final bool wrap;

  /// Entering the group from outside returns to its last focused member.
  final bool rememberFocus;

  bool staysOn(NavDirection d) =>
      d.isHorizontal ? stayHorizontal : stayVertical;
}

/// One focusable as the algorithm sees it.
class NavCandidate {
  const NavCandidate(this.id, this.rect, {this.group});

  final String id;
  final Rect rect;
  final String? group;

  @override
  String toString() => 'NavCandidate($id, $rect, group: $group)';
}

/// Picks the next focus from [from] in direction [dir], or null to stay put.
///
/// [rules] gives per-group behaviour, and [groupMemory] the last focused member
/// of each group (used when entering a group that remembers its focus).
String? findNext({
  required NavCandidate from,
  required NavDirection dir,
  required Iterable<NavCandidate> candidates,
  Map<String, NavGroupRules> rules = const {},
  Map<String, String> groupMemory = const {},
}) {
  final others = candidates.where((c) => c.id != from.id).toList();
  final fromRules = from.group == null ? null : rules[from.group];

  if (fromRules != null && fromRules.staysOn(dir)) {
    final inGroup = others.where((c) => c.group == from.group).toList();
    final best = _best(from.rect, dir, inGroup);
    if (best != null) return best.id;
    if (fromRules.wrap && inGroup.isNotEmpty) {
      return _wrapTarget(from.rect, dir, inGroup)?.id;
    }
    return null;
  }

  final best = _best(from.rect, dir, others);
  if (best == null) return null;

  // Entering another group that remembers its focus: return to that member,
  // as long as it lies in the direction of travel and about as near as the
  // best candidate (so a group spanning several rows never jumps a row).
  final target = best.group;
  if (target != null &&
      target != from.group &&
      (rules[target]?.rememberFocus ?? false)) {
    final rememberedId = groupMemory[target];
    if (rememberedId != null && rememberedId != best.id) {
      final bestMajor = majorAxisDistance(dir, from.rect, best.rect);
      for (final c in others) {
        if (c.id == rememberedId &&
            isInDirection(from.rect, c.rect, dir) &&
            majorAxisDistance(dir, from.rect, c.rect) <=
                bestMajor + _sameRowTolerance) {
          return c.id;
        }
      }
    }
  }
  return best.id;
}

/// How much farther (in px, along the direction of travel) a remembered group
/// member may be than the best candidate and still count as the same row.
const double _sameRowTolerance = 12;

/// The candidate nearest to [source] in [dir], or null.
NavCandidate? _best(
  Rect source,
  NavDirection dir,
  List<NavCandidate> candidates,
) {
  NavCandidate? best;
  for (final c in candidates) {
    if (!isInDirection(source, c.rect, dir)) continue;
    if (best == null || isBetter(dir, source, c.rect, best.rect)) best = c;
  }
  return best;
}

/// When wrapping inside a group, the member farthest in the opposite
/// direction that still shares the source's beam (or simply the farthest).
NavCandidate? _wrapTarget(
  Rect source,
  NavDirection dir,
  List<NavCandidate> group,
) {
  // Pretend the source sits just beyond the far edge and search again.
  var bounds = group.first.rect;
  for (final c in group) {
    bounds = bounds.expandToInclude(c.rect);
  }
  final Rect ghost = switch (dir) {
    NavDirection.right => Rect.fromLTWH(
      bounds.left - source.width - 1,
      source.top,
      source.width,
      source.height,
    ),
    NavDirection.left => Rect.fromLTWH(
      bounds.right + 1,
      source.top,
      source.width,
      source.height,
    ),
    NavDirection.down => Rect.fromLTWH(
      source.left,
      bounds.top - source.height - 1,
      source.width,
      source.height,
    ),
    NavDirection.up => Rect.fromLTWH(
      source.left,
      bounds.bottom + 1,
      source.width,
      source.height,
    ),
  };
  return _best(ghost, dir, group);
}

/// Whether [dest] lies in direction [dir] from [source].
bool isInDirection(Rect source, Rect dest, NavDirection dir) {
  return switch (dir) {
    NavDirection.left =>
      (source.right > dest.right || source.left >= dest.right) &&
          source.left > dest.left,
    NavDirection.right =>
      (source.left < dest.left || source.right <= dest.left) &&
          source.right < dest.right,
    NavDirection.up =>
      (source.bottom > dest.bottom || source.top >= dest.bottom) &&
          source.top > dest.top,
    NavDirection.down =>
      (source.top < dest.top || source.bottom <= dest.top) &&
          source.bottom < dest.bottom,
  };
}

/// Whether [a] and [b] overlap on the axis perpendicular to [dir].
bool beamsOverlap(NavDirection dir, Rect a, Rect b) {
  return dir.isHorizontal
      ? (b.bottom > a.top && b.top < a.bottom)
      : (b.right > a.left && b.left < a.right);
}

/// Whether [rect1] is a better next focus than [rect2] from [source].
bool isBetter(NavDirection dir, Rect source, Rect rect1, Rect rect2) {
  if (beamBeats(dir, source, rect1, rect2)) return true;
  if (beamBeats(dir, source, rect2, rect1)) return false;
  // Both in the beam: the nearest row (or column) first, then the one best
  // aligned with the source. Without this, a wide source (a settings card)
  // would skip a small button right below it for a wide card further down.
  if (beamsOverlap(dir, source, rect1) && beamsOverlap(dir, source, rect2)) {
    final m1 = majorAxisDistance(dir, source, rect1);
    final m2 = majorAxisDistance(dir, source, rect2);
    if ((m1 - m2).abs() > 1) return m1 < m2;
    return minorAxisDistance(dir, source, rect1) <
        minorAxisDistance(dir, source, rect2);
  }
  return weightedDistance(dir, source, rect1) <
      weightedDistance(dir, source, rect2);
}

/// Whether [rect1] wins over [rect2] by being in the source's beam.
bool beamBeats(NavDirection dir, Rect source, Rect rect1, Rect rect2) {
  final in1 = beamsOverlap(dir, source, rect1);
  final in2 = beamsOverlap(dir, source, rect2);
  if (in2 || !in1) return false;
  if (!isInDirection(source, rect2, dir)) return true;
  // Sideways, staying in the beam always wins.
  if (dir.isHorizontal) return true;
  // Vertically, the beam wins unless the other candidate is entirely closer.
  return majorAxisDistance(dir, source, rect1) <
      majorAxisDistanceToFarEdge(dir, source, rect2);
}

/// Gap between the source's leading edge and the candidate's near edge.
double majorAxisDistance(NavDirection dir, Rect source, Rect dest) {
  final d = switch (dir) {
    NavDirection.left => source.left - dest.right,
    NavDirection.right => dest.left - source.right,
    NavDirection.up => source.top - dest.bottom,
    NavDirection.down => dest.top - source.bottom,
  };
  return d < 0 ? 0 : d;
}

double majorAxisDistanceToFarEdge(NavDirection dir, Rect source, Rect dest) {
  final d = switch (dir) {
    NavDirection.left => source.left - dest.left,
    NavDirection.right => dest.right - source.right,
    NavDirection.up => source.top - dest.top,
    NavDirection.down => dest.bottom - source.bottom,
  };
  return d < 1 ? 1 : d;
}

/// Offset between centres across the direction of travel.
double minorAxisDistance(NavDirection dir, Rect source, Rect dest) {
  final Offset a = source.center;
  final Offset b = dest.center;
  return dir.isHorizontal ? (a.dy - b.dy).abs() : (a.dx - b.dx).abs();
}

/// Distance score: travel along the direction counts 13× more than drift.
double weightedDistance(NavDirection dir, Rect source, Rect dest) {
  final major = majorAxisDistance(dir, source, dest);
  final minor = minorAxisDistance(dir, source, dest);
  return 13 * major * major + minor * minor;
}

/// The candidate a fresh page should focus first: top-most, then left-most.
NavCandidate? firstInReadingOrder(Iterable<NavCandidate> candidates) {
  NavCandidate? best;
  for (final c in candidates) {
    if (best == null) {
      best = c;
      continue;
    }
    final dy = c.rect.top - best.rect.top;
    if (dy < -4 || (dy.abs() <= 4 && c.rect.left < best.rect.left)) best = c;
  }
  return best;
}
