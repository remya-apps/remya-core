import 'dart:convert';

import 'package:toml/toml.dart';

/// Fonts shared by Remya apps (`shared/typography.toml`).
const displayFontsSettingId = 'typography.display-fonts';
const monospaceFontsSettingId = 'typography.monospace-fonts';
const emojiFontsSettingId = 'typography.emoji-fonts';

const typographySettingIds = {
  displayFontsSettingId,
  monospaceFontsSettingId,
  emojiFontsSettingId,
};

/// The most families Core accepts in one list.
const typographyFamiliesMax = 8;

/// The `Get("typography")` value: font families in order of preference. They
/// need not be installed; apps append the matching generic family.
class TypographyConfig {
  const TypographyConfig({
    this.display = defaultDisplay,
    this.monospace = defaultMonospace,
    this.emoji = defaultEmoji,
  });

  static const defaultDisplay = [
    'Inter',
    'Noto Sans CJK SC',
    'Noto Sans CJK TC',
  ];
  static const defaultMonospace = [
    'JetBrains Mono',
    'JetBrainsMono Nerd Font Mono',
  ];
  static const defaultEmoji = ['Noto Color Emoji'];

  final List<String> display;
  final List<String> monospace;
  final List<String> emoji;

  factory TypographyConfig.parse(String content) =>
      .fromMap(TomlDocument.parse(content).toMap());

  factory TypographyConfig.fromMap(Map<String, dynamic> map) {
    final table = map['typography'] ?? const <String, dynamic>{};
    if (map['version'] != 1 ||
        map.keys.any((key) => !const {'version', 'typography'}.contains(key)) ||
        table is! Map ||
        table.keys.any(
          (key) => !const {
            'display_fonts',
            'monospace_fonts',
            'emoji_fonts',
          }.contains(key),
        )) {
      throw const FormatException('Unsupported shared typography schema');
    }
    List<String> families(String key, List<String> defaults) {
      final value = table[key] ?? const <String>[];
      if (value is! List ||
          value.length > typographyFamiliesMax ||
          value.any((family) => family is! String || family.trim().isEmpty)) {
        throw FormatException('Invalid typography $key');
      }
      return value.isEmpty ? defaults : .unmodifiable(value.cast<String>());
    }

    return .new(
      display: families('display_fonts', defaultDisplay),
      monospace: families('monospace_fonts', defaultMonospace),
      emoji: families('emoji_fonts', defaultEmoji),
    );
  }

  Map<String, dynamic> toMap() => {
    'version': 1,
    'typography': {
      'display_fonts': display,
      'monospace_fonts': monospace,
      'emoji_fonts': emoji,
    },
  };

  List<String> valueOf(String settingId) => switch (settingId) {
    displayFontsSettingId => display,
    monospaceFontsSettingId => monospace,
    emojiFontsSettingId => emoji,
    _ => throw ArgumentError.value(settingId, 'settingId'),
  };

  String toJson() => jsonEncode(toMap());

  @override
  bool operator ==(Object other) =>
      other is TypographyConfig && other.toJson() == toJson();

  @override
  int get hashCode => toJson().hashCode;
}
