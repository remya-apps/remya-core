// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Korean (`ko`).
class RemyaUiMessagesKo extends RemyaUiMessages {
  RemyaUiMessagesKo([String locale = 'ko']) : super(locale);

  @override
  String get sans => '산세리프';

  @override
  String get serif => '세리프';

  @override
  String get monospace => '고정폭';

  @override
  String get font => '글꼴';

  @override
  String get searchFonts => '글꼴 검색';

  @override
  String get noMatchingFonts => '일치하는 글꼴 없음';

  @override
  String get systemFontsCouldNotBeLoaded => '시스템 글꼴을 불러올 수 없음';

  @override
  String get cancel => '취소';

  @override
  String get noLatinLetters => '라틴 문자 없음';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return '시간 및 날짜 형식을 읽을 수 없습니다: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return '시간 및 날짜 형식을 저장할 수 없습니다: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return '잘못된 시간 및 날짜 형식: $message';
  }

  @override
  String get justNow => '방금';

  @override
  String minAgo({required int minutes}) {
    return '$minutes분 전';
  }

  @override
  String hAgo({required int hours}) {
    return '$hours시간 전';
  }

  @override
  String get yesterday => '어제';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: '$days일 전',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => '지난주';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '항목 $count개',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count개 이상',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => '빈 폴더';

  @override
  String get place => '장소';

  @override
  String get folder => '폴더';

  @override
  String executable({required String mime}) {
    return '$mime (실행 파일)';
  }

  @override
  String get symbolicLink => '심볼릭 링크';

  @override
  String get executableFile => '실행 파일';

  @override
  String get file => '파일';

  @override
  String get type => '유형';

  @override
  String get size => '크기';

  @override
  String get modified => '수정됨';

  @override
  String get hidden => '숨김';

  @override
  String get yes => '예';

  @override
  String get loadingPreview => '미리보기 로드 중';

  @override
  String get empty => '비어 있음';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count줄',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return '$start–$end행';
  }

  @override
  String lineNumber({required Object number}) {
    return '$number행';
  }

  @override
  String get emptyFile => '빈 파일';

  @override
  String get image => '이미지';

  @override
  String get imagePreviewExceeds4MibLimit => '이미지 미리보기가 4 MiB 한도를 넘음';

  @override
  String get imagePreviewUnavailable => '이미지 미리보기를 사용할 수 없음';

  @override
  String moreCount({required Object count}) {
    return '+$count개 더 보기';
  }

  @override
  String get moreItems => '항목 더 보기…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count줄',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository => '저장소를 열 수 없습니다.';

  @override
  String get repository => '저장소';

  @override
  String get thirdPartyLicenses => '서드파티 라이선스';

  @override
  String get viewLicensesForFlutterAndDependencies => 'Flutter와 종속 항목의 라이선스 보기';

  @override
  String get projectLicense => '프로젝트 라이선스';

  @override
  String unableToSelectAvatar({required Object error}) {
    return '아바타를 선택할 수 없습니다: $error';
  }

  @override
  String get changeAvatar => '아바타 변경';

  @override
  String get sharedAcrossRemyaApps => 'Remy\'a 앱에서 공유됩니다.';

  @override
  String get savedAccountAvatar => '저장된 계정 아바타';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return '저장된 아바타를 읽을 수 없습니다: $error';
  }

  @override
  String get accountAvatar => '계정 아바타';

  @override
  String unableToLoadImage({required Object error}) {
    return '이미지를 불러올 수 없습니다: $error';
  }

  @override
  String get cropAvatar => '아바타 자르기';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      '끌어 위치를 바꿉니다. 핀치, 스크롤 또는 슬라이더로 확대합니다.';

  @override
  String get saveAvatar => '아바타 저장';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return '코드 테마를 읽을 수 없습니다. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return '이 테마를 사용할 수 없습니다. $error';
  }

  @override
  String get codeThemes => '코드 테마';

  @override
  String get lightCodeTheme => '밝은 코드 테마';

  @override
  String get darkCodeTheme => '어두운 코드 테마';

  @override
  String get custom => '사용자 지정';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      '다운로드되지 않음. 코드는 Material 색을 표시합니다.';

  @override
  String get couldNotReadTheThemeFile => '테마 파일을 읽을 수 없습니다.';

  @override
  String get download => '다운로드';

  @override
  String get enterAnHttpsUrl => 'https:// URL을 입력합니다';

  @override
  String get themeUrl => '테마 URL';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'VS Code 테마 (.json) 또는 TextMate 테마 (.tmTheme)';

  @override
  String get light => '밝게';

  @override
  String get dark => '어둡게';

  @override
  String get timeAndDateFormats => '시간 및 날짜 형식';

  @override
  String get appliesToAllApps => '변경은 모든 Remy\'a 앱에 적용됩니다.';

  @override
  String get retry => '다시 시도';

  @override
  String get monday => '월요일';

  @override
  String get sunday => '일요일';

  @override
  String get saturday => '토요일';

  @override
  String regionalFormat({required Object value}) {
    return '지역 형식 ($value)';
  }

  @override
  String get timeFormat => '시간 형식';

  @override
  String get n24Hour => '24시간';

  @override
  String get n12Hour => '12시간';

  @override
  String get firstDayOfWeek => '한 주의 시작';

  @override
  String get shortDate => '짧은 날짜';

  @override
  String patternOf({required Object label}) {
    return '$label 패턴';
  }

  @override
  String preview({required String preview}) {
    return '미리보기: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => '패턴 구문: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => '라이선스를 불러올 수 없습니다.';

  @override
  String get noLicensesFound => '라이선스가 없습니다.';

  @override
  String get materialTheme => 'Material 테마';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Material 테마를 읽을 수 없습니다. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Material 테마를 저장할 수 없습니다. $error';
  }

  @override
  String get accentColor => '강조 색';

  @override
  String get shades => '명암';

  @override
  String get colors => '색';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return '배경을 샘플링할 수 없습니다. 마지막 색을 유지합니다. $error';
  }

  @override
  String get themeMode => '테마 모드';

  @override
  String get accentColorSource => '강조 색 소스';

  @override
  String get fromBackground => '배경에서';

  @override
  String get chooseColor => '색 선택';

  @override
  String get materialStyleVariant => 'Material 스타일 변형';

  @override
  String get tonalSpot => '톤 스폿';

  @override
  String get fidelity => '충실';

  @override
  String get monochrome => '단색';

  @override
  String get neutral => '중립';

  @override
  String get vibrant => '선명';

  @override
  String get expressive => '표현';

  @override
  String get content => '콘텐츠';

  @override
  String get rainbow => '무지개';

  @override
  String get fruitSalad => '과일 샐러드';

  @override
  String get contrast => '대비';

  @override
  String get standard => '표준';

  @override
  String get medium => '중간';

  @override
  String get high => '높음';

  @override
  String get loading => '로드 중';

  @override
  String get connections => '연결';

  @override
  String get personalization => '개인 설정';

  @override
  String get deviceSystem => '기기 및 시스템';

  @override
  String get accountsPrivacy => '계정 및 개인정보';

  @override
  String get languageAccessibility => '언어 및 접근성';

  @override
  String get findASetting => '설정 찾기';

  @override
  String get clearSearch => '검색 지우기';

  @override
  String get back => '뒤로';

  @override
  String get decrease => '줄이기';

  @override
  String get increase => '늘리기';

  @override
  String get advanced => '고급';

  @override
  String get close => '닫기';

  @override
  String get displayFonts => '표시 글꼴';

  @override
  String get monospaceFonts => '고정폭 글꼴';

  @override
  String get emojiFonts => '이모지 글꼴';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return '글꼴을 읽을 수 없습니다. $error';
  }

  @override
  String get fonts => '글꼴';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return '글꼴을 저장할 수 없습니다. $error';
  }

  @override
  String get addFont => '글꼴 추가';

  @override
  String get reset => '초기화';

  @override
  String get done => '완료';

  @override
  String get notInstalled => '설치되지 않음';

  @override
  String get moveUp => '위로 이동';

  @override
  String get remove => '제거';

  @override
  String get settingsServiceError => '설정 서비스 오류';

  @override
  String get language => '언어';

  @override
  String get systemLanguage => '시스템 언어';

  @override
  String languageError({required String error}) {
    return '언어를 바꿀 수 없습니다: $error';
  }

  @override
  String get images => '이미지';
}
