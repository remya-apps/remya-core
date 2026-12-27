// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Ukrainian (`uk`).
class RemyaUiMessagesUk extends RemyaUiMessages {
  RemyaUiMessagesUk([String locale = 'uk']) : super(locale);

  @override
  String get sans => 'Без засічок';

  @override
  String get serif => 'Із засічками';

  @override
  String get monospace => 'Моноширинний';

  @override
  String get font => 'Шрифт';

  @override
  String get searchFonts => 'Шукати шрифти';

  @override
  String get noMatchingFonts => 'Немає відповідних шрифтів';

  @override
  String get systemFontsCouldNotBeLoaded =>
      'Не вдалося завантажити системні шрифти';

  @override
  String get cancel => 'Скасувати';

  @override
  String get noLatinLetters => 'Немає латинських літер';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Не вдалося прочитати формати часу і дати: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Не вдалося зберегти формати часу і дати: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Недійсні формати часу і дати: $message';
  }

  @override
  String get justNow => 'щойно';

  @override
  String minAgo({required int minutes}) {
    return '$minutes хв тому';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours год тому';
  }

  @override
  String get yesterday => 'вчора';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days дня тому',
      many: '$days днів тому',
      few: '$days дні тому',
      one: '$days день тому',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'минулого тижня';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count елемента',
      many: '$count елементів',
      few: '$count елементи',
      one: '$count елемент',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ елемента',
      many: '$count+ елементів',
      few: '$count+ елементи',
      one: '$count+ елемент',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Порожня тека';

  @override
  String get place => 'Місце';

  @override
  String get folder => 'Тека';

  @override
  String executable({required String mime}) {
    return '$mime (виконуваний)';
  }

  @override
  String get symbolicLink => 'Символічне посилання';

  @override
  String get executableFile => 'Виконуваний файл';

  @override
  String get file => 'Файл';

  @override
  String get type => 'Тип';

  @override
  String get size => 'Розмір';

  @override
  String get modified => 'Змінено';

  @override
  String get hidden => 'Приховано';

  @override
  String get yes => 'Так';

  @override
  String get loadingPreview => 'Завантаження перегляду';

  @override
  String get empty => 'Порожньо';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count рядка',
      many: '$count рядків',
      few: '$count рядки',
      one: '$count рядок',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Рядки $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Рядок $number';
  }

  @override
  String get emptyFile => 'Порожній файл';

  @override
  String get image => 'Зображення';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'Перегляд зображення перевищує межу 4 MiB';

  @override
  String get imagePreviewUnavailable => 'Перегляд зображення недоступний';

  @override
  String moreCount({required Object count}) {
    return '+$count ще';
  }

  @override
  String get moreItems => 'Ще елементи…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count ще рядка',
      many: '+$count ще рядків',
      few: '+$count ще рядки',
      one: '+$count ще рядок',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Не вдалося відкрити репозиторій.';

  @override
  String get repository => 'Репозиторій';

  @override
  String get thirdPartyLicenses => 'Сторонні ліцензії';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Переглянути ліцензії Flutter і залежностей';

  @override
  String get projectLicense => 'Ліцензія проєкту';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Не вдалося вибрати аватар: $error';
  }

  @override
  String get changeAvatar => 'Змінити аватар';

  @override
  String get sharedAcrossRemyaApps => 'Спільний для застосунків Remy\'a.';

  @override
  String get savedAccountAvatar => 'Збережений аватар облікового запису';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Не вдалося прочитати збережений аватар: $error';
  }

  @override
  String get accountAvatar => 'Аватар облікового запису';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Не вдалося завантажити зображення: $error';
  }

  @override
  String get cropAvatar => 'Обрізати аватар';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Перетягніть, щоб змістити. Зведіть пальці, прокрутіть або скористайтеся повзунком, щоб масштабувати.';

  @override
  String get saveAvatar => 'Зберегти аватар';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Не вдалося прочитати теми коду. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Не вдалося використати цю тему. $error';
  }

  @override
  String get codeThemes => 'Теми коду';

  @override
  String get lightCodeTheme => 'Світла тема коду';

  @override
  String get darkCodeTheme => 'Темна тема коду';

  @override
  String get custom => 'Власний';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Не завантажено. Код показує кольори Material.';

  @override
  String get couldNotReadTheThemeFile => 'Не вдалося прочитати файл теми.';

  @override
  String get download => 'Завантажити';

  @override
  String get enterAnHttpsUrl => 'Введіть URL https://';

  @override
  String get themeUrl => 'URL теми';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Тема VS Code (.json) або тема TextMate (.tmTheme)';

  @override
  String get light => 'Світла';

  @override
  String get dark => 'Темна';

  @override
  String get timeAndDateFormats => 'Формати часу і дати';

  @override
  String get appliesToAllApps =>
      'Зміни застосовуються до всіх застосунків Remy\'a.';

  @override
  String get retry => 'Повторити';

  @override
  String get monday => 'Понеділок';

  @override
  String get sunday => 'Неділя';

  @override
  String get saturday => 'Субота';

  @override
  String regionalFormat({required Object value}) {
    return 'Регіональний формат ($value)';
  }

  @override
  String get timeFormat => 'Формат часу';

  @override
  String get n24Hour => '24-годинний';

  @override
  String get n12Hour => '12-годинний';

  @override
  String get firstDayOfWeek => 'Перший день тижня';

  @override
  String get shortDate => 'Коротка дата';

  @override
  String patternOf({required Object label}) {
    return 'Взірець $label';
  }

  @override
  String preview({required String preview}) {
    return 'Попередній перегляд: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Синтаксис взірця: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Не вдалося завантажити ліцензії.';

  @override
  String get noLicensesFound => 'Ліцензій не знайдено.';

  @override
  String get materialTheme => 'Тема Material';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Не вдалося прочитати тему Material. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Не вдалося зберегти тему Material. $error';
  }

  @override
  String get accentColor => 'Акцентний колір';

  @override
  String get shades => 'Відтінки';

  @override
  String get colors => 'Кольори';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Не вдалося взяти зразок тла. Збережено останній колір. $error';
  }

  @override
  String get themeMode => 'Режим теми';

  @override
  String get accentColorSource => 'Джерело акцентного кольору';

  @override
  String get fromBackground => 'З тла';

  @override
  String get chooseColor => 'Вибрати колір';

  @override
  String get materialStyleVariant => 'Варіант стилю Material';

  @override
  String get tonalSpot => 'Тональна пляма';

  @override
  String get fidelity => 'Точність';

  @override
  String get monochrome => 'Монохром';

  @override
  String get neutral => 'Нейтральний';

  @override
  String get vibrant => 'Яскравий';

  @override
  String get expressive => 'Виразний';

  @override
  String get content => 'Вміст';

  @override
  String get rainbow => 'Веселка';

  @override
  String get fruitSalad => 'Фруктовий салат';

  @override
  String get contrast => 'Контраст';

  @override
  String get standard => 'Стандартний';

  @override
  String get medium => 'Середній';

  @override
  String get high => 'Високий';

  @override
  String get loading => 'Завантаження';

  @override
  String get connections => 'З’єднання';

  @override
  String get personalization => 'Персоналізація';

  @override
  String get deviceSystem => 'Пристрій і система';

  @override
  String get accountsPrivacy => 'Облікові записи й конфіденційність';

  @override
  String get languageAccessibility => 'Мова й доступність';

  @override
  String get findASetting => 'Знайти налаштування';

  @override
  String get clearSearch => 'Очистити пошук';

  @override
  String get back => 'Назад';

  @override
  String get decrease => 'Зменшити';

  @override
  String get increase => 'Збільшити';

  @override
  String get advanced => 'Додатково';

  @override
  String get close => 'Закрити';

  @override
  String get displayFonts => 'Шрифти відображення';

  @override
  String get monospaceFonts => 'Моноширинні шрифти';

  @override
  String get emojiFonts => 'Шрифти емодзі';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Не вдалося прочитати шрифти. $error';
  }

  @override
  String get fonts => 'Шрифти';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Не вдалося зберегти шрифти. $error';
  }

  @override
  String get addFont => 'Додати шрифт';

  @override
  String get reset => 'Скинути';

  @override
  String get done => 'Готово';

  @override
  String get notInstalled => 'Не встановлено';

  @override
  String get moveUp => 'Перемістити вгору';

  @override
  String get remove => 'Вилучити';

  @override
  String get settingsServiceError => 'Помилка служби налаштувань';

  @override
  String get language => 'Мова';

  @override
  String get systemLanguage => 'Мова системи';

  @override
  String languageError({required String error}) {
    return 'Не вдалося змінити мову: $error';
  }

  @override
  String get images => 'Зображення';
}
