// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Dutch Flemish (`nl`).
class RemyaUiMessagesNl extends RemyaUiMessages {
  RemyaUiMessagesNl([String locale = 'nl']) : super(locale);

  @override
  String get sans => 'Schreefloos';

  @override
  String get serif => 'Schreef';

  @override
  String get monospace => 'Monospace';

  @override
  String get font => 'Lettertype';

  @override
  String get searchFonts => 'Lettertypen zoeken';

  @override
  String get noMatchingFonts => 'Geen overeenkomende lettertypen';

  @override
  String get systemFontsCouldNotBeLoaded =>
      'Systeemlettertypen konden niet worden geladen';

  @override
  String get cancel => 'Annuleren';

  @override
  String get noLatinLetters => 'Geen Latijnse letters';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Kan tijd- en datumnotaties niet lezen: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Kan tijd- en datumnotaties niet opslaan: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Ongeldige tijd- en datumnotaties: $message';
  }

  @override
  String get justNow => 'zojuist';

  @override
  String minAgo({required int minutes}) {
    return '$minutes min geleden';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours u geleden';
  }

  @override
  String get yesterday => 'gisteren';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days dagen geleden',
      one: '$days dag geleden',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'vorige week';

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
  String get emptyFolder => 'Lege map';

  @override
  String get place => 'Plaats';

  @override
  String get folder => 'Map';

  @override
  String executable({required String mime}) {
    return '$mime (uitvoerbaar)';
  }

  @override
  String get symbolicLink => 'Symbolische koppeling';

  @override
  String get executableFile => 'Uitvoerbaar bestand';

  @override
  String get file => 'Bestand';

  @override
  String get type => 'Type';

  @override
  String get size => 'Grootte';

  @override
  String get modified => 'Gewijzigd';

  @override
  String get hidden => 'Verborgen';

  @override
  String get yes => 'Ja';

  @override
  String get loadingPreview => 'Voorbeeld laden';

  @override
  String get empty => 'Leeg';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count regels',
      one: '1 regel',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Regels $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Regel $number';
  }

  @override
  String get emptyFile => 'Leeg bestand';

  @override
  String get image => 'Afbeelding';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'Afbeeldingsvoorbeeld overschrijdt de limiet van 4 MiB';

  @override
  String get imagePreviewUnavailable => 'Afbeeldingsvoorbeeld niet beschikbaar';

  @override
  String moreCount({required Object count}) {
    return '+$count meer';
  }

  @override
  String get moreItems => 'Meer items…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count regels meer',
      one: '+1 regel meer',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Kan de opslagplaats niet openen.';

  @override
  String get repository => 'Opslagplaats';

  @override
  String get thirdPartyLicenses => 'Licenties van derden';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Licenties van Flutter en afhankelijkheden bekijken';

  @override
  String get projectLicense => 'Projectlicentie';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Kan avatar niet kiezen: $error';
  }

  @override
  String get changeAvatar => 'Avatar wijzigen';

  @override
  String get sharedAcrossRemyaApps => 'Gedeeld door Remy\'a-apps.';

  @override
  String get savedAccountAvatar => 'Opgeslagen accountavatar';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Kan opgeslagen avatar niet lezen: $error';
  }

  @override
  String get accountAvatar => 'Accountavatar';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Kan afbeelding niet laden: $error';
  }

  @override
  String get cropAvatar => 'Avatar bijsnijden';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Sleep om te verplaatsen. Knijp, scroll of gebruik de schuifregelaar om te zoomen.';

  @override
  String get saveAvatar => 'Avatar opslaan';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Kan de codethema\'s niet lezen. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Kan dit thema niet gebruiken. $error';
  }

  @override
  String get codeThemes => 'Codethema\'s';

  @override
  String get lightCodeTheme => 'Licht codethema';

  @override
  String get darkCodeTheme => 'Donker codethema';

  @override
  String get custom => 'Aangepast';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Niet gedownload. Code toont Material-kleuren.';

  @override
  String get couldNotReadTheThemeFile => 'Kan het themabestand niet lezen.';

  @override
  String get download => 'Downloaden';

  @override
  String get enterAnHttpsUrl => 'Voer een https://-URL in';

  @override
  String get themeUrl => 'Thema-URL';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Een VS Code-thema (.json) of TextMate-thema (.tmTheme)';

  @override
  String get light => 'Licht';

  @override
  String get dark => 'Donker';

  @override
  String get timeAndDateFormats => 'Tijd- en datumnotaties';

  @override
  String get appliesToAllApps => 'Wijzigingen gelden voor alle Remy\'a-apps.';

  @override
  String get retry => 'Opnieuw proberen';

  @override
  String get monday => 'Maandag';

  @override
  String get sunday => 'Zondag';

  @override
  String get saturday => 'Zaterdag';

  @override
  String regionalFormat({required Object value}) {
    return 'Regionale notatie ($value)';
  }

  @override
  String get timeFormat => 'Tijdnotatie';

  @override
  String get n24Hour => '24-uurs';

  @override
  String get n12Hour => '12-uurs';

  @override
  String get firstDayOfWeek => 'Eerste dag van de week';

  @override
  String get shortDate => 'Korte datum';

  @override
  String patternOf({required Object label}) {
    return 'Patroon voor $label';
  }

  @override
  String preview({required String preview}) {
    return 'Voorbeeld: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Patroonsyntaxis: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Kan licenties niet laden.';

  @override
  String get noLicensesFound => 'Geen licenties gevonden.';

  @override
  String get materialTheme => 'Material-thema';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Kan het Material-thema niet lezen. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Kan het Material-thema niet opslaan. $error';
  }

  @override
  String get accentColor => 'Accentkleur';

  @override
  String get shades => 'Tinten';

  @override
  String get colors => 'Kleuren';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Kan de achtergrond niet bemonsteren. De laatste kleur blijft behouden. $error';
  }

  @override
  String get themeMode => 'Themamodus';

  @override
  String get accentColorSource => 'Bron van accentkleur';

  @override
  String get fromBackground => 'Van achtergrond';

  @override
  String get chooseColor => 'Kleur kiezen';

  @override
  String get materialStyleVariant => 'Material-stijlvariant';

  @override
  String get tonalSpot => 'Tonale spot';

  @override
  String get fidelity => 'Getrouwheid';

  @override
  String get monochrome => 'Monochroom';

  @override
  String get neutral => 'Neutraal';

  @override
  String get vibrant => 'Levendig';

  @override
  String get expressive => 'Expressief';

  @override
  String get content => 'Inhoud';

  @override
  String get rainbow => 'Regenboog';

  @override
  String get fruitSalad => 'Fruitsalade';

  @override
  String get contrast => 'Contrast';

  @override
  String get standard => 'Standaard';

  @override
  String get medium => 'Gemiddeld';

  @override
  String get high => 'Hoog';

  @override
  String get loading => 'Laden';

  @override
  String get connections => 'Verbindingen';

  @override
  String get personalization => 'Uiterlijk';

  @override
  String get deviceSystem => 'Apparaat en systeem';

  @override
  String get accountsPrivacy => 'Accounts en privacy';

  @override
  String get languageAccessibility => 'Taal en toegankelijkheid';

  @override
  String get findASetting => 'Een instelling zoeken';

  @override
  String get clearSearch => 'Zoekopdracht wissen';

  @override
  String get back => 'Terug';

  @override
  String get decrease => 'Verlagen';

  @override
  String get increase => 'Verhogen';

  @override
  String get advanced => 'Geavanceerd';

  @override
  String get close => 'Sluiten';

  @override
  String get displayFonts => 'Weergavelettertypen';

  @override
  String get monospaceFonts => 'Monospacelettertypen';

  @override
  String get emojiFonts => 'Emoji-lettertypen';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Kan de lettertypen niet lezen. $error';
  }

  @override
  String get fonts => 'Lettertypen';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Kan de lettertypen niet opslaan. $error';
  }

  @override
  String get addFont => 'Lettertype toevoegen';

  @override
  String get reset => 'Opnieuw instellen';

  @override
  String get done => 'Gereed';

  @override
  String get notInstalled => 'Niet geïnstalleerd';

  @override
  String get moveUp => 'Omhoog verplaatsen';

  @override
  String get remove => 'Verwijderen';

  @override
  String get settingsServiceError => 'Fout in de instellingendienst';

  @override
  String get language => 'Taal';

  @override
  String get systemLanguage => 'Systeemtaal';

  @override
  String languageError({required String error}) {
    return 'Kan de taal niet wijzigen: $error';
  }

  @override
  String get images => 'Afbeeldingen';
}
