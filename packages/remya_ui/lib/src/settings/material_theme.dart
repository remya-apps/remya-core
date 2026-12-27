import 'dart:async';

import 'package:flex_color_picker/flex_color_picker.dart';
import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';

import '../l10n.dart';
import '../theme.dart';
import 'buttons.dart';
import 'choices.dart';
import 'navigation.dart';
import 'scaffold.dart';
import 'surfaces.dart';
import 'code_theme_settings.dart';
import 'typography_settings.dart';

const remyaMaterialThemePageId = 'material-theme';

/// Adds the shared theme to an app's settings window.
RemyaSettingsPage remyaMaterialThemePage({SettingsClient? client}) =>
    RemyaSettingsPage(
      id: remyaMaterialThemePageId,
      title: l10n.materialTheme,
      icon: Icons.palette_rounded,
      category: .personalization,
      builder: (_) => RemyaMaterialThemeSettings(client: client),
    );

/// Edits the theme and fonts in Core from any Remya settings window.
class RemyaMaterialThemeSettings extends StatefulWidget {
  const RemyaMaterialThemeSettings({super.key, this.client});

  /// A supplied session connection is borrowed from the caller.
  final SettingsClient? client;

  @override
  State<RemyaMaterialThemeSettings> createState() =>
      _RemyaMaterialThemeSettingsState();
}

class _RemyaMaterialThemeSettingsState
    extends State<RemyaMaterialThemeSettings> {
  late final SettingsClient _client = widget.client ?? SettingsClient();
  late final StreamSubscription<SettingsChange> _changes;
  ThemeConfig? _theme;
  String? _accentSource;
  String? _accentError;
  String? _loadError;
  String? _saveError;
  int _readRevision = 0;
  bool _saving = false;

  @override
  void initState() {
    super.initState();
    _changes = _client.changes.listen((change) {
      if (const {'theme', 'accent', 'error'}.contains(change.topic)) {
        unawaited(_reload());
      }
    }, onError: (Object error) => unawaited(_reload()));
    unawaited(_reload());
  }

  @override
  void dispose() {
    final cancel = _changes.cancel();
    if (widget.client == null) {
      unawaited(
        cancel
            .catchError((Object _) {})
            .whenComplete(() => _client.close().catchError((Object _) {})),
      );
    } else {
      unawaited(cancel.catchError((Object _) {}));
    }
    super.dispose();
  }

  Future<void> _reload() async {
    final revision = ++_readRevision;
    try {
      final replies = await Future.wait([
        _client.call('Get', ['theme']),
        _client.call('Get', ['accent']),
      ]);
      final [theme, accent] = replies;
      final value = ThemeConfig.fromMap(theme)
          .withSeed(ThemeConfig.seedFromAccent(accent));
      final source = accent['source'] as String;
      final accentError = accent['error'] as String?;
      if (!mounted || revision != _readRevision) return;
      setState(() {
        _theme = value;
        _accentSource = source;
        _accentError = accentError;
        _loadError = null;
      });
    } catch (error) {
      if (!mounted || revision != _readRevision) return;
      setState(
        () => _loadError = l10n.couldNotReadTheMaterialTheme(error: error),
      );
    }
  }

  Future<void> _save(String id, String value) async {
    if (_saving || _loadError != null) return;
    setState(() {
      _saving = true;
      _saveError = null;
    });
    try {
      await _client.call('Set', [id, value]);
      if (mounted) await _reload();
    } catch (error) {
      if (mounted) {
        setState(
          () => _saveError = l10n.couldNotSaveTheMaterialTheme(error: error),
        );
      }
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  Future<void> _pickAccent(Color seed) async {
    var picked = seed;
    final confirmed = await ColorPicker(
      color: seed,
      onColorChanged: (color) => picked = color,
      pickersEnabled: const {
        ColorPickerType.primary: true,
        ColorPickerType.accent: false,
        ColorPickerType.wheel: true,
      },
      showColorCode: true,
      colorCodeHasColor: true,
      heading: Text(l10n.accentColor),
      subheading: Text(l10n.shades),
      wheelSubheading: Text(l10n.shades),
    ).showPickerDialog(context);
    if (confirmed && mounted) {
      final rgb = picked.toARGB32() & 0xFFFFFF;
      await _save(
        accentColorSettingId,
        '#${rgb.toRadixString(16).padLeft(6, '0').toUpperCase()}',
      );
    }
  }

  SettingRow _choice(
    String id,
    String label,
    String value,
    Map<String, String> choices,
  ) => SettingRow(
    id: id,
    label: SettingLabel(label),
    control: SettingsChoice<String>(
      key: ValueKey('control-$id'),
      label: label,
      selected: value,
      choices: choices,
      onSelected: _saving || _loadError != null
          ? null
          : (selected) => unawaited(_save(id, selected)),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final theme = _theme;
    final error = _loadError ?? _saveError;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: 12,
      children: [
        Text(l10n.appliesToAllApps),
        if (error != null)
          SettingsErrorCard(
            message: error,
            actionLabel: _loadError == null ? null : l10n.retry,
            onRetry: _saving ? null : _reload,
          ),
        if (theme == null && _loadError == null) const RemyaLoadingBar(),
        if (theme != null)
          SettingsSection(
            title: l10n.colors,
            children: [
              if (_accentError case final error?)
                SettingsErrorCard(
                  message: l10n.couldNotSampleTheBackgroundTheLast(
                    error: error,
                  ),
                  actionLabel: null,
                ),
              SettingsSurface(
                padding: .zero,
                child: settingsRows([
                  _choice(
                    materialThemeModeSettingId,
                    l10n.themeMode,
                    theme.mode,
                    {'light': l10n.light, 'dark': l10n.dark},
                  ),
                  _choice(
                    accentSourceSettingId,
                    l10n.accentColorSource,
                    _accentSource!,
                    {'background': l10n.fromBackground, 'custom': l10n.custom},
                  ),
                  SettingRow(
                    id: accentColorSettingId,
                    label: SettingLabel(
                      l10n.accentColor,
                      description:
                          theme.seedColor ?? ThemeConfig.defaultSeedColor,
                    ),
                    control: _accentSource == 'custom'
                        ? SettingsButton(
                            key: const ValueKey('accent-color-button'),
                            onPressed: _saving || _loadError != null
                                ? null
                                : () => _pickAccent(
                                    RemyaTheme.seedFromHex(theme.seedColor),
                                  ),
                            icon: Icon(
                              Icons.circle,
                              color: RemyaTheme.seedFromHex(theme.seedColor),
                            ),
                            label: l10n.chooseColor,
                          )
                        : null,
                  ),
                  _choice(
                    materialStyleSettingId,
                    l10n.materialStyleVariant,
                    theme.styleVariant,
                    {
                      'tonal_spot': l10n.tonalSpot,
                      'fidelity': l10n.fidelity,
                      'monochrome': l10n.monochrome,
                      'neutral': l10n.neutral,
                      'vibrant': l10n.vibrant,
                      'expressive': l10n.expressive,
                      'content': l10n.content,
                      'rainbow': l10n.rainbow,
                      'fruit_salad': l10n.fruitSalad,
                    },
                  ),
                  _choice(
                    materialContrastSettingId,
                    l10n.contrast,
                    theme.contrast.name,
                    {
                      'standard': l10n.standard,
                      'medium': l10n.medium,
                      'high': l10n.high,
                    },
                  ),
                ]),
              ),
            ],
          ),
        RemyaTypographySettings(client: _client),
        RemyaCodeThemeSettings(client: _client),
      ],
    );
  }
}
