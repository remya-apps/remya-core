// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Indonesian (`id`).
class RemyaUiMessagesId extends RemyaUiMessages {
  RemyaUiMessagesId([String locale = 'id']) : super(locale);

  @override
  String get sans => 'Sans';

  @override
  String get serif => 'Serif';

  @override
  String get monospace => 'Monospace';

  @override
  String get font => 'Fonta';

  @override
  String get searchFonts => 'Cari fonta';

  @override
  String get noMatchingFonts => 'Tidak ada fonta yang cocok';

  @override
  String get systemFontsCouldNotBeLoaded => 'Fonta sistem tidak dapat dimuat';

  @override
  String get cancel => 'Batal';

  @override
  String get noLatinLetters => 'Tanpa huruf Latin';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Tidak dapat membaca format waktu dan tanggal: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Tidak dapat menyimpan format waktu dan tanggal: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Format waktu dan tanggal tidak valid: $message';
  }

  @override
  String get justNow => 'baru saja';

  @override
  String minAgo({required int minutes}) {
    return '$minutes mnt lalu';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours jam lalu';
  }

  @override
  String get yesterday => 'kemarin';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days hari lalu',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'pekan lalu';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count item',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ item',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Folder kosong';

  @override
  String get place => 'Tempat';

  @override
  String get folder => 'Folder';

  @override
  String executable({required String mime}) {
    return '$mime (dapat dijalankan)';
  }

  @override
  String get symbolicLink => 'Tautan simbolik';

  @override
  String get executableFile => 'Berkas yang dapat dijalankan';

  @override
  String get file => 'Berkas';

  @override
  String get type => 'Jenis';

  @override
  String get size => 'Ukuran';

  @override
  String get modified => 'Diubah';

  @override
  String get hidden => 'Tersembunyi';

  @override
  String get yes => 'Ya';

  @override
  String get loadingPreview => 'Memuat pratinjau';

  @override
  String get empty => 'Kosong';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count baris',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Baris $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Baris $number';
  }

  @override
  String get emptyFile => 'Berkas kosong';

  @override
  String get image => 'Gambar';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'Pratinjau gambar melebihi batas 4 MiB';

  @override
  String get imagePreviewUnavailable => 'Pratinjau gambar tidak tersedia';

  @override
  String moreCount({required Object count}) {
    return '+$count lagi';
  }

  @override
  String get moreItems => 'Item lainnya…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count baris lagi',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Tidak dapat membuka repositori.';

  @override
  String get repository => 'Repositori';

  @override
  String get thirdPartyLicenses => 'Lisensi pihak ketiga';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Lihat lisensi Flutter dan dependensi';

  @override
  String get projectLicense => 'Lisensi proyek';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Tidak dapat memilih avatar: $error';
  }

  @override
  String get changeAvatar => 'Ubah avatar';

  @override
  String get sharedAcrossRemyaApps => 'Dibagikan di semua aplikasi Remy\'a.';

  @override
  String get savedAccountAvatar => 'Avatar akun tersimpan';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Tidak dapat membaca avatar tersimpan: $error';
  }

  @override
  String get accountAvatar => 'Avatar akun';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Tidak dapat memuat gambar: $error';
  }

  @override
  String get cropAvatar => 'Pangkas avatar';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Seret untuk mengatur posisi. Cubit, gulir, atau gunakan penggeser untuk memperbesar.';

  @override
  String get saveAvatar => 'Simpan avatar';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Tidak dapat membaca tema kode. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Tidak dapat memakai tema ini. $error';
  }

  @override
  String get codeThemes => 'Tema kode';

  @override
  String get lightCodeTheme => 'Tema kode terang';

  @override
  String get darkCodeTheme => 'Tema kode gelap';

  @override
  String get custom => 'Khusus';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Belum diunduh. Kode menampilkan warna Material.';

  @override
  String get couldNotReadTheThemeFile => 'Tidak dapat membaca berkas tema.';

  @override
  String get download => 'Unduh';

  @override
  String get enterAnHttpsUrl => 'Masukkan URL https://';

  @override
  String get themeUrl => 'URL tema';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Tema VS Code (.json) atau tema TextMate (.tmTheme)';

  @override
  String get light => 'Terang';

  @override
  String get dark => 'Gelap';

  @override
  String get timeAndDateFormats => 'Format waktu dan tanggal';

  @override
  String get appliesToAllApps =>
      'Perubahan berlaku untuk semua aplikasi Remy\'a.';

  @override
  String get retry => 'Coba lagi';

  @override
  String get monday => 'Senin';

  @override
  String get sunday => 'Minggu';

  @override
  String get saturday => 'Sabtu';

  @override
  String regionalFormat({required Object value}) {
    return 'Format regional ($value)';
  }

  @override
  String get timeFormat => 'Format waktu';

  @override
  String get n24Hour => '24 jam';

  @override
  String get n12Hour => '12 jam';

  @override
  String get firstDayOfWeek => 'Hari pertama pekan';

  @override
  String get shortDate => 'Tanggal singkat';

  @override
  String patternOf({required Object label}) {
    return 'Pola $label';
  }

  @override
  String preview({required String preview}) {
    return 'Pratinjau: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Sintaksis pola: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Tidak dapat memuat lisensi.';

  @override
  String get noLicensesFound => 'Tidak ada lisensi.';

  @override
  String get materialTheme => 'Tema Material';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Tidak dapat membaca tema Material. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Tidak dapat menyimpan tema Material. $error';
  }

  @override
  String get accentColor => 'Warna aksen';

  @override
  String get shades => 'Nuansa';

  @override
  String get colors => 'Warna';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Tidak dapat mengambil sampel latar belakang. Warna terakhir dipertahankan. $error';
  }

  @override
  String get themeMode => 'Mode tema';

  @override
  String get accentColorSource => 'Sumber warna aksen';

  @override
  String get fromBackground => 'Dari latar belakang';

  @override
  String get chooseColor => 'Pilih warna';

  @override
  String get materialStyleVariant => 'Varian gaya Material';

  @override
  String get tonalSpot => 'Titik tonal';

  @override
  String get fidelity => 'Fidelitas';

  @override
  String get monochrome => 'Monokrom';

  @override
  String get neutral => 'Netral';

  @override
  String get vibrant => 'Cerah';

  @override
  String get expressive => 'Ekspresif';

  @override
  String get content => 'Konten';

  @override
  String get rainbow => 'Pelangi';

  @override
  String get fruitSalad => 'Salad buah';

  @override
  String get contrast => 'Kontras';

  @override
  String get standard => 'Standar';

  @override
  String get medium => 'Sedang';

  @override
  String get high => 'Tinggi';

  @override
  String get loading => 'Memuat';

  @override
  String get connections => 'Koneksi';

  @override
  String get personalization => 'Personalisasi';

  @override
  String get deviceSystem => 'Perangkat & sistem';

  @override
  String get accountsPrivacy => 'Akun & privasi';

  @override
  String get languageAccessibility => 'Bahasa & aksesibilitas';

  @override
  String get findASetting => 'Cari setelan';

  @override
  String get clearSearch => 'Hapus pencarian';

  @override
  String get back => 'Kembali';

  @override
  String get decrease => 'Kurangi';

  @override
  String get increase => 'Tambah';

  @override
  String get advanced => 'Lanjutan';

  @override
  String get close => 'Tutup';

  @override
  String get displayFonts => 'Fonta tampilan';

  @override
  String get monospaceFonts => 'Fonta monospace';

  @override
  String get emojiFonts => 'Fonta emoji';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Tidak dapat membaca fonta. $error';
  }

  @override
  String get fonts => 'Fonta';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Tidak dapat menyimpan fonta. $error';
  }

  @override
  String get addFont => 'Tambah fonta';

  @override
  String get reset => 'Setel ulang';

  @override
  String get done => 'Selesai';

  @override
  String get notInstalled => 'Tidak terpasang';

  @override
  String get moveUp => 'Naikkan';

  @override
  String get remove => 'Hapus';

  @override
  String get settingsServiceError => 'Kesalahan layanan setelan';

  @override
  String get language => 'Bahasa';

  @override
  String get systemLanguage => 'Bahasa sistem';

  @override
  String languageError({required String error}) {
    return 'Tidak dapat mengubah bahasa: $error';
  }

  @override
  String get images => 'Gambar';
}
