import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:material_ui/material_ui.dart' show GlobalMaterialLocalizations;
import 'package:intl/intl.dart' as intl;

import 'messages_cs.dart';
import 'messages_de.dart';
import 'messages_en.dart';
import 'messages_es.dart';
import 'messages_fr.dart';
import 'messages_id.dart';
import 'messages_it.dart';
import 'messages_ja.dart';
import 'messages_ko.dart';
import 'messages_nl.dart';
import 'messages_pl.dart';
import 'messages_pt.dart';
import 'messages_ru.dart';
import 'messages_sv.dart';
import 'messages_th.dart';
import 'messages_tr.dart';
import 'messages_uk.dart';
import 'messages_vi.dart';
import 'messages_zh.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of RemyaUiMessages
/// returned by `RemyaUiMessages.of(context)`.
///
/// Applications need to include `RemyaUiMessages.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'l10n/messages.dart';
///
/// return MaterialApp(
///   localizationsDelegates: RemyaUiMessages.localizationsDelegates,
///   supportedLocales: RemyaUiMessages.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the RemyaUiMessages.supportedLocales
/// property.
abstract class RemyaUiMessages {
  RemyaUiMessages(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static RemyaUiMessages of(BuildContext context) {
    return Localizations.of<RemyaUiMessages>(context, RemyaUiMessages)!;
  }

  static const LocalizationsDelegate<RemyaUiMessages> delegate =
      _RemyaUiMessagesDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegates.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        ...GlobalMaterialLocalizations.delegates,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[
    Locale('cs'),
    Locale('de'),
    Locale('en'),
    Locale('es'),
    Locale('fr'),
    Locale('id'),
    Locale('it'),
    Locale('ja'),
    Locale('ko'),
    Locale('nl'),
    Locale('pl'),
    Locale('pt'),
    Locale('ru'),
    Locale('sv'),
    Locale('th'),
    Locale('tr'),
    Locale('uk'),
    Locale('vi'),
    Locale('zh'),
    Locale.fromSubtags(languageCode: 'zh', scriptCode: 'Hant'),
  ];

  /// No description provided for @sans.
  ///
  /// In en, this message translates to:
  /// **'Sans'**
  String get sans;

  /// No description provided for @serif.
  ///
  /// In en, this message translates to:
  /// **'Serif'**
  String get serif;

  /// No description provided for @monospace.
  ///
  /// In en, this message translates to:
  /// **'Monospace'**
  String get monospace;

  /// No description provided for @font.
  ///
  /// In en, this message translates to:
  /// **'Font'**
  String get font;

  /// No description provided for @searchFonts.
  ///
  /// In en, this message translates to:
  /// **'Search fonts'**
  String get searchFonts;

  /// No description provided for @noMatchingFonts.
  ///
  /// In en, this message translates to:
  /// **'No matching fonts'**
  String get noMatchingFonts;

  /// No description provided for @systemFontsCouldNotBeLoaded.
  ///
  /// In en, this message translates to:
  /// **'System fonts could not be loaded'**
  String get systemFontsCouldNotBeLoaded;

  /// No description provided for @cancel.
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get cancel;

  /// No description provided for @noLatinLetters.
  ///
  /// In en, this message translates to:
  /// **'No Latin letters'**
  String get noLatinLetters;

  /// No description provided for @couldNotReadTimeAndDateFormats.
  ///
  /// In en, this message translates to:
  /// **'Could not read time and date formats: {failure}'**
  String couldNotReadTimeAndDateFormats({required Object failure});

  /// No description provided for @couldNotSaveTimeAndDateFormats.
  ///
  /// In en, this message translates to:
  /// **'Could not save time and date formats: {failure}'**
  String couldNotSaveTimeAndDateFormats({required Object failure});

  /// No description provided for @invalidTimeAndDateFormats.
  ///
  /// In en, this message translates to:
  /// **'Invalid time and date formats: {message}'**
  String invalidTimeAndDateFormats({required String message});

  /// No description provided for @justNow.
  ///
  /// In en, this message translates to:
  /// **'just now'**
  String get justNow;

  /// No description provided for @minAgo.
  ///
  /// In en, this message translates to:
  /// **'{minutes} min ago'**
  String minAgo({required int minutes});

  /// No description provided for @hAgo.
  ///
  /// In en, this message translates to:
  /// **'{hours} h ago'**
  String hAgo({required int hours});

  /// No description provided for @yesterday.
  ///
  /// In en, this message translates to:
  /// **'yesterday'**
  String get yesterday;

  /// No description provided for @daysAgo.
  ///
  /// In en, this message translates to:
  /// **'{days, plural, =1{{days} day ago} other{{days} days ago}}'**
  String daysAgo({required int days});

  /// No description provided for @lastWeek.
  ///
  /// In en, this message translates to:
  /// **'last week'**
  String get lastWeek;

  /// No description provided for @itemCount.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 item} other{{count} items}}'**
  String itemCount({required int count});

  /// No description provided for @itemCountOrMore.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, other{{count}+ items}}'**
  String itemCountOrMore({required int count});

  /// No description provided for @emptyFolder.
  ///
  /// In en, this message translates to:
  /// **'Empty folder'**
  String get emptyFolder;

  /// No description provided for @place.
  ///
  /// In en, this message translates to:
  /// **'Place'**
  String get place;

  /// No description provided for @folder.
  ///
  /// In en, this message translates to:
  /// **'Folder'**
  String get folder;

  /// No description provided for @executable.
  ///
  /// In en, this message translates to:
  /// **'{mime} (executable)'**
  String executable({required String mime});

  /// No description provided for @symbolicLink.
  ///
  /// In en, this message translates to:
  /// **'Symbolic link'**
  String get symbolicLink;

  /// No description provided for @executableFile.
  ///
  /// In en, this message translates to:
  /// **'Executable file'**
  String get executableFile;

  /// No description provided for @file.
  ///
  /// In en, this message translates to:
  /// **'File'**
  String get file;

  /// No description provided for @type.
  ///
  /// In en, this message translates to:
  /// **'Type'**
  String get type;

  /// No description provided for @size.
  ///
  /// In en, this message translates to:
  /// **'Size'**
  String get size;

  /// No description provided for @modified.
  ///
  /// In en, this message translates to:
  /// **'Modified'**
  String get modified;

  /// No description provided for @hidden.
  ///
  /// In en, this message translates to:
  /// **'Hidden'**
  String get hidden;

  /// No description provided for @yes.
  ///
  /// In en, this message translates to:
  /// **'Yes'**
  String get yes;

  /// No description provided for @loadingPreview.
  ///
  /// In en, this message translates to:
  /// **'Loading preview'**
  String get loadingPreview;

  /// No description provided for @empty.
  ///
  /// In en, this message translates to:
  /// **'Empty'**
  String get empty;

  /// No description provided for @lineCount.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 line} other{{count} lines}}'**
  String lineCount({required int count});

  /// No description provided for @lineRange.
  ///
  /// In en, this message translates to:
  /// **'Lines {start}–{end}'**
  String lineRange({required Object start, required Object end});

  /// No description provided for @lineNumber.
  ///
  /// In en, this message translates to:
  /// **'Line {number}'**
  String lineNumber({required Object number});

  /// No description provided for @emptyFile.
  ///
  /// In en, this message translates to:
  /// **'Empty file'**
  String get emptyFile;

  /// No description provided for @image.
  ///
  /// In en, this message translates to:
  /// **'Image'**
  String get image;

  /// No description provided for @imagePreviewExceeds4MibLimit.
  ///
  /// In en, this message translates to:
  /// **'Image preview exceeds 4 MiB limit'**
  String get imagePreviewExceeds4MibLimit;

  /// No description provided for @imagePreviewUnavailable.
  ///
  /// In en, this message translates to:
  /// **'Image preview unavailable'**
  String get imagePreviewUnavailable;

  /// No description provided for @moreCount.
  ///
  /// In en, this message translates to:
  /// **'+{count} more'**
  String moreCount({required Object count});

  /// No description provided for @moreItems.
  ///
  /// In en, this message translates to:
  /// **'More items…'**
  String get moreItems;

  /// No description provided for @moreLines.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{+1 more line} other{+{count} more lines}}'**
  String moreLines({required int count});

  /// No description provided for @unableToOpenTheRepository.
  ///
  /// In en, this message translates to:
  /// **'Unable to open the repository.'**
  String get unableToOpenTheRepository;

  /// No description provided for @repository.
  ///
  /// In en, this message translates to:
  /// **'Repository'**
  String get repository;

  /// No description provided for @thirdPartyLicenses.
  ///
  /// In en, this message translates to:
  /// **'Third-party licenses'**
  String get thirdPartyLicenses;

  /// No description provided for @viewLicensesForFlutterAndDependencies.
  ///
  /// In en, this message translates to:
  /// **'View licenses for Flutter and dependencies'**
  String get viewLicensesForFlutterAndDependencies;

  /// No description provided for @projectLicense.
  ///
  /// In en, this message translates to:
  /// **'Project license'**
  String get projectLicense;

  /// No description provided for @unableToSelectAvatar.
  ///
  /// In en, this message translates to:
  /// **'Unable to select avatar: {error}'**
  String unableToSelectAvatar({required Object error});

  /// No description provided for @changeAvatar.
  ///
  /// In en, this message translates to:
  /// **'Change avatar'**
  String get changeAvatar;

  /// No description provided for @sharedAcrossRemyaApps.
  ///
  /// In en, this message translates to:
  /// **'Shared across Remy\'a apps.'**
  String get sharedAcrossRemyaApps;

  /// No description provided for @savedAccountAvatar.
  ///
  /// In en, this message translates to:
  /// **'Saved account avatar'**
  String get savedAccountAvatar;

  /// No description provided for @unableToReadSavedAvatar.
  ///
  /// In en, this message translates to:
  /// **'Unable to read saved avatar: {error}'**
  String unableToReadSavedAvatar({required String error});

  /// No description provided for @accountAvatar.
  ///
  /// In en, this message translates to:
  /// **'Account avatar'**
  String get accountAvatar;

  /// No description provided for @unableToLoadImage.
  ///
  /// In en, this message translates to:
  /// **'Unable to load image: {error}'**
  String unableToLoadImage({required Object error});

  /// No description provided for @cropAvatar.
  ///
  /// In en, this message translates to:
  /// **'Crop avatar'**
  String get cropAvatar;

  /// No description provided for @dragToRepositionPinchScrollOrUse.
  ///
  /// In en, this message translates to:
  /// **'Drag to reposition. Pinch, scroll or use the slider to zoom.'**
  String get dragToRepositionPinchScrollOrUse;

  /// No description provided for @saveAvatar.
  ///
  /// In en, this message translates to:
  /// **'Save avatar'**
  String get saveAvatar;

  /// No description provided for @couldNotReadTheCodeThemes.
  ///
  /// In en, this message translates to:
  /// **'Could not read the code themes. {error}'**
  String couldNotReadTheCodeThemes({required Object error});

  /// No description provided for @couldNotUseThisTheme.
  ///
  /// In en, this message translates to:
  /// **'Could not use this theme. {error}'**
  String couldNotUseThisTheme({required Object error});

  /// No description provided for @codeThemes.
  ///
  /// In en, this message translates to:
  /// **'Code themes'**
  String get codeThemes;

  /// No description provided for @lightCodeTheme.
  ///
  /// In en, this message translates to:
  /// **'Light code theme'**
  String get lightCodeTheme;

  /// No description provided for @darkCodeTheme.
  ///
  /// In en, this message translates to:
  /// **'Dark code theme'**
  String get darkCodeTheme;

  /// No description provided for @custom.
  ///
  /// In en, this message translates to:
  /// **'Custom'**
  String get custom;

  /// No description provided for @notDownloadedCodeShowsMaterialColors.
  ///
  /// In en, this message translates to:
  /// **'Not downloaded. Code shows Material colors.'**
  String get notDownloadedCodeShowsMaterialColors;

  /// No description provided for @couldNotReadTheThemeFile.
  ///
  /// In en, this message translates to:
  /// **'Could not read the theme file.'**
  String get couldNotReadTheThemeFile;

  /// No description provided for @download.
  ///
  /// In en, this message translates to:
  /// **'Download'**
  String get download;

  /// No description provided for @enterAnHttpsUrl.
  ///
  /// In en, this message translates to:
  /// **'Enter an https:// URL'**
  String get enterAnHttpsUrl;

  /// No description provided for @themeUrl.
  ///
  /// In en, this message translates to:
  /// **'Theme URL'**
  String get themeUrl;

  /// No description provided for @aVsCodeThemeJsonOrTextmate.
  ///
  /// In en, this message translates to:
  /// **'A VS Code theme (.json) or TextMate theme (.tmTheme)'**
  String get aVsCodeThemeJsonOrTextmate;

  /// No description provided for @light.
  ///
  /// In en, this message translates to:
  /// **'Light'**
  String get light;

  /// No description provided for @dark.
  ///
  /// In en, this message translates to:
  /// **'Dark'**
  String get dark;

  /// No description provided for @timeAndDateFormats.
  ///
  /// In en, this message translates to:
  /// **'Time and date formats'**
  String get timeAndDateFormats;

  /// No description provided for @appliesToAllApps.
  ///
  /// In en, this message translates to:
  /// **'Changes apply to all Remy\'a apps.'**
  String get appliesToAllApps;

  /// No description provided for @retry.
  ///
  /// In en, this message translates to:
  /// **'Retry'**
  String get retry;

  /// No description provided for @monday.
  ///
  /// In en, this message translates to:
  /// **'Monday'**
  String get monday;

  /// No description provided for @sunday.
  ///
  /// In en, this message translates to:
  /// **'Sunday'**
  String get sunday;

  /// No description provided for @saturday.
  ///
  /// In en, this message translates to:
  /// **'Saturday'**
  String get saturday;

  /// No description provided for @regionalFormat.
  ///
  /// In en, this message translates to:
  /// **'Regional format ({value})'**
  String regionalFormat({required Object value});

  /// No description provided for @timeFormat.
  ///
  /// In en, this message translates to:
  /// **'Time format'**
  String get timeFormat;

  /// No description provided for @n24Hour.
  ///
  /// In en, this message translates to:
  /// **'24-hour'**
  String get n24Hour;

  /// No description provided for @n12Hour.
  ///
  /// In en, this message translates to:
  /// **'12-hour'**
  String get n12Hour;

  /// No description provided for @firstDayOfWeek.
  ///
  /// In en, this message translates to:
  /// **'First day of week'**
  String get firstDayOfWeek;

  /// No description provided for @shortDate.
  ///
  /// In en, this message translates to:
  /// **'Short date'**
  String get shortDate;

  /// No description provided for @patternOf.
  ///
  /// In en, this message translates to:
  /// **'{label} pattern'**
  String patternOf({required Object label});

  /// No description provided for @preview.
  ///
  /// In en, this message translates to:
  /// **'Preview: {preview}'**
  String preview({required String preview});

  /// No description provided for @patternSyntaxUnicodeUts35.
  ///
  /// In en, this message translates to:
  /// **'Pattern syntax: Unicode UTS #35'**
  String get patternSyntaxUnicodeUts35;

  /// No description provided for @unableToLoadLicenses.
  ///
  /// In en, this message translates to:
  /// **'Unable to load licenses.'**
  String get unableToLoadLicenses;

  /// No description provided for @noLicensesFound.
  ///
  /// In en, this message translates to:
  /// **'No licenses found.'**
  String get noLicensesFound;

  /// No description provided for @materialTheme.
  ///
  /// In en, this message translates to:
  /// **'Material theme'**
  String get materialTheme;

  /// No description provided for @couldNotReadTheMaterialTheme.
  ///
  /// In en, this message translates to:
  /// **'Could not read the Material theme. {error}'**
  String couldNotReadTheMaterialTheme({required Object error});

  /// No description provided for @couldNotSaveTheMaterialTheme.
  ///
  /// In en, this message translates to:
  /// **'Could not save the Material theme. {error}'**
  String couldNotSaveTheMaterialTheme({required Object error});

  /// No description provided for @accentColor.
  ///
  /// In en, this message translates to:
  /// **'Accent color'**
  String get accentColor;

  /// No description provided for @shades.
  ///
  /// In en, this message translates to:
  /// **'Shades'**
  String get shades;

  /// No description provided for @colors.
  ///
  /// In en, this message translates to:
  /// **'Colors'**
  String get colors;

  /// No description provided for @couldNotSampleTheBackgroundTheLast.
  ///
  /// In en, this message translates to:
  /// **'Could not sample the background. The last color is kept. {error}'**
  String couldNotSampleTheBackgroundTheLast({required String error});

  /// No description provided for @themeMode.
  ///
  /// In en, this message translates to:
  /// **'Theme mode'**
  String get themeMode;

  /// No description provided for @accentColorSource.
  ///
  /// In en, this message translates to:
  /// **'Accent color source'**
  String get accentColorSource;

  /// No description provided for @fromBackground.
  ///
  /// In en, this message translates to:
  /// **'From background'**
  String get fromBackground;

  /// No description provided for @chooseColor.
  ///
  /// In en, this message translates to:
  /// **'Choose color'**
  String get chooseColor;

  /// No description provided for @materialStyleVariant.
  ///
  /// In en, this message translates to:
  /// **'Material style variant'**
  String get materialStyleVariant;

  /// No description provided for @tonalSpot.
  ///
  /// In en, this message translates to:
  /// **'Tonal spot'**
  String get tonalSpot;

  /// No description provided for @fidelity.
  ///
  /// In en, this message translates to:
  /// **'Fidelity'**
  String get fidelity;

  /// No description provided for @monochrome.
  ///
  /// In en, this message translates to:
  /// **'Monochrome'**
  String get monochrome;

  /// No description provided for @neutral.
  ///
  /// In en, this message translates to:
  /// **'Neutral'**
  String get neutral;

  /// No description provided for @vibrant.
  ///
  /// In en, this message translates to:
  /// **'Vibrant'**
  String get vibrant;

  /// No description provided for @expressive.
  ///
  /// In en, this message translates to:
  /// **'Expressive'**
  String get expressive;

  /// No description provided for @content.
  ///
  /// In en, this message translates to:
  /// **'Content'**
  String get content;

  /// No description provided for @rainbow.
  ///
  /// In en, this message translates to:
  /// **'Rainbow'**
  String get rainbow;

  /// No description provided for @fruitSalad.
  ///
  /// In en, this message translates to:
  /// **'Fruit salad'**
  String get fruitSalad;

  /// No description provided for @contrast.
  ///
  /// In en, this message translates to:
  /// **'Contrast'**
  String get contrast;

  /// No description provided for @standard.
  ///
  /// In en, this message translates to:
  /// **'Standard'**
  String get standard;

  /// No description provided for @medium.
  ///
  /// In en, this message translates to:
  /// **'Medium'**
  String get medium;

  /// No description provided for @high.
  ///
  /// In en, this message translates to:
  /// **'High'**
  String get high;

  /// No description provided for @loading.
  ///
  /// In en, this message translates to:
  /// **'Loading'**
  String get loading;

  /// No description provided for @connections.
  ///
  /// In en, this message translates to:
  /// **'Connections'**
  String get connections;

  /// No description provided for @personalization.
  ///
  /// In en, this message translates to:
  /// **'Personalization'**
  String get personalization;

  /// No description provided for @deviceSystem.
  ///
  /// In en, this message translates to:
  /// **'Device & system'**
  String get deviceSystem;

  /// No description provided for @accountsPrivacy.
  ///
  /// In en, this message translates to:
  /// **'Accounts & privacy'**
  String get accountsPrivacy;

  /// No description provided for @languageAccessibility.
  ///
  /// In en, this message translates to:
  /// **'Language & accessibility'**
  String get languageAccessibility;

  /// No description provided for @findASetting.
  ///
  /// In en, this message translates to:
  /// **'Find a setting'**
  String get findASetting;

  /// No description provided for @clearSearch.
  ///
  /// In en, this message translates to:
  /// **'Clear search'**
  String get clearSearch;

  /// No description provided for @back.
  ///
  /// In en, this message translates to:
  /// **'Back'**
  String get back;

  /// No description provided for @decrease.
  ///
  /// In en, this message translates to:
  /// **'Decrease'**
  String get decrease;

  /// No description provided for @increase.
  ///
  /// In en, this message translates to:
  /// **'Increase'**
  String get increase;

  /// No description provided for @advanced.
  ///
  /// In en, this message translates to:
  /// **'Advanced'**
  String get advanced;

  /// No description provided for @close.
  ///
  /// In en, this message translates to:
  /// **'Close'**
  String get close;

  /// No description provided for @displayFonts.
  ///
  /// In en, this message translates to:
  /// **'Display fonts'**
  String get displayFonts;

  /// No description provided for @monospaceFonts.
  ///
  /// In en, this message translates to:
  /// **'Monospace fonts'**
  String get monospaceFonts;

  /// No description provided for @emojiFonts.
  ///
  /// In en, this message translates to:
  /// **'Emoji fonts'**
  String get emojiFonts;

  /// No description provided for @couldNotReadTheFonts.
  ///
  /// In en, this message translates to:
  /// **'Could not read the fonts. {error}'**
  String couldNotReadTheFonts({required Object error});

  /// No description provided for @fonts.
  ///
  /// In en, this message translates to:
  /// **'Fonts'**
  String get fonts;

  /// No description provided for @couldNotSaveTheFonts.
  ///
  /// In en, this message translates to:
  /// **'Could not save the fonts. {error}'**
  String couldNotSaveTheFonts({required Object error});

  /// No description provided for @addFont.
  ///
  /// In en, this message translates to:
  /// **'Add font'**
  String get addFont;

  /// No description provided for @reset.
  ///
  /// In en, this message translates to:
  /// **'Reset'**
  String get reset;

  /// No description provided for @done.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get done;

  /// No description provided for @notInstalled.
  ///
  /// In en, this message translates to:
  /// **'Not installed'**
  String get notInstalled;

  /// No description provided for @moveUp.
  ///
  /// In en, this message translates to:
  /// **'Move up'**
  String get moveUp;

  /// No description provided for @remove.
  ///
  /// In en, this message translates to:
  /// **'Remove'**
  String get remove;

  /// No description provided for @settingsServiceError.
  ///
  /// In en, this message translates to:
  /// **'Settings service error'**
  String get settingsServiceError;

  /// No description provided for @language.
  ///
  /// In en, this message translates to:
  /// **'Language'**
  String get language;

  /// No description provided for @systemLanguage.
  ///
  /// In en, this message translates to:
  /// **'System language'**
  String get systemLanguage;

  /// No description provided for @languageError.
  ///
  /// In en, this message translates to:
  /// **'Could not change the language: {error}'**
  String languageError({required String error});

  /// File type filter in a file chooser
  ///
  /// In en, this message translates to:
  /// **'Images'**
  String get images;
}

class _RemyaUiMessagesDelegate extends LocalizationsDelegate<RemyaUiMessages> {
  const _RemyaUiMessagesDelegate();

