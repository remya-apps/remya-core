import 'dart:convert';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../l10n.dart';
import 'file_format.dart';
import 'preview.dart';

const _maxImageBytes = 4 * 1024 * 1024;
const _maxBase64Length = 8 * 1024 * 1024;

/// Supply FileIconTile.new to keep the artwork optional for other apps.
typedef RemyaFileIconBuilder = Widget Function({
  required String basename,
  required bool isDirectory,
  required double size,
});

/// File entry and bounded preview data returned by remya_preview.
class RemyaFilePreview extends StatefulWidget {
  const RemyaFilePreview({
    super.key,
    required this.name,
    required this.path,
    required this.isDirectory,
    required this.iconBuilder,
    this.data,
    this.size,
    this.modified,
    this.displayPath,
    this.snippet,
    this.line,
    this.isPlace = false,
    this.isSymlink = false,
    this.executable = false,
    this.loading = false,
    this.compact = false,
  });

  final String name;
  final String path;
  final bool isDirectory;
  final RemyaFileIconBuilder iconBuilder;
  final Map<String, dynamic>? data;
  final int? size;
  final int? modified;
  final String? displayPath;
  final String? snippet;
  final int? line;
  final bool isPlace;
  final bool isSymlink;
  final bool executable;
  final bool loading;
  final bool compact;

  @override
  State<RemyaFilePreview> createState() => _RemyaFilePreviewState();
}

class _RemyaFilePreviewState extends State<RemyaFilePreview> {
  Map<String, dynamic>? _staleData;

  @override
  void didUpdateWidget(RemyaFilePreview oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.path != oldWidget.path || widget.line != oldWidget.line) {
      _staleData = oldWidget.data;
    }
    if (!identical(widget.data, _staleData)) _staleData = null;
  }

  Map<String, dynamic>? get _effectiveData {
    final data = widget.data;
    if (widget.loading || data == null || identical(data, _staleData)) {
      return null;
    }
    final path = _nonEmptyString(data['path']);
    return path == null || path == widget.path ? data : null;
  }

  @override
  Widget build(BuildContext context) {
    final data = _effectiveData;
    final kind = _nonEmptyString(data?['kind']);
    final image = _nonEmptyString(data?['imageBase64']);
    final body = switch (data) {
      {'kind': 'text', 'text': final String text} => _TextPreview(
        entry: widget,
        data: data,
        text: text,
      ),
      final data?
          when kind == 'image' ||
              kind == 'document' ||
              (kind == null && image != null) =>
        _ImagePreview(entry: widget, data: data, image: image),
      _ => _LoadingOrMetadataPreview(entry: widget, data: data),
    };
    return RemyaPreviewFrame(
      compact: widget.compact,
      child: SingleChildScrollView(
        key: ValueKey((widget.path, widget.line)),
        primary: false,
        child: body,
      ),
    );
  }
}

class _LoadingOrMetadataPreview extends StatelessWidget {
  const _LoadingOrMetadataPreview({required this.entry, required this.data});

  final RemyaFilePreview entry;
  final Map<String, dynamic>? data;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final spacing = entry.compact ? 8.0 : 12.0;
    final kind = _nonEmptyString(data?['kind']);
    final isDirectory = kind == 'directory' || entry.isDirectory;
    final name = _nonEmptyString(data?['name']) ?? entry.name;
    final mime = _nonEmptyString(data?['mime']);
    final note =
        _nonEmptyString(data?['note']) ?? _nonEmptyString(data?['diagnostic']);
    final children = _parseChildren(data?['children']);
    final hasChildren = data != null && data!['children'] is List;
    final childCount = _asInt(data?['childCount']);
    final hiddenCount = _asInt(data?['hiddenCount']);
    final truncated = data?['truncated'] == true;
    final hidden = data?['hidden'] == true;
    final size = isDirectory ? null : (_asInt(data?['size']) ?? entry.size);
    final modified = _asInt(data?['modified']) ?? entry.modified;
    final path =
        entry.displayPath ?? _nonEmptyString(data?['path']) ?? entry.path;

