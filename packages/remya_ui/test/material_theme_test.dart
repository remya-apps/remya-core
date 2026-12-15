import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';
import 'package:remya_ui/remya_ui.dart';
import 'package:remya_ui/settings_ui.dart';

class _Core extends SettingsClient {
  final updates = StreamController<SettingsChange>.broadcast();
  String mode = 'light';
  String source = 'custom';
  String styleVariant = 'tonal_spot';
  MaterialContrast contrast = .standard;
  TypographyConfig typography = const TypographyConfig();
  bool reject = false;
  final writes = <List<String>>[];

  @override
  Stream<SettingsChange> get changes => updates.stream;

  @override
  Future<Map<String, dynamic>> call(
    String method, [
    List<String> arguments = const [],
  ]) async {
    if (method == 'Set') {
      writes.add(arguments);
      if (reject) throw StateError('Cannot write preferences');
      if (typographySettingIds.contains(arguments.first)) {
        final families = (jsonDecode(arguments.last) as List).cast<String>();
        final table = typography.toMap()['typography'] as Map;
        table['${arguments.first.split('.').last.split('-').first}_fonts'] =
            families;
        typography = .fromMap({'version': 1, 'typography': table});
        return typography.toMap();
      }
      switch (arguments.first) {
        case materialThemeModeSettingId:
          mode = arguments.last;
          updates.add((topic: 'theme', value: _theme));
        case accentSourceSettingId:
          source = arguments.last;
          updates.add((topic: 'accent', value: _accent));
        case materialStyleSettingId:
          styleVariant = arguments.last;
          updates.add((topic: 'theme', value: _theme));
        case materialContrastSettingId:
          contrast = MaterialContrast.values.byName(arguments.last);
          updates.add((topic: 'theme', value: _theme));
        default:
          fail('Unexpected setting id: ${arguments.first}');
      }
    }
    if (arguments.singleOrNull == 'accent') {
      return _accent;
    }
    if (arguments.singleOrNull == 'typography') return typography.toMap();
    return _theme;
  }

  Map<String, dynamic> get _accent => {'source': source, 'color': '#8054C9'};

  Map<String, dynamic> get _theme => ThemeConfig(
    mode: mode,
    styleVariant: styleVariant,
    contrast: contrast,
  ).toMap();
}

