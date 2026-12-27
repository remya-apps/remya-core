// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for German (`de`).
class RemyaUiMessagesDe extends RemyaUiMessages {
  RemyaUiMessagesDe([String locale = 'de']) : super(locale);

  @override
  String get sans => 'Serifenlos';

  @override
  String get serif => 'Serifen';

  @override
  String get monospace => 'Dicktengleich';

  @override
  String get font => 'Schrift';

  @override
  String get searchFonts => 'Schriften suchen';

  @override
  String get noMatchingFonts => 'Keine passenden Schriften';

  @override
  String get systemFontsCouldNotBeLoaded =>
      'Systemschriften konnten nicht geladen werden';

  @override
  String get cancel => 'Abbrechen';

  @override
  String get noLatinLetters => 'Keine lateinischen Buchstaben';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Zeit- und Datumsformate konnten nicht gelesen werden: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Zeit- und Datumsformate konnten nicht gespeichert werden: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Ungültige Zeit- und Datumsformate: $message';
  }

  @override
  String get justNow => 'gerade eben';

  @override
  String minAgo({required int minutes}) {
    return 'vor $minutes Min.';
  }

  @override
  String hAgo({required int hours}) {
    return 'vor $hours Std.';
  }

  @override
  String get yesterday => 'gestern';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: 'vor $days Tagen',
      one: 'vor $days Tag',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'letzte Woche';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count Elemente',
      one: '1 Element',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ Elemente',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Leerer Ordner';

  @override
  String get place => 'Ort';

  @override
  String get folder => 'Ordner';

  @override
  String executable({required String mime}) {
    return '$mime (ausführbar)';
  }

  @override
  String get symbolicLink => 'Symbolische Verknüpfung';

  @override
  String get executableFile => 'Ausführbare Datei';

  @override
  String get file => 'Datei';

  @override
  String get type => 'Typ';

  @override
  String get size => 'Größe';

  @override
  String get modified => 'Geändert';

  @override
  String get hidden => 'Ausgeblendet';

  @override
  String get yes => 'Ja';

  @override
  String get loadingPreview => 'Vorschau wird geladen';

  @override
  String get empty => 'Leer';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count Zeilen',
      one: '1 Zeile',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Zeilen $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Zeile $number';
  }

  @override
  String get emptyFile => 'Leere Datei';

  @override
  String get image => 'Bild';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'Bildvorschau überschreitet das Limit von 4 MiB';

  @override
  String get imagePreviewUnavailable => 'Bildvorschau nicht verfügbar';

  @override
  String moreCount({required Object count}) {
    return '+$count weitere';
  }

  @override
  String get moreItems => 'Weitere Elemente…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count weitere Zeilen',
      one: '+1 weitere Zeile',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository =>
      'Das Repository konnte nicht geöffnet werden.';

  @override
  String get repository => 'Repository';

  @override
  String get thirdPartyLicenses => 'Lizenzen Dritter';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Lizenzen für Flutter und Abhängigkeiten ansehen';

  @override
  String get projectLicense => 'Projektlizenz';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Avatar konnte nicht ausgewählt werden: $error';
  }

  @override
  String get changeAvatar => 'Avatar ändern';

  @override
  String get sharedAcrossRemyaApps => 'Für alle Remy\'a-Apps gemeinsam.';

  @override
  String get savedAccountAvatar => 'Gespeicherter Konto-Avatar';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Gespeicherter Avatar konnte nicht gelesen werden: $error';
  }

  @override
  String get accountAvatar => 'Konto-Avatar';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Bild konnte nicht geladen werden: $error';
  }

  @override
  String get cropAvatar => 'Avatar zuschneiden';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Ziehen zum Verschieben. Zum Zoomen zusammenziehen, scrollen oder den Regler nutzen.';

  @override
  String get saveAvatar => 'Avatar speichern';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Die Code-Themen konnten nicht gelesen werden. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Dieses Thema konnte nicht verwendet werden. $error';
  }

  @override
  String get codeThemes => 'Code-Themen';

  @override
  String get lightCodeTheme => 'Helles Code-Thema';

  @override
  String get darkCodeTheme => 'Dunkles Code-Thema';

  @override
  String get custom => 'Benutzerdefiniert';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Nicht heruntergeladen. Code zeigt Material-Farben.';

  @override
  String get couldNotReadTheThemeFile =>
      'Die Themendatei konnte nicht gelesen werden.';

  @override
  String get download => 'Herunterladen';

  @override
  String get enterAnHttpsUrl => 'Eine https://-URL eingeben';

  @override
  String get themeUrl => 'Themen-URL';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Ein VS-Code-Thema (.json) oder TextMate-Thema (.tmTheme)';

  @override
  String get light => 'Hell';

  @override
  String get dark => 'Dunkel';

  @override
  String get timeAndDateFormats => 'Zeit- und Datumsformate';

  @override
  String get appliesToAllApps => 'Änderungen gelten für alle Remy\'a-Apps.';

  @override
  String get retry => 'Erneut versuchen';

  @override
  String get monday => 'Montag';

  @override
  String get sunday => 'Sonntag';

  @override
  String get saturday => 'Samstag';

  @override
  String regionalFormat({required Object value}) {
    return 'Regionales Format ($value)';
  }

  @override
  String get timeFormat => 'Zeitformat';

  @override
  String get n24Hour => '24 Stunden';

  @override
  String get n12Hour => '12 Stunden';

  @override
  String get firstDayOfWeek => 'Erster Wochentag';

  @override
  String get shortDate => 'Kurzes Datum';

  @override
  String patternOf({required Object label}) {
    return 'Muster für $label';
  }

  @override
  String preview({required String preview}) {
    return 'Vorschau: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Mustersyntax: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Lizenzen konnten nicht geladen werden.';

  @override
  String get noLicensesFound => 'Keine Lizenzen gefunden.';

  @override
  String get materialTheme => 'Material-Thema';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Das Material-Thema konnte nicht gelesen werden. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Das Material-Thema konnte nicht gespeichert werden. $error';
  }

  @override
  String get accentColor => 'Akzentfarbe';

  @override
  String get shades => 'Farbtöne';

  @override
  String get colors => 'Farben';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Der Hintergrund konnte nicht abgetastet werden. Die letzte Farbe bleibt. $error';
  }

  @override
  String get themeMode => 'Themenmodus';

  @override
  String get accentColorSource => 'Quelle der Akzentfarbe';

  @override
  String get fromBackground => 'Vom Hintergrund';

  @override
  String get chooseColor => 'Farbe wählen';

  @override
  String get materialStyleVariant => 'Material-Stilvariante';

  @override
  String get tonalSpot => 'Tonpunkt';

  @override
  String get fidelity => 'Farbtreue';

  @override
  String get monochrome => 'Monochrom';

  @override
  String get neutral => 'Neutral';

  @override
  String get vibrant => 'Lebhaft';

  @override
  String get expressive => 'Ausdrucksstark';

  @override
  String get content => 'Inhalt';

  @override
  String get rainbow => 'Regenbogen';

  @override
  String get fruitSalad => 'Obstsalat';

  @override
  String get contrast => 'Kontrast';

  @override
  String get standard => 'Standard';

  @override
  String get medium => 'Mittel';

  @override
  String get high => 'Hoch';

  @override
  String get loading => 'Wird geladen';

  @override
  String get connections => 'Verbindungen';

  @override
  String get personalization => 'Personalisierung';

  @override
  String get deviceSystem => 'Gerät und System';

  @override
  String get accountsPrivacy => 'Konten und Datenschutz';

  @override
  String get languageAccessibility => 'Sprache und Barrierefreiheit';

  @override
  String get findASetting => 'Einstellung suchen';

  @override
  String get clearSearch => 'Suche leeren';

  @override
  String get back => 'Zurück';

  @override
  String get decrease => 'Verringern';

  @override
  String get increase => 'Erhöhen';

  @override
  String get advanced => 'Erweitert';

  @override
  String get close => 'Schließen';

  @override
  String get displayFonts => 'Display-Schriften';

  @override
  String get monospaceFonts => 'Dicktengleiche Schriften';

  @override
  String get emojiFonts => 'Emoji-Schriften';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Die Schriften konnten nicht gelesen werden. $error';
  }

  @override
  String get fonts => 'Schriften';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Die Schriften konnten nicht gespeichert werden. $error';
  }

  @override
  String get addFont => 'Schrift hinzufügen';

  @override
  String get reset => 'Zurücksetzen';

  @override
  String get done => 'Fertig';

  @override
  String get notInstalled => 'Nicht installiert';

  @override
  String get moveUp => 'Nach oben';

  @override
  String get remove => 'Entfernen';

  @override
  String get settingsServiceError => 'Fehler des Einstellungsdienstes';

  @override
  String get language => 'Sprache';

  @override
  String get systemLanguage => 'Systemsprache';

  @override
  String languageError({required String error}) {
    return 'Die Sprache konnte nicht geändert werden: $error';
  }

  @override
  String get images => 'Bilder';
}
