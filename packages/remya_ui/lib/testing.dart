/// Checks for the tests of Remya apps.
library;

import 'dart:convert';
import 'dart:io';

import 'src/language.dart';

/// What is wrong with the translations in [directory], one line each.
///
/// English is complete by definition. A message missing from another language
/// is fine because English is shown; one that English does not have, or one with
/// other placeholders, is a problem.
List<String> translationProblems(Directory directory) {
  Map<String, dynamic> read(String name) =>
      jsonDecode(File('${directory.path}/app_$name.arb').readAsStringSync())
          as Map<String, dynamic>;

  final english = read('en');
  final problems = <String>[];
  for (final locale in remyaSupportedLocales) {
    // `zh` is the Simplified Chinese file; gen_l10n requires a base language.
    final name = locale.scriptCode == 'Hans'
        ? 'zh'
        : locale.toLanguageTag().replaceAll('-', '_');
    final messages = read(name);
    if (messages['@@locale'] != name) problems.add('$name: wrong @@locale');
    for (final MapEntry(:key, :value) in messages.entries) {
      if (key.startsWith('@')) continue;
      final source = english[key];
      if (source is! String) {
        problems.add('$name: unknown message $key');
      } else if (value is! String || value.trim().isEmpty) {
        problems.add('$name: empty message $key');
      } else if (_shape(value) != _shape(source)) {
        problems.add('$name: other placeholders in $key');
      }
    }
  }
  return problems;
}

/// The arguments of an ICU [message]: plain ones as often as they occur outside
/// plurals, plural ones once.
String _shape(String message) {
  final found = <String>[];
  void scan(String text) {
    for (var i = 0; i < text.length; i++) {
      if (text[i] != '{') continue;
      final start = i + 1;
      for (var depth = 1; depth > 0;) {
        i++;
        if (i == text.length) return found.add('unbalanced braces');
        if (text[i] == '{') depth++;
        if (text[i] == '}') depth--;
      }
      final body = text.substring(start, i);
      final plural = RegExp(r'^\s*(\w+)\s*,\s*(plural|select)\s*,')
          .firstMatch(body);
      if (plural == null) {
        found.add(body.trim());
      } else {
        found.add('${plural[1]}, ${plural[2]}');
        if (!RegExp(r'\bother\s*\{').hasMatch(body)) found.add('no other case');
      }
    }
  }

  scan(message);
  return (found..sort()).join('; ');
}
