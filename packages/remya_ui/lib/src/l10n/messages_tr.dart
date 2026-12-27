// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Turkish (`tr`).
class RemyaUiMessagesTr extends RemyaUiMessages {
  RemyaUiMessagesTr([String locale = 'tr']) : super(locale);

  @override
  String get sans => 'Sans';

  @override
  String get serif => 'Serif';

  @override
  String get monospace => 'Eş aralıklı';

  @override
  String get font => 'Yazı tipi';

  @override
  String get searchFonts => 'Yazı tipi ara';

  @override
  String get noMatchingFonts => 'Eşleşen yazı tipi yok';

  @override
  String get systemFontsCouldNotBeLoaded => 'Sistem yazı tipleri yüklenemedi';

  @override
  String get cancel => 'İptal';

  @override
  String get noLatinLetters => 'Latin harf yok';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Saat ve tarih biçimleri okunamadı: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Saat ve tarih biçimleri kaydedilemedi: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Geçersiz saat ve tarih biçimleri: $message';
  }

  @override
  String get justNow => 'az önce';

  @override
  String minAgo({required int minutes}) {
    return '$minutes dk önce';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours sa önce';
  }

  @override
  String get yesterday => 'dün';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days gün önce',
      one: '$days gün önce',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'geçen hafta';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count öge',
      one: '1 öge',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ öge',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Boş klasör';

  @override
  String get place => 'Yer';

  @override
  String get folder => 'Klasör';

  @override
  String executable({required String mime}) {
    return '$mime (yürütülebilir)';
  }

  @override
  String get symbolicLink => 'Simgesel bağlantı';

  @override
  String get executableFile => 'Yürütülebilir dosya';

  @override
  String get file => 'Dosya';

  @override
  String get type => 'Tür';

  @override
  String get size => 'Boyut';

  @override
  String get modified => 'Değiştirilme';

  @override
  String get hidden => 'Gizli';

  @override
  String get yes => 'Evet';

  @override
  String get loadingPreview => 'Önizleme yükleniyor';

  @override
  String get empty => 'Boş';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count satır',
      one: '1 satır',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Satırlar $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Satır $number';
  }

  @override
  String get emptyFile => 'Boş dosya';

  @override
  String get image => 'Görüntü';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'Görüntü önizlemesi 4 MiB sınırını aşıyor';

  @override
  String get imagePreviewUnavailable => 'Görüntü önizlemesi kullanılamıyor';

  @override
  String moreCount({required Object count}) {
    return '+$count daha';
  }

  @override
  String get moreItems => 'Diğer ögeler…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count satır daha',
      one: '+1 satır daha',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Depo açılamadı.';

  @override
  String get repository => 'Depo';

  @override
  String get thirdPartyLicenses => 'Üçüncü taraf lisansları';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Flutter ve bağımlılıkların lisanslarını görüntüle';

  @override
  String get projectLicense => 'Proje lisansı';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Avatar seçilemedi: $error';
  }

  @override
  String get changeAvatar => 'Avatarı değiştir';

  @override
  String get sharedAcrossRemyaApps => 'Remy\'a uygulamalarında ortaktır.';

  @override
  String get savedAccountAvatar => 'Kayıtlı hesap avatarı';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Kayıtlı avatar okunamadı: $error';
  }

  @override
  String get accountAvatar => 'Hesap avatarı';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Görüntü yüklenemedi: $error';
  }

  @override
  String get cropAvatar => 'Avatarı kırp';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Yeniden konumlandırmak için sürükleyin. Yakınlaştırmak için çimdikleyin, kaydırın veya sürgüyü kullanın.';

  @override
  String get saveAvatar => 'Avatarı kaydet';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Kod temaları okunamadı. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Bu tema kullanılamadı. $error';
  }

  @override
  String get codeThemes => 'Kod temaları';

  @override
  String get lightCodeTheme => 'Açık kod teması';

  @override
  String get darkCodeTheme => 'Koyu kod teması';

  @override
  String get custom => 'Özel';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'İndirilmedi. Kod, Material renklerini gösterir.';

  @override
  String get couldNotReadTheThemeFile => 'Tema dosyası okunamadı.';

  @override
  String get download => 'İndir';

  @override
  String get enterAnHttpsUrl => 'Bir https:// URL\'si girin';

  @override
  String get themeUrl => 'Tema URL\'si';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Bir VS Code teması (.json) veya TextMate teması (.tmTheme)';

  @override
  String get light => 'Açık';

  @override
  String get dark => 'Koyu';

  @override
  String get timeAndDateFormats => 'Saat ve tarih biçimleri';

  @override
  String get appliesToAllApps =>
      'Değişiklikler tüm Remy\'a uygulamalarına uygulanır.';

  @override
  String get retry => 'Yeniden dene';

  @override
  String get monday => 'Pazartesi';

  @override
  String get sunday => 'Pazar';

  @override
  String get saturday => 'Cumartesi';

  @override
  String regionalFormat({required Object value}) {
    return 'Bölgesel biçim ($value)';
  }

  @override
  String get timeFormat => 'Saat biçimi';

  @override
  String get n24Hour => '24 saat';

  @override
  String get n12Hour => '12 saat';

  @override
  String get firstDayOfWeek => 'Haftanın ilk günü';

  @override
  String get shortDate => 'Kısa tarih';

  @override
  String patternOf({required Object label}) {
    return '$label deseni';
  }

  @override
  String preview({required String preview}) {
    return 'Önizleme: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Desen sözdizimi: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Lisanslar yüklenemedi.';

  @override
  String get noLicensesFound => 'Lisans bulunamadı.';

  @override
  String get materialTheme => 'Material teması';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Material teması okunamadı. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Material teması kaydedilemedi. $error';
  }

  @override
  String get accentColor => 'Vurgu rengi';

  @override
  String get shades => 'Tonlar';

  @override
  String get colors => 'Renkler';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Arka plan örneklenemedi. Son renk tutulur. $error';
  }

  @override
  String get themeMode => 'Tema kipi';

  @override
  String get accentColorSource => 'Vurgu rengi kaynağı';

  @override
  String get fromBackground => 'Arka plandan';

  @override
  String get chooseColor => 'Renk seç';

  @override
  String get materialStyleVariant => 'Material biçem çeşidi';

  @override
  String get tonalSpot => 'Ton noktası';

  @override
  String get fidelity => 'Sadakat';

  @override
  String get monochrome => 'Tek renk';

  @override
  String get neutral => 'Nötr';

  @override
  String get vibrant => 'Canlı';

  @override
  String get expressive => 'Anlatımcı';

  @override
  String get content => 'İçerik';

  @override
  String get rainbow => 'Gökkuşağı';

  @override
  String get fruitSalad => 'Meyve salatası';

  @override
  String get contrast => 'Karşıtlık';

  @override
  String get standard => 'Standart';

  @override
  String get medium => 'Orta';

  @override
  String get high => 'Yüksek';

  @override
  String get loading => 'Yükleniyor';

  @override
  String get connections => 'Bağlantılar';

  @override
  String get personalization => 'Kişiselleştirme';

  @override
  String get deviceSystem => 'Aygıt ve sistem';

  @override
  String get accountsPrivacy => 'Hesaplar ve gizlilik';

  @override
  String get languageAccessibility => 'Dil ve erişilebilirlik';

  @override
  String get findASetting => 'Ayar bul';

  @override
  String get clearSearch => 'Aramayı temizle';

  @override
  String get back => 'Geri';

  @override
  String get decrease => 'Azalt';

  @override
  String get increase => 'Artır';

  @override
  String get advanced => 'Gelişmiş';

  @override
  String get close => 'Kapat';

  @override
  String get displayFonts => 'Görüntü yazı tipleri';

  @override
  String get monospaceFonts => 'Eş aralıklı yazı tipleri';

  @override
  String get emojiFonts => 'Emoji yazı tipleri';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Yazı tipleri okunamadı. $error';
  }

  @override
  String get fonts => 'Yazı tipleri';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Yazı tipleri kaydedilemedi. $error';
  }

  @override
  String get addFont => 'Yazı tipi ekle';

  @override
  String get reset => 'Sıfırla';

  @override
  String get done => 'Bitti';

  @override
  String get notInstalled => 'Yüklü değil';

  @override
  String get moveUp => 'Yukarı taşı';

  @override
  String get remove => 'Kaldır';

  @override
  String get settingsServiceError => 'Ayarlar hizmeti hatası';

  @override
  String get language => 'Dil';

  @override
  String get systemLanguage => 'Sistem dili';

  @override
  String languageError({required String error}) {
    return 'Dil değiştirilemedi: $error';
  }

  @override
  String get images => 'Görüntüler';
}
