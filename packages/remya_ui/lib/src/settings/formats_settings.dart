import 'dart:async';
import 'dart:io';

import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';

import '../fonts.dart';
import '../formats.dart';
import '../l10n.dart';
import '../language.dart';
import 'choices.dart';
import 'navigation.dart';
import 'scaffold.dart';
import 'surfaces.dart';

const remyaFormatsPageId = 'formats';

/// Adds the shared time and date formats to an app's settings window.
RemyaSettingsPage remyaFormatsPage({SettingsClient? client}) =>
    RemyaSettingsPage(
      id: remyaFormatsPageId,
      title: l10n.timeAndDateFormats,
      icon: Icons.schedule_rounded,
      category: .preferences,
      builder: (_) => RemyaFormatSettings(client: client),
    );

/// Edits the shared formats in Core from any Remya settings window.
class RemyaFormatSettings extends StatefulWidget {
  const RemyaFormatSettings({super.key, this.client, this.locale});

  /// A supplied session connection is borrowed from the caller.
  final SettingsClient? client;

  /// The locale `System` resolves against; defaults to `LC_TIME`.
  final String? locale;

  @override
  State<RemyaFormatSettings> createState() => _RemyaFormatSettingsState();
}

class _RemyaFormatSettingsState extends State<RemyaFormatSettings> {
  late final _controller = RemyaFormatsController(
    client: widget.client,
    locale: widget.locale,
  );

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
    builder: (context, _) => Column(
      crossAxisAlignment: .stretch,
      spacing: 12,
      children: [
        Text(l10n.appliesToAllApps),
        RemyaFormatsErrorCard(_controller),
        if (!_controller.loaded)
          const RemyaLoadingBar()
        else
          SettingsSurface(
            padding: .zero,
            child: settingsRows([
              for (final id in formatSettingIds)
                RemyaFormatRow(controller: _controller, id: id),
            ]),
          ),
      ],
    ),
  );
}

/// The read or save failure of [controller], if any.
class RemyaFormatsErrorCard extends StatelessWidget {
  const RemyaFormatsErrorCard(this.controller, {super.key});

  final RemyaFormatsController controller;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: controller,
    builder: (context, _) => switch (controller.error ?? controller.saveError) {
      final message? => SettingsErrorCard(
        message: message,
        actionLabel: controller.error == null ? null : l10n.retry,
        onRetry: controller.saving ? null : controller.reload,
      ),
      null => const SizedBox.shrink(),
    },
  );
}

/// One of [formatSettingIds] as a settings row. Time and date formats offer
/// Custom, which edits a UTS #35 pattern below the row.
class RemyaFormatRow extends StatefulWidget {
  const RemyaFormatRow({super.key, required this.controller, required this.id});

  final RemyaFormatsController controller;
  final String id;

  @override
  State<RemyaFormatRow> createState() => _RemyaFormatRowState();
}

class _RemyaFormatRowState extends State<RemyaFormatRow> {
  /// Custom was chosen but no pattern is saved yet.
  bool _choosingCustom = false;

