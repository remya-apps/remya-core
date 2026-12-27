import 'l10n/messages.dart';
import 'language.dart';

final _messages = RemyaMessages(lookupRemyaUiMessages);

/// The messages of this package in the current interface language.
RemyaUiMessages get l10n => _messages.current;
