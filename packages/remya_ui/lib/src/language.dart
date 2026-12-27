import 'dart:async';

import 'package:intl/date_symbol_data_local.dart';
import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';

/// The [interfaceLanguages] as Flutter locales. `pt` is Brazilian Portuguese.
final remyaSupportedLocales = List<Locale>.unmodifiable(
  interfaceLanguages.keys.map(_localeOf),
);

Locale _localeOf(String tag) => switch (tag.split('-')) {
  ['zh', final script] => .fromSubtags(languageCode: 'zh', scriptCode: script),
  [final language, ...] => Locale(language),
  [] => const Locale('en'),
};

Locale _locale = const Locale('en');
bool _applied = false;

/// The language every message is shown in. It is English until a
/// [RemyaLanguageController] starts.
Locale get remyaLocale => _locale;

// The local symbol data is installed synchronously; the future is a formality.
final _symbolsReady = initializeDateFormatting();

/// [remyaLocale] as an intl locale, for weekday and month names in messages.
/// Dates in the user's regional format come from `RemyaFormats` instead.
String get remyaIntlLocale {
  _symbolsReady.ignore();
  return switch (_locale) {
    Locale(scriptCode: 'Hant') => 'zh_TW',
    Locale(languageCode: 'zh') => 'zh_CN',
    Locale(languageCode: 'pt') => 'pt_BR',
    Locale(languageCode: 'en') => 'en_US',
    Locale(:final languageCode) => languageCode,
  };
}

/// The text before and after the one placeholder of [message], to give the
/// value its own style in any word order.
(String, String) messageParts(String Function(String value) message) {
  final [before, after] = message('\uFFFC').split('\uFFFC');
  return (before, after);
}

/// Texts of the built-in Material widgets. English needs no extra delegates.
List<LocalizationsDelegate<dynamic>>? get remyaLocalizationsDelegates =>
    _locale.languageCode == 'en' ? null : GlobalMaterialLocalizations.delegates;

/// The supported locale of a saved [choice]. `system` takes the first supported
/// one of the [system] locales; unsupported languages fall back to English.
Locale resolveRemyaLocale(String choice, List<Locale> system) {
  if (choice != 'system') return _localeOf(choice);
  for (final locale in system) {
    if (locale.languageCode == 'zh') {
      final traditional =
          locale.scriptCode == 'Hant' ||
          locale.scriptCode == null &&
              const {'TW', 'HK', 'MO'}.contains(locale.countryCode);
      return _localeOf(traditional ? 'zh-Hant' : 'zh-Hans');
    }
    for (final supported in remyaSupportedLocales) {
      if (supported.languageCode == locale.languageCode) return supported;
    }
  }
  return const Locale('en');
}

/// Holds the `gen_l10n` messages of one package in [remyaLocale], so that
/// controllers can use them without a [BuildContext].
class RemyaMessages<T extends Object> {
  RemyaMessages(this._lookup);

  final T Function(Locale) _lookup;
  Locale? _loaded;
  late T _messages;

  T get current {
    if (_loaded != _locale) {
      _messages = _lookup(_locale);
      _loaded = _locale;
    }
    return _messages;
  }
}

/// Follows `Get("interface")` and `Changed("interface")` and applies the
/// language to the whole app. The last valid language stays on errors.
class RemyaLanguageController extends ChangeNotifier {
  RemyaLanguageController({SettingsClient? client})
    : _client = client ?? SettingsClient(),
      _ownsClient = client == null;

  final SettingsClient _client;
  final bool _ownsClient;
  StreamSubscription<SettingsChange>? _changes;
  bool _disposed = false;

  /// `system` or a key of [interfaceLanguages]; null until the first read.
  String? choice;

  /// The last failed read or save.
  Object? error;
  bool saving = false;

  /// Starts following Core; idempotent.
  Future<void> start() async {
    if (_disposed || _changes != null) return;
    _changes = _client.changes.listen((change) {
      if (change.topic == 'interface') _apply(change.value);
    }, onError: _fail);
    await reload();
  }

  Future<void> reload() => _request('Get', ['interface']);

  Future<void> set(String language) async {
    if (saving || _disposed) return;
    saving = true;
    notifyListeners();
    await _request('Set', [interfaceLanguageSettingId, language]);
    saving = false;
    if (!_disposed) notifyListeners();
  }

  Future<void> _request(String method, List<String> arguments) async {
    try {
      _apply(await _client.call(method, arguments));
    } catch (failure) {
      _fail(failure);
    }
  }

  void _apply(Map<String, dynamic> value) {
    if (_disposed) return;
    try {
      choice = interfaceLanguageFrom(value);
    } on FormatException catch (failure) {
      return _fail(failure);
    }
    error = null;
    _show(choice!);
    notifyListeners();
  }

  void _show(String choice) {
    _applied = true;
    final next = resolveRemyaLocale(
      choice,
      WidgetsBinding.instance.platformDispatcher.locales,
    );
    if (next == _locale) return;
    _locale = next;
    // Messages are read without a context, so no element depends on them.
    void rebuild(Element element) {
      element.markNeedsBuild();
      element.visitChildren(rebuild);
    }

    WidgetsBinding.instance.rootElement?.visitChildren(rebuild);
  }

  void _fail(Object failure) {
    if (_disposed) return;
    debugPrint('Interface language: $failure');
    error = failure;
    if (!_applied) _show('system');
    notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    final cancel = _changes?.cancel() ?? Future<void>.value();
    unawaited(
      cancel.catchError((Object _) {}).whenComplete(() {
        if (_ownsClient) return _client.close().catchError((Object _) {});
      }),
    );
    super.dispose();
  }
}