void main() {
  test(
    'older themes default to standard and contrast reaches both schemes',
    () {
      final old = ThemeConfig.parse(
        'version = 1\n[theme]\ntheme_mode = "dark"',
      );
      expect(old.contrast, MaterialContrast.standard);
      final newConfig = ThemeConfig.parse(
        'version = 1\n[theme]\ncontrast = "high"',
      ).withSeed('#8054C9');
      expect(
        ThemeConfig.fromMap(newConfig.toMap()).contrast,
        MaterialContrast.high,
      );
      for (final brightness in Brightness.values) {
        final themed = RemyaTheme.fromConfig(newConfig).theme(brightness);
        expect(
          themed.colorScheme.primary,
          isNot(const RemyaTheme().theme(brightness).colorScheme.primary),
        );
      }
    },
  );

  testWidgets(
    'theme choices render MD3E segments and menu and retain readback on failure',
    (tester) async {
      final core = _Core();
      addTearDown(core.updates.close);
      final appTheme = const RemyaTheme().theme(.light);
      await tester.pumpWidget(
        MaterialApp(
          theme: appTheme,
          home: Scaffold(
            body: SingleChildScrollView(
              child: RemyaMaterialThemeSettings(client: core),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();

      // 2-3 item choices render as solid SettingsSegmentedButton.
      for (final id in [
        materialThemeModeSettingId,
        accentSourceSettingId,
        materialContrastSettingId,
      ]) {
        expect(
          find.descendant(
            of: find.byKey(ValueKey('control-$id')),
            matching: find.byType(SettingsSegmentedButton<String>),
          ),
          findsOneWidget,
        );
      }

      final modeControl = find.byKey(
        const ValueKey('control-$materialThemeModeSettingId'),
      );
      expect(
        tester
            .widget<SettingsSegmentedButton<String>>(
              find.descendant(
                of: modeControl,
                matching: find.byType(SettingsSegmentedButton<String>),
              ),
            )
            .selected,
        'light',
      );
      for (final title in ['Colors', 'Fonts', 'Code themes']) {
        expect(
          find.widgetWithText(SettingsSectionTitle, title),
          findsOne,
          reason: title,
        );
      }
      await tester.tap(find.text('Dark'));
      await tester.pumpAndSettle();
      expect(core.writes.last, [materialThemeModeSettingId, 'dark']);

      await tester.tap(find.text('From background'));
      await tester.pumpAndSettle();
      expect(core.writes.last, [accentSourceSettingId, 'background']);

      final contrastControl = find.byKey(
        const ValueKey('control-$materialContrastSettingId'),
      );
      await tester.ensureVisible(contrastControl);
      await tester.tap(find.text('Medium'));
      await tester.pumpAndSettle();
      expect(core.writes.last, [materialContrastSettingId, 'medium']);
      expect(
        tester
            .widget<SettingsSegmentedButton<String>>(
              find.descendant(
                of: contrastControl,
                matching: find.byType(SettingsSegmentedButton<String>),
              ),
            )
            .selected,
        'medium',
      );

      core.reject = true;
      await tester.tap(find.text('High'));
      await tester.pumpAndSettle();
      expect(
        find.textContaining('Could not save the Material theme'),
        findsOneWidget,
      );
      expect(
        tester
            .widget<SettingsSegmentedButton<String>>(
              find.descendant(
                of: contrastControl,
                matching: find.byType(SettingsSegmentedButton<String>),
              ),
            )
            .selected,
        'medium',
      );
      core.reject = false;

      // Multi-option Material style variant uses SettingsDropdown (MenuAnchor)
      // with MD3E container radius/padding and secondaryContainer selected pill.
      final styleControl = find.byKey(
        const ValueKey('control-$materialStyleSettingId'),
      );
      expect(
        find.descendant(
          of: styleControl,
          matching: find.byType(SettingsDropdown<String>),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(of: styleControl, matching: find.byType(MenuAnchor)),
        findsOneWidget,
      );
      expect(
        appTheme.menuTheme.style?.shape?.resolve(const {}),
        const RoundedRectangleBorder(borderRadius: .all(.circular(18))),
      );
      expect(
        appTheme.menuTheme.style?.padding?.resolve(const {}),
        const EdgeInsets.all(6),
      );

      await tester.ensureVisible(styleControl);
      await tester.tap(styleControl);
      await tester.pumpAndSettle();

      final selectedItem = tester.widget<MenuItemButton>(
        find.ancestor(
          of: find.text('Tonal spot').last,
          matching: find.byType(MenuItemButton),
        ),
      );
      expect(
        selectedItem.statesController?.value,
        contains(WidgetState.selected),
      );
      expect(
        appTheme.menuButtonTheme.style?.backgroundColor?.resolve({
          WidgetState.selected,
        }),
        appTheme.colorScheme.secondaryContainer,
      );

      await tester.tap(find.text('Expressive').last);
      await tester.pumpAndSettle();
      expect(core.writes.last, [materialStyleSettingId, 'expressive']);
      expect(
        tester
            .widget<SettingsDropdown<String>>(
              find.descendant(
                of: styleControl,
                matching: find.byType(SettingsDropdown<String>),
              ),
            )
            .selected,
        'expressive',
      );
    },
  );

  testWidgets('font lists save every change and reset to the defaults', (
    tester,
  ) async {
    final core = _Core();
    addTearDown(core.updates.close);
    await tester.pumpWidget(
      MaterialApp(
        theme: const RemyaTheme().theme(.light),
        home: Scaffold(
          body: SingleChildScrollView(
            child: RemyaMaterialThemeSettings(client: core),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('Inter, Noto Sans CJK SC, Noto Sans CJK TC'), findsOne);

    final control = find.byKey(
      const ValueKey('control-$displayFontsSettingId'),
    );
    await tester.ensureVisible(control);
    await tester.tap(control);
    await tester.pumpAndSettle();
    Finder action(String family, String tooltip) => find.descendant(
      of: find.byKey(ValueKey('family-$family')),
      matching: find.byTooltip(tooltip),
    );
    FilledButton addButton() => tester.widget(
      find.descendant(
        of: find.byKey(const ValueKey('add-font')),
        matching: find.byType(FilledButton),
      ),
    );
    expect(action('Inter', 'Move up'), findsNothing);
    await tester.tap(action('Noto Sans CJK SC', 'Move up'));
    await tester.pumpAndSettle();
    expect(core.typography.display, [
      'Noto Sans CJK SC',
      'Inter',
      'Noto Sans CJK TC',
    ]);
    for (final family in ['Inter', 'Noto Sans CJK TC']) {
      await tester.tap(action(family, 'Remove'));
      await tester.pumpAndSettle();
    }
    expect(core.typography.display, ['Noto Sans CJK SC']);
    // The last family stays: an empty list means the default.
    await tester.tap(action('Noto Sans CJK SC', 'Remove'), warnIfMissed: false);
    await tester.pumpAndSettle();
    expect(core.typography.display, ['Noto Sans CJK SC']);

    core.reject = true;
    await tester.tap(find.text('Reset'));
    await tester.pumpAndSettle();
    expect(find.textContaining('Could not save the fonts'), findsOne);
    expect(core.typography.display, ['Noto Sans CJK SC']);
    core.reject = false;
    await tester.tap(find.text('Reset'));
    await tester.pumpAndSettle();
    expect(core.writes.last, [displayFontsSettingId, '[]']);
    expect(core.typography, const TypographyConfig());
    expect(addButton().onPressed, isNotNull);

    core.typography = const TypographyConfig(
      display: ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'],
    );
    core.updates.add((topic: 'typography', value: core.typography.toMap()));
    await tester.pumpAndSettle();
    expect(addButton().onPressed, isNull);
  });

  testWidgets('shared fonts reach theme text, code, emoji and not icons', (
    tester,
  ) async {
    const theme = RemyaTheme(
      typography: TypographyConfig(
        display: ['Serifa'],
        monospace: ['Mono'],
        emoji: ['Emo'],
      ),
    );
    late BuildContext context;
    await tester.pumpWidget(
      MaterialApp(
        theme: theme.theme(.light),
        home: Builder(
          builder: (value) {
            context = value;
            return const Icon(Icons.abc);
          },
        ),
      ),
    );
    final body = Theme.of(context).textTheme.bodyMedium!;
    expect(body.fontFamily, 'Serifa');
    expect(body.fontFamilyFallback, ['sans-serif', 'Emo', 'emoji']);
    final fonts = RemyaFonts.of(context);
    expect(fonts.monospace.fontFamily, 'Mono');
    expect(fonts.monospace.fontFamilyFallback, [
      'monospace',
      'Serifa',
      'sans-serif',
      'Emo',
      'emoji',
    ]);
    expect(fonts.emoji.fontFamily, 'Emo');
    expect(fonts.emoji.fontFamilyFallback!.first, 'emoji');
    final icon = tester.widget<RichText>(find.byType(RichText)).text.style!;
    expect(icon.fontFamily, 'MaterialIcons');
  });

  testWidgets('disabled menu items draw no container', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: const RemyaTheme().theme(.dark),
        home: const Scaffold(
          body: MenuItemButton(onPressed: null, child: Text('Disabled')),
        ),
      ),
    );
    final fill = tester
        .widget<Material>(
          find.descendant(
            of: find.byType(MenuItemButton),
            matching: find.byType(Material),
          ),
        )
        .color;
    expect(fill?.a ?? 0, 0);
  });
}
