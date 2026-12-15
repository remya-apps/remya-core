import 'package:material_ui/material_ui.dart';

import 'package:remya_client/settings_contract.dart';

import 'fonts.dart';

export 'package:remya_client/settings_contract.dart' show MaterialContrast;

extension MaterialStyleKey on DynamicSchemeVariant {
  String get configKey => name.replaceAllMapped(
    RegExp('[A-Z]'),
    (match) => '_${match[0]!.toLowerCase()}',
  );
}

/// The shared Material color scheme and fonts used by Remya applications.
class RemyaTheme {
  const RemyaTheme({
    this.styleVariant = .tonalSpot,
    this.mode = .light,
    this.contrast = .standard,
    this.seedColor = defaultSeed,
    this.typography = const TypographyConfig(),
  });

  static const defaultSeed = Color(0xFF8054C9);

  /// Parses `#RRGGBB`; anything else keeps the default seed.
  static Color seedFromHex(String? hex) {
    final value = hex == null
        ? null
        : int.tryParse(hex.substring(1), radix: 16);
    return value == null ? defaultSeed : Color(0xFF000000 | value);
  }

  final DynamicSchemeVariant styleVariant;
  final ThemeMode mode;
  final MaterialContrast contrast;
  final Color seedColor;
  final TypographyConfig typography;

  factory RemyaTheme.parse(String content) =>
      .fromConfig(ThemeConfig.parse(content));

  factory RemyaTheme.fromMap(Map<String, dynamic> map) =>
      .fromConfig(ThemeConfig.fromMap(map));

  factory RemyaTheme.fromConfig(
    ThemeConfig config, {
    TypographyConfig typography = const TypographyConfig(),
  }) => .new(
    styleVariant: DynamicSchemeVariant.values.singleWhere(
      (value) => value.configKey == config.styleVariant,
    ),
    mode: config.mode == 'dark' ? .dark : .light,
    contrast: config.contrast,
    seedColor: seedFromHex(config.seedColor),
    typography: typography,
  );

  ThemeData theme(Brightness brightness) {
    final fonts = RemyaFonts(typography);
    final colors = ColorScheme.fromSeed(
      seedColor: seedColor,
      brightness: brightness,
      dynamicSchemeVariant: styleVariant,
      contrastLevel: contrast.level,
    );
    // MD3E container & pill-item overrides until material_ui styles Menu natively.
    const menuStyle = MenuStyle(
      padding: WidgetStatePropertyAll(EdgeInsets.all(6)),
      shape: WidgetStatePropertyAll(
        RoundedRectangleBorder(borderRadius: .all(.circular(18))),
      ),
    );
    return .new(
      useMaterial3: true,
      colorScheme: colors,
      typography: .material2025(platform: .linux, colorScheme: colors),
      iconButtonTheme: const .new(variant: .material3Expressive),
      filledButtonTheme: const .new(variant: .material3Expressive),
      elevatedButtonTheme: const .new(variant: .material3Expressive),
      outlinedButtonTheme: const .new(variant: .material3Expressive),
      textButtonTheme: const .new(variant: .material3Expressive),
      // copyWith: the constructor's opt-in flag is deprecated, copyWith's is not.
      progressIndicatorTheme: const ProgressIndicatorThemeData().copyWith(
        year2023: false,
      ),
      sliderTheme: const SliderThemeData().copyWith(year2023: false),
      menuTheme: const MenuThemeData(style: menuStyle),
      menuButtonTheme: MenuButtonThemeData(
        style: ButtonStyle(
          shape: const WidgetStatePropertyAll(StadiumBorder()),
          minimumSize: const WidgetStatePropertyAll(Size(64, 40)),
          padding: const WidgetStatePropertyAll(
            EdgeInsets.symmetric(horizontal: 14, vertical: 8),
          ),
          // Menu items draw no container, even disabled; null would fall
          // through to the expressive TextButton's disabled fill.
          backgroundColor: .resolveWith((states) {
            if (states.contains(WidgetState.disabled)) {
              return Colors.transparent;
            }
            if (states.contains(WidgetState.selected)) {
              return colors.secondaryContainer;
            }
            return null;
          }),
          foregroundColor: .resolveWith((states) {
            if (states.contains(WidgetState.disabled)) {
              return colors.onSurface.withValues(alpha: .38);
            }
            if (states.contains(WidgetState.selected)) {
              return colors.onSecondaryContainer;
            }
            return colors.onSurface;
          }),
          iconColor: .resolveWith((states) {
            if (states.contains(WidgetState.disabled)) {
              return colors.onSurface.withValues(alpha: .38);
            }
            if (states.contains(WidgetState.selected)) {
              return colors.onSecondaryContainer;
            }
            return colors.onSurfaceVariant;
          }),
          overlayColor: .resolveWith((states) {
            final base = states.contains(WidgetState.selected)
                ? colors.onSecondaryContainer
                : colors.onSurface;
            if (states.contains(WidgetState.pressed) ||
                states.contains(WidgetState.focused)) {
              return base.withValues(alpha: .1);
            }
            if (states.contains(WidgetState.hovered)) {
              return base.withValues(alpha: .08);
            }
            return null;
          }),
        ),
      ),
      dropdownMenuTheme: const DropdownMenuThemeData(
        menuStyle: menuStyle,
        inputDecorationTheme: InputDecorationThemeData(
          isDense: true,
          constraints: BoxConstraints.tightFor(height: 48),
          contentPadding: .symmetric(horizontal: 14),
          border: OutlineInputBorder(borderRadius: .all(.circular(14))),
        ),
      ),
      fontFamily: fonts.display.first,
      fontFamilyFallback: fonts.display.sublist(1),
      extensions: [fonts],
    );
  }
}
