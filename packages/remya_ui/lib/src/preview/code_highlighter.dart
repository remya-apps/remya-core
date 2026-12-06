import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:remya_client/settings_contract.dart';

/// What one code preview asks Core to highlight.
typedef CodeHighlightRequest = ({
  String text,
  String? path,
  String? language,
  bool dark,
});

/// Caches Core `Highlight` replies for code previews and drops them when the
/// shared code theme changes. Failures leave previews as plain text.
class RemyaCodeHighlightController extends ChangeNotifier {
  RemyaCodeHighlightController({
    required this._highlight,
    Stream<void>? invalidations,
  }) {
    _invalidations = invalidations?.listen((_) => invalidate());
  }

  /// Highlights through [client], which stays owned by the caller.
  factory RemyaCodeHighlightController.service(SettingsClient client) => .new(
    highlight: (request) => client.highlight(
      request.text,
      path: request.path,
      language: request.language,
      dark: request.dark,
    ),
    invalidations: client.changes
        .where((change) => change.topic == 'code-theme')
        .handleError((Object _) {}),
  );

  static const _capacity = 32;

  final Future<CodeHighlight> Function(CodeHighlightRequest) _highlight;
  StreamSubscription<void>? _invalidations;
  final _cache = <CodeHighlightRequest, CodeHighlight>{};
  final _pending = <CodeHighlightRequest>{};
  final _failed = <CodeHighlightRequest>{};
  int _generation = 0;
  bool _disposed = false;

  /// The cached reply, or null while it loads or after it failed. A miss
  /// starts one request; listeners hear when it lands.
  CodeHighlight? lookup(CodeHighlightRequest request) {
    final cached = _cache.remove(request);
    if (cached != null) return _cache[request] = cached;
    if (!_pending.contains(request) && !_failed.contains(request)) {
      unawaited(_load(request));
    }
    return null;
  }

  Future<void> _load(CodeHighlightRequest request) async {
    final generation = _generation;
    _pending.add(request);
    try {
      final result = await _highlight(request);
      if (_disposed || generation != _generation) return;
      _cache[request] = result;
      if (_cache.length > _capacity) _cache.remove(_cache.keys.first);
    } catch (_) {
      if (_disposed || generation != _generation) return;
      // Retried after the next theme change; plain text until then.
      _failed.add(request);
    } finally {
      if (generation == _generation) _pending.remove(request);
    }
    notifyListeners();
  }

  /// Forgets every reply, for example after the code theme changed.
  void invalidate() {
    if (_disposed) return;
    _generation++;
    _cache.clear();
    _pending.clear();
    _failed.clear();
    notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    unawaited(_invalidations?.cancel());
    super.dispose();
  }
}

/// Provides [controller] to the [RemyaPreviewCode] widgets below it. Without
/// one, code previews stay plain.
class RemyaCodeHighlighter
    extends InheritedNotifier<RemyaCodeHighlightController> {
  const RemyaCodeHighlighter({
    super.key,
    required RemyaCodeHighlightController controller,
    required super.child,
  }) : super(notifier: controller);

  static RemyaCodeHighlightController? maybeOf(BuildContext context) => context
      .dependOnInheritedWidgetOfExactType<RemyaCodeHighlighter>()
      ?.notifier;
}
