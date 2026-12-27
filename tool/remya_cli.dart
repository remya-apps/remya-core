import 'dart:convert';
import 'dart:io';

import 'package:dbus/dbus.dart';
import 'package:remya_client/settings_contract.dart';

const usage = '''Usage: remya <command> [arguments]
  get <theme|system|system-information|hostname|display|display-brightness|auto-brightness|background|accent|interface|typography|code-theme|fonts|startup|startup-candidates:query|network|proxy|airplane|bluetooth|sound|power|battery-saver|battery-history:json|cameras|account-information|updates|storage|printers|cleanup|font-search:query|font:family|catalog|about|page:id|setting-id>  Read state or metadata
  manage <feature>                   Start managing the current system snapshot
  set <setting-id> <value|->           Apply an available setting; - reads the value from stdin
  set auto-brightness.enabled <true|false>  Enable automatic brightness
  set auto-brightness.source <sensor|daylight|camera>  Select the light source
  set auto-brightness.interval <1-120>  Camera sampling interval in minutes
  set auto-brightness.output:<output> <true|false>  Include an output
  set auto-brightness.reset reset      Clear learned brightness
  get google-account                   Read the shared Google account status
  set google-account.connect <json>    Start sign-in with optional calendar, tasks and profile flags
  set google-account.avatar-sync <true|false>  Set Google profile picture sync
  set google-account.disconnect '{}'  Revoke the shared Google connection
  google-calendar <json|->            Read Google calendars and events; - reads JSON from stdin
  google-tasks <json|->               Run an account-bound Google Tasks operation; - reads JSON from stdin
  highlight [--path P] [--language L] [--dark] [--ansi]  Highlight stdin with the code theme
  passkey-list <device-id>           List passkeys on a security key
  passkey-delete <device-id> <id>     Delete one passkey from a security key
  replace <setting-id> <json|-> <revision>  Save an app preference if unchanged
  theme-backup-preview <json|->       Validate a theme backup and print a restore review
  get backup.configuration-export    Export the shared Material theme as JSON
  set backup.configuration-restore <json|->  Restore a reviewed theme backup
  open-app <app> [page]              Open registered application settings
  install-appimage <path>            Install an AppImage and show its progress in Settings
  list                               List all controls and availability
  search <query>                     Search settings pages
  open [page-id|home|about|licenses|repository]   Open a page or repository
  resolve <appearance|date-time|display|hostname|background|default-apps|startup|network|power|cameras:node-name> <system|settings>  Resolve a configuration conflict
  resolve display <keep|revert>      Confirm or undo a pending display change
  reload                             Reload configuration and system state
  watch [theme|all]                   Stream changes as JSON lines
  restart                            Restart the system (save work first)
  close                              Close the GUI and keep Core resident
  quit                               Stop the Core service
  --help                             Show this help

All successful commands print JSON. Writes use the same backend as the GUI.
''';

Future<String> _readThemeBackupInput() async {
  try {
    return await readThemeBackup(stdin);
  } on FormatException catch (error) {
    throw ArgumentError(error.message);
  }
}

/// Basic colors for semantic roles when the slot uses the app's Material colors.
const _roleColors = {
  'keyword': '35',
  'string': '32',
  'comment': '90',
  'number': '33',
  'function': '34',
  'type': '36',
};

String _ansi(Map<String, dynamic> result) {
  final styles = (result['styles'] as List).cast<Map<String, dynamic>>();
  final out = StringBuffer();
  for (final line in result['lines'] as List) {
    for (final piece in line as List) {
      final style = styles[piece[1] as int];
      final fg = style['fg'] as String?;
      final codes = [
        if (fg != null)
          '38;2;${[for (var i = 1; i < 7; i += 2) int.parse(fg.substring(i, i + 2), radix: 16)].join(';')}'
        else if (_roleColors[style['role']] case final color?)
          color,
        if (style['bold'] == true) '1',
        if (style['italic'] == true) '3',
        if (style['underline'] == true) '4',
      ];
      out.write(
        codes.isEmpty ? piece[0] : '\x1b[${codes.join(';')}m${piece[0]}\x1b[0m',
      );
    }
    out.writeln();
  }
  return out.toString();
}

Future<void> _highlight(SettingsClient client, List<String> args) async {
  final request = <String, dynamic>{'dark': false};
  var ansi = false;
  for (var i = 0; i < args.length; i++) {
    switch (args[i]) {
      case '--dark':
        request['dark'] = true;
      case '--ansi':
        ansi = true;
      case '--path' || '--language' when i + 1 < args.length:
        request[args[i].substring(2)] = args[++i];
      default:
        throw ArgumentError('Unknown highlight argument: ${args[i]}');
    }
  }
  request['text'] = await utf8.decoder.bind(stdin).join();
  final result = await client.call('Highlight', [jsonEncode(request)]);
  if (ansi) {
    stdout.write(_ansi(result));
  } else {
    stdout.writeln(jsonEncode(result));
  }
}

