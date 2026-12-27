// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for French (`fr`).
class RemyaUiMessagesFr extends RemyaUiMessages {
  RemyaUiMessagesFr([String locale = 'fr']) : super(locale);

  @override
  String get sans => 'Sans empattement';

  @override
  String get serif => 'Empattement';

  @override
  String get monospace => 'Chasse fixe';

  @override
  String get font => 'Police';

  @override
  String get searchFonts => 'Rechercher des polices';

  @override
  String get noMatchingFonts => 'Aucune police correspondante';

  @override
  String get systemFontsCouldNotBeLoaded =>
      'Impossible de charger les polices système';

  @override
  String get cancel => 'Annuler';

  @override
  String get noLatinLetters => 'Pas de lettres latines';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Impossible de lire les formats de date et d’heure : $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Impossible d’enregistrer les formats de date et d’heure : $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Formats de date et d’heure incorrects : $message';
  }

  @override
  String get justNow => 'à l’instant';

  @override
  String minAgo({required int minutes}) {
    return 'il y a $minutes min';
  }

  @override
  String hAgo({required int hours}) {
    return 'il y a $hours h';
  }

  @override
  String get yesterday => 'hier';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: 'il y a $days jours',
      one: 'il y a $days jour',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'la semaine dernière';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count éléments',
      one: '$count élément',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ éléments',
      one: '$count+ éléments',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Dossier vide';

  @override
  String get place => 'Emplacement';

  @override
  String get folder => 'Dossier';

  @override
  String executable({required String mime}) {
    return '$mime (exécutable)';
  }

  @override
  String get symbolicLink => 'Lien symbolique';

  @override
  String get executableFile => 'Fichier exécutable';

  @override
  String get file => 'Fichier';

  @override
  String get type => 'Type';

  @override
  String get size => 'Taille';

  @override
  String get modified => 'Modifié';

  @override
  String get hidden => 'Masqué';

  @override
  String get yes => 'Oui';

  @override
  String get loadingPreview => 'Chargement de l’aperçu';

  @override
  String get empty => 'Vide';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count lignes',
      one: '$count ligne',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Lignes $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Ligne $number';
  }

  @override
  String get emptyFile => 'Fichier vide';

  @override
  String get image => 'Image';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'L’aperçu d’image dépasse la limite de 4 MiB';

  @override
  String get imagePreviewUnavailable => 'Aperçu d’image indisponible';

  @override
  String moreCount({required Object count}) {
    return '+$count de plus';
  }

  @override
  String get moreItems => 'Plus d’éléments…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count lignes de plus',
      one: '+$count ligne de plus',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Impossible d’ouvrir le dépôt.';

  @override
  String get repository => 'Dépôt';

  @override
  String get thirdPartyLicenses => 'Licences tierces';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Voir les licences de Flutter et des dépendances';

  @override
  String get projectLicense => 'Licence du projet';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Impossible de choisir l’avatar : $error';
  }

  @override
  String get changeAvatar => 'Changer l’avatar';

  @override
  String get sharedAcrossRemyaApps => 'Partagé entre les applications Remy\'a.';

  @override
  String get savedAccountAvatar => 'Avatar de compte enregistré';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Impossible de lire l’avatar enregistré : $error';
  }

  @override
  String get accountAvatar => 'Avatar du compte';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Impossible de charger l’image : $error';
  }

  @override
  String get cropAvatar => 'Rogner l’avatar';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Glissez pour repositionner. Pincez, faites défiler ou utilisez le curseur pour zoomer.';

  @override
  String get saveAvatar => 'Enregistrer l’avatar';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Impossible de lire les thèmes de code. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Impossible d’utiliser ce thème. $error';
  }

  @override
  String get codeThemes => 'Thèmes de code';

  @override
  String get lightCodeTheme => 'Thème de code clair';

  @override
  String get darkCodeTheme => 'Thème de code sombre';

  @override
  String get custom => 'Personnalisé';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Non téléchargé. Le code affiche les couleurs Material.';

  @override
  String get couldNotReadTheThemeFile =>
      'Impossible de lire le fichier de thème.';

  @override
  String get download => 'Télécharger';

  @override
  String get enterAnHttpsUrl => 'Saisissez une URL https://';

  @override
  String get themeUrl => 'URL du thème';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Un thème VS Code (.json) ou TextMate (.tmTheme)';

  @override
  String get light => 'Clair';

  @override
  String get dark => 'Sombre';

  @override
  String get timeAndDateFormats => 'Formats de date et d’heure';

  @override
  String get appliesToAllApps =>
      'Les changements s’appliquent à toutes les applications Remy\'a.';

  @override
  String get retry => 'Réessayer';

  @override
  String get monday => 'Lundi';

  @override
  String get sunday => 'Dimanche';

  @override
  String get saturday => 'Samedi';

  @override
  String regionalFormat({required Object value}) {
    return 'Format régional ($value)';
  }

  @override
  String get timeFormat => 'Format de l’heure';

  @override
  String get n24Hour => '24 heures';

  @override
  String get n12Hour => '12 heures';

  @override
  String get firstDayOfWeek => 'Premier jour de la semaine';

  @override
  String get shortDate => 'Date courte';

  @override
  String patternOf({required Object label}) {
    return 'Modèle de $label';
  }

  @override
  String preview({required String preview}) {
    return 'Aperçu : $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 =>
      'Syntaxe des modèles : Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Impossible de charger les licences.';

  @override
  String get noLicensesFound => 'Aucune licence trouvée.';

  @override
  String get materialTheme => 'Thème Material';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Impossible de lire le thème Material. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Impossible d’enregistrer le thème Material. $error';
  }

  @override
  String get accentColor => 'Couleur d’accentuation';

  @override
  String get shades => 'Nuances';

  @override
  String get colors => 'Couleurs';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Impossible d’échantillonner l’arrière-plan. La dernière couleur est conservée. $error';
  }

  @override
  String get themeMode => 'Mode du thème';

  @override
  String get accentColorSource => 'Source de la couleur d’accentuation';

  @override
  String get fromBackground => 'Depuis l’arrière-plan';

  @override
  String get chooseColor => 'Choisir une couleur';

  @override
  String get materialStyleVariant => 'Variante de style Material';

  @override
  String get tonalSpot => 'Tache tonale';

  @override
  String get fidelity => 'Fidélité';

  @override
  String get monochrome => 'Monochrome';

  @override
  String get neutral => 'Neutre';

  @override
  String get vibrant => 'Vif';

  @override
  String get expressive => 'Expressif';

  @override
  String get content => 'Contenu';

  @override
  String get rainbow => 'Arc-en-ciel';

  @override
  String get fruitSalad => 'Salade de fruits';

  @override
  String get contrast => 'Contraste';

  @override
  String get standard => 'Standard';

  @override
  String get medium => 'Moyen';

  @override
  String get high => 'Élevé';

  @override
  String get loading => 'Chargement';

  @override
  String get connections => 'Connexions';

  @override
  String get personalization => 'Personnalisation';

  @override
  String get deviceSystem => 'Appareil et système';

  @override
  String get accountsPrivacy => 'Comptes et confidentialité';

  @override
  String get languageAccessibility => 'Langue et accessibilité';

  @override
  String get findASetting => 'Rechercher un paramètre';

  @override
  String get clearSearch => 'Effacer la recherche';

  @override
  String get back => 'Retour';

  @override
  String get decrease => 'Diminuer';

  @override
  String get increase => 'Augmenter';

  @override
  String get advanced => 'Avancé';

  @override
  String get close => 'Fermer';

  @override
  String get displayFonts => 'Polices d’affichage';

  @override
  String get monospaceFonts => 'Polices à chasse fixe';

  @override
  String get emojiFonts => 'Polices d’émojis';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Impossible de lire les polices. $error';
  }

  @override
  String get fonts => 'Polices';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Impossible d’enregistrer les polices. $error';
  }

  @override
  String get addFont => 'Ajouter une police';

  @override
  String get reset => 'Réinitialiser';

  @override
  String get done => 'Terminé';

  @override
  String get notInstalled => 'Non installée';

  @override
  String get moveUp => 'Monter';

  @override
  String get remove => 'Retirer';

  @override
  String get settingsServiceError => 'Erreur du service des paramètres';

  @override
  String get language => 'Langue';

  @override
  String get systemLanguage => 'Langue du système';

  @override
  String languageError({required String error}) {
    return 'Impossible de changer la langue : $error';
  }

  @override
  String get images => 'Images';
}
