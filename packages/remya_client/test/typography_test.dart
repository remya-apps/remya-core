import 'package:remya_client/remya_client.dart';
import 'package:test/test.dart';

void main() {
  test('typography fills missing lists and rejects invalid ones', () {
    final config = TypographyConfig.parse(
      'version = 1\n[typography]\ndisplay_fonts = ["A", "B"]\nemoji_fonts = []',
    );
    expect(config.display, ['A', 'B']);
    expect(config.monospace, TypographyConfig.defaultMonospace);
    expect(config.valueOf(emojiFontsSettingId), TypographyConfig.defaultEmoji);
    expect(TypographyConfig.fromMap(config.toMap()), config);
    expect(config, isNot(const TypographyConfig()));
    expect(TypographyConfig.fromMap({'version': 1}), const TypographyConfig());
    for (final table in [
      {'display_fonts': 'A'},
      {
        'display_fonts': [1],
      },
      {
        'display_fonts': [' '],
      },
      {'display_fonts': List.generate(9, (i) => '$i')},
      {'serif_fonts': <String>[]},
    ]) {
      expect(
        () => TypographyConfig.fromMap({'version': 1, 'typography': table}),
        throwsFormatException,
        reason: '$table',
      );
    }
    expect(
      () => TypographyConfig.fromMap({'version': 2}),
      throwsFormatException,
    );
  });
}