Future<void> main(List<String> arguments) async {
  if (arguments.isEmpty || arguments.singleOrNull == '--help') {
    stdout.write(usage);
    return;
  }
  final client = SettingsClient();
  try {
    final command = arguments.first;
    final args = arguments.skip(1).toList();
    if (command == 'passkey-list' || command == 'passkey-delete') {
      final deleting = command == 'passkey-delete';
      if (args.length != (deleting ? 2 : 1)) {
        throw ArgumentError(
          'Expected a device ID and, for deletion, a credential ID.',
        );
      }
      if (stdin.hasTerminal) stderr.write('Security key PIN: ');
      final echo = stdin.hasTerminal ? stdin.echoMode : null;
      final String? pin;
      try {
        if (echo != null) stdin.echoMode = false;
        pin = stdin.readLineSync(encoding: utf8);
      } finally {
        if (echo != null) {
          stdin.echoMode = echo;
          stderr.writeln();
        }
      }
      if (pin == null) throw ArgumentError('A security key PIN is required.');
      stdout.writeln(
        jsonEncode(
          await client.passkeyCredentials(
            device: args.first,
            pin: pin,
            deleteCredential: deleting ? args.last : null,
          ),
        ),
      );
      return;
    }
    if (command == 'highlight') {
      await _highlight(client, args);
      return;
    }
    if (command == 'list') {
      if (args.isNotEmpty) throw ArgumentError('list takes no arguments');
      final controls = <dynamic>[];
      List<dynamic> apps = const [];
      String? cursor = '0';
      while (cursor != null) {
        final page = await client.call('List', [cursor]);
        controls.addAll(page['controls'] as List);
        apps = page['apps'] as List;
        cursor = page['next_cursor'] as String?;
      }
      stdout.writeln(
        jsonEncode({'api_version': 1, 'controls': controls, 'apps': apps}),
      );
      return;
    }
    if (command == 'watch') {
      if (args.length > 1 ||
          (args.isNotEmpty && !{'theme', 'all'}.contains(args.single))) {
        throw ArgumentError('watch accepts theme or all');
      }
      await for (final change in client.watch()) {
        if (args.singleOrNull == 'all' || change.topic == 'theme') {
          stdout.writeln(
            jsonEncode({'topic': change.topic, 'value': change.value}),
          );
        }
      }
      return;
    }
    if (command == 'install-appimage') {
      if (args.length != 1) {
        throw ArgumentError('install-appimage takes one path');
      }
      // Relative paths come from a shell; the service only accepts absolute ones.
      final path = File(args.single).absolute.path;
      stdout.writeln(
        jsonEncode(await client.call('Set', ['appimages.install', path])),
      );
      await client.call('Open', ['appimages']);
      return;
    }
    const methods = {
      'get': 'Get',
      'google-tasks': 'GoogleTasks',
      'google-calendar': 'GoogleCalendar',
      'manage': 'Manage',
      'set': 'Set',
      'replace': 'Replace',
      'theme-backup-preview': 'PreviewThemeBackup',
      'open-app': 'OpenApp',
      'list': 'List',
      'search': 'Search',
      'open': 'Open',
      'reload': 'Reload',
      'resolve': 'Resolve',
      'quit': 'Quit',
      'close': 'Close',
      'restart': 'Restart',
    };
    final method = methods[command];
    if (method == null) throw ArgumentError('Unknown command: $command');
    // Passwords stay out of the process list by arriving on stdin.
    final values = command == 'theme-backup-preview' && args.singleOrNull == '-'
        ? [await _readThemeBackupInput()]
        : {'google-tasks', 'google-calendar'}.contains(command) &&
              args.singleOrNull == '-'
        ? [(await utf8.decoder.bind(stdin).join()).trim()]
        : command == 'open' && args.isEmpty
        ? ['home']
        : command == 'open-app' && args.length == 1
        ? [args[0], '']
        : ((command == 'set' && args.length == 2) ||
                  (command == 'replace' && args.length == 3)) &&
              args[1] == '-'
        ? [
            args[0],
            command == 'set' && args[0] == themeBackupRestoreSettingId
                ? await _readThemeBackupInput()
                : (await utf8.decoder.bind(stdin).join()).trim(),
            ...args.skip(2),
          ]
        : args;
    stdout.writeln(jsonEncode(await client.call(method, values)));
  } catch (error) {
    stderr.writeln(
      jsonEncode({
        'error': {
          'code': error is DBusMethodResponseException
              ? error.errorName
              : error is ArgumentError
              ? 'InvalidArgument'
              : 'ConnectionFailed',
          'message': error.toString(),
        },
      }),
    );
    exitCode = error is ArgumentError ? 2 : 1;
  } finally {
    await client.close();
  }
}
