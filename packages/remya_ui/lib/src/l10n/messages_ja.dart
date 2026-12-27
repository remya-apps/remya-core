// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Japanese (`ja`).
class RemyaUiMessagesJa extends RemyaUiMessages {
  RemyaUiMessagesJa([String locale = 'ja']) : super(locale);

  @override
  String get sans => 'サンセリフ';

  @override
  String get serif => 'セリフ';

  @override
  String get monospace => '等幅';

  @override
  String get font => 'フォント';

  @override
  String get searchFonts => 'フォントを検索';

  @override
  String get noMatchingFonts => '一致するフォントがありません';

  @override
  String get systemFontsCouldNotBeLoaded => 'システムフォントを読み込めませんでした';

  @override
  String get cancel => 'キャンセル';

  @override
  String get noLatinLetters => 'ラテン文字なし';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return '時刻と日付の形式を読み取れませんでした: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return '時刻と日付の形式を保存できませんでした: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return '時刻と日付の形式が無効です: $message';
  }

  @override
  String get justNow => 'たった今';

  @override
  String minAgo({required int minutes}) {
    return '$minutes 分前';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours 時間前';
  }

  @override
  String get yesterday => '昨日';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days 日前',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => '先週';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '項目 $count 個',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ 個',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => '空のフォルダー';

  @override
  String get place => '場所';

  @override
  String get folder => 'フォルダー';

  @override
  String executable({required String mime}) {
    return '$mime（実行可能）';
  }

  @override
  String get symbolicLink => 'シンボリックリンク';

  @override
  String get executableFile => '実行ファイル';

  @override
  String get file => 'ファイル';

  @override
  String get type => '種類';

  @override
  String get size => 'サイズ';

  @override
  String get modified => '更新日時';

  @override
  String get hidden => '非表示';

  @override
  String get yes => 'はい';

  @override
  String get loadingPreview => 'プレビューを読み込み中';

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
    return '行 $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return '$number 行目';
  }

  @override
  String get emptyFile => '空のファイル';

  @override
  String get image => '画像';

  @override
  String get imagePreviewExceeds4MibLimit => '画像プレビューが 4 MiB の上限を超えています';

  @override
  String get imagePreviewUnavailable => '画像プレビューを表示できません';

  @override
  String moreCount({required Object count}) {
    return '+$count 件';
  }

  @override
  String get moreItems => 'ほかの項目…';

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
  String get unableToOpenTheRepository => 'リポジトリを開けません。';

  @override
  String get repository => 'リポジトリ';

  @override
  String get thirdPartyLicenses => 'サードパーティのライセンス';

  @override
  String get viewLicensesForFlutterAndDependencies => 'Flutter と依存関係のライセンスを表示';

  @override
  String get projectLicense => 'プロジェクトのライセンス';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'アバターを選択できません: $error';
  }

  @override
  String get changeAvatar => 'アバターを変更';

  @override
  String get sharedAcrossRemyaApps => 'Remy\'a のアプリで共有されます。';

  @override
  String get savedAccountAvatar => '保存済みのアカウントアバター';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return '保存済みのアバターを読み取れません: $error';
  }

  @override
  String get accountAvatar => 'アカウントアバター';

  @override
  String unableToLoadImage({required Object error}) {
    return '画像を読み込めません: $error';
  }

  @override
  String get cropAvatar => 'アバターを切り抜く';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'ドラッグで位置を調整。ピンチ、スクロール、またはスライダーで拡大します。';

  @override
  String get saveAvatar => 'アバターを保存';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'コードテーマを読み取れませんでした。$error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'このテーマを使えませんでした。$error';
  }

  @override
  String get codeThemes => 'コードテーマ';

  @override
  String get lightCodeTheme => 'ライトのコードテーマ';

  @override
  String get darkCodeTheme => 'ダークのコードテーマ';

  @override
  String get custom => 'カスタム';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      '未ダウンロードです。コードは Material の色で表示されます。';

  @override
  String get couldNotReadTheThemeFile => 'テーマファイルを読み取れませんでした。';

  @override
  String get download => 'ダウンロード';

  @override
  String get enterAnHttpsUrl => 'https:// の URL を入力';

  @override
  String get themeUrl => 'テーマ URL';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'VS Code テーマ（.json）または TextMate テーマ（.tmTheme）';

  @override
  String get light => 'ライト';

  @override
  String get dark => 'ダーク';

  @override
  String get timeAndDateFormats => '時刻と日付の形式';

  @override
  String get appliesToAllApps => '変更はすべての Remy\'a アプリに適用されます。';

  @override
  String get retry => '再試行';

  @override
  String get monday => '月曜日';

  @override
  String get sunday => '日曜日';

  @override
  String get saturday => '土曜日';

  @override
  String regionalFormat({required Object value}) {
    return '地域の形式（$value）';
  }

  @override
  String get timeFormat => '時刻の形式';

  @override
  String get n24Hour => '24時間制';

  @override
  String get n12Hour => '12時間制';

  @override
  String get firstDayOfWeek => '週の開始曜日';

  @override
  String get shortDate => '短い日付';

  @override
  String patternOf({required Object label}) {
    return '$label のパターン';
  }

  @override
  String preview({required String preview}) {
    return 'プレビュー: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'パターンの構文: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'ライセンスを読み込めません。';

  @override
  String get noLicensesFound => 'ライセンスが見つかりません。';

  @override
  String get materialTheme => 'Material テーマ';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Material テーマを読み取れませんでした。$error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Material テーマを保存できませんでした。$error';
  }

  @override
  String get accentColor => 'アクセントカラー';

  @override
  String get shades => '濃淡';

  @override
  String get colors => '色';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return '背景色を取得できませんでした。直前の色を保持します。$error';
  }

  @override
  String get themeMode => 'テーマモード';

  @override
  String get accentColorSource => 'アクセントカラーの取得元';

  @override
  String get fromBackground => '背景から';

  @override
  String get chooseColor => '色を選ぶ';

  @override
  String get materialStyleVariant => 'Material のスタイル';

  @override
  String get tonalSpot => 'トーナルスポット';

  @override
  String get fidelity => 'フィデリティ';

  @override
  String get monochrome => 'モノクローム';

  @override
  String get neutral => 'ニュートラル';

  @override
  String get vibrant => 'ビビッド';

  @override
  String get expressive => 'エクスプレッシブ';

  @override
  String get content => 'コンテンツ';

  @override
  String get rainbow => 'レインボー';

  @override
  String get fruitSalad => 'フルーツサラダ';

  @override
  String get contrast => 'コントラスト';

  @override
  String get standard => '標準';

  @override
  String get medium => '中';

  @override
  String get high => '高';

  @override
  String get loading => '読み込み中';

  @override
  String get connections => '接続';

  @override
  String get personalization => '個人設定';

  @override
  String get deviceSystem => 'デバイスとシステム';

  @override
  String get accountsPrivacy => 'アカウントとプライバシー';

  @override
  String get languageAccessibility => '言語とユーザー補助';

  @override
  String get findASetting => '設定を検索';

  @override
  String get clearSearch => '検索を消去';

  @override
  String get back => '戻る';

  @override
  String get decrease => '減らす';

  @override
  String get increase => '増やす';

  @override
  String get advanced => '詳細';

  @override
  String get close => '閉じる';

  @override
  String get displayFonts => '表示フォント';

  @override
  String get monospaceFonts => '等幅フォント';

  @override
  String get emojiFonts => '絵文字フォント';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'フォントを読み取れませんでした。$error';
  }

  @override
  String get fonts => 'フォント';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'フォントを保存できませんでした。$error';
  }

  @override
  String get addFont => 'フォントを追加';

  @override
  String get reset => 'リセット';

  @override
  String get done => '完了';

  @override
  String get notInstalled => '未インストール';

  @override
  String get moveUp => '上へ';

  @override
  String get remove => '削除';

  @override
  String get settingsServiceError => '設定サービスのエラー';

  @override
  String get language => '言語';

  @override
  String get systemLanguage => 'システムの言語';

  @override
  String languageError({required String error}) {
    return '言語を変更できませんでした: $error';
  }

  @override
  String get images => '画像';
}
