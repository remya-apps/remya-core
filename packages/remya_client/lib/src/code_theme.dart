import 'dart:convert';

import 'dbus_client.dart';

/// Code highlighting themes shared by Remya apps (`shared/code-theme.toml`).
const lightCodeThemeSettingId = 'code-theme.light';
const darkCodeThemeSettingId = 'code-theme.dark';

const codeThemeSettingIds = {lightCodeThemeSettingId, darkCodeThemeSettingId};

/// Highlights with the app's own color scheme; needs no theme file.
const materialCodeTheme = 'material';

enum CodeThemeState { ready, missing, invalid }

/// Whether a slot's selected theme is ready for highlighting.
typedef CodeThemeStatus = ({CodeThemeState state, String? message});

/// A curated theme Core provides by id.
typedef CodeThemeOption = ({String id, String name, bool dark});

/// The `Get("code-theme")` value: one theme per brightness, each `material`,
/// a curated id or an `https://` URL of a VS Code or TextMate theme.
class CodeThemeConfig {
  const CodeThemeConfig({
    this.light = 'one-light',
    this.dark = 'one-dark-pro',
    this.status = const {},
    this.themes = const [],
  });

  final String light;
  final String dark;

  /// Keyed by setting id; a missing entry means ready.
  final Map<String, CodeThemeStatus> status;
  final List<CodeThemeOption> themes;

  factory CodeThemeConfig.fromMap(Map<String, dynamic> map) {
    final table = map['code-theme'];
    if (map['version'] != 1 ||
        table is! Map ||
        table['light'] is! String ||
        table['dark'] is! String) {
      throw const FormatException('Unsupported shared code theme schema');
    }
    final status = map['status'];
    final themes = map['themes'];
    return .new(
      light: table['light'] as String,
      dark: table['dark'] as String,
      status: {
        if (status is Map)
          for (final MapEntry(:key, :value) in status.entries)
            if (value is Map)
              'code-theme.$key': (
                state: CodeThemeState.values.firstWhere(
                  (state) => state.name == value['state'],
                  orElse: () => CodeThemeState.invalid,
                ),
                message: value['message'] as String?,
              ),
      },
      themes: [
        if (themes is List)
          for (final theme in themes.whereType<Map>())
            (
              id: theme['id'] as String,
              name: theme['name'] as String,
              dark: theme['variant'] == 'dark',
            ),
      ],
    );
  }

  String valueOf(String settingId) => switch (settingId) {
    lightCodeThemeSettingId => light,
    darkCodeThemeSettingId => dark,
    _ => throw ArgumentError.value(settingId, 'settingId'),
  };

  CodeThemeStatus statusOf(String settingId) =>
      status[settingId] ?? (state: CodeThemeState.ready, message: null);
}

/// One `Highlight` style. Colors are ARGB; [role] replaces [foreground] for
/// the `material` theme and names a token kind such as `keyword`.
typedef CodeHighlightStyle = ({
  int? foreground,
  String? role,
  bool bold,
  bool italic,
  bool underline,
});

/// The colors of a code theme, ARGB.
typedef CodeHighlightTheme = ({
  String name,
  int foreground,
  int background,
  int? lineHighlight,
});

/// The `Highlight` reply: text pieces per line, each with a [styles] index.
class CodeHighlight {
  const CodeHighlight({
    required this.lines,
    required this.styles,
    this.language,
    this.confidence,
    this.theme,
  });

  /// The syntax used, or null when the text stays plain.
  final String? language;

  /// The detector's probability when no path or hint chose the language.
  final double? confidence;

  /// Null when the `material` role colors apply.
  final CodeHighlightTheme? theme;
  final List<CodeHighlightStyle> styles;
  final List<List<(String, int)>> lines;

  factory CodeHighlight.fromMap(Map<String, dynamic> map) {
    final theme = map['theme'];
    return .new(
      language: map['language'] as String?,
      confidence: (map['confidence'] as num?)?.toDouble(),
      theme: theme is Map
          ? (
              name: theme['name'] as String? ?? '',
              foreground: parseCodeColor(theme['foreground'] as String),
              background: parseCodeColor(theme['background'] as String),
              lineHighlight: switch (theme['lineHighlight']) {
                final String color => parseCodeColor(color),
                _ => null,
              },
            )
          : null,
      styles: [
        for (final style in (map['styles'] as List).cast<Map>())
          (
            foreground: switch (style['fg']) {
              final String color => parseCodeColor(color),
              _ => null,
            },
            role: style['role'] as String?,
            bold: style['bold'] == true,
            italic: style['italic'] == true,
            underline: style['underline'] == true,
          ),
      ],
      lines: [
        for (final line in (map['lines'] as List).cast<List>())
          [
            for (final piece in line.cast<List>())
              (piece[0] as String, piece[1] as int),
          ],
      ],
    );
  }
}

/// Parses `#rrggbb` or `#rrggbbaa` into ARGB.
int parseCodeColor(String value) {
  final hex = value.startsWith('#') ? value.substring(1) : value;
  final rgba = switch (hex.length) {
    6 => '${hex}ff',
    8 => hex,
    _ => throw FormatException('Invalid color $value'),
  };
  final rgb = int.parse(rgba.substring(0, 6), radix: 16);
  final alpha = int.parse(rgba.substring(6), radix: 16);
  return alpha << 24 | rgb;
}

extension CodeHighlightClient on SettingsClient {
  /// Highlights [text] with the code theme of the given brightness. The
  /// language comes from [language], then [path], then the first line, then
  /// Core's detector.
  Future<CodeHighlight> highlight(
    String text, {
    String? path,
    String? language,
    required bool dark,
  }) async => .fromMap(
    await call('Highlight', [
      jsonEncode({
        'text': text,
        'path': ?path,
        'language': ?language,
        'dark': dark,
      }),
    ]),
  );
}
