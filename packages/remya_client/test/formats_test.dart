import 'package:remya_client/remya_client.dart';
import 'package:test/test.dart';

void main() {
  test('formats fill missing keys and reject unknown values', () {
    final config = FormatsConfig.fromMap({
      'version': 1,
      'formats': {'time_format': '24h'},
    });
    expect(config.timeFormat, '24h');
    expect(config.valueOf(firstWeekdaySettingId), 'system');
    expect(FormatsConfig.fromMap(config.toMap()), config);
    for (final formats in [
      {'time_format': 'auto'},
      {'clock': '24h'},
      {'date_format': 'custom'},
      {'date_format': 'custom', 'date_pattern': 'yyyy T'},
    ]) {
      expect(
        () => FormatsConfig.fromMap({'version': 1, 'formats': formats}),
        throwsFormatException,
      );
    }
    expect(
      () => FormatsConfig.fromMap({'version': 2, 'formats': {}}),
      throwsFormatException,
    );
  });

  test('patterns follow UTS #35 with the letters Core accepts', () {
    for (final valid in ['yyyy-MM-dd', "h:mm a 'o''clock'", 'EEE d MMM']) {
      expect(formatPatternError(valid), isNull, reason: valid);
    }
    for (final invalid in ['', "''", 'yyyy T', "'open", 'HH\n', 'y' * 65]) {
      expect(formatPatternError(invalid), isNotNull, reason: invalid);
    }
  });
}
