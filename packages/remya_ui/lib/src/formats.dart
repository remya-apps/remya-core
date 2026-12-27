import 'dart:async';
import 'dart:io';

import 'package:intl/date_symbol_data_local.dart';
import 'package:intl/date_symbols.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';

import 'l10n.dart';

// The local symbol data is installed synchronously; the future is a formality.
final _symbolsReady = initializeDateFormatting();

/// The intl locale of `LC_ALL`, `LC_TIME` or `LANG`, or `en_US`.
String systemTimeLocale([Map<String, String>? environment]) {
  _symbolsReady.ignore();
  final env = environment ?? Platform.environment;
  final configured = [env['LC_ALL'], env['LC_TIME'], env['LANG']]
      .whereType<String>()
      .firstWhere((value) => value.isNotEmpty, orElse: () => 'en_US');
  return Intl.verifiedLocale(
    configured.split(RegExp(r'[.@]')).first,
    DateFormat.localeExists,
    onFailure: (_) => 'en_US',
  )!;
}

/// The field letters of a UTS #35 pattern, without quoted literals.
String _fields(String pattern) => pattern.replaceAll(RegExp("'[^']*'"), '');

/// Shared [FormatsConfig] resolved against a regional format locale.
class RemyaFormats {
  RemyaFormats(this.config, {String? locale})
    : locale = locale ?? systemTimeLocale() {
    _symbolsReady.ignore();
  }

  final FormatsConfig config;

  /// The intl locale `system` choices follow.
  final String locale;

  DateSymbols get _symbols => DateFormat(null, locale).dateSymbols;

  /// True when [time] uses the custom UTS #35 time pattern.
  bool get customTime => config.timeFormat == 'custom';

  bool get use24Hour => switch (config.timeFormat) {
    '12h' => false,
    '24h' => true,
    'custom' when _fields(config.timePattern).contains(RegExp('[Hk]')) => true,
    'custom' when _fields(config.timePattern).contains(RegExp('[hK]')) => false,
    _ => !DateFormat.jm(locale).pattern!.contains('a'),
  };

  /// [DateTime.monday] through [DateTime.sunday].
  int get firstWeekday => switch (config.firstWeekday) {
    'monday' => DateTime.monday,
    'sunday' => DateTime.sunday,
    'saturday' => DateTime.saturday,
    _ => _symbols.FIRSTDAYOFWEEK + 1,
  };

  /// The weekday whose week is week 1: ISO for Monday, the locale's own rule
  /// for its first day, otherwise the week containing January 1.
  int get firstWeekCutoff {
    final first = firstWeekday;
    if (first == DateTime.monday) return DateTime.thursday;
    if (first == _symbols.FIRSTDAYOFWEEK + 1) {
      return _symbols.FIRSTWEEKCUTOFFDAY + 1;
    }
    return (first + 5) % 7 + 1;
  }

  String _pattern(String pattern, DateTime time) =>
      DateFormat(pattern, locale).format(time);

  /// `15:04` or `3:04`, without the day period. Custom patterns are not split.
  String hourMinute(DateTime time) =>
      _pattern(use24Hour ? 'HH:mm' : 'h:mm', time);

  /// `PM` in 12-hour time, otherwise null.
  String? dayPeriod(DateTime time) => use24Hour ? null : _pattern('a', time);

  /// The time of day; a custom pattern decides seconds itself.
  String time(DateTime time, {bool seconds = false}) {
    if (customTime) return _pattern(config.timePattern, time);
    final clock = seconds
        ? '${hourMinute(time)}:${_pattern('ss', time)}'
        : hourMinute(time);
    return [clock, ?dayPeriod(time)].join(' ');
  }

  /// A stored `HH:mm` setting value as a time of day; other text is returned as is.
  String clockValue(String value) {
    final match = RegExp(r'^(\d{2}):(\d{2})$').firstMatch(value);
    final (hour, minute) = (
      int.tryParse(match?[1] ?? ''),
      int.tryParse(match?[2] ?? ''),
    );
    if (hour == null || minute == null || hour > 23 || minute > 59) {
      return value;
    }
    return time(DateTime(2000, 1, 1, hour, minute));
  }

  /// A forecast-style hour: `15:00` or `3 PM`.
  String hour(DateTime time) => _pattern(use24Hour ? 'HH:00' : 'h a', time);

  /// The UTS #35 pattern [shortDate] uses.
  String get datePattern => switch (config.dateFormat) {
    'iso' => 'yyyy-MM-dd',
    'dmy' => 'dd/MM/yyyy',
    'mdy' => 'MM/dd/yyyy',
    'custom' => config.datePattern,
    _ => DateFormat.yMd(locale).pattern!,
  };

