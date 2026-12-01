import 'package:material_ui/material_ui.dart';

/// Lays [child] out at the full width it is given and, when it is taller
/// than the space, shrinks it to fit instead of overflowing: the content
/// of fixed-size cards stays whole at large text sizes (design 05 §5.10).
/// Smaller content sits at [alignment].
class ShrinkToFit extends StatelessWidget {
  const ShrinkToFit({
    super.key,
    required this.child,
    this.alignment = Alignment.bottomLeft,
  });

  final Widget child;
  final AlignmentGeometry alignment;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, constraints) => FittedBox(
      fit: BoxFit.scaleDown,
      alignment: alignment,
      child: SizedBox(width: constraints.maxWidth, child: child),
    ),
  );
}
