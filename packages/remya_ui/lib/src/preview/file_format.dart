import 'dart:io' show Platform;

import '../l10n.dart';

/// Formats a byte count into a compact human-readable size string.
String filesSize(int bytes) {
  if (bytes < 0) return '0 B';
  if (bytes < 1024) return '$bytes B';
  const units = ['KB', 'MB', 'GB', 'TB'];
  var value = bytes / 1024;
  var unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex++;
  }
  return '${value.toStringAsFixed(1)} ${units[unitIndex]}';
}

/// Formats a Unix timestamp in seconds into a concise relative modification time.
String filesModified(int unixSeconds) {
  if (unixSeconds <= 0 || unixSeconds > 8640000000000) return '';
  final time = DateTime.fromMillisecondsSinceEpoch(unixSeconds * 1000);
  final elapsed = DateTime.now().difference(time);
  if (elapsed.isNegative || elapsed.inMinutes < 1) return l10n.justNow;
  if (elapsed.inMinutes < 60) return l10n.minAgo(minutes: elapsed.inMinutes);
  if (elapsed.inHours < 24) return l10n.hAgo(hours: elapsed.inHours);
  if (elapsed.inDays < 2) return l10n.yesterday;
  if (elapsed.inDays < 7) return l10n.daysAgo(days: elapsed.inDays);
  if (elapsed.inDays < 14) return l10n.lastWeek;
  final month = time.month.toString().padLeft(2, '0');
  final day = time.day.toString().padLeft(2, '0');
  return '${time.year}-$month-$day';
}

/// Abbreviate long paths while retaining both ends and the home marker.
String condenseFilePath(String path) {
  final home = Platform.environment['HOME'];
  if (home != null && home.startsWith('/') && home != '/') {
    if (path == home) return '~';
    if (path.startsWith('$home/')) path = '~${path.substring(home.length)}';
  }
  if (path.length <= 38) return path;
  final isHome = path == '~' || path.startsWith('~/');
  final isRoot = path.startsWith('/');
  final rawSegments = path.split('/').where((s) => s.isNotEmpty).toList();
  if (isHome && rawSegments.isNotEmpty && rawSegments.first == '~') {
    rawSegments.removeAt(0);
  }
  if (rawSegments.length <= 3) return path;
  final prefix = isHome
      ? '~/${rawSegments.first}'
      : isRoot
      ? '/${rawSegments.first}'
      : rawSegments.first;
  final tail = rawSegments.sublist(rawSegments.length - 2).join('/');
  return '$prefix/…/$tail';
}