    final String summary;
    if (isDirectory) {
      if (childCount != null) {
        summary = l10n.itemCount(count: childCount);
      } else if (hasChildren) {
        if (truncated) {
          summary = l10n.itemCountOrMore(count: children.length);
        } else if (children.isEmpty) {
          summary = l10n.emptyFolder;
        } else {
          summary = l10n.itemCount(count: children.length);
        }
      } else {
        summary = entry.isPlace ? l10n.place : l10n.folder;
      }
    } else if (mime != null) {
      summary = entry.executable ? l10n.executable(mime: mime) : mime;
    } else if (entry.isSymlink) {
      summary = l10n.symbolicLink;
    } else if (entry.executable) {
      summary = l10n.executableFile;
    } else {
      summary = l10n.file;
    }

    final shownChildren = children.take(5).toList(growable: false);
    final int? remainingCount;
    if (childCount != null && childCount > shownChildren.length) {
      remainingCount = childCount - shownChildren.length;
    } else if (childCount == null &&
        !truncated &&
        children.length > shownChildren.length) {
      remainingCount = children.length - shownChildren.length;
    } else {
      remainingCount = null;
    }

    final metadata = <String, String>{
      if (kind != null && kind != 'directory' && kind != 'metadata')
        l10n.type: kind,
      if (size != null) l10n.size: ?_formatSize(size),
      if (modified != null) l10n.modified: ?_formatModified(modified),
      if (hiddenCount != null && hiddenCount > 0)
        l10n.hidden: '$hiddenCount'
      else if (hidden)
        l10n.hidden: l10n.yes,
    };

    final snippet = entry.snippet;
    final showSnippet =
        snippet != null &&
        snippet.isNotEmpty &&
        (entry.loading || data == null);

    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      spacing: spacing,
      children: [
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: entry.iconBuilder(
            basename: name,
            isDirectory: isDirectory,
            size: 56,
          ),
        ),
        RemyaPreviewTitle(title: name, subtitle: summary),
        if (entry.loading)
          LinearProgressIndicator(
            minHeight: 2,
            borderRadius: .circular(2),
            semanticsLabel: l10n.loadingPreview,
          ),
        if (showSnippet)
          RemyaPreviewCode(
            snippet,
            firstLine: math.max(1, entry.line ?? 1),
            highlightedLine: entry.line,
            showRemainder: false,
            path: name,
          )
        else if (isDirectory && hasChildren)
          _DirectoryEntriesList(
            entries: shownChildren,
            iconBuilder: entry.iconBuilder,
            remainingCount: remainingCount,
            truncatedWithoutTotal:
                remainingCount == null && truncated && children.isNotEmpty,
          ),
        if (note != null)
          RemyaPreviewContent(
            child: Text(note, style: theme.textTheme.bodySmall),
          ),
        if (metadata.isNotEmpty || path.isNotEmpty)
          _PreviewFooter(metadata: metadata, path: path),
      ],
    );
  }
}

class _TextPreview extends StatelessWidget {
  const _TextPreview({
    required this.entry,
    required this.data,
    required this.text,
  });

  final RemyaFilePreview entry;
  final Map<String, dynamic> data;
  final String text;

  @override
  Widget build(BuildContext context) {
    final name = _nonEmptyString(data['name']) ?? entry.name;
    final theme = Theme.of(context);
    final mime = _nonEmptyString(data['mime']);
    final startLine = math.max(1, _asInt(data['startLine']) ?? 1);
    final selectedLine = _asInt(data['selectedLine']) ?? entry.line;
    final truncated = data['truncated'] == true;
    final lineCount = text.isEmpty ? 0 : math.min(8, text.split('\n').length);
    final String lineInfo;
    if (lineCount == 0) {
      lineInfo = l10n.empty;
    } else if (!truncated && startLine == 1) {
      lineInfo = l10n.lineCount(count: lineCount);
    } else {
      final endLine = startLine + lineCount - 1;
      lineInfo = l10n.lineRange(
        start: startLine,
        end: '$endLine${truncated ? '+' : ''}',
      );
    }

    final subtitleParts = <String>[
      ?mime,
      if (selectedLine != null) l10n.lineNumber(number: '$selectedLine'),
      lineInfo,
    ];

    return _ContentPreview(
      entry: entry,
      data: data,
      title: name,
      subtitle: subtitleParts.join(', '),
      child: text.isNotEmpty
          ? RemyaPreviewCode(
              text,
              firstLine: startLine,
              highlightedLine: selectedLine,
              showRemainder: false,
              path: name,
            )
          : RemyaPreviewContent(
              child: Text(l10n.emptyFile, style: theme.textTheme.bodySmall),
            ),
    );
  }
}

