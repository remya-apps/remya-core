# Translations

Remya Bar, Screen Capture, Launcher, their settings windows and the shared
`remya_ui` pages are shown in one interface language. It is the shared setting
[`interface.language`](public-api.md#interface-language) and follows the system
language by default. Unsupported languages and missing messages show English.

## English is the source of truth

Normal development maintains English only.

- Add, change and remove messages in `app_en.arb`. Do not add, update or review
  any other language, and do not hold a change back for a translation. A message
  that a language does not have is shown in English.
- When the meaning of an English message changes, give it a new key, or delete
  its key from the other files. Otherwise the old translation keeps showing the
  old meaning. Leave the translations alone when only the wording changes.
- When a message is removed, remove its key from every file.
- Translate only when the maintainer asks for it, as a separate change.

## Files

| Package | Messages | Generated code |
| --- | --- | --- |
| Bar, Screen Capture, Launcher | `lib/l10n/app_*.arb` | `lib/l10n/generated/`, not committed; `flutter pub get`, `run` and `build` create it |
| `remya_ui` | `packages/remya_ui/lib/src/l10n/arb/app_*.arb` | `lib/src/l10n/messages*.dart`, committed because apps consume the package as source |

Run `fvm flutter gen-l10n` in the package after editing an ARB file. The setup is
Flutter's own [`gen_l10n`](https://docs.flutter.dev/ui/internationalization) with
`l10n.yaml`; built-in Material texts come from `GlobalMaterialLocalizations`.
`app_zh.arb` is Simplified Chinese and `app_pt.arb` is Brazilian Portuguese.

## Using messages

```dart
import '../../l10n/l10n.dart';

Text(l10n.batteryLevel(percent: percent))
```

`l10n` is a global getter, so controllers can use it without a `BuildContext`.
`RemyaLanguageController` rebuilds the whole app when the language changes.

- Every text that a user reads is a message, including tooltips, semantics
  labels and errors written by the app. Names of products, keys, units, formats
  and commands, logs, and error details from Core or the system are not.
- Read a message where it is shown. Do not keep one in a `const`, a `static`, a
  default parameter, a field of an enum value or a `late final`: it would stay in
  the old language. Give enums a getter with a `switch`.
- Never compare, parse or join translated text to decide something. Keep the
  state in an enum or a flag.
- Write whole sentences with placeholders. Do not build one from pieces, and use
  ICU plurals for counts. `messageParts` splits a message around its placeholder
  when the value needs its own style.
- Add a `description` when the English alone is ambiguous, such as “Open” or
  “Left”.
- Format weekday and month names inside a message with `remyaIntlLocale`. Dates
  and times in the user's regional format still come from `RemyaFormats`.

`translationProblems` in `package:remya_ui/testing.dart` reports messages that
English does not have and placeholders that differ. Every package runs it in a
test. It does not report missing translations.

## Adding an app or a language

An app sets `flutter: generate: true`, copies `l10n.yaml` and `lib/l10n/l10n.dart`
from another app, starts one `RemyaLanguageController` before `runApp`, passes
`remyaLocale`, `remyaSupportedLocales` and `remyaLocalizationsDelegates` to every
`MaterialApp`, and adds `remyaLanguagePage` to its settings window.

A language needs an entry in `INTERFACE` (`crates/service/src/shared_tables.rs`), in
`interfaceLanguages` (`remya_client`) and an ARB file in every package.
