import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';

import '../preview/code_highlighter.dart';
import '../preview/preview.dart';
import 'buttons.dart';
import 'choices.dart';
import 'navigation.dart';
import 'surfaces.dart';

const _custom = 'custom';

const _dartSample = '''// Greets each name after a short delay.
Future<void> greet(List<String> names) async {
  for (final name in names) {
    await Future.delayed(const Duration(milliseconds: 200));
    print('Hello, \$name!');
  }
}''';

const _fishSample =
    r'''function mkcd --description 'Create a directory and enter it'
    set -l dir $argv[1]
    if test -z "$dir"
        echo "usage: mkcd DIR" >&2; return 1
    end
    mkdir -p $dir && cd $dir
end''';

/// Edits the shared code highlighting themes in Core, with a live preview of
/// both slots.
class RemyaCodeThemeSettings extends StatefulWidget {
  const RemyaCodeThemeSettings({super.key, required this.client});

  /// Borrowed from the caller.
  final SettingsClient client;

  @override
  State<RemyaCodeThemeSettings> createState() => _RemyaCodeThemeSettingsState();
}

class _RemyaCodeThemeSettingsState extends State<RemyaCodeThemeSettings> {
  late final StreamSubscription<SettingsChange> _changes;
  late final _highlighter = RemyaCodeHighlightController.service(widget.client);
  CodeThemeConfig? _config;
  String? _error;
  String? _saveError;
  final _saving = <String>{};

  /// Slots where Custom was chosen but no URL is saved yet.
  final _choosingCustom = <String>{};
  int _readRevision = 0;

  @override
  void initState() {
    super.initState();
    _changes = widget.client.changes.listen((change) {
      if (const {'code-theme', 'error'}.contains(change.topic)) {
        unawaited(_reload());
      }
    }, onError: (Object _) => unawaited(_reload()));
    unawaited(_reload());
  }

  @override
  void dispose() {
    unawaited(_changes.cancel().catchError((Object _) {}));
    _highlighter.dispose();
    super.dispose();
  }

  Future<void> _reload() async {
    final revision = ++_readRevision;
    try {
      final config = CodeThemeConfig.fromMap(
        await widget.client.call('Get', ['code-theme']),
      );
      if (!mounted || revision != _readRevision) return;
      setState(() {
        _error = null;
        _config = config;
      });
    } catch (error) {
      if (!mounted || revision != _readRevision) return;
      setState(() => _error = 'Could not read the code themes. $error');
    }
  }

  /// Saves [value]; Core downloads and checks the theme first, so this can
  /// take a few seconds and keeps the last valid theme on failure.
  Future<void> _set(String id, String value) async {
    setState(() {
      _saving.add(id);
      _saveError = null;
    });
    try {
      final config = CodeThemeConfig.fromMap(
        await widget.client.call('Set', [id, value]),
      );
      if (!mounted) return;
      _readRevision++;
      _choosingCustom.remove(id);
      _config = config;
      _highlighter.invalidate();
    } catch (error) {
      if (mounted) _saveError = 'Could not use this theme. $error';
    } finally {
      if (mounted) setState(() => _saving.remove(id));
    }
  }

  @override
  Widget build(BuildContext context) {
    final config = _config;
    return Column(
      crossAxisAlignment: .stretch,
      spacing: 12,
      children: [
        if (_error case final message?)
          SettingsErrorCard(message: message, onRetry: _reload),
        if (_saveError case final message?)
          SettingsErrorCard(message: message, actionLabel: null),
        if (config != null)
          SettingsSurface(
            padding: .zero,
            child: settingsRows([
              _slot(config, lightCodeThemeSettingId, 'Light code theme'),
              _slot(config, darkCodeThemeSettingId, 'Dark code theme'),
            ]),
          ),
        if (_saving.isNotEmpty) const RemyaLoadingBar(),
        if (config != null)
          RemyaCodeHighlighter(
            controller: _highlighter,
            child: const _Preview(),
          ),
      ],
    );
  }