class _ImagePreview extends StatefulWidget {
  const _ImagePreview({
    required this.entry,
    required this.data,
    required this.image,
  });

  final RemyaFilePreview entry;
  final Map<String, dynamic> data;
  final String? image;

  @override
  State<_ImagePreview> createState() => _ImagePreviewState();
}

class _ImagePreviewState extends State<_ImagePreview> {
  Uint8List? _bytes;
  bool _tooLarge = false;

  @override
  void initState() {
    super.initState();
    _decode();
  }

  @override
  void didUpdateWidget(_ImagePreview oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.image != widget.image) _decode();
  }

  void _decode() {
    final raw = widget.image;
    _bytes = null;
    _tooLarge = false;
    if (raw == null) return;
    if (raw.length > _maxBase64Length) {
      _tooLarge = true;
      return;
    }
    try {
      final bytes = base64Decode(raw);
      _tooLarge = bytes.length > _maxImageBytes;
      if (bytes.isNotEmpty && !_tooLarge) _bytes = bytes;
    } on FormatException {
      // Malformed or missing thumbnails share the same fallback.
    }
  }

  @override
  Widget build(BuildContext context) {
    final data = widget.data;
    final title = _nonEmptyString(data['name']) ?? widget.entry.name;
    final mime = _nonEmptyString(data['mime']);
    final width = _asInt(data['width']);
    final height = _asInt(data['height']);
    final hasDimensions =
        width != null && height != null && width > 0 && height > 0;
    final cacheWidth = (248 * MediaQuery.devicePixelRatioOf(context))
        .round()
        .clamp(248, 768);

    return _ContentPreview(
      entry: widget.entry,
      data: data,
      title: title,
      subtitle: hasDimensions ? '$width × $height' : mime ?? l10n.image,
      mime: hasDimensions ? mime : null,
      child: _bytes == null
          ? RemyaPreviewContent(
              child: _ImageFallback(
                _tooLarge
                    ? l10n.imagePreviewExceeds4MibLimit
                    : l10n.imagePreviewUnavailable,
              ),
            )
          : RemyaPreviewImageFrame(
              maxHeight: 148,
              child: Center(
                heightFactor: 1,
                child: Image.memory(
                  _bytes!,
                  fit: .contain,
                  cacheWidth: cacheWidth,
                  semanticLabel: title,
                  errorBuilder: (context, error, stackTrace) =>
                      _ImageFallback(l10n.imagePreviewUnavailable),
                ),
              ),
            ),
    );
  }
}

class _ContentPreview extends StatelessWidget {
  const _ContentPreview({
    required this.entry,
    required this.data,
    required this.title,
    required this.subtitle,
    required this.child,
    this.mime,
  });

  final RemyaFilePreview entry;
  final Map<String, dynamic> data;
  final String title;
  final String subtitle;
  final Widget child;
  final String? mime;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final size = _asInt(data['size']) ?? entry.size;
    final modified = _asInt(data['modified']) ?? entry.modified;
    final note =
        _nonEmptyString(data['note']) ?? _nonEmptyString(data['diagnostic']);
    final path = entry.displayPath ?? entry.path;
    final metadata = <String, String>{
      'MIME': ?mime,
      if (size != null) l10n.size: ?_formatSize(size),
      if (modified != null) l10n.modified: ?_formatModified(modified),
      if (data['hidden'] == true) l10n.hidden: l10n.yes,
    };

    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      spacing: entry.compact ? 8 : 12,
      children: [
        Row(
          crossAxisAlignment: .start,
          spacing: 10,
          children: [
            entry.iconBuilder(basename: title, isDirectory: false, size: 28),
            Expanded(
              child: RemyaPreviewTitle(
                title: title,
                subtitle: subtitle,
                compact: true,
              ),
            ),
          ],
        ),
        child,
        if (note != null)
          Text(
            note,
            maxLines: 3,
            overflow: .ellipsis,
            style: theme.textTheme.bodySmall,
          ),
        if (metadata.isNotEmpty || path.isNotEmpty)
          _PreviewFooter(metadata: metadata, path: path),
      ],
    );
  }
}

class _ImageFallback extends StatelessWidget {
  const _ImageFallback(this.message);

