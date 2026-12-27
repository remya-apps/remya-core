import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';

import '../font_picker.dart';
import '../l10n.dart';
import 'buttons.dart';
import 'surfaces.dart';

/// The label, default list and fontconfig patterns offered first for each of
/// [typographySettingIds].
Map<String, (String, List<String>, List<String>)> get _kinds => {
  displayFontsSettingId: (
    l10n.displayFonts,
    TypographyConfig.defaultDisplay,
    const <String>[],
  ),
  monospaceFontsSettingId: (
    l10n.monospaceFonts,
    TypographyConfig.defaultMonospace,
    const [':spacing=100', ':spacing=90'],
  ),
  emojiFontsSettingId: (
    l10n.emojiFonts,
    TypographyConfig.defaultEmoji,
    const [':charset=1f600'],
  ),
};

/// Edits the shared fonts in Core from any Remya settings window.
class RemyaTypographySettings extends StatefulWidget {
  const RemyaTypographySettings({super.key, required this.client});

  /// Borrowed from the caller.
  final SettingsClient client;

  @override
  State<RemyaTypographySettings> createState() =>
      _RemyaTypographySettingsState();
}

class _RemyaTypographySettingsState extends State<RemyaTypographySettings> {
  late final StreamSubscription<SettingsChange> _changes;
  final _config = ValueNotifier<TypographyConfig?>(null);
  String? _error;
  int _readRevision = 0;

  @override
  void initState() {
    super.initState();
    _changes = widget.client.changes.listen((change) {
      if (const {'typography', 'error'}.contains(change.topic)) {
        unawaited(_reload());
      }
    }, onError: (Object _) => unawaited(_reload()));
    unawaited(_reload());
  }

  @override
  void dispose() {
    unawaited(_changes.cancel().catchError((Object _) {}));
    _config.dispose();
    super.dispose();
  }

  Future<void> _reload() async {
    final revision = ++_readRevision;
    try {
      final value = await widget.client.call('Get', ['typography']);
      final config = TypographyConfig.fromMap(value);
      if (!mounted || revision != _readRevision) return;
      setState(() => _error = null);
      _config.value = config;
    } catch (error) {
      if (!mounted || revision != _readRevision) return;
      setState(() => _error = l10n.couldNotReadTheFonts(error: error));
    }
  }

  Future<void> _save(String id, List<String> families) async {
    final saved = await widget.client.call('Set', [id, jsonEncode(families)]);
    final config = TypographyConfig.fromMap(saved);
    if (!mounted) return;
    _readRevision++;
    _config.value = config;
  }

  Future<void> _edit(String id) => showDialog<void>(
    context: context,
    builder: (_) => _FamiliesDialog(
      id: id,
      config: _config,
      onSave: (families) => _save(id, families),
    ),
  );

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: _config,
    builder: (context, config, _) => SettingsSection(
      title: l10n.fonts,
      children: [
        if (_error case final message?)
          SettingsErrorCard(message: message, onRetry: _reload),
        if (config != null)
          SettingsSurface(
            padding: .zero,
            child: settingsRows([
              for (final MapEntry(key: id, value: (label, _, _))
                  in _kinds.entries)
                SettingRow(
                  id: id,
                  label: SettingLabel(
                    label,
                    description: config
                        .valueOf(id)
                        .map(remyaFontLabel)
                        .join(', '),
                  ),
                  control: SettingsButton(
                    key: ValueKey('control-$id'),
                    label: remyaFontLabel(config.valueOf(id).first),
                    onPressed: _error == null
                        ? () => unawaited(_edit(id))
                        : null,
                  ),
                ),
            ]),
          ),
      ],
    ),
  );
}

/// Orders, adds and removes the families of one list; every change is saved.
class _FamiliesDialog extends StatefulWidget {
  const _FamiliesDialog({
    required this.id,
    required this.config,
    required this.onSave,
  });

  final String id;
  final ValueListenable<TypographyConfig?> config;
  final Future<void> Function(List<String>) onSave;

  @override
  State<_FamiliesDialog> createState() => _FamiliesDialogState();
}

