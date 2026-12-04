import 'package:remya_client/remya_client.dart';
import 'package:test/test.dart';

void main() {
  test('theme backup input reads bounded UTF-8 across chunks', () async {
    expect(
      await readThemeBackup(
        Stream.fromIterable([
          [0xc3],
          [0xa9],
        ]),
      ),
      'é',
    );
    expect(
      (await readThemeBackup(Stream.value(List.filled(4096, 0x20)))).length,
      4096,
    );
    await expectLater(
      readThemeBackup(
        Stream.fromIterable([
          List.filled(4096, 0x20),
          [0x20],
        ]),
      ),
      throwsFormatException,
    );
    await expectLater(
      readThemeBackup(Stream.value([0x00])),
      throwsFormatException,
    );
  });
}
