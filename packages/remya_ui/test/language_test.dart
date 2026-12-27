import 'dart:async';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';
import 'package:remya_ui/remya_ui.dart';
import 'package:remya_ui/settings_ui.dart';
import 'package:remya_ui/src/l10n.dart';
import 'package:remya_ui/testing.dart';

class _Core extends SettingsClient {
  final updates = StreamController<SettingsChange>.broadcast();
  String language = 'en';
  Object? failure;

  Map<String, dynamic> get value => {
    'version': 1,
    'interface': {'language': language},
  };

  @override
  Stream<SettingsChange> get changes => updates.stream;

  @override
  Future<Map<String, dynamic>> call(
    String method, [
    List<String> arguments = const [],
  ]) async {
    if (failure case final failure?) throw failure;
    if (method == 'Set') language = arguments.last;
    return value;
  }
}

void main() {
  Locale resolve(List<Locale> system) => resolveRemyaLocale('system', system);

  test('the system language falls back to English', () {
    expect(resolve(const [Locale('zh', 'CN')]).toLanguageTag(), 'zh-Hans');
    expect(resolve(const [Locale('zh', 'TW')]).toLanguageTag(), 'zh-Hant');
    expect(resolve(const [Locale('zh', 'HK')]).toLanguageTag(), 'zh-Hant');
    expect(resolve(const [Locale('pt', 'PT')]), const Locale('pt'));
    expect(
      resolve(const [Locale('eo'), Locale('de', 'AT')]),
      const Locale('de'),
    );
    expect(resolve(const [Locale('eo')]), const Locale('en'));
    expect(resolve(const []), const Locale('en'));
    expect(resolveRemyaLocale('pt-BR', const []), const Locale('pt'));
  });

  test('every supported language has valid translations', () {
    expect(translationProblems(Directory('lib/src/l10n/arb')), isEmpty);
  });

  test('messageParts keeps the text around a value', () {
    expect(messageParts((value) => 'a $value b'), ('a ', ' b'));
  });

  testWidgets('a language change rebuilds const widgets and stays on errors', (
    tester,
  ) async {
    final core = _Core();
    final controller = RemyaLanguageController(client: core);
    addTearDown(() async {
      core.failure = null;
      await controller.set('en');
      controller.dispose();
    });
    await controller.start();
    await tester.pumpWidget(
      const MaterialApp(home: Scaffold(body: _Message())),
    );
    final english = l10n.language;
    expect(find.text(english), findsOneWidget);

    for (final language in ['zh-Hans', 'zh-Hant', 'de']) {
      core.language = language;
      core.updates.add((topic: 'interface', value: core.value));
      await tester.pump();
      await tester.pump();
      expect(remyaLocale.toLanguageTag(), language);
      expect(find.text(l10n.language), findsOneWidget);
      expect(l10n.language, isNot(english));
    }

    core.failure = StateError('offline');
    await controller.reload();
    expect(remyaLocale, const Locale('de'));
    expect(controller.error, isNotNull);
  });

  testWidgets('the language page saves the shared setting', (tester) async {
    final core = _Core();
    addTearDown(() async {
      final controller = RemyaLanguageController(client: core);
      await controller.set('en');
      controller.dispose();
    });
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(body: RemyaLanguageSettings(client: core)),
      ),
    );
    await tester.pumpAndSettle();
    final choice = tester.widget<SettingsChoice<String>>(
      find.byKey(const ValueKey('control-interface.language')),
    );
    expect(choice.choices.keys, ['system', ...interfaceLanguages.keys]);
    choice.onSelected!('ja');
    await tester.pumpAndSettle();
    expect(core.language, 'ja');
    expect(remyaLocale, const Locale('ja'));
  });
}

class _Message extends StatelessWidget {
  const _Message();

  @override
  Widget build(BuildContext context) => Text(l10n.language);
}
