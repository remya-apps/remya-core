import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:remya_ui/preview_ui.dart';

Widget _icon({
  required String basename,
  required bool isDirectory,
  required double size,
}) => SizedBox.square(key: ValueKey((basename, isDirectory)), dimension: size);

Future<void> _pump(
  WidgetTester tester,
  Map<String, dynamic>? data, {
  String path = '/tmp/code.dart',
  double width = 380,
  bool directory = false,
  bool loading = false,
  int? line,
}) => tester.pumpWidget(
  MaterialApp(
    home: Scaffold(
      body: SizedBox(
        width: width,
        height: 300,
        child: RemyaSplitBody.sideBySide(
          width: width,
          results: const Text('Results'),
          sidebar: RemyaFilePreview(
            path: path,
            name: path.split('/').last,
            isDirectory: directory,
            iconBuilder: _icon,
            line: line,
            data: data,
            compact: width < RemyaSplitBody.minSplitWidth,
            loading: loading,
          ),
        ),
      ),
    ),
  ),
);

void main() {
  testWidgets('split retains its right pane across compact and wide layouts', (
    tester,
  ) async {
    for (final (width, sidebar) in [
      (380.0, 163.68),
      (540.0, 234.08),
      (622.0, 314.0),
      (800.0, 344.0),
    ]) {
      await _pump(tester, const {
        'kind': 'text',
        'text': 'print("a long line of source code");',
        'startLine': 17,
        'selectedLine': 17,
        'size': 4096,
        'modified': 12345,
      }, width: width);
      final pane = tester.getRect(find.byType(RemyaFilePreview));
      final list = tester.getRect(find.text('Results'));
      expect(pane.left, list.right + 8);
      expect(pane.width, closeTo(sidebar, .001));
      expect(pane.bottom, list.bottom);
      expect(find.byKey(const ValueKey(('code.dart', false))), findsOneWidget);
      final code = tester.widget<RemyaPreviewCode>(
        find.byType(RemyaPreviewCode),
      );
      expect(code.firstLine, 17);
      expect(code.highlightedLine, 17);
      expect(find.text('4.0 KB'), findsOneWidget);
      expect(tester.takeException(), isNull);
    }
  });

  testWidgets('only the current file and line can display content', (
    tester,
  ) async {
    const text = {'kind': 'text', 'text': 'previous hit'};
    await _pump(tester, text, line: 4);
    expect(find.byType(RemyaPreviewCode), findsOneWidget);
    await _pump(tester, text, line: 5);
    expect(find.byType(RemyaPreviewCode), findsNothing);
    await _pump(tester, {...text, 'path': '/tmp/other.dart'});
    expect(find.byType(RemyaPreviewCode), findsNothing);
    await _pump(tester, text, loading: true);
    expect(find.byType(RemyaPreviewCode), findsNothing);
    expect(find.bySemanticsLabel('Loading preview'), findsOneWidget);
    await _pump(tester, const {'kind': 'text', 'text': ''});
    expect(find.text('Empty file'), findsOneWidget);
  });

  testWidgets('folders preview five children with file and folder icons', (
    tester,
  ) async {
    await _pump(
      tester,
      {
        'kind': 'directory',
        'childCount': 12,
        'children': [
          {'name': 'src', 'directory': true},
          for (var i = 0; i < 6; i++) {'name': 'document-$i.md'},
        ],
      },
      path: '/tmp/projects',
      directory: true,
    );
    expect(find.byKey(const ValueKey(('projects', true))), findsOneWidget);
    expect(find.byKey(const ValueKey(('src', true))), findsOneWidget);
    expect(
      find.byKey(const ValueKey(('document-3.md', false))),
      findsOneWidget,
    );
    expect(find.text('document-4.md'), findsNothing);
    expect(find.text('+7 more'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('invalid thumbnails retain dimensions and a readable fallback', (
    tester,
  ) async {
    await _pump(tester, const {
      'kind': 'image',
      'width': 1920,
      'height': 1080,
      'imageBase64': '!',
    }, path: '/tmp/broken.png');
    expect(find.text('1920 × 1080'), findsOneWidget);
    expect(find.text('Image preview unavailable'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });
}
