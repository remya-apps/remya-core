// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Thai (`th`).
class RemyaUiMessagesTh extends RemyaUiMessages {
  RemyaUiMessagesTh([String locale = 'th']) : super(locale);

  @override
  String get sans => 'แซนส์';

  @override
  String get serif => 'เซริฟ';

  @override
  String get monospace => 'ความกว้างคงที่';

  @override
  String get font => 'แบบอักษร';

  @override
  String get searchFonts => 'ค้นหาแบบอักษร';

  @override
  String get noMatchingFonts => 'ไม่มีแบบอักษรที่ตรงกัน';

  @override
  String get systemFontsCouldNotBeLoaded => 'โหลดแบบอักษรของระบบไม่ได้';

  @override
  String get cancel => 'ยกเลิก';

  @override
  String get noLatinLetters => 'ไม่มีอักษรละติน';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'อ่านรูปแบบเวลาและวันที่ไม่ได้: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'บันทึกรูปแบบเวลาและวันที่ไม่ได้: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'รูปแบบเวลาและวันที่ไม่ถูกต้อง: $message';
  }

  @override
  String get justNow => 'เมื่อสักครู่';

  @override
  String minAgo({required int minutes}) {
    return '$minutes นาทีที่แล้ว';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours ชม. ที่แล้ว';
  }

  @override
  String get yesterday => 'เมื่อวาน';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days วันที่แล้ว',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'สัปดาห์ที่แล้ว';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count รายการ',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ รายการ',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'โฟลเดอร์ว่าง';

  @override
  String get place => 'สถานที่';

  @override
  String get folder => 'โฟลเดอร์';

  @override
  String executable({required String mime}) {
    return '$mime (ปฏิบัติการได้)';
  }

  @override
  String get symbolicLink => 'ลิงก์สัญลักษณ์';

  @override
  String get executableFile => 'ไฟล์ปฏิบัติการ';

  @override
  String get file => 'ไฟล์';

  @override
  String get type => 'ชนิด';

  @override
  String get size => 'ขนาด';

  @override
  String get modified => 'แก้ไขเมื่อ';

  @override
  String get hidden => 'ซ่อนอยู่';

  @override
  String get yes => 'ใช่';

  @override
  String get loadingPreview => 'กำลังโหลดตัวอย่าง';

  @override
  String get empty => 'ว่าง';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count บรรทัด',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'บรรทัด $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'บรรทัด $number';
  }

  @override
  String get emptyFile => 'ไฟล์ว่าง';

  @override
  String get image => 'รูปภาพ';

  @override
  String get imagePreviewExceeds4MibLimit => 'ตัวอย่างรูปภาพเกินขีดจำกัด 4 MiB';

  @override
  String get imagePreviewUnavailable => 'ไม่มีตัวอย่างรูปภาพ';

  @override
  String moreCount({required Object count}) {
    return '+$count เพิ่มเติม';
  }

  @override
  String get moreItems => 'รายการเพิ่มเติม…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count บรรทัด',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'เปิดที่เก็บไม่ได้';

  @override
  String get repository => 'ที่เก็บ';

  @override
  String get thirdPartyLicenses => 'สัญญาอนุญาตของบุคคลที่สาม';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'ดูสัญญาอนุญาตของ Flutter และไลบรารีที่ใช้งาน';

  @override
  String get projectLicense => 'สัญญาอนุญาตของโครงการ';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'เลือกรูปประจำตัวไม่ได้: $error';
  }

  @override
  String get changeAvatar => 'เปลี่ยนรูปประจำตัว';

  @override
  String get sharedAcrossRemyaApps => 'ใช้ร่วมกันในแอป Remy\'a';

  @override
  String get savedAccountAvatar => 'รูปประจำตัวบัญชีที่บันทึกไว้';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'อ่านรูปประจำตัวที่บันทึกไว้ไม่ได้: $error';
  }

  @override
  String get accountAvatar => 'รูปประจำตัวบัญชี';

  @override
  String unableToLoadImage({required Object error}) {
    return 'โหลดรูปภาพไม่ได้: $error';
  }

  @override
  String get cropAvatar => 'ครอบตัดรูปประจำตัว';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'ลากเพื่อจัดตำแหน่ง หยิก เลื่อน หรือใช้แถบเลื่อนเพื่อซูม';

  @override
  String get saveAvatar => 'บันทึกรูปประจำตัว';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'อ่านธีมโค้ดไม่ได้ $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'ใช้ธีมนี้ไม่ได้ $error';
  }

  @override
  String get codeThemes => 'ธีมโค้ด';

  @override
  String get lightCodeTheme => 'ธีมโค้ดสว่าง';

  @override
  String get darkCodeTheme => 'ธีมโค้ดมืด';

  @override
  String get custom => 'กำหนดเอง';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'ยังไม่ได้ดาวน์โหลด โค้ดจะแสดงสี Material';

  @override
  String get couldNotReadTheThemeFile => 'อ่านไฟล์ธีมไม่ได้';

  @override
  String get download => 'ดาวน์โหลด';

  @override
  String get enterAnHttpsUrl => 'ป้อน URL https://';

  @override
  String get themeUrl => 'URL ธีม';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'ธีม VS Code (.json) หรือธีม TextMate (.tmTheme)';

  @override
  String get light => 'สว่าง';

  @override
  String get dark => 'มืด';

  @override
  String get timeAndDateFormats => 'รูปแบบเวลาและวันที่';

  @override
  String get appliesToAllApps => 'การเปลี่ยนแปลงมีผลกับแอป Remy\'a ทั้งหมด';

  @override
  String get retry => 'ลองอีกครั้ง';

  @override
  String get monday => 'วันจันทร์';

  @override
  String get sunday => 'วันอาทิตย์';

  @override
  String get saturday => 'วันเสาร์';

  @override
  String regionalFormat({required Object value}) {
    return 'รูปแบบภูมิภาค ($value)';
  }

  @override
  String get timeFormat => 'รูปแบบเวลา';

  @override
  String get n24Hour => '24 ชั่วโมง';

  @override
  String get n12Hour => '12 ชั่วโมง';

  @override
  String get firstDayOfWeek => 'วันแรกของสัปดาห์';

  @override
  String get shortDate => 'วันที่แบบสั้น';

  @override
  String patternOf({required Object label}) {
    return 'รูปแบบ $label';
  }

  @override
  String preview({required String preview}) {
    return 'ตัวอย่าง: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'ไวยากรณ์รูปแบบ: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'โหลดสัญญาอนุญาตไม่ได้';

  @override
  String get noLicensesFound => 'ไม่พบสัญญาอนุญาต';

  @override
  String get materialTheme => 'ธีม Material';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'อ่านธีม Material ไม่ได้ $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'บันทึกธีม Material ไม่ได้ $error';
  }

  @override
  String get accentColor => 'สีเน้น';

  @override
  String get shades => 'เฉด';

  @override
  String get colors => 'สี';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'สุ่มตัวอย่างพื้นหลังไม่ได้ คงสีล่าสุดไว้ $error';
  }

  @override
  String get themeMode => 'โหมดธีม';

  @override
  String get accentColorSource => 'แหล่งสีเน้น';

  @override
  String get fromBackground => 'จากพื้นหลัง';

  @override
  String get chooseColor => 'เลือกสี';

  @override
  String get materialStyleVariant => 'รูปแบบสไตล์ Material';

  @override
  String get tonalSpot => 'โทนจุด';

  @override
  String get fidelity => 'ความเที่ยง';

  @override
  String get monochrome => 'สีเดียว';

  @override
  String get neutral => 'เป็นกลาง';

  @override
  String get vibrant => 'สดใส';

  @override
  String get expressive => 'สื่ออารมณ์';

  @override
  String get content => 'เนื้อหา';

  @override
  String get rainbow => 'รุ้ง';

  @override
  String get fruitSalad => 'สลัดผลไม้';

  @override
  String get contrast => 'ความคมชัด';

  @override
  String get standard => 'มาตรฐาน';

  @override
  String get medium => 'ปานกลาง';

  @override
  String get high => 'สูง';

  @override
  String get loading => 'กำลังโหลด';

  @override
  String get connections => 'การเชื่อมต่อ';

  @override
  String get personalization => 'การปรับให้เป็นส่วนตัว';

  @override
  String get deviceSystem => 'อุปกรณ์และระบบ';

  @override
  String get accountsPrivacy => 'บัญชีและความเป็นส่วนตัว';

  @override
  String get languageAccessibility => 'ภาษาและการช่วยการเข้าถึง';

  @override
  String get findASetting => 'ค้นหาการตั้งค่า';

  @override
  String get clearSearch => 'ล้างการค้นหา';

  @override
  String get back => 'กลับ';

  @override
  String get decrease => 'ลด';

  @override
  String get increase => 'เพิ่ม';

  @override
  String get advanced => 'ขั้นสูง';

  @override
  String get close => 'ปิด';

  @override
  String get displayFonts => 'แบบอักษรแสดงผล';

  @override
  String get monospaceFonts => 'แบบอักษรความกว้างคงที่';

  @override
  String get emojiFonts => 'แบบอักษรอีโมจิ';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'อ่านแบบอักษรไม่ได้ $error';
  }

  @override
  String get fonts => 'แบบอักษร';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'บันทึกแบบอักษรไม่ได้ $error';
  }

  @override
  String get addFont => 'เพิ่มแบบอักษร';

  @override
  String get reset => 'รีเซ็ต';

  @override
  String get done => 'เสร็จ';

  @override
  String get notInstalled => 'ไม่ได้ติดตั้ง';

  @override
  String get moveUp => 'ย้ายขึ้น';

  @override
  String get remove => 'นำออก';

  @override
  String get settingsServiceError => 'ข้อผิดพลาดบริการการตั้งค่า';

  @override
  String get language => 'ภาษา';

  @override
  String get systemLanguage => 'ภาษาของระบบ';

  @override
  String languageError({required String error}) {
    return 'เปลี่ยนภาษาไม่ได้: $error';
  }

  @override
  String get images => 'รูปภาพ';
}
