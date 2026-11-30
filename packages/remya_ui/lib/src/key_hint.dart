import 'package:material_ui/material_ui.dart';

/// One key, drawn as an outlined cap.
class RemyaKeycap extends StatelessWidget {
  const RemyaKeycap(this.label, {this.compact = false, super.key});

  final String label;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final height = compact ? 16.0 : 20.0;
    return Container(
      height: height,
      constraints: BoxConstraints(minWidth: height),
      alignment: Alignment.center,
      padding: EdgeInsets.symmetric(horizontal: compact ? 3 : 5),
      decoration: ShapeDecoration(
        shape: RoundedRectangleBorder(
          borderRadius: .circular(6),
          side: BorderSide(color: theme.colorScheme.outlineVariant),
        ),
      ),
      child: Text(
        label,
        style: theme.textTheme.labelSmall?.copyWith(
          fontSize: compact ? 10 : 11,
          letterSpacing: 0,
          color: theme.colorScheme.onSurfaceVariant,
        ),
      ),
    );
  }
}

/// A key combination with an optional short name for what it does.
class RemyaKeyHint extends StatelessWidget {
  const RemyaKeyHint(this.keys, {this.label, super.key});

  final List<String> keys;
  final String? label;

  @override
  Widget build(BuildContext context) => Row(
    mainAxisSize: .min,
    spacing: 4,
    children: [
      for (final key in keys) RemyaKeycap(key),
      if (label case final label?)
        Flexible(
          child: Text(label, style: Theme.of(context).textTheme.bodySmall),
        ),
    ],
  );
}
