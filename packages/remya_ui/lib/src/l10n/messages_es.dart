// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Spanish Castilian (`es`).
class RemyaUiMessagesEs extends RemyaUiMessages {
  RemyaUiMessagesEs([String locale = 'es']) : super(locale);

  @override
  String get sans => 'Palo seco';

  @override
  String get serif => 'Con serifa';

  @override
  String get monospace => 'Monoespaciada';

  @override
  String get font => 'Fuente';

  @override
  String get searchFonts => 'Buscar fuentes';

  @override
  String get noMatchingFonts => 'Ninguna fuente coincidente';

  @override
  String get systemFontsCouldNotBeLoaded =>
      'No se han podido cargar las fuentes del sistema';

  @override
  String get cancel => 'Cancelar';

  @override
  String get noLatinLetters => 'Sin letras latinas';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'No se han podido leer los formatos de hora y fecha: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'No se han podido guardar los formatos de hora y fecha: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Formatos de hora y fecha no válidos: $message';
  }

  @override
  String get justNow => 'ahora mismo';

  @override
  String minAgo({required int minutes}) {
    return 'hace $minutes min';
  }

  @override
  String hAgo({required int hours}) {
    return 'hace $hours h';
  }

  @override
  String get yesterday => 'ayer';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: 'hace $days días',
      one: 'hace $days día',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'la semana pasada';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count elementos',
      one: '1 elemento',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ elementos',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Carpeta vacía';

  @override
  String get place => 'Lugar';

  @override
  String get folder => 'Carpeta';

  @override
  String executable({required String mime}) {
    return '$mime (ejecutable)';
  }

  @override
  String get symbolicLink => 'Enlace simbólico';

  @override
  String get executableFile => 'Archivo ejecutable';

  @override
  String get file => 'Archivo';

  @override
  String get type => 'Tipo';

  @override
  String get size => 'Tamaño';

  @override
  String get modified => 'Modificado';

  @override
  String get hidden => 'Oculto';

  @override
  String get yes => 'Sí';

  @override
  String get loadingPreview => 'Cargando la vista previa';

  @override
  String get empty => 'Vacío';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count líneas',
      one: '1 línea',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Líneas $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Línea $number';
  }

  @override
  String get emptyFile => 'Archivo vacío';

  @override
  String get image => 'Imagen';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'La vista previa de la imagen supera el límite de 4 MiB';

  @override
  String get imagePreviewUnavailable =>
      'Vista previa de la imagen no disponible';

  @override
  String moreCount({required Object count}) {
    return '+$count más';
  }

  @override
  String get moreItems => 'Más elementos…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count líneas más',
      one: '+1 línea más',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository =>
      'No se ha podido abrir el repositorio.';

  @override
  String get repository => 'Repositorio';

  @override
  String get thirdPartyLicenses => 'Licencias de terceros';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Ver las licencias de Flutter y las dependencias';

  @override
  String get projectLicense => 'Licencia del proyecto';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'No se ha podido seleccionar el avatar: $error';
  }

  @override
  String get changeAvatar => 'Cambiar avatar';

  @override
  String get sharedAcrossRemyaApps =>
      'Compartido entre las aplicaciones de Remy\'a.';

  @override
  String get savedAccountAvatar => 'Avatar de cuenta guardado';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'No se ha podido leer el avatar guardado: $error';
  }

  @override
  String get accountAvatar => 'Avatar de la cuenta';

  @override
  String unableToLoadImage({required Object error}) {
    return 'No se ha podido cargar la imagen: $error';
  }

  @override
  String get cropAvatar => 'Recortar avatar';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Arrastra para recolocar. Pellizca, desplázate o usa el control para ampliar.';

  @override
  String get saveAvatar => 'Guardar avatar';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'No se han podido leer los temas de código. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'No se ha podido usar este tema. $error';
  }

  @override
  String get codeThemes => 'Temas de código';

  @override
  String get lightCodeTheme => 'Tema de código claro';

  @override
  String get darkCodeTheme => 'Tema de código oscuro';

  @override
  String get custom => 'Personalizado';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Sin descargar. El código muestra los colores de Material.';

  @override
  String get couldNotReadTheThemeFile =>
      'No se ha podido leer el archivo del tema.';

  @override
  String get download => 'Descargar';

  @override
  String get enterAnHttpsUrl => 'Introduce una URL https://';

  @override
  String get themeUrl => 'URL del tema';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Un tema de VS Code (.json) o de TextMate (.tmTheme)';

  @override
  String get light => 'Claro';

  @override
  String get dark => 'Oscuro';

  @override
  String get timeAndDateFormats => 'Formatos de hora y fecha';

  @override
  String get appliesToAllApps =>
      'Los cambios se aplican a todas las aplicaciones de Remy\'a.';

  @override
  String get retry => 'Reintentar';

  @override
  String get monday => 'Lunes';

  @override
  String get sunday => 'Domingo';

  @override
  String get saturday => 'Sábado';

  @override
  String regionalFormat({required Object value}) {
    return 'Formato regional ($value)';
  }

  @override
  String get timeFormat => 'Formato de hora';

  @override
  String get n24Hour => '24 horas';

  @override
  String get n12Hour => '12 horas';

  @override
  String get firstDayOfWeek => 'Primer día de la semana';

  @override
  String get shortDate => 'Fecha corta';

  @override
  String patternOf({required Object label}) {
    return 'Patrón de $label';
  }

  @override
  String preview({required String preview}) {
    return 'Vista previa: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 =>
      'Sintaxis del patrón: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'No se han podido cargar las licencias.';

  @override
  String get noLicensesFound => 'No se han encontrado licencias.';

  @override
  String get materialTheme => 'Tema Material';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'No se ha podido leer el tema Material. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'No se ha podido guardar el tema Material. $error';
  }

  @override
  String get accentColor => 'Color de acento';

  @override
  String get shades => 'Tonos';

  @override
  String get colors => 'Colores';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'No se ha podido muestrear el fondo. Se conserva el último color. $error';
  }

  @override
  String get themeMode => 'Modo del tema';

  @override
  String get accentColorSource => 'Origen del color de acento';

  @override
  String get fromBackground => 'Del fondo';

  @override
  String get chooseColor => 'Elegir color';

  @override
  String get materialStyleVariant => 'Variante de estilo Material';

  @override
  String get tonalSpot => 'Mancha tonal';

  @override
  String get fidelity => 'Fidelidad';

  @override
  String get monochrome => 'Monocromo';

  @override
  String get neutral => 'Neutro';

  @override
  String get vibrant => 'Vibrante';

  @override
  String get expressive => 'Expresivo';

  @override
  String get content => 'Contenido';

  @override
  String get rainbow => 'Arcoíris';

  @override
  String get fruitSalad => 'Ensalada de frutas';

  @override
  String get contrast => 'Contraste';

  @override
  String get standard => 'Estándar';

  @override
  String get medium => 'Medio';

  @override
  String get high => 'Alto';

  @override
  String get loading => 'Cargando';

  @override
  String get connections => 'Conexiones';

  @override
  String get personalization => 'Personalización';

  @override
  String get deviceSystem => 'Dispositivo y sistema';

  @override
  String get accountsPrivacy => 'Cuentas y privacidad';

  @override
  String get languageAccessibility => 'Idioma y accesibilidad';

  @override
  String get findASetting => 'Buscar un ajuste';

  @override
  String get clearSearch => 'Borrar la búsqueda';

  @override
  String get back => 'Atrás';

  @override
  String get decrease => 'Reducir';

  @override
  String get increase => 'Aumentar';

  @override
  String get advanced => 'Avanzado';

  @override
  String get close => 'Cerrar';

  @override
  String get displayFonts => 'Fuentes de pantalla';

  @override
  String get monospaceFonts => 'Fuentes monoespaciadas';

  @override
  String get emojiFonts => 'Fuentes de emoji';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'No se han podido leer las fuentes. $error';
  }

  @override
  String get fonts => 'Fuentes';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'No se han podido guardar las fuentes. $error';
  }

  @override
  String get addFont => 'Añadir fuente';

  @override
  String get reset => 'Restablecer';

  @override
  String get done => 'Hecho';

  @override
  String get notInstalled => 'No instalada';

  @override
  String get moveUp => 'Subir';

  @override
  String get remove => 'Quitar';

  @override
  String get settingsServiceError => 'Error del servicio de configuración';

  @override
  String get language => 'Idioma';

  @override
  String get systemLanguage => 'Idioma del sistema';

  @override
  String languageError({required String error}) {
    return 'No se ha podido cambiar el idioma: $error';
  }

  @override
  String get images => 'Imágenes';
}
