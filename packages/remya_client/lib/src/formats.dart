/// Time and date formats shared by Remya apps (`shared/formats.toml`).
const timeFormatSettingId = 'formats.time-format';
const timePatternSettingId = 'formats.time-pattern';
const firstWeekdaySettingId = 'formats.first-weekday';
const dateFormatSettingId = 'formats.date-format';
const datePatternSettingId = 'formats.date-pattern';

/// The choices edited as rows; each pattern belongs to its format's row.
const formatSettingIds = {
  timeFormatSettingId,
  firstWeekdaySettingId,
  dateFormatSettingId,
};

/// The date field symbol table of Unicode Technical Standard #35.
const formatPatternReference =
    'https://www.unicode.org/reports/tr35/tr35-dates.html#Date_Field_Symbol_Table';

/// UTS #35 field letters that Core and `intl` both support.
const _patternFields = 'GyMLdcEahHkKmsSzZvQ';
const _patternMaxChars = 64;

/// Why [pattern] is not an accepted UTS #35 pattern, or null. Matches Core.
String? formatPatternError(String pattern) {
  if (pattern.runes.length > _patternMaxChars) {
    return 'Use at most $_patternMaxChars characters';
  }
  var quoted = false;
  var fields = 0;
  for (final rune in pattern.runes) {
    final char = String.fromCharCode(rune);
    if (rune < 0x20 || (rune >= 0x7f && rune < 0xa0)) {
      return 'Control characters are not allowed';
    }
    if (char == "'") {
      quoted = !quoted;
    } else if (!quoted && RegExp('[A-Za-z]').hasMatch(char)) {
      if (!_patternFields.contains(char)) {
        return 'Unsupported letter $char; quote literal text';
      }
      fields++;
    }
  }
  if (quoted) return 'Unterminated quote';
  if (fields == 0) return 'Add at least one date or time field';
  return null;
}

/// The `Get("formats")` value. `system` follows the regional format (`LC_TIME`);
/// `custom` uses a UTS #35 pattern.
class FormatsConfig {
  const FormatsConfig({
    this.timeFormat = 'system',
    this.timePattern = '',
    this.firstWeekday = 'system',
    this.dateFormat = 'system',
    this.datePattern = '',
  });

  static const timeFormats = {'system', '12h', '24h', 'custom'};
  static const firstWeekdays = {'system', 'monday', 'sunday', 'saturday'};

  /// `iso` is `2026-11-29`, `dmy` `29/11/2026` and `mdy` `11/29/2026`.
  static const dateFormats = {'system', 'iso', 'dmy', 'mdy', 'custom'};

  final String timeFormat;
  final String timePattern;
  final String firstWeekday;
  final String dateFormat;
  final String datePattern;

  factory FormatsConfig.fromMap(Map<String, dynamic> map) {
    final formats = map['formats'];
    if (map['version'] != 1 ||
        map.keys.any((key) => !const {'version', 'formats'}.contains(key)) ||
        formats is! Map ||
        formats.keys.any(
          (key) => !const {
            'time_format',
            'time_pattern',
            'first_weekday',
            'date_format',
            'date_pattern',
          }.contains(key),
        )) {
      throw const FormatException('Unsupported shared formats schema');
    }
    String choice(String key, Set<String> choices) {
      final value = formats[key] ?? 'system';
      if (!choices.contains(value)) {
        throw FormatException('Invalid formats $key');
      }
      return value as String;
    }

    String pattern(String key, String format) {
      final value = formats[key] ?? '';
      if (value is! String ||
          (value.isEmpty && format == 'custom') ||
          (value.isNotEmpty && formatPatternError(value) != null)) {
        throw FormatException('Invalid formats $key');
      }
      return value;
    }

    final timeFormat = choice('time_format', timeFormats);
    final dateFormat = choice('date_format', dateFormats);
    return .new(
      timeFormat: timeFormat,
      timePattern: pattern('time_pattern', timeFormat),
      firstWeekday: choice('first_weekday', firstWeekdays),
      dateFormat: dateFormat,
      datePattern: pattern('date_pattern', dateFormat),
    );
  }

  Map<String, dynamic> toMap() => {
    'version': 1,
    'formats': {
      'time_format': timeFormat,
      'time_pattern': timePattern,
      'first_weekday': firstWeekday,
      'date_format': dateFormat,
      'date_pattern': datePattern,
    },
  };

  String valueOf(String settingId) => switch (settingId) {
    timeFormatSettingId => timeFormat,
    timePatternSettingId => timePattern,
    firstWeekdaySettingId => firstWeekday,
    dateFormatSettingId => dateFormat,
    datePatternSettingId => datePattern,
    _ => throw ArgumentError.value(settingId, 'settingId'),
  };

  @override
  bool operator ==(Object other) =>
      other is FormatsConfig &&
      other.timeFormat == timeFormat &&
      other.timePattern == timePattern &&
      other.firstWeekday == firstWeekday &&
      other.dateFormat == dateFormat &&
      other.datePattern == datePattern;

  @override
  int get hashCode => Object.hash(
    timeFormat,
    timePattern,
    firstWeekday,
    dateFormat,
    datePattern,
  );
}