  String? get _patternId => switch (widget.id) {
    timeFormatSettingId => timePatternSettingId,
    dateFormatSettingId => datePatternSettingId,
    _ => null,
  };

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.controller,
    builder: (context, _) {
      final controller = widget.controller;
      final formats = controller.formats;
      final config = formats.config;
      final id = widget.id;
      final now = DateTime.now();
      RemyaFormats only(FormatsConfig config) =>
          RemyaFormats(config, locale: formats.locale);
      final regional = only(const FormatsConfig());
      final weekdays = {
        DateTime.monday: l10n.monday,
        DateTime.sunday: l10n.sunday,
        DateTime.saturday: l10n.saturday,
      };
      String locale(String value) => l10n.regionalFormat(value: value);
      final (label, description, choices) = switch (id) {
        timeFormatSettingId => (
          l10n.timeFormat,
          formats.time(now),
          {
            'system': locale(regional.use24Hour ? l10n.n24Hour : l10n.n12Hour),
            '12h': l10n.n12Hour,
            '24h': l10n.n24Hour,
            'custom': l10n.custom,
          },
        ),
        firstWeekdaySettingId => (
          l10n.firstDayOfWeek,
          null,
          {
            'system': locale(
              weekdays[regional.firstWeekday] ??
                  DateFormat.EEEE(remyaIntlLocale)
                      .format(DateTime(2024, 1, regional.firstWeekday)),
            ),
            'monday': l10n.monday,
            'sunday': l10n.sunday,
            'saturday': l10n.saturday,
          },
        ),
        _ => (
          l10n.shortDate,
          formats.shortDate(now),
          {
            'system': locale(regional.shortDate(now)),
            for (final format in const ['iso', 'dmy', 'mdy'])
              format: only(FormatsConfig(dateFormat: format)).shortDate(now),
            'custom': l10n.custom,
          },
        ),
      };
      final saved = config.valueOf(id);
      final custom = saved == 'custom' || _choosingCustom;
      final ready =
          controller.loaded && controller.error == null && !controller.saving;
      final patternId = _patternId;
      final row = SettingRow(
        id: id,
        label: SettingLabel(label, description: description),
        control: SettingsChoice<String>(
          key: ValueKey('control-$id'),
          label: label,
          selected: custom ? 'custom' : saved,
          choices: choices,
          onSelected: ready
              ? (value) {
                  final pattern = patternId == null
                      ? ''
                      : config.valueOf(patternId);
                  // Custom saves once a pattern exists; until then only the field opens.
                  setState(
                    () =>
                        _choosingCustom = value == 'custom' && pattern.isEmpty,
                  );
                  if (!_choosingCustom) unawaited(controller.set(id, value));
                }
              : null,
        ),
      );
      if (!custom || patternId == null) return row;
      final pattern = config.valueOf(patternId);
      return Column(
        crossAxisAlignment: .stretch,
        children: [
          row,
          _PatternField(
            key: ValueKey('pattern-$patternId'),
            id: patternId,
            label: l10n.patternOf(label: label),
            initial: pattern.isNotEmpty
                ? pattern
                : id == timeFormatSettingId
                ? formats.timePattern
                : formats.datePattern,
            locale: formats.locale,
            enabled: ready,
            onCommit: (value) async {
              await controller.set(patternId, value);
              if (mounted && controller.saveError == null) {
                setState(() => _choosingCustom = false);
              }
            },
          ),
        ],
      );
    },
  );
}

/// Edits a UTS #35 pattern with a live preview; commits on Enter or blur.
class _PatternField extends StatefulWidget {
  const _PatternField({
    super.key,
    required this.id,
    required this.label,
    required this.initial,
    required this.locale,
    required this.enabled,
    required this.onCommit,
  });

  final String id;
  final String label;
  final String initial;
  final String locale;
  final bool enabled;
  final Future<void> Function(String) onCommit;

  @override
  State<_PatternField> createState() => _PatternFieldState();
}

class _PatternFieldState extends State<_PatternField> {
  late final _text = TextEditingController(text: widget.initial);
  final _focus = FocusNode();
  String _committed = '';

  @override
  void initState() {
    super.initState();
    _focus.addListener(() {
      if (!_focus.hasFocus) _commit();
    });
  }

  @override
  void didUpdateWidget(_PatternField old) {
    super.didUpdateWidget(old);
    // Follow external changes unless the user is typing.
    if (widget.initial != old.initial && !_focus.hasFocus) {
      _text.text = widget.initial;
    }
  }

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _commit() {
    final value = _text.text;
    if (formatPatternError(value) != null || value == _committed) return;
    _committed = value;
    unawaited(widget.onCommit(value));
  }

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    final colors = Theme.of(context).colorScheme;
    return ValueListenableBuilder(
      valueListenable: _text,
      builder: (context, value, _) {
        final error = formatPatternError(value.text);
        String? preview;
        if (error == null) {
          try {
            preview = DateFormat(
              value.text,
              widget.locale,
            ).format(DateTime.now());
          } catch (failure) {
            preview = null;
          }
        }
        return Padding(
          padding: const .fromLTRB(20, 0, 20, 18),
          child: Column(
            crossAxisAlignment: .start,
            spacing: 4,
            children: [
              TextField(
                key: ValueKey('field-${widget.id}'),
                controller: _text,
                focusNode: _focus,
                enabled: widget.enabled,
                style: RemyaFonts.of(context).monospace,
                decoration: InputDecoration(
                  labelText: widget.label,
                  helperText: preview == null
                      ? null
                      : l10n.preview(preview: preview),
                  errorText: error,
                ),
                onSubmitted: (_) => _commit(),
              ),
              InkWell(
                onTap: () => Process.run('xdg-open', [formatPatternReference]),
                child: Text(
                  l10n.patternSyntaxUnicodeUts35,
                  style: text.labelSmall?.copyWith(
                    color: colors.primary,
                    decoration: TextDecoration.underline,
                    decorationColor: colors.primary,
                  ),
                ),
              ),
            ],
          ),
        );
      },
    );
  }
}
