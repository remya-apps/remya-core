// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Chinese (`zh`).
class RemyaUiMessagesZh extends RemyaUiMessages {
  RemyaUiMessagesZh([String locale = 'zh']) : super(locale);

  @override
  String get sans => '无衬线';

  @override
  String get serif => '衬线';

  @override
  String get monospace => '等宽';

  @override
  String get font => '字体';

  @override
  String get searchFonts => '搜索字体';

  @override
  String get noMatchingFonts => '没有匹配的字体';

  @override
  String get systemFontsCouldNotBeLoaded => '无法加载系统字体';

  @override
  String get cancel => '取消';

  @override
  String get noLatinLetters => '没有拉丁字母';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return '无法读取时间和日期格式：$failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return '无法保存时间和日期格式：$failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return '时间和日期格式无效：$message';
  }

  @override
  String get justNow => '刚刚';

  @override
  String minAgo({required int minutes}) {
    return '$minutes 分钟前';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours 小时前';
  }

  @override
  String get yesterday => '昨天';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days 天前',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => '上周';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count 项',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ 项',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => '空文件夹';

  @override
  String get place => '位置';

  @override
  String get folder => '文件夹';

  @override
  String executable({required String mime}) {
    return '$mime（可执行）';
  }

  @override
  String get symbolicLink => '符号链接';

  @override
  String get executableFile => '可执行文件';

  @override
  String get file => '文件';

  @override
  String get type => '类型';

  @override
  String get size => '大小';

  @override
  String get modified => '修改时间';

  @override
  String get hidden => '隐藏';

  @override
  String get yes => '是';

  @override
  String get loadingPreview => '正在加载预览';

  @override
  String get empty => '空';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count 行',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return '第 $start–$end 行';
  }

  @override
  String lineNumber({required Object number}) {
    return '第 $number 行';
  }

  @override
  String get emptyFile => '空文件';

  @override
  String get image => '图片';

  @override
  String get imagePreviewExceeds4MibLimit => '图片预览超过 4 MiB 限制';

  @override
  String get imagePreviewUnavailable => '无法预览图片';

  @override
  String moreCount({required Object count}) {
    return '+$count 更多';
  }

  @override
  String get moreItems => '更多项…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count 行',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => '无法打开仓库。';

  @override
  String get repository => '仓库';

  @override
  String get thirdPartyLicenses => '第三方许可证';

  @override
  String get viewLicensesForFlutterAndDependencies => '查看 Flutter 及其依赖项的许可证';

  @override
  String get projectLicense => '项目许可证';

  @override
  String unableToSelectAvatar({required Object error}) {
    return '无法选择头像：$error';
  }

  @override
  String get changeAvatar => '更换头像';

  @override
  String get sharedAcrossRemyaApps => '在所有 Remy\'a 应用间共享。';

  @override
  String get savedAccountAvatar => '已保存账号头像';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return '无法读取已保存的头像：$error';
  }

  @override
  String get accountAvatar => '账号头像';

  @override
  String unableToLoadImage({required Object error}) {
    return '无法加载图片：$error';
  }

  @override
  String get cropAvatar => '裁剪头像';

  @override
  String get dragToRepositionPinchScrollOrUse => '拖动以调整位置。捏合、滚动或使用滑块缩放。';

  @override
  String get saveAvatar => '保存头像';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return '无法读取代码主题。$error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return '无法使用此主题。$error';
  }

  @override
  String get codeThemes => '代码主题';

  @override
  String get lightCodeTheme => '浅色代码主题';

  @override
  String get darkCodeTheme => '深色代码主题';

  @override
  String get custom => '自定义';

  @override
  String get notDownloadedCodeShowsMaterialColors => '尚未下载。代码将使用 Material 颜色。';

  @override
  String get couldNotReadTheThemeFile => '无法读取主题文件。';

  @override
  String get download => '下载';

  @override
  String get enterAnHttpsUrl => '输入 https:// 网址';

  @override
  String get themeUrl => '主题 URL';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'VS Code 主题（.json）或 TextMate 主题（.tmTheme）';

  @override
  String get light => '浅色';

  @override
  String get dark => '深色';

  @override
  String get timeAndDateFormats => '时间和日期格式';

  @override
  String get appliesToAllApps => '更改会应用到所有 Remy\'a 应用。';

  @override
  String get retry => '重试';

  @override
  String get monday => '星期一';

  @override
  String get sunday => '星期日';

  @override
  String get saturday => '星期六';

  @override
  String regionalFormat({required Object value}) {
    return '区域格式（$value）';
  }

  @override
  String get timeFormat => '时间格式';

  @override
  String get n24Hour => '24 小时制';

  @override
  String get n12Hour => '12 小时制';

  @override
  String get firstDayOfWeek => '一周的第一天';

  @override
  String get shortDate => '短日期';

  @override
  String patternOf({required Object label}) {
    return '$label 模式';
  }

  @override
  String preview({required String preview}) {
    return '预览：$preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => '格式语法：Unicode UTS #35';

  @override
  String get unableToLoadLicenses => '无法加载许可证。';

  @override
  String get noLicensesFound => '未找到许可证。';

  @override
  String get materialTheme => 'Material 主题';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return '无法读取 Material 主题。$error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return '无法保存 Material 主题。$error';
  }

  @override
  String get accentColor => '强调色';

  @override
  String get shades => '色阶';

  @override
  String get colors => '颜色';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return '无法采样背景。已保留上次的颜色。$error';
  }

  @override
  String get themeMode => '主题模式';

  @override
  String get accentColorSource => '强调色来源';

  @override
  String get fromBackground => '来自背景';

  @override
  String get chooseColor => '选择颜色';

  @override
  String get materialStyleVariant => 'Material 样式变体';

  @override
  String get tonalSpot => '色调点';

  @override
  String get fidelity => '保真';

  @override
  String get monochrome => '单色';

  @override
  String get neutral => '中性';

  @override
  String get vibrant => '鲜艳';

  @override
  String get expressive => '表现力';

  @override
  String get content => '内容';

  @override
  String get rainbow => '彩虹';

  @override
  String get fruitSalad => '水果沙拉';

  @override
  String get contrast => '对比度';

  @override
  String get standard => '标准';

  @override
  String get medium => '中等';

  @override
  String get high => '高';

  @override
  String get loading => '正在加载';

  @override
  String get connections => '连接';

  @override
  String get personalization => '个性化';

  @override
  String get deviceSystem => '设备与系统';

  @override
  String get accountsPrivacy => '账号与隐私';

  @override
  String get languageAccessibility => '语言与无障碍';

  @override
  String get findASetting => '查找设置';

  @override
  String get clearSearch => '清除搜索';

  @override
  String get back => '返回';

  @override
  String get decrease => '减少';

  @override
  String get increase => '增加';

  @override
  String get advanced => '高级';

  @override
  String get close => '关闭';

  @override
  String get displayFonts => '展示字体';

  @override
  String get monospaceFonts => '等宽字体';

  @override
  String get emojiFonts => '表情字体';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return '无法读取字体。$error';
  }

  @override
  String get fonts => '字体';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return '无法保存字体。$error';
  }

  @override
  String get addFont => '添加字体';

  @override
  String get reset => '重置';

  @override
  String get done => '完成';

  @override
  String get notInstalled => '未安装';

  @override
  String get moveUp => '上移';

  @override
  String get remove => '移除';

  @override
  String get settingsServiceError => '设置服务出错';

  @override
  String get language => '语言';

  @override
  String get systemLanguage => '系统语言';

  @override
  String languageError({required String error}) {
    return '无法更改语言：$error';
  }

  @override
  String get images => '图片';
}

