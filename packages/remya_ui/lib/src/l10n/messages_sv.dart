// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Swedish (`sv`).
class RemyaUiMessagesSv extends RemyaUiMessages {
  RemyaUiMessagesSv([String locale = 'sv']) : super(locale);

  @override
  String get sans => 'Sans-serif';

  @override
  String get serif => 'Antikva';

  @override
  String get monospace => 'Fast bredd';

  @override
  String get font => 'Typsnitt';

  @override
  String get searchFonts => 'Sök typsnitt';

  @override
  String get noMatchingFonts => 'Inga matchande typsnitt';

  @override
  String get systemFontsCouldNotBeLoaded =>
      'Systemtypsnitt kunde inte läsas in';

  @override
  String get cancel => 'Avbryt';

  @override
  String get noLatinLetters => 'Inga latinska bokstäver';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Kunde inte läsa tids- och datumformat: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Kunde inte spara tids- och datumformat: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Ogiltiga tids- och datumformat: $message';
  }

  @override
  String get justNow => 'alldeles nyss';

  @override
  String minAgo({required int minutes}) {
    return '$minutes min sedan';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours tim sedan';
  }

  @override
  String get yesterday => 'i går';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days dagar sedan',
      one: '$days dag sedan',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'förra veckan';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count objekt',
      one: '1 objekt',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ objekt',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Tom mapp';

  @override
  String get place => 'Plats';

  @override
  String get folder => 'Mapp';

  @override
  String executable({required String mime}) {
    return '$mime (körbar)';
  }

  @override
  String get symbolicLink => 'Symbolisk länk';

  @override
  String get executableFile => 'Körbar fil';

  @override
  String get file => 'Fil';

  @override
  String get type => 'Typ';

  @override
  String get size => 'Storlek';

  @override
  String get modified => 'Ändrad';

  @override
  String get hidden => 'Dold';

  @override
  String get yes => 'Ja';

  @override
  String get loadingPreview => 'Läser in förhandsvisning';

  @override
  String get empty => 'Tom';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count rader',
      one: '1 rad',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Rader $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Rad $number';
  }

  @override
  String get emptyFile => 'Tom fil';

  @override
  String get image => 'Bild';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'Bildförhandsvisningen överskrider gränsen på 4 MiB';

  @override
  String get imagePreviewUnavailable => 'Bildförhandsvisning otillgänglig';

  @override
  String moreCount({required Object count}) {
    return '+$count till';
  }

  @override
  String get moreItems => 'Fler objekt…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count rader till',
      one: '+1 rad till',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Kunde inte öppna arkivet.';

  @override
  String get repository => 'Arkiv';

  @override
  String get thirdPartyLicenses => 'Tredjepartslicenser';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Visa licenser för Flutter och beroenden';

  @override
  String get projectLicense => 'Projektlicens';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Kunde inte välja avatar: $error';
  }

  @override
  String get changeAvatar => 'Byt avatar';

  @override
  String get sharedAcrossRemyaApps => 'Delas mellan Remy\'a-appar.';

  @override
  String get savedAccountAvatar => 'Sparad kontoavatar';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Kunde inte läsa sparad avatar: $error';
  }

  @override
  String get accountAvatar => 'Kontoavatar';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Kunde inte läsa in bilden: $error';
  }

  @override
  String get cropAvatar => 'Beskär avatar';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Dra för att flytta. Nyp, rulla eller använd skjutreglaget för att zooma.';

  @override
  String get saveAvatar => 'Spara avatar';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Kunde inte läsa kodtemana. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Kunde inte använda det här temat. $error';
  }

  @override
  String get codeThemes => 'Kodteman';

  @override
  String get lightCodeTheme => 'Ljust kodtema';

  @override
  String get darkCodeTheme => 'Mörkt kodtema';

  @override
  String get custom => 'Anpassat';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Inte hämtat. Koden visar Material-färger.';

  @override
  String get couldNotReadTheThemeFile => 'Kunde inte läsa temafilen.';

  @override
  String get download => 'Hämta';

  @override
  String get enterAnHttpsUrl => 'Ange en https://-URL';

  @override
  String get themeUrl => 'Tema-URL';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Ett VS Code-tema (.json) eller TextMate-tema (.tmTheme)';

  @override
  String get light => 'Ljust';

  @override
  String get dark => 'Mörkt';

  @override
  String get timeAndDateFormats => 'Tids- och datumformat';

  @override
  String get appliesToAllApps => 'Ändringarna gäller alla Remy\'a-appar.';

  @override
  String get retry => 'Försök igen';

  @override
  String get monday => 'Måndag';

  @override
  String get sunday => 'Söndag';

  @override
  String get saturday => 'Lördag';

  @override
  String regionalFormat({required Object value}) {
    return 'Regionalt format ($value)';
  }

  @override
  String get timeFormat => 'Tidsformat';

  @override
  String get n24Hour => '24-timmars';

  @override
  String get n12Hour => '12-timmars';

  @override
  String get firstDayOfWeek => 'Veckans första dag';

  @override
  String get shortDate => 'Kort datum';

  @override
  String patternOf({required Object label}) {
    return '$label-mönster';
  }

  @override
  String preview({required String preview}) {
    return 'Förhandsvisning: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Mönstersyntax: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Kunde inte läsa in licenser.';

  @override
  String get noLicensesFound => 'Inga licenser hittades.';

  @override
  String get materialTheme => 'Material-tema';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Kunde inte läsa Material-temat. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Kunde inte spara Material-temat. $error';
  }

  @override
  String get accentColor => 'Accentfärg';

  @override
  String get shades => 'Nyanser';

  @override
  String get colors => 'Färger';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Kunde inte sampla bakgrunden. Den senaste färgen behålls. $error';
  }

  @override
  String get themeMode => 'Temaläge';

  @override
  String get accentColorSource => 'Källa för accentfärg';

  @override
  String get fromBackground => 'Från bakgrund';

  @override
  String get chooseColor => 'Välj färg';

  @override
  String get materialStyleVariant => 'Material-stilvariant';

  @override
  String get tonalSpot => 'Tonal punkt';

  @override
  String get fidelity => 'Trogenhet';

  @override
  String get monochrome => 'Monokrom';

  @override
  String get neutral => 'Neutral';

  @override
  String get vibrant => 'Livfull';

  @override
  String get expressive => 'Uttrycksfull';

  @override
  String get content => 'Innehåll';

  @override
  String get rainbow => 'Regnbåge';

  @override
  String get fruitSalad => 'Fruktsallad';

  @override
  String get contrast => 'Kontrast';

  @override
  String get standard => 'Standard';

  @override
  String get medium => 'Medel';

  @override
  String get high => 'Hög';

  @override
  String get loading => 'Läser in';

  @override
  String get connections => 'Anslutningar';

  @override
  String get personalization => 'Anpassning';

  @override
  String get deviceSystem => 'Enhet och system';

  @override
  String get accountsPrivacy => 'Konton och integritet';

  @override
  String get languageAccessibility => 'Språk och tillgänglighet';

  @override
  String get findASetting => 'Hitta en inställning';

  @override
  String get clearSearch => 'Rensa sökning';

  @override
  String get back => 'Bakåt';

  @override
  String get decrease => 'Minska';

  @override
  String get increase => 'Öka';

  @override
  String get advanced => 'Avancerat';

  @override
  String get close => 'Stäng';

  @override
  String get displayFonts => 'Visningstypsnitt';

  @override
  String get monospaceFonts => 'Typsnitt med fast bredd';

  @override
  String get emojiFonts => 'Emojitypsnitt';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Kunde inte läsa typsnitten. $error';
  }

  @override
  String get fonts => 'Typsnitt';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Kunde inte spara typsnitten. $error';
  }

  @override
  String get addFont => 'Lägg till typsnitt';

  @override
  String get reset => 'Återställ';

  @override
  String get done => 'Klar';

  @override
  String get notInstalled => 'Inte installerat';

  @override
  String get moveUp => 'Flytta upp';

  @override
  String get remove => 'Ta bort';

  @override
  String get settingsServiceError => 'Fel i inställningstjänsten';

  @override
  String get language => 'Språk';

  @override
  String get systemLanguage => 'Systemspråk';

  @override
  String languageError({required String error}) {
    return 'Kunde inte byta språk: $error';
  }

  @override
  String get images => 'Bilder';
}