  final String message;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    return Padding(
      padding: const .symmetric(vertical: 12, horizontal: 8),
      child: Column(
        mainAxisSize: .min,
        spacing: 6,
        children: [
          Icon(Icons.image_rounded, size: 24, color: colors.onSurfaceVariant),
          Text(message, textAlign: .center, style: theme.textTheme.bodySmall),
        ],
      ),
    );
  }
}

class RemyaPreviewTitle extends StatelessWidget {
  const RemyaPreviewTitle({
    required this.title,
    required this.subtitle,
    this.compact = false,
    super.key,
  });

  final bool compact;

  final String title;
  final String subtitle;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .start,
      spacing: 2,
      children: [
        Text(
          title,
          maxLines: 2,
          overflow: .ellipsis,
          style: TextStyle(
            fontSize: compact ? 15 : 16,
            fontWeight: .w600,
            height: 20 / (compact ? 15 : 16),
          ),
        ),
        Text(
          subtitle,
          maxLines: 2,
          overflow: .ellipsis,
          style: theme.textTheme.bodySmall,
        ),
      ],
    );
  }
}

class _DirectoryEntriesList extends StatelessWidget {
  const _DirectoryEntriesList({
    required this.entries,
    required this.iconBuilder,
    required this.remainingCount,
    required this.truncatedWithoutTotal,
  });

  final RemyaFileIconBuilder iconBuilder;
  final List<_DirectoryChild> entries;
  final int? remainingCount;
  final bool truncatedWithoutTotal;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    if (entries.isEmpty) {
      return Text(l10n.emptyFolder, style: theme.textTheme.bodySmall);
    }
    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      spacing: 6,
      children: [
        for (final item in entries)
          Row(
            spacing: 8,
            children: [
              iconBuilder(
                basename: item.name,
                isDirectory: item.directory,
                size: 20,
              ),
              Expanded(
                child: Text(
                  item.name,
                  maxLines: 1,
                  overflow: .ellipsis,
                  style: theme.textTheme.bodySmall,
                ),
              ),
            ],
          ),
        if (remainingCount case final remaining? when remaining > 0)
          Text(
            l10n.moreCount(count: remaining),
            style: theme.textTheme.bodySmall?.copyWith(fontSize: 11),
          )
        else if (truncatedWithoutTotal)
          Text(
            l10n.moreItems,
            style: theme.textTheme.bodySmall?.copyWith(fontSize: 11),
          ),
      ],
    );
  }
}

class _PreviewFooter extends StatelessWidget {
  const _PreviewFooter({required this.metadata, required this.path});

  final Map<String, String> metadata;
  final String path;

  @override
  Widget build(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    return Column(
      mainAxisSize: .min,
      crossAxisAlignment: .stretch,
      spacing: 8,
      children: [
        if (metadata.isNotEmpty || path.isNotEmpty)
          Divider(height: 1, thickness: 1, color: colors.outlineVariant),
        if (metadata.isNotEmpty) RemyaPreviewMetadata(metadata),
        if (path.isNotEmpty) RemyaPreviewPath(path),
      ],
    );
  }
}

class RemyaPreviewPath extends StatelessWidget {
  const RemyaPreviewPath(this.path, {super.key});

  final String path;

  @override
  Widget build(BuildContext context) => Text(
    condenseFilePath(path),
    maxLines: 2,
    overflow: .ellipsis,
    style: Theme.of(context).textTheme.bodySmall?.copyWith(fontSize: 11),
  );
}

class _DirectoryChild {
  const _DirectoryChild(this.name, this.directory);

  final String name;
  final bool directory;
}

List<_DirectoryChild> _parseChildren(Object? raw) {
  if (raw is! List) return const [];
  final result = <_DirectoryChild>[];
  for (final item in raw) {
    if (item is Map) {
      final name = _nonEmptyString(item['name']);
      if (name != null) {
        result.add(_DirectoryChild(name, item['directory'] == true));
      }
    }
  }
  return result;
}

String? _formatSize(int bytes) {
  if (bytes < 0) return null;
  final formatted = filesSize(bytes);
  return formatted.isEmpty ? null : formatted;
}

String? _formatModified(int seconds) {
  if (seconds <= 0) return null;
  final formatted = filesModified(seconds);
  return formatted.isEmpty ? null : formatted;
}

int? _asInt(Object? value) => value is int
    ? value
    : (value is num && value.isFinite ? value.toInt() : null);

String? _nonEmptyString(Object? value) =>
    value is String && value.isNotEmpty ? value : null;