/// The translations for Chinese, using the Han script (`zh_Hant`).
class RemyaUiMessagesZhHant extends RemyaUiMessagesZh {
  RemyaUiMessagesZhHant() : super('zh_Hant');

  @override
  String get sans => '無襯線';

  @override
  String get serif => '襯線';

  @override
  String get monospace => '等寬';

  @override
  String get font => '字型';

  @override
  String get searchFonts => '搜尋字型';

  @override
  String get noMatchingFonts => '沒有相符的字型';

  @override
  String get systemFontsCouldNotBeLoaded => '無法載入系統字型';

  @override
  String get cancel => '取消';

  @override
  String get noLatinLetters => '沒有拉丁字母';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return '無法讀取時間與日期格式：$failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return '無法儲存時間與日期格式：$failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return '時間與日期格式無效：$message';
  }

  @override
  String get justNow => '剛剛';

  @override
  String minAgo({required int minutes}) {
    return '$minutes 分鐘前';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours 小時前';
  }

  @override
  String get yesterday => '昨天';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days 天前',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => '上週';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count 個項目',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ 個項目',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => '空資料夾';

  @override
  String get place => '位置';

  @override
  String get folder => '資料夾';

  @override
  String executable({required String mime}) {
    return '$mime（可執行檔）';
  }

  @override
  String get symbolicLink => '符號連結';

  @override
  String get executableFile => '可執行檔';

  @override
  String get file => '檔案';

  @override
  String get type => '類型';

  @override
  String get size => '大小';

  @override
  String get modified => '修改時間';

  @override
  String get hidden => '已隱藏';

  @override
  String get yes => '是';

  @override
  String get loadingPreview => '正在載入預覽';

  @override
  String get empty => '空白';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count 行',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return '第 $start–$end 行';
  }

  @override
  String lineNumber({required Object number}) {
    return '第 $number 行';
  }

  @override
  String get emptyFile => '空檔案';

  @override
  String get image => '圖片';

  @override
  String get imagePreviewExceeds4MibLimit => '圖片預覽超過 4 MiB 上限';

  @override
  String get imagePreviewUnavailable => '無法預覽圖片';

  @override
  String moreCount({required Object count}) {
    return '+$count 個';
  }

  @override
  String get moreItems => '更多項目…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count 行',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => '無法開啟存放庫。';

  @override
  String get repository => '存放庫';

  @override
  String get thirdPartyLicenses => '第三方授權';

  @override
  String get viewLicensesForFlutterAndDependencies => '檢視 Flutter 與相依項目的授權';

  @override
  String get projectLicense => '專案授權';

  @override
  String unableToSelectAvatar({required Object error}) {
    return '無法選取頭像：$error';
  }

  @override
  String get changeAvatar => '變更頭像';

  @override
  String get sharedAcrossRemyaApps => '在 Remy\'a 應用程式間共用。';

  @override
  String get savedAccountAvatar => '已儲存的帳戶頭像';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return '無法讀取已儲存的頭像：$error';
  }

  @override
  String get accountAvatar => '帳戶頭像';

  @override
  String unableToLoadImage({required Object error}) {
    return '無法載入圖片：$error';
  }

  @override
  String get cropAvatar => '裁切頭像';

  @override
  String get dragToRepositionPinchScrollOrUse => '拖曳以調整位置。捏合、捲動或使用滑桿縮放。';

  @override
  String get saveAvatar => '儲存頭像';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return '無法讀取程式碼主題。$error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return '無法使用此主題。$error';
  }

  @override
  String get codeThemes => '程式碼主題';

  @override
  String get lightCodeTheme => '淺色程式碼主題';

  @override
  String get darkCodeTheme => '深色程式碼主題';

  @override
  String get custom => '自訂';

  @override
  String get notDownloadedCodeShowsMaterialColors => '尚未下載。程式碼會顯示 Material 色彩。';

  @override
  String get couldNotReadTheThemeFile => '無法讀取主題檔案。';

  @override
  String get download => '下載';

  @override
  String get enterAnHttpsUrl => '輸入 https:// 網址';

  @override
  String get themeUrl => '主題 URL';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'VS Code 主題（.json）或 TextMate 主題（.tmTheme）';

  @override
  String get light => '淺色';

  @override
  String get dark => '深色';

  @override
  String get timeAndDateFormats => '時間與日期格式';

  @override
  String get appliesToAllApps => '變更會套用到所有 Remy\'a 應用程式。';

  @override
  String get retry => '重試';

  @override
  String get monday => '星期一';

  @override
  String get sunday => '星期日';

  @override
  String get saturday => '星期六';

  @override
  String regionalFormat({required Object value}) {
    return '地區格式（$value）';
  }

  @override
  String get timeFormat => '時間格式';

  @override
  String get n24Hour => '24 小時制';

  @override
  String get n12Hour => '12 小時制';

  @override
  String get firstDayOfWeek => '每週的第一天';

  @override
  String get shortDate => '簡短日期';

  @override
  String patternOf({required Object label}) {
    return '$label 格式';
  }

  @override
  String preview({required String preview}) {
    return '預覽：$preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => '格式語法：Unicode UTS #35';

  @override
  String get unableToLoadLicenses => '無法載入授權。';

  @override
  String get noLicensesFound => '找不到授權。';

  @override
  String get materialTheme => 'Material 主題';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return '無法讀取 Material 主題。$error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return '無法儲存 Material 主題。$error';
  }

  @override
  String get accentColor => '強調色';

  @override
  String get shades => '色階';

  @override
  String get colors => '色彩';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return '無法取樣背景。已保留上次的色彩。$error';
  }

  @override
  String get themeMode => '主題模式';

  @override
  String get accentColorSource => '強調色來源';

  @override
  String get fromBackground => '來自背景';

  @override
  String get chooseColor => '選擇色彩';

  @override
  String get materialStyleVariant => 'Material 樣式變化';

  @override
  String get tonalSpot => '色調點';

  @override
  String get fidelity => '高擬真';

  @override
  String get monochrome => '單色';

  @override
  String get neutral => '中性';

  @override
  String get vibrant => '鮮豔';

  @override
  String get expressive => '表現';

  @override
  String get content => '內容';

  @override
  String get rainbow => '彩虹';

  @override
  String get fruitSalad => '水果沙拉';

  @override
  String get contrast => '對比';

  @override
  String get standard => '標準';

  @override
  String get medium => '中';

  @override
  String get high => '高';

  @override
  String get loading => '載入中';

  @override
  String get connections => '連線';

  @override
  String get personalization => '個人化';

  @override
  String get deviceSystem => '裝置與系統';

  @override
  String get accountsPrivacy => '帳戶與隱私';

  @override
  String get languageAccessibility => '語言與無障礙';

  @override
  String get findASetting => '尋找設定';

  @override
  String get clearSearch => '清除搜尋';

  @override
  String get back => '返回';

  @override
  String get decrease => '減少';

  @override
  String get increase => '增加';

  @override
  String get advanced => '進階';

  @override
  String get close => '關閉';

  @override
  String get displayFonts => '顯示字型';

  @override
  String get monospaceFonts => '等寬字型';

  @override
  String get emojiFonts => '表情符號字型';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return '無法讀取字型。$error';
  }

  @override
  String get fonts => '字型';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return '無法儲存字型。$error';
  }

  @override
  String get addFont => '新增字型';

  @override
  String get reset => '重設';

  @override
  String get done => '完成';

  @override
  String get notInstalled => '未安裝';

  @override
  String get moveUp => '上移';

  @override
  String get remove => '移除';

  @override
  String get settingsServiceError => '設定服務錯誤';

  @override
  String get language => '語言';

  @override
  String get systemLanguage => '系統語言';

  @override
  String languageError({required String error}) {
    return '無法變更語言：$error';
  }

  @override
  String get images => '圖片';
}
