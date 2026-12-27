// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class RemyaUiMessagesEn extends RemyaUiMessages {
  RemyaUiMessagesEn([String locale = 'en']) : super(locale);

  @override
  String get sans => 'Sans';

  @override
  String get serif => 'Serif';

  @override
  String get monospace => 'Monospace';

  @override
  String get font => 'Font';

  @override
  String get searchFonts => 'Search fonts';

  @override
  String get noMatchingFonts => 'No matching fonts';

  @override
  String get systemFontsCouldNotBeLoaded => 'System fonts could not be loaded';

  @override
  String get cancel => 'Cancel';

  @override
  String get noLatinLetters => 'No Latin letters';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Could not read time and date formats: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Could not save time and date formats: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Invalid time and date formats: $message';
  }

  @override
  String get justNow => 'just now';

  @override
  String minAgo({required int minutes}) {
    return '$minutes min ago';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours h ago';
  }

  @override
  String get yesterday => 'yesterday';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days days ago',
      one: '$days day ago',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'last week';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count items',
      one: '1 item',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ items',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Empty folder';

  @override
  String get place => 'Place';

  @override
  String get folder => 'Folder';

  @override
  String executable({required String mime}) {
    return '$mime (executable)';
  }

  @override
  String get symbolicLink => 'Symbolic link';

  @override
  String get executableFile => 'Executable file';

  @override
  String get file => 'File';

  @override
  String get type => 'Type';

  @override
  String get size => 'Size';

  @override
  String get modified => 'Modified';

  @override
  String get hidden => 'Hidden';

  @override
  String get yes => 'Yes';

  @override
  String get loadingPreview => 'Loading preview';

  @override
  String get empty => 'Empty';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count lines',
      one: '1 line',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Lines $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Line $number';
  }

  @override
  String get emptyFile => 'Empty file';

  @override
  String get image => 'Image';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'Image preview exceeds 4 MiB limit';

  @override
  String get imagePreviewUnavailable => 'Image preview unavailable';

  @override
  String moreCount({required Object count}) {
    return '+$count more';
  }

  @override
  String get moreItems => 'More items…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count more lines',
      one: '+1 more line',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Unable to open the repository.';

  @override
  String get repository => 'Repository';

  @override
  String get thirdPartyLicenses => 'Third-party licenses';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'View licenses for Flutter and dependencies';

  @override
  String get projectLicense => 'Project license';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Unable to select avatar: $error';
  }

  @override
  String get changeAvatar => 'Change avatar';

  @override
  String get sharedAcrossRemyaApps => 'Shared across Remy\'a apps.';

  @override
  String get savedAccountAvatar => 'Saved account avatar';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Unable to read saved avatar: $error';
  }

  @override
  String get accountAvatar => 'Account avatar';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Unable to load image: $error';
  }

  @override
  String get cropAvatar => 'Crop avatar';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Drag to reposition. Pinch, scroll or use the slider to zoom.';

  @override
  String get saveAvatar => 'Save avatar';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Could not read the code themes. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Could not use this theme. $error';
  }

  @override
  String get codeThemes => 'Code themes';

  @override
  String get lightCodeTheme => 'Light code theme';

  @override
  String get darkCodeTheme => 'Dark code theme';

  @override
  String get custom => 'Custom';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Not downloaded. Code shows Material colors.';

  @override
  String get couldNotReadTheThemeFile => 'Could not read the theme file.';

  @override
  String get download => 'Download';

  @override
  String get enterAnHttpsUrl => 'Enter an https:// URL';

  @override
  String get themeUrl => 'Theme URL';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'A VS Code theme (.json) or TextMate theme (.tmTheme)';

  @override
  String get light => 'Light';

  @override
  String get dark => 'Dark';

  @override
  String get timeAndDateFormats => 'Time and date formats';

  @override
  String get appliesToAllApps => 'Changes apply to all Remy\'a apps.';

  @override
  String get retry => 'Retry';

  @override
  String get monday => 'Monday';

  @override
  String get sunday => 'Sunday';

  @override
  String get saturday => 'Saturday';

  @override
  String regionalFormat({required Object value}) {
    return 'Regional format ($value)';
  }

  @override
  String get timeFormat => 'Time format';

  @override
  String get n24Hour => '24-hour';

  @override
  String get n12Hour => '12-hour';

  @override
  String get firstDayOfWeek => 'First day of week';

  @override
  String get shortDate => 'Short date';

  @override
  String patternOf({required Object label}) {
    return '$label pattern';
  }

  @override
  String preview({required String preview}) {
    return 'Preview: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Pattern syntax: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Unable to load licenses.';

  @override
  String get noLicensesFound => 'No licenses found.';

  @override
  String get materialTheme => 'Material theme';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Could not read the Material theme. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Could not save the Material theme. $error';
  }

  @override
  String get accentColor => 'Accent color';

  @override
  String get shades => 'Shades';

  @override
  String get colors => 'Colors';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Could not sample the background. The last color is kept. $error';
  }

  @override
  String get themeMode => 'Theme mode';

  @override
  String get accentColorSource => 'Accent color source';

  @override
  String get fromBackground => 'From background';

  @override
  String get chooseColor => 'Choose color';

  @override
  String get materialStyleVariant => 'Material style variant';

  @override
  String get tonalSpot => 'Tonal spot';

  @override
  String get fidelity => 'Fidelity';

  @override
  String get monochrome => 'Monochrome';

  @override
  String get neutral => 'Neutral';

  @override
  String get vibrant => 'Vibrant';

  @override
  String get expressive => 'Expressive';

  @override
  String get content => 'Content';

  @override
  String get rainbow => 'Rainbow';

  @override
  String get fruitSalad => 'Fruit salad';

  @override
  String get contrast => 'Contrast';

  @override
  String get standard => 'Standard';

  @override
  String get medium => 'Medium';

  @override
  String get high => 'High';

  @override
  String get loading => 'Loading';

  @override
  String get connections => 'Connections';

  @override
  String get personalization => 'Personalization';

  @override
  String get deviceSystem => 'Device & system';

  @override
  String get accountsPrivacy => 'Accounts & privacy';

  @override
  String get languageAccessibility => 'Language & accessibility';

  @override
  String get findASetting => 'Find a setting';

  @override
  String get clearSearch => 'Clear search';

  @override
  String get back => 'Back';

  @override
  String get decrease => 'Decrease';

  @override
  String get increase => 'Increase';

  @override
  String get advanced => 'Advanced';

  @override
  String get close => 'Close';

  @override
  String get displayFonts => 'Display fonts';

  @override
  String get monospaceFonts => 'Monospace fonts';

  @override
  String get emojiFonts => 'Emoji fonts';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Could not read the fonts. $error';
  }

  @override
  String get fonts => 'Fonts';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Could not save the fonts. $error';
  }

  @override
  String get addFont => 'Add font';

  @override
  String get reset => 'Reset';

  @override
  String get done => 'Done';

  @override
  String get notInstalled => 'Not installed';

  @override
  String get moveUp => 'Move up';

  @override
  String get remove => 'Remove';

  @override
  String get settingsServiceError => 'Settings service error';

  @override
  String get language => 'Language';

  @override
  String get systemLanguage => 'System language';

  @override
  String languageError({required String error}) {
    return 'Could not change the language: $error';
  }

  @override
  String get images => 'Images';
}
