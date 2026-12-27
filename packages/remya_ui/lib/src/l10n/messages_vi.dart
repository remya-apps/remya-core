// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Vietnamese (`vi`).
class RemyaUiMessagesVi extends RemyaUiMessages {
  RemyaUiMessagesVi([String locale = 'vi']) : super(locale);

  @override
  String get sans => 'Không chân';

  @override
  String get serif => 'Có chân';

  @override
  String get monospace => 'Đơn cách';

  @override
  String get font => 'Phông';

  @override
  String get searchFonts => 'Tìm phông';

  @override
  String get noMatchingFonts => 'Không có phông khớp';

  @override
  String get systemFontsCouldNotBeLoaded => 'Không tải được phông hệ thống';

  @override
  String get cancel => 'Hủy';

  @override
  String get noLatinLetters => 'Không có chữ Latin';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Không đọc được định dạng giờ và ngày: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Không lưu được định dạng giờ và ngày: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Định dạng giờ và ngày không hợp lệ: $message';
  }

  @override
  String get justNow => 'vừa xong';

  @override
  String minAgo({required int minutes}) {
    return '$minutes phút trước';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours giờ trước';
  }

  @override
  String get yesterday => 'hôm qua';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days ngày trước',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'tuần trước';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count mục',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ mục',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Thư mục trống';

  @override
  String get place => 'Vị trí';

  @override
  String get folder => 'Thư mục';

  @override
  String executable({required String mime}) {
    return '$mime (có thể chạy)';
  }

  @override
  String get symbolicLink => 'Liên kết tượng trưng';

  @override
  String get executableFile => 'Tệp thực thi';

  @override
  String get file => 'Tệp';

  @override
  String get type => 'Loại';

  @override
  String get size => 'Kích thước';

  @override
  String get modified => 'Đã sửa';

  @override
  String get hidden => 'Ẩn';

  @override
  String get yes => 'Có';

  @override
  String get loadingPreview => 'Đang tải xem trước';

  @override
  String get empty => 'Trống';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count dòng',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Dòng $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Dòng $number';
  }

  @override
  String get emptyFile => 'Tệp trống';

  @override
  String get image => 'Ảnh';

  @override
  String get imagePreviewExceeds4MibLimit => 'Xem trước ảnh vượt hạn mức 4 MiB';

  @override
  String get imagePreviewUnavailable => 'Không xem trước được ảnh';

  @override
  String moreCount({required Object count}) {
    return '+$count nữa';
  }

  @override
  String get moreItems => 'Mục khác…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count dòng nữa',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => 'Không mở được kho lưu trữ.';

  @override
  String get repository => 'Kho lưu trữ';

  @override
  String get thirdPartyLicenses => 'Giấy phép bên thứ ba';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Xem giấy phép Flutter và các phần phụ thuộc';

  @override
  String get projectLicense => 'Giấy phép dự án';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Không chọn được ảnh đại diện: $error';
  }

  @override
  String get changeAvatar => 'Đổi ảnh đại diện';

  @override
  String get sharedAcrossRemyaApps => 'Dùng chung giữa các ứng dụng Remy\'a.';

  @override
  String get savedAccountAvatar => 'Ảnh đại diện tài khoản đã lưu';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Không đọc được ảnh đại diện đã lưu: $error';
  }

  @override
  String get accountAvatar => 'Ảnh đại diện tài khoản';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Không tải được ảnh: $error';
  }

  @override
  String get cropAvatar => 'Cắt ảnh đại diện';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Kéo để chỉnh vị trí. Chụm, cuộn hoặc dùng thanh trượt để thu phóng.';

  @override
  String get saveAvatar => 'Lưu ảnh đại diện';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Không đọc được chủ đề mã. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Không dùng được chủ đề này. $error';
  }

  @override
  String get codeThemes => 'Chủ đề mã';

  @override
  String get lightCodeTheme => 'Chủ đề mã sáng';

  @override
  String get darkCodeTheme => 'Chủ đề mã tối';

  @override
  String get custom => 'Tùy chỉnh';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Chưa tải. Mã hiện màu Material.';

  @override
  String get couldNotReadTheThemeFile => 'Không đọc được tệp chủ đề.';

  @override
  String get download => 'Tải xuống';

  @override
  String get enterAnHttpsUrl => 'Nhập URL https://';

  @override
  String get themeUrl => 'URL chủ đề';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Chủ đề VS Code (.json) hoặc chủ đề TextMate (.tmTheme)';

  @override
  String get light => 'Sáng';

  @override
  String get dark => 'Tối';

  @override
  String get timeAndDateFormats => 'Định dạng giờ và ngày';

  @override
  String get appliesToAllApps => 'Thay đổi áp dụng cho mọi ứng dụng Remy\'a.';

  @override
  String get retry => 'Thử lại';

  @override
  String get monday => 'Thứ Hai';

  @override
  String get sunday => 'Chủ Nhật';

  @override
  String get saturday => 'Thứ Bảy';

  @override
  String regionalFormat({required Object value}) {
    return 'Định dạng vùng ($value)';
  }

  @override
  String get timeFormat => 'Định dạng giờ';

  @override
  String get n24Hour => '24 giờ';

  @override
  String get n12Hour => '12 giờ';

  @override
  String get firstDayOfWeek => 'Ngày đầu tuần';

  @override
  String get shortDate => 'Ngày ngắn';

  @override
  String patternOf({required Object label}) {
    return 'Mẫu $label';
  }

  @override
  String preview({required String preview}) {
    return 'Xem trước: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Cú pháp mẫu: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Không tải được giấy phép.';

  @override
  String get noLicensesFound => 'Không thấy giấy phép.';

  @override
  String get materialTheme => 'Chủ đề Material';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Không đọc được chủ đề Material. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Không lưu được chủ đề Material. $error';
  }

  @override
  String get accentColor => 'Màu nhấn';

  @override
  String get shades => 'Sắc độ';

  @override
  String get colors => 'Màu';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Không lấy mẫu được nền. Giữ màu cuối. $error';
  }

  @override
  String get themeMode => 'Chế độ chủ đề';

  @override
  String get accentColorSource => 'Nguồn màu nhấn';

  @override
  String get fromBackground => 'Từ nền';

  @override
  String get chooseColor => 'Chọn màu';

  @override
  String get materialStyleVariant => 'Biến thể kiểu Material';

  @override
  String get tonalSpot => 'Điểm tông';

  @override
  String get fidelity => 'Trung thực';

  @override
  String get monochrome => 'Đơn sắc';

  @override
  String get neutral => 'Trung tính';

  @override
  String get vibrant => 'Rực rỡ';

  @override
  String get expressive => 'Biểu cảm';

  @override
  String get content => 'Nội dung';

  @override
  String get rainbow => 'Cầu vồng';

  @override
  String get fruitSalad => 'Trái cây';

  @override
  String get contrast => 'Tương phản';

  @override
  String get standard => 'Chuẩn';

  @override
  String get medium => 'Vừa';

  @override
  String get high => 'Cao';

  @override
  String get loading => 'Đang tải';

  @override
  String get connections => 'Kết nối';

  @override
  String get personalization => 'Cá nhân hóa';

  @override
  String get deviceSystem => 'Thiết bị và hệ thống';

  @override
  String get accountsPrivacy => 'Tài khoản và quyền riêng tư';

  @override
  String get languageAccessibility => 'Ngôn ngữ và trợ năng';

  @override
  String get findASetting => 'Tìm cài đặt';

  @override
  String get clearSearch => 'Xóa tìm kiếm';

  @override
  String get back => 'Quay lại';

  @override
  String get decrease => 'Giảm';

  @override
  String get increase => 'Tăng';

  @override
  String get advanced => 'Nâng cao';

  @override
  String get close => 'Đóng';

  @override
  String get displayFonts => 'Phông hiển thị';

  @override
  String get monospaceFonts => 'Phông đơn cách';

  @override
  String get emojiFonts => 'Phông emoji';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Không đọc được phông. $error';
  }

  @override
  String get fonts => 'Phông';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Không lưu được phông. $error';
  }

  @override
  String get addFont => 'Thêm phông';

  @override
  String get reset => 'Đặt lại';

  @override
  String get done => 'Xong';

  @override
  String get notInstalled => 'Chưa cài';

  @override
  String get moveUp => 'Chuyển lên';

  @override
  String get remove => 'Gỡ';

  @override
  String get settingsServiceError => 'Lỗi dịch vụ cài đặt';

  @override
  String get language => 'Ngôn ngữ';

  @override
  String get systemLanguage => 'Ngôn ngữ hệ thống';

  @override
  String languageError({required String error}) {
    return 'Không đổi được ngôn ngữ: $error';
  }

  @override
  String get images => 'Ảnh';
}
