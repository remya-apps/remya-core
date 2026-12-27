// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Russian (`ru`).
class RemyaUiMessagesRu extends RemyaUiMessages {
  RemyaUiMessagesRu([String locale = 'ru']) : super(locale);

  @override
  String get sans => 'Без засечек';

  @override
  String get serif => 'С засечками';

  @override
  String get monospace => 'Моноширинный';

  @override
  String get font => 'Шрифт';

  @override
  String get searchFonts => 'Поиск шрифтов';

  @override
  String get noMatchingFonts => 'Нет подходящих шрифтов';

  @override
  String get systemFontsCouldNotBeLoaded =>
      'Не удалось загрузить системные шрифты';

  @override
  String get cancel => 'Отмена';

  @override
  String get noLatinLetters => 'Нет латинских букв';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Не удалось прочитать форматы времени и даты: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Не удалось сохранить форматы времени и даты: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Недопустимые форматы времени и даты: $message';
  }

  @override
  String get justNow => 'только что';

  @override
  String minAgo({required int minutes}) {
    return '$minutes мин назад';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours ч назад';
  }

  @override
  String get yesterday => 'вчера';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days дня назад',
      many: '$days дней назад',
      few: '$days дня назад',
      one: '$days день назад',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'на прошлой неделе';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count элемента',
      many: '$count элементов',
      few: '$count элемента',
      one: '$count элемент',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ элемента',
      many: '$count+ элементов',
      few: '$count+ элемента',
      one: '$count+ элемент',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Пустая папка';

  @override
  String get place => 'Место';

  @override
  String get folder => 'Папка';

  @override
  String executable({required String mime}) {
    return '$mime (исполняемый)';
  }

  @override
  String get symbolicLink => 'Символическая ссылка';

  @override
  String get executableFile => 'Исполняемый файл';

  @override
  String get file => 'Файл';

  @override
  String get type => 'Тип';

  @override
  String get size => 'Размер';

  @override
  String get modified => 'Изменён';

  @override
  String get hidden => 'Скрыто';

  @override
  String get yes => 'Да';

  @override
  String get loadingPreview => 'Загрузка предпросмотра';

  @override
  String get empty => 'Пусто';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count строки',
      many: '$count строк',
      few: '$count строки',
      one: '$count строка',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Строки $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Строка $number';
  }

  @override
  String get emptyFile => 'Пустой файл';

  @override
  String get image => 'Изображение';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'Предпросмотр изображения превышает предел 4 MiB';

  @override
  String get imagePreviewUnavailable => 'Предпросмотр изображения недоступен';

  @override
  String moreCount({required Object count}) {
    return '+$count ещё';
  }

  @override
  String get moreItems => 'Ещё элементы…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count строки',
      many: '+$count строк',
      few: '+$count строки',
      one: '+$count строка',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Не удалось открыть репозиторий.';

  @override
  String get repository => 'Репозиторий';

  @override
  String get thirdPartyLicenses => 'Сторонние лицензии';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Лицензии Flutter и зависимостей';

  @override
  String get projectLicense => 'Лицензия проекта';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Не удалось выбрать аватар: $error';
  }

  @override
  String get changeAvatar => 'Сменить аватар';

  @override
  String get sharedAcrossRemyaApps => 'Общий для приложений Remy\'a.';

  @override
  String get savedAccountAvatar => 'Сохранённый аватар учётной записи';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Не удалось прочитать сохранённый аватар: $error';
  }

  @override
  String get accountAvatar => 'Аватар учётной записи';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Не удалось загрузить изображение: $error';
  }

  @override
  String get cropAvatar => 'Обрезать аватар';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Перетащите, чтобы сдвинуть. Для масштаба сведите пальцы, прокрутите или двигайте ползунок.';

  @override
  String get saveAvatar => 'Сохранить аватар';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Не удалось прочитать темы кода. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Не удалось применить эту тему. $error';
  }

  @override
  String get codeThemes => 'Темы кода';

  @override
  String get lightCodeTheme => 'Светлая тема кода';

  @override
  String get darkCodeTheme => 'Тёмная тема кода';

  @override
  String get custom => 'Пользовательский';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Не загружена. Код показывает цвета Material.';

  @override
  String get couldNotReadTheThemeFile => 'Не удалось прочитать файл темы.';

  @override
  String get download => 'Скачать';

  @override
  String get enterAnHttpsUrl => 'Введите адрес https://';

  @override
  String get themeUrl => 'URL темы';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Тема VS Code (.json) или TextMate (.tmTheme)';

  @override
  String get light => 'Светлая';

  @override
  String get dark => 'Тёмная';

  @override
  String get timeAndDateFormats => 'Форматы времени и даты';

  @override
  String get appliesToAllApps =>
      'Изменения применяются ко всем приложениям Remy\'a.';

  @override
  String get retry => 'Повторить';

  @override
  String get monday => 'Понедельник';

  @override
  String get sunday => 'Воскресенье';

  @override
  String get saturday => 'Суббота';

  @override
  String regionalFormat({required Object value}) {
    return 'Региональный формат ($value)';
  }

  @override
  String get timeFormat => 'Формат времени';

  @override
  String get n24Hour => '24 часа';

  @override
  String get n12Hour => '12 часов';

  @override
  String get firstDayOfWeek => 'Первый день недели';

  @override
  String get shortDate => 'Краткая дата';

  @override
  String patternOf({required Object label}) {
    return 'Шаблон «$label»';
  }

  @override
  String preview({required String preview}) {
    return 'Предпросмотр: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Синтаксис шаблона: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Не удалось загрузить лицензии.';

  @override
  String get noLicensesFound => 'Лицензии не найдены.';

  @override
  String get materialTheme => 'Тема Material';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Не удалось прочитать тему Material. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Не удалось сохранить тему Material. $error';
  }

  @override
  String get accentColor => 'Цвет акцента';

  @override
  String get shades => 'Оттенки';

  @override
  String get colors => 'Цвета';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Не удалось снять цвет фона. Оставлен последний цвет. $error';
  }

  @override
  String get themeMode => 'Режим темы';

  @override
  String get accentColorSource => 'Источник цвета акцента';

  @override
  String get fromBackground => 'С фона';

  @override
  String get chooseColor => 'Выбрать цвет';

  @override
  String get materialStyleVariant => 'Вариант стиля Material';

  @override
  String get tonalSpot => 'Тоновое пятно';

  @override
  String get fidelity => 'Точность';

  @override
  String get monochrome => 'Монохром';

  @override
  String get neutral => 'Нейтральный';

  @override
  String get vibrant => 'Насыщенный';

  @override
  String get expressive => 'Выразительный';

  @override
  String get content => 'Содержимое';

  @override
  String get rainbow => 'Радуга';

  @override
  String get fruitSalad => 'Фруктовый салат';

  @override
  String get contrast => 'Контраст';

  @override
  String get standard => 'Обычный';

  @override
  String get medium => 'Средний';

  @override
  String get high => 'Высокий';

  @override
  String get loading => 'Загрузка';

  @override
  String get connections => 'Подключения';

  @override
  String get personalization => 'Персонализация';

  @override
  String get deviceSystem => 'Устройство и система';

  @override
  String get accountsPrivacy => 'Учётные записи и конфиденциальность';

  @override
  String get languageAccessibility => 'Язык и доступность';

  @override
  String get findASetting => 'Найти параметр';

  @override
  String get clearSearch => 'Очистить поиск';

  @override
  String get back => 'Назад';

  @override
  String get decrease => 'Уменьшить';

  @override
  String get increase => 'Увеличить';

  @override
  String get advanced => 'Дополнительно';

  @override
  String get close => 'Закрыть';

  @override
  String get displayFonts => 'Шрифты интерфейса';

  @override
  String get monospaceFonts => 'Моноширинные шрифты';

  @override
  String get emojiFonts => 'Шрифты эмодзи';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Не удалось прочитать шрифты. $error';
  }

  @override
  String get fonts => 'Шрифты';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Не удалось сохранить шрифты. $error';
  }

  @override
  String get addFont => 'Добавить шрифт';

  @override
  String get reset => 'Сбросить';

  @override
  String get done => 'Готово';

  @override
  String get notInstalled => 'Не установлен';

  @override
  String get moveUp => 'Переместить вверх';

  @override
  String get remove => 'Удалить';

  @override
  String get settingsServiceError => 'Ошибка службы параметров';

  @override
  String get language => 'Язык';

  @override
  String get systemLanguage => 'Язык системы';

  @override
  String languageError({required String error}) {
    return 'Не удалось сменить язык: $error';
  }

  @override
  String get images => 'Изображения';
}
