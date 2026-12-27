import 'package:material_ui/material_ui.dart';

import 'package:remya_client/settings_contract.dart';

import '../fonts.dart';
import '../l10n.dart';
import 'code_highlighter.dart';

TextStyle remyaPreviewMono(BuildContext context) =>
    RemyaFonts.of(context).monospace.copyWith(fontSize: 12, height: 1.5);

/// The text style of one Core `Highlight` style; `material` roles take
/// their colors from [colors].
TextStyle remyaCodeTextStyle(CodeHighlightStyle style, ColorScheme colors) =>
    TextStyle(
      color: switch (style.foreground) {
        final argb? => Color(argb),
        null => switch (style.role) {
          'comment' => colors.onSurfaceVariant,
          'string' => colors.tertiary,
          'keyword' || 'number' => colors.primary,
          'function' || 'type' => colors.secondary,
          _ => null,
        },
      },
      fontWeight: style.bold ? .bold : null,
      fontStyle: style.italic ? .italic : null,
      decoration: style.underline ? TextDecoration.underline : null,
    );

class RemyaPreviewFrame extends StatelessWidget {
  const RemyaPreviewFrame({
    required this.child,
    this.compact = false,
    super.key,
  });

  final Widget child;
  final bool compact;

  @override
  Widget build(BuildContext context) => Container(
    padding: .all(compact ? 10 : 16),
    decoration: BoxDecoration(
      color: Theme.of(context).colorScheme.surfaceContainerHighest,
      borderRadius: .circular(20),
    ),
    child: child,
  );
}

class RemyaPreviewContent extends StatelessWidget {
  const RemyaPreviewContent({required this.child, this.color, super.key});

  final Widget child;

  /// Fill in place of `surfaceContainer`, such as a code theme's background.
  final Color? color;

  @override
  Widget build(BuildContext context) => Container(
    padding: const .all(12),
    decoration: BoxDecoration(
      color: color ?? Theme.of(context).colorScheme.surfaceContainer,
      borderRadius: .circular(12),
    ),
    child: child,
  );
}

class RemyaPreviewCode extends StatelessWidget {
  const RemyaPreviewCode(
    this.text, {
    this.firstLine = 1,
    this.highlightedLine,
    this.showRemainder = true,
    this.syntaxHighlight = true,
    this.lineNumbers = true,
    this.wrap = false,
    this.path,
    this.language,
    this.brightness,
    super.key,
  });

  final String text;
  final int firstLine;
  final int? highlightedLine;
  final bool showRemainder;
  final bool syntaxHighlight;

  /// Shows the line-number gutter.
  final bool lineNumbers;

  /// Wraps long lines instead of cutting them with an ellipsis.
  final bool wrap;

  /// A file name or path; its extension picks the language.
  final String? path;

  /// A syntax name or token, such as `fish`, that overrides [path].
  final String? language;

  /// Which code theme slot to use; defaults to the ambient theme's.
  final Brightness? brightness;

  static const _shownLines = 8;

  /// Enough context for the detector without sending whole files.
  static const _sentLines = 60;
  static const _sentChars = 16 * 1024;

  @override
  Widget build(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    final lines = text.split('\n');
    final highlight = syntaxHighlight ? _highlight(context, lines) : null;
    final theme = highlight?.theme;
    final code = Column(
      crossAxisAlignment: .stretch,
      spacing: 2,
      children: [
        for (final (index, line) in lines.take(_shownLines).indexed)
          _buildLine(
            context,
            colors,
            firstLine + index,
            switch (highlight?.lines) {
              final highlighted? when index < highlighted.length => [
                for (final (piece, style) in highlighted[index])
                  TextSpan(
                    text: piece,
                    style: _style(highlight!.styles[style], colors),
                  ),
              ],
              _ => [TextSpan(text: line)],
            },
            theme,
          ),
        if (showRemainder && lines.length > _shownLines)
          Text(l10n.moreLines(count: lines.length - _shownLines)),
      ],
    );
    // The card itself takes the theme background, so callers never nest it.
    return RemyaPreviewContent(
      color: theme == null ? null : Color(theme.background),
      child: code,
    );
  }

