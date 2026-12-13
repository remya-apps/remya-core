import 'package:flutter/services.dart';
import 'package:flutter_svg/flutter_svg.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:remya_file_icons/remya_file_icons.dart';

void main() {
  testWidgets('file tiles use the packaged theme artwork and license', (
    tester,
  ) async {
    final assets = await FileIconAssets.ensureLoaded();
    expect(FileIconAssets.cached, same(assets));
    expect(
      await rootBundle.loadString(FileIconAssets.licenseAsset),
      contains('Copyright'),
    );
    await tester.pumpWidget(
      const MaterialApp(
        home: FileIconTile(basename: 'main.dart', isDirectory: false),
      ),
    );
    await tester.pumpAndSettle();
    final svg = tester.widget<SvgPicture>(find.byType(SvgPicture));
    final loader = svg.bytesLoader as SvgAssetLoader;
    expect(loader.packageName, 'remya_file_icons');
    expect(loader.assetName, 'assets/material_icon_theme/icons/dart.svg');
  });
}
