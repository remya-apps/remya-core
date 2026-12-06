import 'package:remya_client/settings_contract.dart';
import 'package:test/test.dart';

void main() {
  test('parses the code theme config with status and catalog', () {
    final config = CodeThemeConfig.fromMap({
      'version': 1,
      'code-theme': {'light': 'material', 'dark': 'https://example.com/t.json'},
      'status': {
        'light': {'state': 'ready'},
        'dark': {'state': 'missing'},
      },
      'themes': [
        {'id': 'dracula', 'name': 'Dracula', 'variant': 'dark'},
      ],
    });
    expect(config.valueOf(lightCodeThemeSettingId), materialCodeTheme);
    expect(config.dark, 'https://example.com/t.json');
    expect(
      config.statusOf(darkCodeThemeSettingId).state,
      CodeThemeState.missing,
    );
    expect(
      config.statusOf(lightCodeThemeSettingId).state,
      CodeThemeState.ready,
    );
    expect(config.themes.single, (id: 'dracula', name: 'Dracula', dark: true));
  });

  test('rejects an unknown schema', () {
    expect(
      () => CodeThemeConfig.fromMap({'version': 2, 'code-theme': {}}),
      throwsFormatException,
    );
  });

  test('parses highlight replies and colors', () {
    final result = CodeHighlight.fromMap({
      'language': 'Fish',
      'confidence': null,
      'theme': {
        'name': 'Dracula',
        'foreground': '#f8f8f2ff',
        'background': '#282a36',
        'lineHighlight': null,
      },
      'styles': [
        {'bold': false, 'italic': false, 'underline': false},
        {'fg': '#ff79c680', 'bold': true, 'italic': false, 'underline': false},
      ],
      'lines': [
        [
          ['end', 1],
          [' # done', 0],
        ],
      ],
    });
    expect(result.language, 'Fish');
    expect(result.theme!.background, 0xff282a36);
    expect(result.styles[1].foreground, 0x80ff79c6);
    expect(result.styles[1].bold, isTrue);
    expect(result.lines.single.first, ('end', 1));
  });
}
