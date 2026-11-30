import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';

/// Text styles of the shared fonts, with generic families behind the chosen ones.
/// The display fonts are the theme's own font.
class RemyaFonts extends ThemeExtension<RemyaFonts> {
  const RemyaFonts([this.config = const TypographyConfig()]);

  final TypographyConfig config;

  // Emoji follow sans-serif: emoji fonts also draw digits, which would show
  // whenever none of the display fonts is installed.
  List<String> get display => [
    ...config.display,
    'sans-serif',
    ...config.emoji,
    'emoji',
  ];

  /// Code and fixed-width values.
  TextStyle get monospace =>
      _style([...config.monospace, 'monospace', ...display]);

  /// Text known to be emoji.
  TextStyle get emoji => _style([...config.emoji, 'emoji', ...display]);

  static TextStyle _style(List<String> families) => TextStyle(
    fontFamily: families.first,
    fontFamilyFallback: [
      ...{...families.skip(1)},
    ],
  );

  /// Fonts of the nearest [RemyaTheme], or the defaults.
  static RemyaFonts of(BuildContext context) =>
      Theme.of(context).extension<RemyaFonts>() ?? const RemyaFonts();

  @override
  RemyaFonts copyWith() => this;

  @override
  RemyaFonts lerp(RemyaFonts? other, double t) =>
      t < .5 || other == null ? this : other;

  @override
  bool operator ==(Object other) =>
      other is RemyaFonts && other.config == config;

  @override
  int get hashCode => config.hashCode;
}