  CodeHighlight? _highlight(BuildContext context, List<String> lines) {
    final controller = RemyaCodeHighlighter.maybeOf(context);
    if (controller == null) return null;
    var sent = lines.take(_sentLines).join('\n');
    if (sent.length > _sentChars) {
      final cut = sent.lastIndexOf('\n', _sentChars);
      sent = sent.substring(0, cut > 0 ? cut : _sentChars);
    }
    return controller.lookup((
      text: sent,
      path: path,
      language: language,
      dark: (brightness ?? Theme.of(context).brightness) == .dark,
    ));
  }

  static TextStyle _style(CodeHighlightStyle style, ColorScheme colors) =>
      remyaCodeTextStyle(style, colors);

  Widget _buildLine(
    BuildContext context,
    ColorScheme colors,
    int lineNumber,
    List<TextSpan> spans,
    CodeHighlightTheme? theme,
  ) {
    final highlighted = highlightedLine == lineNumber;
    final foreground = theme == null ? null : Color(theme.foreground);
    final codeStyle = remyaPreviewMono(context).copyWith(
      color: highlighted && theme == null
          ? colors.onSecondaryContainer
          : foreground ?? colors.onSurface,
    );
    final row = Row(
      crossAxisAlignment: .start,
      spacing: 10,
      children: [
        if (lineNumbers)
          Text(
            '$lineNumber',
            style: remyaPreviewMono(context).copyWith(
              color:
                  foreground?.withValues(alpha: 0.6) ??
                  (highlighted
                      ? colors.onSecondaryContainer
                      : colors.onSurfaceVariant),
            ),
          ),
        Expanded(
          child: Text.rich(
            TextSpan(children: spans),
            style: codeStyle,
            overflow: wrap ? null : .ellipsis,
            maxLines: wrap ? null : 1,
          ),
        ),
      ],
    );
    if (!highlighted) return row;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: switch (theme?.lineHighlight) {
          final argb? => Color(argb),
          _ when theme != null => foreground!.withValues(alpha: 0.12),
          _ => colors.secondaryContainer,
        },
        borderRadius: .circular(4),
      ),
      child: row,
    );
  }
}

class RemyaPreviewImageFrame extends StatelessWidget {
  const RemyaPreviewImageFrame({
    required this.child,
    this.maxHeight = 220,
    super.key,
  });

  final Widget child;
  final double maxHeight;

  @override
  Widget build(BuildContext context) => ClipRRect(
    borderRadius: .circular(12),
    child: ConstrainedBox(
      constraints: BoxConstraints(maxHeight: maxHeight),
      child: CustomPaint(
        painter: _TransparencyGrid(Theme.of(context).colorScheme),
        child: child,
      ),
    ),
  );
}

class _TransparencyGrid extends CustomPainter {
  const _TransparencyGrid(this.colors);

  final ColorScheme colors;

  @override
  void paint(Canvas canvas, Size size) {
    const tile = 8.0;
    canvas.drawRect(
      Offset.zero & size,
      Paint()..color = colors.surfaceContainer,
    );
    final paint = Paint()..color = colors.surfaceContainerHigh;
    for (var y = 0.0; y < size.height; y += tile) {
      for (var x = y % (tile * 2); x < size.width; x += tile * 2) {
        canvas.drawRect(Rect.fromLTWH(x, y, tile, tile), paint);
      }
    }
  }

  @override
  bool shouldRepaint(_TransparencyGrid oldDelegate) =>
      colors != oldDelegate.colors;
}

class RemyaPreviewMetadata extends StatelessWidget {
  const RemyaPreviewMetadata(this.metadata, {super.key});

  final Map<String, String> metadata;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colors = theme.colorScheme;
    return Column(
      spacing: 6,
      children: [
        for (final entry in metadata.entries)
          Row(
            crossAxisAlignment: .start,
            mainAxisAlignment: .spaceBetween,
            spacing: 8,
            children: [
              Flexible(
                child: Text(entry.key, style: theme.textTheme.bodySmall),
              ),
              Flexible(
                flex: 2,
                child: Text(
                  entry.value,
                  textAlign: .end,
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: colors.onSurface,
                    fontWeight: .w500,
                  ),
                ),
              ),
            ],
          ),
      ],
    );
  }
}
