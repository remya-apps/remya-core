/// The interface language of Remya apps (`shared/interface.toml`).
const interfaceLanguageSettingId = 'interface.language';

/// BCP 47 tags of the supported languages, named in the language itself.
const interfaceLanguages = {
  'en': 'English',
  'zh-Hans': '简体中文',
  'zh-Hant': '繁體中文',
  'ja': '日本語',
  'ko': '한국어',
  'de': 'Deutsch',
  'fr': 'Français',
  'es': 'Español',
  'pt-BR': 'Português (Brasil)',
  'ru': 'Русский',
  'it': 'Italiano',
  'pl': 'Polski',
  'nl': 'Nederlands',
  'tr': 'Türkçe',
  'uk': 'Українська',
  'cs': 'Čeština',
  'sv': 'Svenska',
  'id': 'Bahasa Indonesia',
  'vi': 'Tiếng Việt',
  'th': 'ไทย',
};

/// The saved choice in a `Get("interface")` value: `system` or a key of
/// [interfaceLanguages].
String interfaceLanguageFrom(Map<String, dynamic> value) {
  final table = value['interface'];
  final language = table is Map ? table['language'] : null;
  if (value['version'] != 1 ||
      (language != 'system' && !interfaceLanguages.containsKey(language))) {
    throw const FormatException('Unsupported shared interface schema');
  }
  return language as String;
}
