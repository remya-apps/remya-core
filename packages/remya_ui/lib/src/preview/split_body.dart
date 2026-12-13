import 'dart:math';

import 'package:material_ui/material_ui.dart';

/// A results list and its right-hand preview. Use [sideBySide] directly when
/// the viewport provides the height and controls narrow-screen behavior.
class RemyaSplitBody extends StatelessWidget {
  const RemyaSplitBody({
    required this.results,
    required this.preview,
    super.key,
  });

  static const panelWidth = 960.0;
  static const gap = 8.0;
  static const minSplitWidth = 550.0;

  static double sidebarWidthFor(double width) => width < minSplitWidth
      ? max(0.0, width - gap) * .44
      : min(344.0, width - gap - 300);

  static Widget sideBySide({
    required double width,
    required Widget results,
    required Widget sidebar,
  }) => Row(
    crossAxisAlignment: .stretch,
    spacing: gap,
    children: [
      Expanded(child: results),
      SizedBox(width: sidebarWidthFor(width), child: sidebar),
    ],
  );

  final Widget results;
  final Widget preview;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, constraints) {
      if (constraints.maxWidth < minSplitWidth) {
        return Column(
          crossAxisAlignment: .stretch,
          spacing: gap,
          children: [results, preview],
        );
      }
      return IntrinsicHeight(
        child: sideBySide(
          width: constraints.maxWidth,
          results: results,
          sidebar: preview,
        ),
      );
    },
  );
}
