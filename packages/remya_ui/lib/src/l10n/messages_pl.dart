// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Polish (`pl`).
class RemyaUiMessagesPl extends RemyaUiMessages {
  RemyaUiMessagesPl([String locale = 'pl']) : super(locale);

  @override
  String get sans => 'Bezszeryfowa';

  @override
  String get serif => 'Szeryfowa';

  @override
  String get monospace => 'O stałej szerokości';

  @override
  String get font => 'Czcionka';

  @override
  String get searchFonts => 'Szukaj czcionek';

  @override
  String get noMatchingFonts => 'Brak pasujących czcionek';

  @override
  String get systemFontsCouldNotBeLoaded =>
      'Nie można wczytać czcionek systemowych';

  @override
  String get cancel => 'Anuluj';

  @override
  String get noLatinLetters => 'Brak liter łacińskich';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Nie można odczytać formatów godziny i daty: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Nie można zapisać formatów godziny i daty: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Nieprawidłowe formaty godziny i daty: $message';
  }

  @override
  String get justNow => 'przed chwilą';

  @override
  String minAgo({required int minutes}) {
    return '$minutes min temu';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours godz. temu';
  }

  @override
  String get yesterday => 'wczoraj';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days dnia temu',
      many: '$days dni temu',
      few: '$days dni temu',
      one: '$days dzień temu',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'w zeszłym tygodniu';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count elementu',
      many: '$count elementów',
      few: '$count elementy',
      one: '1 element',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ elementu',
      many: '$count+ elementów',
      few: '$count+ elementy',
      one: '$count+ element',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Pusty katalog';

  @override
  String get place => 'Miejsce';

  @override
  String get folder => 'Katalog';

  @override
  String executable({required String mime}) {
    return '$mime (wykonywalny)';
  }

  @override
  String get symbolicLink => 'Dowiązanie symboliczne';

  @override
  String get executableFile => 'Plik wykonywalny';

  @override
  String get file => 'Plik';

  @override
  String get type => 'Typ';

  @override
  String get size => 'Rozmiar';

  @override
  String get modified => 'Zmodyfikowano';

  @override
  String get hidden => 'Ukryte';

  @override
  String get yes => 'Tak';

  @override
  String get loadingPreview => 'Wczytywanie podglądu';

  @override
  String get empty => 'Puste';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count linii',
      many: '$count linii',
      few: '$count linie',
      one: '1 linia',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Linie $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Linia $number';
  }

  @override
  String get emptyFile => 'Pusty plik';

  @override
  String get image => 'Obraz';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'Podgląd obrazu przekracza limit 4 MiB';

  @override
  String get imagePreviewUnavailable => 'Podgląd obrazu niedostępny';

  @override
  String moreCount({required Object count}) {
    return '+$count więcej';
  }

  @override
  String get moreItems => 'Więcej elementów…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count linii więcej',
      many: '+$count linii więcej',
      few: '+$count linie więcej',
      one: '+1 linia więcej',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Nie można otworzyć repozytorium.';

  @override
  String get repository => 'Repozytorium';

  @override
  String get thirdPartyLicenses => 'Licencje stron trzecich';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Pokaż licencje Flutter i zależności';

  @override
  String get projectLicense => 'Licencja projektu';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Nie można wybrać awatara: $error';
  }

  @override
  String get changeAvatar => 'Zmień awatar';

  @override
  String get sharedAcrossRemyaApps => 'Wspólne dla aplikacji Remy\'a.';

  @override
  String get savedAccountAvatar => 'Zapisany awatar konta';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Nie można odczytać zapisanego awatara: $error';
  }

  @override
  String get accountAvatar => 'Awatar konta';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Nie można wczytać obrazu: $error';
  }

  @override
  String get cropAvatar => 'Przytnij awatar';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Przeciągnij, aby przesunąć. Uszczypnij, przewiń albo użyj suwaka, aby zmienić powiększenie.';

  @override
  String get saveAvatar => 'Zapisz awatar';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Nie można odczytać motywów kodu. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Nie można użyć tego motywu. $error';
  }

  @override
  String get codeThemes => 'Motywy kodu';

  @override
  String get lightCodeTheme => 'Jasny motyw kodu';

  @override
  String get darkCodeTheme => 'Ciemny motyw kodu';

  @override
  String get custom => 'Własny';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Nie pobrano. Kod używa kolorów Material.';

  @override
  String get couldNotReadTheThemeFile => 'Nie można odczytać pliku motywu.';

  @override
  String get download => 'Pobierz';

  @override
  String get enterAnHttpsUrl => 'Wpisz adres URL https://';

  @override
  String get themeUrl => 'Adres URL motywu';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Motyw VS Code (.json) lub motyw TextMate (.tmTheme)';

  @override
  String get light => 'Jasny';

  @override
  String get dark => 'Ciemny';

  @override
  String get timeAndDateFormats => 'Formaty godziny i daty';

  @override
  String get appliesToAllApps => 'Zmiany dotyczą wszystkich aplikacji Remy\'a.';

  @override
  String get retry => 'Ponów';

  @override
  String get monday => 'Poniedziałek';

  @override
  String get sunday => 'Niedziela';

  @override
  String get saturday => 'Sobota';

  @override
  String regionalFormat({required Object value}) {
    return 'Format regionalny ($value)';
  }

  @override
  String get timeFormat => 'Format godziny';

  @override
  String get n24Hour => '24-godzinny';

  @override
  String get n12Hour => '12-godzinny';

  @override
  String get firstDayOfWeek => 'Pierwszy dzień tygodnia';

  @override
  String get shortDate => 'Krótka data';

  @override
  String patternOf({required Object label}) {
    return '$label — wzorzec';
  }

  @override
  String preview({required String preview}) {
    return 'Podgląd: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Składnia wzorca: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Nie można wczytać licencji.';

  @override
  String get noLicensesFound => 'Nie znaleziono licencji.';

  @override
  String get materialTheme => 'Motyw Material';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Nie można odczytać motywu Material. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Nie można zapisać motywu Material. $error';
  }

  @override
  String get accentColor => 'Kolor akcentu';

  @override
  String get shades => 'Odcienie';

  @override
  String get colors => 'Kolory';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Nie można pobrać próbki tła. Zachowano ostatni kolor. $error';
  }

  @override
  String get themeMode => 'Tryb motywu';

  @override
  String get accentColorSource => 'Źródło koloru akcentu';

  @override
  String get fromBackground => 'Z tła';

  @override
  String get chooseColor => 'Wybierz kolor';

  @override
  String get materialStyleVariant => 'Wariant stylu Material';

  @override
  String get tonalSpot => 'Plama tonalna';

  @override
  String get fidelity => 'Wierność';

  @override
  String get monochrome => 'Monochromatyczny';

  @override
  String get neutral => 'Neutralny';

  @override
  String get vibrant => 'Żywy';

  @override
  String get expressive => 'Ekspresyjny';

  @override
  String get content => 'Treść';

  @override
  String get rainbow => 'Tęcza';

  @override
  String get fruitSalad => 'Sałatka owocowa';

  @override
  String get contrast => 'Kontrast';

  @override
  String get standard => 'Standardowy';

  @override
  String get medium => 'Średni';

  @override
  String get high => 'Wysoki';

  @override
  String get loading => 'Wczytywanie';

  @override
  String get connections => 'Połączenia';

  @override
  String get personalization => 'Personalizacja';

  @override
  String get deviceSystem => 'Urządzenie i system';

  @override
  String get accountsPrivacy => 'Konta i prywatność';

  @override
  String get languageAccessibility => 'Język i ułatwienia dostępu';

  @override
  String get findASetting => 'Znajdź ustawienie';

  @override
  String get clearSearch => 'Wyczyść wyszukiwanie';

  @override
  String get back => 'Wstecz';

  @override
  String get decrease => 'Zmniejsz';

  @override
  String get increase => 'Zwiększ';

  @override
  String get advanced => 'Zaawansowane';

  @override
  String get close => 'Zamknij';

  @override
  String get displayFonts => 'Czcionki nagłówków';

  @override
  String get monospaceFonts => 'Czcionki o stałej szerokości';

  @override
  String get emojiFonts => 'Czcionki emoji';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Nie można odczytać czcionek. $error';
  }

  @override
  String get fonts => 'Czcionki';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Nie można zapisać czcionek. $error';
  }

  @override
  String get addFont => 'Dodaj czcionkę';

  @override
  String get reset => 'Przywróć';

  @override
  String get done => 'Gotowe';

  @override
  String get notInstalled => 'Nie zainstalowano';

  @override
  String get moveUp => 'Przesuń w górę';

  @override
  String get remove => 'Usuń';

  @override
  String get settingsServiceError => 'Błąd usługi ustawień';

  @override
  String get language => 'Język';

  @override
  String get systemLanguage => 'Język systemu';

  @override
  String languageError({required String error}) {
    return 'Nie można zmienić języka: $error';
  }

  @override
  String get images => 'Obrazy';
}