  Widget _slot(CodeThemeConfig config, String id, String label) {
    final dark = id == darkCodeThemeSettingId;
    final value = config.valueOf(id);
    final themes = [
      ...config.themes.where((theme) => theme.dark == dark),
      ...config.themes.where((theme) => theme.dark != dark),
    ];
    final choices = {
      materialCodeTheme: 'Material',
      for (final theme in themes) theme.id: theme.name,
      _custom: 'Custom',
    };
    final custom = !choices.containsKey(value) || _choosingCustom.contains(id);
    final ready = _error == null && !_saving.contains(id);
    final status = config.statusOf(id);
    return Column(
      crossAxisAlignment: .stretch,
      children: [
        SettingRow(
          id: id,
          label: SettingLabel(
            label,
            description: switch (status.state) {
              .ready => null,
              .missing => 'Not downloaded. Code shows Material colors.',
              .invalid => status.message ?? 'Could not read the theme file.',
            },
          ),
          control: Row(
            mainAxisSize: .min,
            spacing: 8,
            children: [
              if (status.state != .ready && value != materialCodeTheme)
                SettingsButton(
                  key: ValueKey('download-$id'),
                  label: 'Download',
                  onPressed: ready ? () => unawaited(_set(id, value)) : null,
                ),
              SettingsChoice<String>(
                key: ValueKey('control-$id'),
                label: label,
                selected: custom ? _custom : value,
                choices: choices,
                onSelected: ready
                    ? (choice) {
                        if (choice == _custom) {
                          setState(() => _choosingCustom.add(id));
                        } else {
                          setState(() => _choosingCustom.remove(id));
                          unawaited(_set(id, choice));
                        }
                      }
                    : null,
              ),
            ],
          ),
        ),
        if (custom)
          _UrlField(
            key: ValueKey('url-$id'),
            id: id,
            initial: choices.containsKey(value) ? '' : value,
            enabled: ready,
            onCommit: (url) => _set(id, url),
          ),
      ],
    );
  }
}

/// A theme URL; commits on Enter or blur once it looks like `https://…`.
class _UrlField extends StatefulWidget {
  const _UrlField({
    super.key,
    required this.id,
    required this.initial,
    required this.enabled,
    required this.onCommit,
  });

  final String id;
  final String initial;
  final bool enabled;
  final Future<void> Function(String) onCommit;

  @override
  State<_UrlField> createState() => _UrlFieldState();
}

class _UrlFieldState extends State<_UrlField> {
  late final _text = TextEditingController(text: widget.initial);
  final _focus = FocusNode();
  late String _committed = widget.initial;

  @override
  void initState() {
    super.initState();
    _focus.addListener(() {
      if (!_focus.hasFocus) _commit();
    });
  }

  @override
  void didUpdateWidget(_UrlField old) {
    super.didUpdateWidget(old);
    if (widget.initial != old.initial && !_focus.hasFocus) {
      _text.text = _committed = widget.initial;
    }
  }

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    super.dispose();
  }

  static String? _problem(String value) {
    final uri = Uri.tryParse(value.trim());
    if (value.trim().isEmpty) return null;
    return uri != null && uri.scheme == 'https' && uri.host.isNotEmpty
        ? null
        : 'Enter an https:// URL';
  }

  void _commit() {
    final value = _text.text.trim();
    if (value.isEmpty || _problem(value) != null || value == _committed) {
      return;
    }
    _committed = value;
    unawaited(widget.onCommit(value));
  }

  @override
  Widget build(BuildContext context) => Padding(
    padding: const .fromLTRB(20, 0, 20, 18),
    child: ValueListenableBuilder(
      valueListenable: _text,
      builder: (context, value, _) => TextField(
        key: ValueKey('field-${widget.id}'),
        controller: _text,
        focusNode: _focus,
        enabled: widget.enabled,
        keyboardType: .url,
        decoration: InputDecoration(
          labelText: 'Theme URL',
          helperText: 'A VS Code theme (.json) or TextMate theme (.tmTheme)',
          errorText: _problem(value.text),
        ),
        onSubmitted: (_) => _commit(),
      ),
    ),
  );
}

/// The Dart and fish samples under each slot's theme.
class _Preview extends StatelessWidget {
  const _Preview();

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    Widget column(Brightness brightness, String title) {
      final colors = brightness == theme.brightness
          ? theme.colorScheme
          : ColorScheme.fromSeed(
              seedColor: theme.colorScheme.primary,
              brightness: brightness,
            );
      return Expanded(
        child: Theme(
          data: theme.copyWith(colorScheme: colors),
          child: RemyaPreviewFrame(
            child: Column(
              crossAxisAlignment: .stretch,
              spacing: 12,
              children: [
                Text(
                  title,
                  style: theme.textTheme.titleSmall?.copyWith(
                    color: colors.onSurface,
                  ),
                ),
                for (final (sample, path) in const [
                  (_dartSample, 'sample.dart'),
                  (_fishSample, 'sample.fish'),
                ])
                  RemyaPreviewCode(
                    sample,
                    path: path,
                    brightness: brightness,
                    showRemainder: false,
                  ),
              ],
            ),
          ),
        ),
      );
    }

    return Row(
      crossAxisAlignment: .start,
      spacing: 12,
      children: [column(.light, 'Light'), column(.dark, 'Dark')],
    );
  }
}
