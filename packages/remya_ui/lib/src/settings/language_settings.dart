import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';

import '../language.dart';
import '../l10n.dart';
import 'choices.dart';
import 'navigation.dart';
import 'scaffold.dart';
import 'surfaces.dart';

const remyaLanguagePageId = 'language';

/// Adds the shared interface language to an app's settings window.
RemyaSettingsPage remyaLanguagePage({SettingsClient? client}) =>
    RemyaSettingsPage(
      id: remyaLanguagePageId,
      title: l10n.language,
      icon: Icons.translate_rounded,
      category: .preferences,
      builder: (_) => RemyaLanguageSettings(client: client),
    );

/// Chooses the language of all Remya apps in Core.
class RemyaLanguageSettings extends StatefulWidget {
  const RemyaLanguageSettings({super.key, this.client});

  /// A supplied session connection is borrowed from the caller.
  final SettingsClient? client;

  @override
  State<RemyaLanguageSettings> createState() => _RemyaLanguageSettingsState();
}

class _RemyaLanguageSettingsState extends State<RemyaLanguageSettings> {
  late final _controller = RemyaLanguageController(client: widget.client);

  @override
  void initState() {
    super.initState();
    unawaited(_controller.start());
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _controller,
    builder: (context, _) {
      final choice = _controller.choice;
      return Column(
        crossAxisAlignment: .stretch,
        spacing: 12,
        children: [
          Text(l10n.appliesToAllApps),
          if (_controller.error case final error?)
            SettingsErrorCard(
              message: l10n.languageError(error: '$error'),
              onRetry: _controller.saving ? null : _controller.reload,
            ),
          if (choice == null && _controller.error == null)
            const RemyaLoadingBar(),
          if (choice != null)
            SettingsSurface(
              padding: .zero,
              child: SettingRow(
                id: interfaceLanguageSettingId,
                label: SettingLabel(l10n.language),
                control: SettingsChoice<String>(
                  key: const ValueKey('control-$interfaceLanguageSettingId'),
                  label: l10n.language,
                  selected: choice,
                  choices: {
                    'system': l10n.systemLanguage,
                    ...interfaceLanguages,
                  },
                  onSelected: _controller.saving
                      ? null
                      : (value) => unawaited(_controller.set(value)),
                ),
              ),
            ),
        ],
      );
    },
  );
}
