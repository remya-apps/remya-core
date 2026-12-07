import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';
import 'package:remya_ui/remya_ui.dart';
import 'package:remya_ui/settings_ui.dart';

class _Core extends SettingsClient {
  final updates = StreamController<SettingsChange>.broadcast();
  Map<String, dynamic> value = const FormatsConfig().toMap();
  final writes = <List<String>>[];

  @override
  Stream<SettingsChange> get changes => updates.stream;

  @override
  Future<Map<String, dynamic>> call(
    String method, [
    List<String> arguments = const [],
  ]) async {
    if (method == 'Set') {
      writes.add(arguments);
      final map = {...value['formats'] as Map<String, dynamic>};
      final key = arguments.first
          .substring('formats.'.length)
          .replaceAll('-', '_');
      map[key] = arguments.last;
      if (key.endsWith('_pattern')) {
        map[key.replaceFirst('_pattern', '_format')] = 'custom';
      }
      value = {'version': 1, 'formats': map};
    }
    return value;
  }
}

RemyaFormats _formats(FormatsConfig config, [String locale = 'en_US']) =>
    RemyaFormats(config, locale: locale);

void main() {
  final time = DateTime(2026, 11, 29, 15, 4, 5);

  test('system choices follow the locale and explicit choices override it', () {
    final us = _formats(const FormatsConfig());
    expect(us.use24Hour, isFalse);
    expect(us.time(time), '3:04 PM');
    expect(us.firstWeekday, DateTime.sunday);
    expect(us.shortDate(time), '11/29/2026');

    final de = _formats(const FormatsConfig(), 'de_DE');
    expect(de.time(time, seconds: true), '15:04:05');
    expect(de.firstWeekday, DateTime.monday);
    expect(de.firstWeekCutoff, DateTime.thursday);

    final custom = _formats(
      const FormatsConfig(
        timeFormat: '24h',
        firstWeekday: 'saturday',
        dateFormat: 'iso',
      ),
    );
    expect(custom.hourMinute(time), '15:04');
    expect(custom.dayPeriod(time), isNull);
    expect(custom.firstWeekday, DateTime.saturday);
    expect(custom.firstWeekCutoff, DateTime.friday);
    expect(custom.shortDate(time), '2026-11-29');
    expect(custom.monthDay(time), '11-29');
    expect(
      _formats(const FormatsConfig(dateFormat: 'dmy')).monthDay(time),
      '29/11',
    );
  });

  test('custom UTS #35 patterns replace the built-in layouts', () {
    final custom = _formats(
      const FormatsConfig(
        timeFormat: 'custom',
        timePattern: "HH 'h' mm",
        dateFormat: 'custom',
        datePattern: 'EEE, yyyy.MM.dd',
      ),
    );
    expect(custom.customTime, isTrue);
    expect(custom.use24Hour, isTrue);
    expect(custom.time(time, seconds: true), '15 h 04');
    expect(custom.shortDate(time), 'Sun, 2026.11.29');
    expect(custom.monthDay(time), 'Sun, 2026.11.29');
    expect(
      _formats(const FormatsConfig(timeFormat: 'custom', timePattern: 'h:mm a'))
          .use24Hour,
      isFalse,
    );
  });

  test('stored HH:mm values follow the clock format', () {
    final twelve = RemyaFormats(
      const FormatsConfig(timeFormat: '12h'),
      locale: 'en_US',
    );
    expect(twelve.clockValue('22:05'), '10:05 PM');
    expect(twelve.clockValue('00:00'), '12:00 AM');
    for (final invalid in ['24:00', '7:00', 'sunset', '']) {
      expect(twelve.clockValue(invalid), invalid);
    }
  });

  test('systemTimeLocale prefers LC_ALL, LC_TIME, then LANG', () {
    expect(systemTimeLocale({'LANG': 'de_DE.UTF-8'}), 'de');
    expect(systemTimeLocale({'LC_TIME': 'fr_FR.UTF-8', 'LANG': 'de'}), 'fr');
    expect(systemTimeLocale({'LANG': 'xx_YY'}), 'en_US');
  });

  test('the controller keeps the last valid formats', () async {
    final core = _Core();
    final controller = RemyaFormatsController(client: core, locale: 'en_US');
    await controller.start();
    core.updates.add((
      topic: 'formats',
      value: const FormatsConfig(timeFormat: '24h').toMap(),
    ));
    await pumpEventQueue();
    expect(controller.formats.use24Hour, isTrue);
    core.updates.add((
      topic: 'formats',
      value: {
        'version': 1,
        'formats': {'hour_cycle': 'auto'},
      },
    ));
    await pumpEventQueue();
    expect(controller.formats.use24Hour, isTrue);
    expect(controller.error, contains('Invalid'));
    controller.dispose();
  });

  testWidgets('the scope sets the hour cycle and the editor writes Core', (
    tester,
  ) async {
    final core = _Core();
    final controller = RemyaFormatsController(client: core, locale: 'en_US');
    await controller.start();
    late bool use24Hour;
    await tester.pumpWidget(
      MaterialApp(
        builder: (context, child) =>
            RemyaFormatsScope(controller: controller, child: child!),
        home: Scaffold(
          body: Column(
            children: [
              Builder(
                builder: (context) {
                  use24Hour = MediaQuery.alwaysUse24HourFormatOf(context);
                  return Text(RemyaFormats.of(context).hourMinute(DateTime(0)));
                },
              ),
              Expanded(
                child: SingleChildScrollView(
                  child: RemyaFormatSettings(client: core, locale: 'en_US'),
                ),
              ),
            ],
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(use24Hour, isFalse);
    expect(find.text('12:00'), findsOneWidget);

    expect(find.text('Regional format (12-hour)'), findsOneWidget);
    await tester.tap(
      find.byKey(const ValueKey('control-$timeFormatSettingId')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('24-hour').last);
    await tester.pumpAndSettle();
    expect(core.writes.single, [timeFormatSettingId, '24h']);
    core.updates.add((topic: 'formats', value: core.value));
    await tester.pumpAndSettle();
    expect(use24Hour, isTrue);
    expect(find.text('00:00'), findsOneWidget);
    controller.dispose();
  });

  testWidgets('Custom edits a checked pattern and saves it on Enter', (
    tester,
  ) async {
    final core = _Core();
    await tester.pumpWidget(
      MaterialApp(
        theme: ThemeData(
          extensions: const [
            RemyaFonts(TypographyConfig(monospace: ['Iosevka'])),
          ],
        ),
        home: Scaffold(
          body: SingleChildScrollView(
            child: RemyaFormatSettings(client: core, locale: 'en_US'),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const ValueKey('control-$dateFormatSettingId')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.text('Custom').last);
    await tester.pumpAndSettle();
    expect(core.writes, isEmpty);
    final field = find.byKey(const ValueKey('field-$datePatternSettingId'));
    expect(tester.widget<TextField>(field).controller!.text, 'M/d/y');
    // The pattern follows the shared monospace fonts, not a bare generic family.
    expect(tester.widget<TextField>(field).style?.fontFamily, 'Iosevka');
    expect(find.text('Pattern syntax: Unicode UTS #35'), findsOneWidget);

    await tester.enterText(field, 'yyyy T');
    await tester.pump();
    expect(find.textContaining('Unsupported letter T'), findsOneWidget);
    await tester.testTextInput.receiveAction(.done);
    await tester.pumpAndSettle();
    expect(core.writes, isEmpty);

    await tester.enterText(field, "yyyy-MM-dd 'W'");
    await tester.pump();
    expect(find.textContaining('Preview: '), findsOneWidget);
    await tester.testTextInput.receiveAction(.done);
    await tester.pumpAndSettle();
    expect(core.writes.single, [datePatternSettingId, "yyyy-MM-dd 'W'"]);
    expect(core.value['formats']['date_format'], 'custom');
  });
}
