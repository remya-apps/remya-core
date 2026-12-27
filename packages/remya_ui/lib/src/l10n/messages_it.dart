// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Italian (`it`).
class RemyaUiMessagesIt extends RemyaUiMessages {
  RemyaUiMessagesIt([String locale = 'it']) : super(locale);

  @override
  String get sans => 'Senza grazie';

  @override
  String get serif => 'Con grazie';

  @override
  String get monospace => 'A spaziatura fissa';

  @override
  String get font => 'Carattere';

  @override
  String get searchFonts => 'Cerca caratteri';

  @override
  String get noMatchingFonts => 'Nessun carattere corrispondente';

  @override
  String get systemFontsCouldNotBeLoaded =>
      'Impossibile caricare i caratteri di sistema';

  @override
  String get cancel => 'Annulla';

  @override
  String get noLatinLetters => 'Senza lettere latine';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Impossibile leggere i formati di data e ora: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Impossibile salvare i formati di data e ora: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Formati di data e ora non validi: $message';
  }

  @override
  String get justNow => 'adesso';

  @override
  String minAgo({required int minutes}) {
    return '$minutes min fa';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours h fa';
  }

  @override
  String get yesterday => 'ieri';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days giorni fa',
      one: '$days giorno fa',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'la settimana scorsa';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count elementi',
      one: '1 elemento',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ elementi',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Cartella vuota';

  @override
  String get place => 'Luogo';

  @override
  String get folder => 'Cartella';

  @override
  String executable({required String mime}) {
    return '$mime (eseguibile)';
  }

  @override
  String get symbolicLink => 'Collegamento simbolico';

  @override
  String get executableFile => 'File eseguibile';

  @override
  String get file => 'File';

  @override
  String get type => 'Tipo';

  @override
  String get size => 'Dimensione';

  @override
  String get modified => 'Modificato';

  @override
  String get hidden => 'Nascosto';

  @override
  String get yes => 'Sì';

  @override
  String get loadingPreview => 'Caricamento dell\'anteprima';

  @override
  String get empty => 'Vuoto';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count righe',
      one: '1 riga',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Righe $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Riga $number';
  }

  @override
  String get emptyFile => 'File vuoto';

  @override
  String get image => 'Immagine';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'L\'anteprima dell\'immagine supera il limite di 4 MiB';

  @override
  String get imagePreviewUnavailable =>
      'Anteprima dell\'immagine non disponibile';

  @override
  String moreCount({required Object count}) {
    return '+$count altri';
  }

  @override
  String get moreItems => 'Altri elementi…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count altre righe',
      one: '+1 altra riga',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Impossibile aprire il repository.';

  @override
  String get repository => 'Repository';

  @override
  String get thirdPartyLicenses => 'Licenze di terze parti';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Vedi le licenze di Flutter e delle dipendenze';

  @override
  String get projectLicense => 'Licenza del progetto';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Impossibile selezionare l\'avatar: $error';
  }

  @override
  String get changeAvatar => 'Cambia avatar';

  @override
  String get sharedAcrossRemyaApps => 'Condiviso fra le app di Remy\'a.';

  @override
  String get savedAccountAvatar => 'Avatar dell\'account salvato';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Impossibile leggere l\'avatar salvato: $error';
  }

  @override
  String get accountAvatar => 'Avatar dell\'account';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Impossibile caricare l\'immagine: $error';
  }

  @override
  String get cropAvatar => 'Ritaglia avatar';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Trascina per riposizionare. Pizzica, scorri o usa il cursore per lo zoom.';

  @override
  String get saveAvatar => 'Salva avatar';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Impossibile leggere i temi del codice. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Impossibile usare questo tema. $error';
  }

  @override
  String get codeThemes => 'Temi del codice';

  @override
  String get lightCodeTheme => 'Tema del codice chiaro';

  @override
  String get darkCodeTheme => 'Tema del codice scuro';

  @override
  String get custom => 'Personalizzato';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Non scaricato. Il codice mostra i colori Material.';

  @override
  String get couldNotReadTheThemeFile =>
      'Impossibile leggere il file del tema.';

  @override
  String get download => 'Scarica';

  @override
  String get enterAnHttpsUrl => 'Inserisci un URL https://';

  @override
  String get themeUrl => 'URL del tema';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Un tema di VS Code (.json) o un tema TextMate (.tmTheme)';

  @override
  String get light => 'Chiaro';

  @override
  String get dark => 'Scuro';

  @override
  String get timeAndDateFormats => 'Formati di data e ora';

  @override
  String get appliesToAllApps =>
      'Le modifiche si applicano a tutte le app di Remy\'a.';

  @override
  String get retry => 'Riprova';

  @override
  String get monday => 'Lunedì';

  @override
  String get sunday => 'Domenica';

  @override
  String get saturday => 'Sabato';

  @override
  String regionalFormat({required Object value}) {
    return 'Formato regionale ($value)';
  }

  @override
  String get timeFormat => 'Formato dell\'ora';

  @override
  String get n24Hour => '24 ore';

  @override
  String get n12Hour => '12 ore';

  @override
  String get firstDayOfWeek => 'Primo giorno della settimana';

  @override
  String get shortDate => 'Data breve';

  @override
  String patternOf({required Object label}) {
    return 'Schema di $label';
  }

  @override
  String preview({required String preview}) {
    return 'Anteprima: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 =>
      'Sintassi del modello: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Impossibile caricare le licenze.';

  @override
  String get noLicensesFound => 'Nessuna licenza trovata.';

  @override
  String get materialTheme => 'Tema Material';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Impossibile leggere il tema Material. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Impossibile salvare il tema Material. $error';
  }

  @override
  String get accentColor => 'Colore d\'accento';

  @override
  String get shades => 'Sfumature';

  @override
  String get colors => 'Colori';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Impossibile campionare lo sfondo. È stato tenuto l\'ultimo colore. $error';
  }

  @override
  String get themeMode => 'Modalità del tema';

  @override
  String get accentColorSource => 'Origine del colore d\'accento';

  @override
  String get fromBackground => 'Dallo sfondo';

  @override
  String get chooseColor => 'Scegli colore';

  @override
  String get materialStyleVariant => 'Variante di stile Material';

  @override
  String get tonalSpot => 'Punto tonale';

  @override
  String get fidelity => 'Fedeltà';

  @override
  String get monochrome => 'Monocromo';

  @override
  String get neutral => 'Neutro';

  @override
  String get vibrant => 'Vivace';

  @override
  String get expressive => 'Espressivo';

  @override
  String get content => 'Contenuto';

  @override
  String get rainbow => 'Arcobaleno';

  @override
  String get fruitSalad => 'Macedonia';

  @override
  String get contrast => 'Contrasto';

  @override
  String get standard => 'Standard';

  @override
  String get medium => 'Medio';

  @override
  String get high => 'Alto';

  @override
  String get loading => 'Caricamento';

  @override
  String get connections => 'Connessioni';

  @override
  String get personalization => 'Personalizzazione';

  @override
  String get deviceSystem => 'Dispositivo e sistema';

  @override
  String get accountsPrivacy => 'Account e privacy';

  @override
  String get languageAccessibility => 'Lingua e accessibilità';

  @override
  String get findASetting => 'Trova un\'impostazione';

  @override
  String get clearSearch => 'Cancella la ricerca';

  @override
  String get back => 'Indietro';

  @override
  String get decrease => 'Diminuisci';

  @override
  String get increase => 'Aumenta';

  @override
  String get advanced => 'Avanzate';

  @override
  String get close => 'Chiudi';

  @override
  String get displayFonts => 'Caratteri di visualizzazione';

  @override
  String get monospaceFonts => 'Caratteri a spaziatura fissa';

  @override
  String get emojiFonts => 'Caratteri emoji';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Impossibile leggere i caratteri. $error';
  }

  @override
  String get fonts => 'Caratteri';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Impossibile salvare i caratteri. $error';
  }

  @override
  String get addFont => 'Aggiungi carattere';

  @override
  String get reset => 'Reimposta';

  @override
  String get done => 'Fine';

  @override
  String get notInstalled => 'Non installato';

  @override
  String get moveUp => 'Sposta su';

  @override
  String get remove => 'Rimuovi';

  @override
  String get settingsServiceError => 'Errore del servizio impostazioni';

  @override
  String get language => 'Lingua';

  @override
  String get systemLanguage => 'Lingua di sistema';

  @override
  String languageError({required String error}) {
    return 'Impossibile cambiare la lingua: $error';
  }

  @override
  String get images => 'Immagini';
}