class _FamiliesDialogState extends State<_FamiliesDialog> {
  /// Null until fontconfig answers, so nothing is marked as missing by mistake.
  RemyaSystemFonts? _fonts;
  bool _saving = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    unawaited(_loadFonts());
  }

  Future<void> _loadFonts() async {
    try {
      final fonts = await loadRemyaSystemFonts();
      if (mounted) setState(() => _fonts = fonts);
    } catch (_) {
      // Only the missing marks depend on the list; the picker reports failures.
    }
  }

  Future<void> _save(List<String> families) async {
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      await widget.onSave(families);
    } catch (error) {
      if (mounted) {
        setState(() => _error = l10n.couldNotSaveTheFonts(error: error));
      }
    }
    if (mounted) setState(() => _saving = false);
  }

  Future<void> _add(List<String> families, List<String> preferred) async {
    final family = await showRemyaFontPicker(
      context,
      preferred: preferred,
      excluded: {...families},
    );
    if (family != null && mounted) await _save([family, ...families]);
  }

  @override
  Widget build(BuildContext context) {
    final (label, defaults, preferred) = _kinds[widget.id]!;
    return ValueListenableBuilder(
      valueListenable: widget.config,
      builder: (context, config, _) {
        final families = config?.valueOf(widget.id) ?? const <String>[];
        return AlertDialog(
          title: Text(label),
          content: SizedBox(
            width: 440,
            child: Column(
              mainAxisSize: .min,
              crossAxisAlignment: .stretch,
              children: [
                if (_error case final message?)
                  SettingsErrorCard(message: message, actionLabel: null),
                Flexible(
                  child: ReorderableListView.builder(
                    shrinkWrap: true,
                    buildDefaultDragHandles: false,
                    itemCount: families.length,
                    onReorderItem: (from, to) {
                      if (_saving) return;
                      final next = [...families];
                      next.insert(to, next.removeAt(from));
                      unawaited(_save(next));
                    },
                    itemBuilder: (context, index) =>
                        _familyTile(families, index),
                  ),
                ),
                Align(
                  alignment: .centerLeft,
                  child: Padding(
                    padding: const .only(top: 12),
                    child: SettingsButton(
                      key: const ValueKey('add-font'),
                      icon: const Icon(Icons.add_rounded),
                      label: l10n.addFont,
                      onPressed:
                          _saving || families.length >= typographyFamiliesMax
                          ? null
                          : () => unawaited(_add(families, preferred)),
                    ),
                  ),
                ),
              ],
            ),
          ),
          actions: [
            TextButton(
              onPressed: _saving || listEquals(families, defaults)
                  ? null
                  : () => unawaited(_save(const [])),
              child: Text(l10n.reset),
            ),
            TextButton(
              onPressed: () => Navigator.pop(context),
              child: Text(l10n.done),
            ),
          ],
        );
      },
    );
  }

  Widget _familyTile(List<String> families, int index) {
    final family = families[index];
    final missing = switch (_fonts) {
      final fonts? => !remyaFontInstalled(family, fonts),
      null => false,
    };
    return ListTile(
      key: ValueKey('family-$family'),
      contentPadding: .zero,
      leading: ReorderableDragStartListener(
        index: index,
        enabled: !_saving,
        child: const Icon(Icons.drag_indicator_rounded),
      ),
      title: Text(remyaFontLabel(family)),
      subtitle: missing ? Text(l10n.notInstalled) : null,
      trailing: Row(
        mainAxisSize: .min,
        children: [
          if (index > 0)
            IconButton(
              tooltip: l10n.moveUp,
              onPressed: _saving
                  ? null
                  : () => unawaited(
                      _save(
                        [...families]
                          ..insert(index - 1, family)
                          ..removeAt(index + 1),
                      ),
                    ),
              icon: const Icon(Icons.arrow_upward_rounded),
            ),
          IconButton(
            tooltip: l10n.remove,
            // An empty list would silently become the default.
            onPressed: _saving || families.length == 1
                ? null
                : () => unawaited(_save([...families]..removeAt(index))),
            icon: const Icon(Icons.close_rounded),
          ),
        ],
      ),
    );
  }
}