  @override
  Future<RemyaUiMessages> load(Locale locale) {
    return SynchronousFuture<RemyaUiMessages>(lookupRemyaUiMessages(locale));
  }

  @override
  bool isSupported(Locale locale) => <String>[
    'cs',
    'de',
    'en',
    'es',
    'fr',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'pl',
    'pt',
    'ru',
    'sv',
    'th',
    'tr',
    'uk',
    'vi',
    'zh',
  ].contains(locale.languageCode);

  @override
  bool shouldReload(_RemyaUiMessagesDelegate old) => false;
}

RemyaUiMessages lookupRemyaUiMessages(Locale locale) {
  // Lookup logic when language+script codes are specified.
  switch (locale.languageCode) {
    case 'zh':
      {
        switch (locale.scriptCode) {
          case 'Hant':
            return RemyaUiMessagesZhHant();
        }
        break;
      }
  }

  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'cs':
      return RemyaUiMessagesCs();
    case 'de':
      return RemyaUiMessagesDe();
    case 'en':
      return RemyaUiMessagesEn();
    case 'es':
      return RemyaUiMessagesEs();
    case 'fr':
      return RemyaUiMessagesFr();
    case 'id':
      return RemyaUiMessagesId();
    case 'it':
      return RemyaUiMessagesIt();
    case 'ja':
      return RemyaUiMessagesJa();
    case 'ko':
      return RemyaUiMessagesKo();
    case 'nl':
      return RemyaUiMessagesNl();
    case 'pl':
      return RemyaUiMessagesPl();
    case 'pt':
      return RemyaUiMessagesPt();
    case 'ru':
      return RemyaUiMessagesRu();
    case 'sv':
      return RemyaUiMessagesSv();
    case 'th':
      return RemyaUiMessagesTh();
    case 'tr':
      return RemyaUiMessagesTr();
    case 'uk':
      return RemyaUiMessagesUk();
    case 'vi':
      return RemyaUiMessagesVi();
    case 'zh':
      return RemyaUiMessagesZh();
  }

  throw FlutterError(
    'RemyaUiMessages.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
