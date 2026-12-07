import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';
import 'package:remya_ui/preview_ui.dart';
import 'package:remya_ui/remya_ui.dart';
import 'package:remya_ui/settings_ui.dart';

const _plainStyle = (
  foreground: null,
  role: null,
  bold: false,
  italic: false,
  underline: false,
);

CodeHighlight _themed(CodeHighlightRequest request) => CodeHighlight(
  language: 'Fish',
  theme: (
    name: 'Dracula',
    foreground: 0xfff8f8f2,
    background: 0xff282a36,
    lineHighlight: null,
  ),
  styles: [
    _plainStyle,
    (
      foreground: 0xffff79c6,
      role: null,
      bold: true,
      italic: false,
      underline: false,
    ),
  ],
  lines: [
    [('end', 1), (' # done', 0)],
  ],
);

CodeHighlight _roles(CodeHighlightRequest request) => CodeHighlight(
  styles: [
    _plainStyle,
    (
      foreground: null,
      role: 'keyword',
      bold: false,
      italic: false,
      underline: false,
    ),
  ],
  lines: [
    [('end', 1)],
  ],
);

Future<void> _pump(WidgetTester tester, Widget child) => tester.pumpWidget(
  MaterialApp(
    theme: const RemyaTheme().theme(.light),
    home: Scaffold(body: SingleChildScrollView(child: child)),
  ),
);

TextSpan? _span(WidgetTester tester, String text) {
  for (final rich in tester.widgetList<RichText>(find.byType(RichText))) {
    TextSpan? found;
    rich.text.visitChildren((span) {
      if (span is TextSpan && span.text == text) found = span;
      return found == null;
    });
    if (found != null) return found;
  }
  return null;
}

class _Core extends SettingsClient {
  final updates = StreamController<SettingsChange>.broadcast();
  String dark = 'material';
  bool reject = false;
  final writes = <List<String>>[];

  @override
  Stream<SettingsChange> get changes => updates.stream;

  Map<String, dynamic> get _config => {
    'version': 1,
    'code-theme': {'light': 'material', 'dark': dark},
    'status': {
      'light': {'state': 'ready'},
      'dark': {'state': 'ready'},
    },
    'themes': [
      {'id': 'dracula', 'name': 'Dracula', 'variant': 'dark'},
      {'id': 'github-light', 'name': 'GitHub Light', 'variant': 'light'},
    ],
  };

  @override
  Future<Map<String, dynamic>> call(
    String method, [
    List<String> arguments = const [],
  ]) async {
    switch (method) {
      case 'Get':
        return _config;
      case 'Set':
        writes.add(arguments);
        if (reject) throw StateError('Download failed');
        dark = arguments.last;
        return _config;
      case 'Highlight':
        return {
          'language': null,
          'styles': [
            {'bold': false, 'italic': false, 'underline': false},
          ],
          'lines': <List>[],
        };
    }
    throw StateError('Unexpected $method');
  }
}

void main() {
  testWidgets('code stays plain without a highlighter', (tester) async {
    await _pump(tester, const RemyaPreviewCode('end # done'));
    expect(find.textContaining('end # done', findRichText: true), findsOne);
    expect(_span(tester, 'end'), isNull);
  });

  testWidgets('commands can drop the gutter and wrap', (tester) async {
    await _pump(
      tester,
      const RemyaPreviewCode('ls', lineNumbers: false, wrap: true),
    );
    expect(find.text('1'), findsNothing);
    final text = tester.widget<RichText>(
      find.textContaining('ls', findRichText: true),
    );
    expect(text.maxLines, isNull);
  });

  testWidgets('theme spans use theme colors and background', (tester) async {
    final requests = <CodeHighlightRequest>[];
    final controller = RemyaCodeHighlightController(
      highlight: (request) async {
        requests.add(request);
        return _themed(request);
      },
    );
    addTearDown(controller.dispose);
    await _pump(
      tester,
      RemyaCodeHighlighter(
        controller: controller,
        child: const RemyaPreviewCode('end # done', path: 'x.fish'),
      ),
    );
    await tester.pumpAndSettle();
    expect(requests.single.path, 'x.fish');
    expect(requests.single.dark, isFalse);
    final keyword = _span(tester, 'end')!;
    expect(keyword.style!.color, const Color(0xffff79c6));
    expect(keyword.style!.fontWeight, FontWeight.bold);
    expect(
      find.byWidgetPredicate(
        (widget) =>
            widget is DecoratedBox &&
            (widget.decoration as BoxDecoration).color ==
                const Color(0xff282a36),
      ),
      findsOne,
    );

    // A theme change refetches.
    controller.invalidate();
    await tester.pumpAndSettle();
    expect(requests, hasLength(2));
  });

  testWidgets('material roles follow the color scheme', (tester) async {
    final controller = RemyaCodeHighlightController(
      highlight: (request) async => _roles(request),
    );
    addTearDown(controller.dispose);
    await _pump(
      tester,
      RemyaCodeHighlighter(
        controller: controller,
        child: const RemyaPreviewCode('end'),
      ),
    );
    await tester.pumpAndSettle();
    final colors = const RemyaTheme().theme(.light).colorScheme;
    expect(_span(tester, 'end')!.style!.color, colors.primary);
    // Unstyled text follows the scheme, not an outer theme's text color.
    final line = tester.widget<RichText>(
      find.byWidgetPredicate(
        (widget) => widget is RichText && widget.text.toPlainText() == 'end',
      ),
    );
    expect(line.text.style!.color, colors.onSurface);
  });

  testWidgets('a failed highlight leaves plain text', (tester) async {
    var calls = 0;
    final controller = RemyaCodeHighlightController(
      highlight: (request) async {
        calls++;
        throw StateError('Core is not running');
      },
    );
    addTearDown(controller.dispose);
    await _pump(
      tester,
      RemyaCodeHighlighter(
        controller: controller,
        child: const RemyaPreviewCode('end # done'),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.textContaining('end # done', findRichText: true), findsOne);
    expect(calls, 1);
  });

  testWidgets('choosing themes saves, custom asks for a URL, failures keep '
      'the last theme', (tester) async {
    final core = _Core();
    addTearDown(core.updates.close);
    await _pump(tester, RemyaCodeThemeSettings(client: core));
    await tester.pumpAndSettle();

    final dark = find.byKey(const ValueKey('control-$darkCodeThemeSettingId'));
    await tester.tap(dark);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Dracula').last);
    await tester.pumpAndSettle();
    expect(core.writes.last, [darkCodeThemeSettingId, 'dracula']);

    await tester.tap(dark);
    await tester.pumpAndSettle();
    await tester.tap(find.text('Custom').last);
    await tester.pumpAndSettle();
    final field = find.byKey(ValueKey('field-$darkCodeThemeSettingId'));
    expect(field, findsOne);
    expect(core.writes, hasLength(1));

    core.reject = true;
    await tester.enterText(field, 'http://example.com/theme.json');
    await tester.testTextInput.receiveAction(.done);
    await tester.pumpAndSettle();
    expect(find.text('Enter an https:// URL'), findsOne);
    expect(core.writes, hasLength(1));

    await tester.enterText(field, 'https://example.com/theme.json');
    await tester.testTextInput.receiveAction(.done);
    await tester.pumpAndSettle();
    expect(core.writes.last.last, 'https://example.com/theme.json');
    expect(find.textContaining('Could not use this theme'), findsOne);
    expect(core.dark, 'dracula');
  });
}
