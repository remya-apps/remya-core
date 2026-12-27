// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Czech (`cs`).
class RemyaUiMessagesCs extends RemyaUiMessages {
  RemyaUiMessagesCs([String locale = 'cs']) : super(locale);

  @override
  String get sans => 'Bezpatkové';

  @override
  String get serif => 'Patkové';

  @override
  String get monospace => 'Neproporcionální';

  @override
  String get font => 'Písmo';

  @override
  String get searchFonts => 'Hledat písma';

  @override
  String get noMatchingFonts => 'Žádná odpovídající písma';

  @override
  String get systemFontsCouldNotBeLoaded =>
      'Systémová písma se nepodařilo načíst';

  @override
  String get cancel => 'Zrušit';

  @override
  String get noLatinLetters => 'Bez latinky';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Formáty času a data se nepodařilo načíst: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Formáty času a data se nepodařilo uložit: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Neplatné formáty času a data: $message';
  }

  @override
  String get justNow => 'právě teď';

  @override
  String minAgo({required int minutes}) {
    return 'před $minutes min';
  }

  @override
  String hAgo({required int hours}) {
    return 'před $hours h';
  }

  @override
  String get yesterday => 'včera';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: 'před $days dny',
      many: 'před $days dne',
      few: 'před $days dny',
      one: 'před $days dnem',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'minulý týden';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count položek',
      many: '$count položky',
      few: '$count položky',
      one: '1 položka',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ položek',
      many: '$count+ položky',
      few: '$count+ položky',
      one: '$count+ položka',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Prázdná složka';

  @override
  String get place => 'Místo';

  @override
  String get folder => 'Složka';

  @override
  String executable({required String mime}) {
    return '$mime (spustitelný)';
  }

  @override
  String get symbolicLink => 'Symbolický odkaz';

  @override
  String get executableFile => 'Spustitelný soubor';

  @override
  String get file => 'Soubor';

  @override
  String get type => 'Typ';

  @override
  String get size => 'Velikost';

  @override
  String get modified => 'Změněno';

  @override
  String get hidden => 'Skryté';

  @override
  String get yes => 'Ano';

  @override
  String get loadingPreview => 'Načítání náhledu';

  @override
  String get empty => 'Prázdné';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count řádků',
      many: '$count řádku',
      few: '$count řádky',
      one: '1 řádek',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Řádky $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Řádek $number';
  }

  @override
  String get emptyFile => 'Prázdný soubor';

  @override
  String get image => 'Obrázek';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'Náhled obrázku překračuje limit 4 MiB';

  @override
  String get imagePreviewUnavailable => 'Náhled obrázku není k dispozici';

  @override
  String moreCount({required Object count}) {
    return '+$count dalších';
  }

  @override
  String get moreItems => 'Další položky…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count dalších řádků',
      many: '+$count dalšího řádku',
      few: '+$count další řádky',
      one: '+1 další řádek',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Repozitář se nepodařilo otevřít.';

  @override
  String get repository => 'Repozitář';

  @override
  String get thirdPartyLicenses => 'Licence třetích stran';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Zobrazit licence Flutteru a závislostí';

  @override
  String get projectLicense => 'Licence projektu';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Avatar se nepodařilo vybrat: $error';
  }

  @override
  String get changeAvatar => 'Změnit avatar';

  @override
  String get sharedAcrossRemyaApps => 'Sdíleno mezi aplikacemi Remy\'a.';

  @override
  String get savedAccountAvatar => 'Uložený avatar účtu';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Uložený avatar se nepodařilo načíst: $error';
  }

  @override
  String get accountAvatar => 'Avatar účtu';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Obrázek se nepodařilo načíst: $error';
  }

  @override
  String get cropAvatar => 'Oříznout avatar';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Tažením posunete. Gestem, posouváním nebo posuvníkem přiblížíte.';

  @override
  String get saveAvatar => 'Uložit avatar';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Motivy kódu se nepodařilo načíst. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Tento motiv se nepodařilo použít. $error';
  }

  @override
  String get codeThemes => 'Motivy kódu';

  @override
  String get lightCodeTheme => 'Světlý motiv kódu';

  @override
  String get darkCodeTheme => 'Tmavý motiv kódu';

  @override
  String get custom => 'Vlastní';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Nestaženo. Kód zobrazuje barvy Material.';

  @override
  String get couldNotReadTheThemeFile => 'Soubor motivu se nepodařilo načíst.';

  @override
  String get download => 'Stáhnout';

  @override
  String get enterAnHttpsUrl => 'Zadejte adresu https://';

  @override
  String get themeUrl => 'URL motivu';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Motiv VS Code (.json) nebo motiv TextMate (.tmTheme)';

  @override
  String get light => 'Světlý';

  @override
  String get dark => 'Tmavý';

  @override
  String get timeAndDateFormats => 'Formáty času a data';

  @override
  String get appliesToAllApps => 'Změny platí pro všechny aplikace Remy\'a.';

  @override
  String get retry => 'Zkusit znovu';

  @override
  String get monday => 'Pondělí';

  @override
  String get sunday => 'Neděle';

  @override
  String get saturday => 'Sobota';

  @override
  String regionalFormat({required Object value}) {
    return 'Regionální formát ($value)';
  }

  @override
  String get timeFormat => 'Formát času';

  @override
  String get n24Hour => '24hodinový';

  @override
  String get n12Hour => '12hodinový';

  @override
  String get firstDayOfWeek => 'První den týdne';

  @override
  String get shortDate => 'Krátké datum';

  @override
  String patternOf({required Object label}) {
    return 'Vzor $label';
  }

  @override
  String preview({required String preview}) {
    return 'Náhled: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Syntaxe vzoru: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Licence se nepodařilo načíst.';

  @override
  String get noLicensesFound => 'Žádné licence.';

  @override
  String get materialTheme => 'Motiv Material';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Motiv Material se nepodařilo načíst. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Motiv Material se nepodařilo uložit. $error';
  }

  @override
  String get accentColor => 'Barva zvýraznění';

  @override
  String get shades => 'Odstíny';

  @override
  String get colors => 'Barvy';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Pozadí se nepodařilo navzorkovat. Ponechává se poslední barva. $error';
  }

  @override
  String get themeMode => 'Režim motivu';

  @override
  String get accentColorSource => 'Zdroj barvy zvýraznění';

  @override
  String get fromBackground => 'Z pozadí';

  @override
  String get chooseColor => 'Zvolit barvu';

  @override
  String get materialStyleVariant => 'Varianta stylu Material';

  @override
  String get tonalSpot => 'Tonální bod';

  @override
  String get fidelity => 'Věrnost';

  @override
  String get monochrome => 'Jednobarevné';

  @override
  String get neutral => 'Neutrální';

  @override
  String get vibrant => 'Syté';

  @override
  String get expressive => 'Výrazné';

  @override
  String get content => 'Obsah';

  @override
  String get rainbow => 'Duha';

  @override
  String get fruitSalad => 'Ovocný salát';

  @override
  String get contrast => 'Kontrast';

  @override
  String get standard => 'Standardní';

  @override
  String get medium => 'Střední';

  @override
  String get high => 'Vysoký';

  @override
  String get loading => 'Načítání';

  @override
  String get connections => 'Připojení';

  @override
  String get personalization => 'Přizpůsobení';

  @override
  String get deviceSystem => 'Zařízení a systém';

  @override
  String get accountsPrivacy => 'Účty a soukromí';

  @override
  String get languageAccessibility => 'Jazyk a přístupnost';

  @override
  String get findASetting => 'Najít nastavení';

  @override
  String get clearSearch => 'Vymazat hledání';

  @override
  String get back => 'Zpět';

  @override
  String get decrease => 'Snížit';

  @override
  String get increase => 'Zvýšit';

  @override
  String get advanced => 'Pokročilé';

  @override
  String get close => 'Zavřít';

  @override
  String get displayFonts => 'Zobrazovací písma';

  @override
  String get monospaceFonts => 'Neproporcionální písma';

  @override
  String get emojiFonts => 'Písma emoji';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Písma se nepodařilo načíst. $error';
  }

  @override
  String get fonts => 'Písma';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Písma se nepodařilo uložit. $error';
  }

  @override
  String get addFont => 'Přidat písmo';

  @override
  String get reset => 'Obnovit';

  @override
  String get done => 'Hotovo';

  @override
  String get notInstalled => 'Nenainstalováno';

  @override
  String get moveUp => 'Posunout nahoru';

  @override
  String get remove => 'Odebrat';

  @override
  String get settingsServiceError => 'Chyba služby nastavení';

  @override
  String get language => 'Jazyk';

  @override
  String get systemLanguage => 'Jazyk systému';

  @override
  String languageError({required String error}) {
    return 'Jazyk se nepodařilo změnit: $error';
  }

  @override
  String get images => 'Obrázky';
}