  /// The UTS #35 pattern [time] uses with seconds.
  String get timePattern => customTime
      ? config.timePattern
      : use24Hour
      ? 'HH:mm:ss'
      : 'h:mm:ss a';

  String shortDate(DateTime date) => _pattern(datePattern, date);

  /// [shortDate] without the year; a custom pattern is used whole.
  String monthDay(DateTime date) => switch (config.dateFormat) {
    'iso' => _pattern('MM-dd', date),
    'dmy' => _pattern('dd/MM', date),
    'mdy' => _pattern('MM/dd', date),
    'custom' => shortDate(date),
    _ => DateFormat.Md(locale).format(date),
  };

  /// Formats from the nearest [RemyaFormatsScope], or system defaults.
  static RemyaFormats of(BuildContext context) =>
      context
          .dependOnInheritedWidgetOfExactType<_FormatsInherited>()
          ?.formats ??
      (_fallback ??= RemyaFormats(const FormatsConfig()));

  static RemyaFormats? _fallback;
}

/// Follows `Get("formats")` and `Changed("formats")`, keeping the last valid
/// formats when Core is unavailable or reports invalid configuration.
class RemyaFormatsController extends ChangeNotifier {
  RemyaFormatsController({SettingsClient? client, String? locale})
    : _client = client ?? SettingsClient(),
      _ownsClient = client == null,
      formats = RemyaFormats(const FormatsConfig(), locale: locale);

  final SettingsClient _client;
  final bool _ownsClient;
  StreamSubscription<SettingsChange>? _changes;
  RemyaFormats formats;

  /// A read failure or invalid configuration; [formats] keeps the last valid value.
  String? error;

  /// The last failed [set], cleared by the next one.
  String? saveError;
  bool loaded = false;
  bool saving = false;
  bool _disposed = false;

  /// Starts following Core; idempotent.
  Future<void> start() async {
    if (_disposed || _changes != null) return;
    _changes = _client.changes.listen((change) {
      if (change.topic == 'formats') _apply(() => change.value);
    }, onError: (Object failure) => _fail('$failure'));
    await reload();
  }

  Future<void> reload() async {
    try {
      final value = await _client.call('Get', ['formats']);
      _apply(() => value);
    } catch (failure) {
      _fail(l10n.couldNotReadTimeAndDateFormats(failure: failure));
    }
    if (!loaded && !_disposed) {
      loaded = true;
      notifyListeners();
    }
  }

  /// Saves one of [formatSettingIds]; a failure is kept in [saveError].
  Future<void> set(String id, String value) async {
    if (saving || _disposed) return;
    saving = true;
    saveError = null;
    notifyListeners();
    try {
      final saved = await _client.call('Set', [id, value]);
      _apply(() => saved);
    } catch (failure) {
      saveError = l10n.couldNotSaveTimeAndDateFormats(failure: failure);
    }
    saving = false;
    if (!_disposed) notifyListeners();
  }

  void _apply(Map<String, dynamic> Function() read) {
    if (_disposed) return;
    try {
      final config = FormatsConfig.fromMap(read());
      final changed = config != formats.config || error != null;
      if (config != formats.config) {
        formats = RemyaFormats(config, locale: formats.locale);
      }
      error = null;
      if (changed) notifyListeners();
    } on FormatException catch (failure) {
      _fail(l10n.invalidTimeAndDateFormats(message: failure.message));
    }
  }

  void _fail(String message) {
    if (_disposed || message == error) return;
    error = message;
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

/// Provides [RemyaFormats.of] and makes [MediaQuery.alwaysUse24HourFormatOf]
/// follow the shared hour cycle. Place it inside `MaterialApp.builder`.
class RemyaFormatsScope extends StatelessWidget {
  const RemyaFormatsScope({
    super.key,
    required this.controller,
    required this.child,
  });

  final RemyaFormatsController controller;
  final Widget child;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: controller,
    builder: (context, child) {
      final formats = controller.formats;
      return _FormatsInherited(
        formats: formats,
        child: MediaQuery(
          data: MediaQuery.of(context)
              .copyWith(alwaysUse24HourFormat: formats.use24Hour),
          child: child!,
        ),
      );
    },
    child: child,
  );
}

class _FormatsInherited extends InheritedWidget {
  const _FormatsInherited({required this.formats, required super.child});

  final RemyaFormats formats;

  @override
  bool updateShouldNotify(_FormatsInherited old) => formats != old.formats;
}
