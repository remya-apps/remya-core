import 'package:material_ui/material_ui.dart';

import 'button_style.dart';
import 'surfaces.dart';

/// Emphasis of a [SettingsButton].
enum SettingsButtonVariant {
  /// Default row action, such as Change or Pin to tray.
  tonal,

  /// The single primary action of a page or row, such as Connect.
  filled,

  /// A destructive or disconnecting action, such as Disconnect.
  destructive,
}

/// The solid MD3E button used for actions in settings rows.
class SettingsButton extends StatelessWidget {
  const SettingsButton({
    super.key,
    required this.label,
    required this.onPressed,
    this.icon,
    this.variant = .tonal,
  });

  final String label;
  final VoidCallback? onPressed;
  final Widget? icon;
  final SettingsButtonVariant variant;

  @override
  Widget build(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    final foreground = switch (variant) {
      .filled => colors.onPrimary,
      .tonal => colors.onSecondaryContainer,
      .destructive => colors.onErrorContainer,
    };
    var style = FilledButton.styleFrom(
      minimumSize: const Size(0, settingsControlHeight),
      padding: .fromLTRB(icon == null ? 16 : 12, 0, 16, 0),
      tapTargetSize: .shrinkWrap,
      splashFactory: NoSplash.splashFactory,
    );
    if (variant == .destructive) {
      style = destructiveTonalButtonStyle(context).merge(style);
    }
    style = style.copyWith(
      side: .resolveWith(
        (states) => states.contains(WidgetState.focused)
            ? BorderSide(color: foreground)
            : null,
      ),
    );
    final child = Row(
      mainAxisSize: .min,
      spacing: 8,
      children: [
        ?icon,
        Flexible(child: Text(label, maxLines: 1, overflow: .ellipsis)),
      ],
    );
    return switch (variant) {
      .filled => FilledButton(onPressed: onPressed, style: style, child: child),
      .tonal || .destructive => FilledButton.tonal(
        onPressed: onPressed,
        style: style,
        child: child,
      ),
    };
  }
}
