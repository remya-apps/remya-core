import 'dart:io';

import 'package:material_ui/material_ui.dart';

import 'l10n.dart';

/// Installed font families, read through fontconfig.
typedef RemyaSystemFonts = ({
  List<String> families,

  /// Families without Latin letters cannot draw their own name.
  Set<String> noLatin,

  /// The installed family behind each generic name.
  Map<String, String> generic,

  /// Families that match one of the requested patterns.
  Set<String> preferred,
});

Map<String, String> get _genericFonts => {
  'sans-serif': l10n.sans,
  'serif': l10n.serif,
  'monospace': l10n.monospace,
};

/// The name shown for a family.
String remyaFontLabel(String family) => _genericFonts[family] ?? family;

/// Whether [family] resolves to something installed.
bool remyaFontInstalled(String family, RemyaSystemFonts fonts) =>
    _genericFonts.containsKey(family) || fonts.families.contains(family);

// One shell for every query: starting a process blocks the UI thread.
const _fontQuery = r"""
set -e
families() { fc-list "$@" --format '%{[]family{%{family}\n}}'; }
families
printf '\f'
families ':charset=41 61 7a:symbol=false'
for name in sans-serif serif monospace; do
  printf '\f'
  fc-match --format '%{family[0]}' "$name"
done
printf '\f'
for pattern; do families "$pattern"; done
""";

/// Lists system fonts; [preferred] holds fontconfig patterns.
Future<RemyaSystemFonts> loadRemyaSystemFonts([
  List<String> preferred = const [],
]) async {
  final result = await Process.run('timeout', [
    '5',
    'sh',
    '-c',
    _fontQuery,
    'sh',
    ...preferred,
  ]);
  if (result.exitCode != 0) throw StateError('fc-list failed');
  final [all, latin, sans, serif, mono, matching] = [
    for (final section in (result.stdout as String).split('\f'))
      {
        for (final line in section.split('\n'))
          if (line.trim().isNotEmpty) line.trim(),
      },
  ];
  return (
    families: all.toList()
      ..sort((a, b) => a.toLowerCase().compareTo(b.toLowerCase())),
    noLatin: all.difference(latin),
    generic: {
      'sans-serif': ?sans.firstOrNull,
      'serif': ?serif.firstOrNull,
      'monospace': ?mono.firstOrNull,
    },
    preferred: matching,
  );
}

/// Picks an installed family. Families matching a fontconfig pattern in
/// [preferred] come first; those in [excluded] are left out.
Future<String?> showRemyaFontPicker(
  BuildContext context, {
  String? selected,
  List<String> preferred = const [],
  Set<String> excluded = const {},
}) => showDialog<String>(
  context: context,
  builder: (_) =>
      _FontPicker(selected: selected, preferred: preferred, excluded: excluded),
);

class _FontPicker extends StatefulWidget {
  const _FontPicker({
    required this.selected,
    required this.preferred,
    required this.excluded,
  });

  final String? selected;
  final List<String> preferred;
  final Set<String> excluded;

  @override
  State<_FontPicker> createState() => _FontPickerState();
}

class _FontPickerState extends State<_FontPicker> {
  late final _systemFonts = loadRemyaSystemFonts(widget.preferred);
  String _query = '';

  List<String> _options(RemyaSystemFonts? fonts) =>
      {
        ?widget.selected,
        ...?fonts?.families.where(fonts.preferred.contains),
        ..._genericFonts.keys,
        ...?fonts?.families,
      }.where((family) {
        return !widget.excluded.contains(family) &&
            remyaFontLabel(family).toLowerCase().contains(_query);
      }).toList();

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(l10n.font),
    content: SizedBox(
      width: 380,
      height: 380,
      child: Column(
        spacing: 8,
        children: [
          TextField(
            autofocus: true,
            decoration: InputDecoration(labelText: l10n.searchFonts),
            onChanged: (value) => setState(() {
              _query = value.trim().toLowerCase();
            }),
          ),
          Expanded(
            child: FutureBuilder<RemyaSystemFonts>(
              future: _systemFonts,
              builder: (context, snapshot) {
                if (snapshot.connectionState != .done) {
                  return const Center(child: LoadingIndicator());
                }
                final fonts = snapshot.data;
                final options = _options(fonts);
                if (options.isEmpty && !snapshot.hasError) {
                  return Center(child: Text(l10n.noMatchingFonts));
                }
                return ListView.builder(
                  // A fixed extent lets long jumps skip the rows in between.
                  itemExtent: 48,
                  itemCount: options.length + (snapshot.hasError ? 1 : 0),
                  itemBuilder: (context, index) {
                    if (index == options.length) {
                      return ListTile(
                        title: Text(l10n.systemFontsCouldNotBeLoaded),
                      );
                    }
                    final family = options[index];
                    return _FontRow(
                      key: ValueKey(family),
                      family: family,
                      preview: fonts?.generic[family] ?? family,
                      latin: !(fonts?.noLatin.contains(family) ?? false),
                      selected: family == widget.selected,
                      onTap: () => Navigator.pop(context, family),
                    );
                  },
                );
              },
            ),
          ),
        ],
      ),
    ),
    actions: [
      TextButton(
        onPressed: () => Navigator.pop(context),
        child: Text(l10n.cancel),
      ),
    ],
  );
}

/// A family name drawn in its own typeface. Loading a typeface blocks the UI
/// thread for several ms, so rows start in the app font and load one per frame;
/// rows that scroll away first are never loaded.
class _FontRow extends StatefulWidget {
  const _FontRow({
    super.key,
    required this.family,
    required this.preview,
    required this.latin,
    required this.selected,
    required this.onTap,
  });

  final String family;

  /// The family to draw with; the engine is slow to resolve generic names.
  final String preview;

  /// Whether the family can draw its own name.
  final bool latin;
  final bool selected;
  final VoidCallback onTap;

  @override
  State<_FontRow> createState() => _FontRowState();
}

class _FontRowState extends State<_FontRow> {
  // The engine keeps loaded typefaces for the process lifetime.
  static final _loaded = <String>{};
  static final _queue = <_FontRowState>[];
  static bool _scheduled = false;

  @override
  void initState() {
    super.initState();
    if (!widget.latin || _loaded.contains(widget.preview)) return;
    _queue.add(this);
    _schedule();
  }

  @override
  void dispose() {
    _queue.remove(this);
    super.dispose();
  }

  static void _schedule() {
    if (_scheduled) return;
    _scheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _scheduled = false;
      if (_queue.isEmpty) return;
      final row = _queue.removeAt(0);
      _loaded.add(row.widget.preview);
      row.setState(() {});
      if (_queue.isNotEmpty) _schedule();
    });
  }

  @override
  Widget build(BuildContext context) {
    final loaded = _loaded.contains(widget.preview);
    final preview = loaded
        ? TextStyle(
            fontFamily: widget.preview,
            fontSize: 16,
            // The engine resolves every fallback again for each new family,
            // which made a row ten times slower with the theme's list.
            fontFamilyFallback: const [],
          )
        : null;
    // Keeps rows aligned whatever the line metrics of the previewed font.
    const strut = StrutStyle(fontSize: 16, forceStrutHeight: true);
    return ListTile(
      title: Text(
        remyaFontLabel(widget.family),
        maxLines: 1,
        overflow: .ellipsis,
        style: widget.latin ? preview : null,
        strutStyle: strut,
      ),
      trailing: widget.latin ? null : Text(l10n.noLatinLetters),
      selected: widget.selected,
      onTap: widget.onTap,
    );
  }
}
