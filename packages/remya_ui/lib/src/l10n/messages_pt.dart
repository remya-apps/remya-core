// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'messages.dart';

// ignore_for_file: type=lint

/// The translations for Portuguese (`pt`).
class RemyaUiMessagesPt extends RemyaUiMessages {
  RemyaUiMessagesPt([String locale = 'pt']) : super(locale);

  @override
  String get sans => 'Sem serifa';

  @override
  String get serif => 'Com serifa';

  @override
  String get monospace => 'Monoespaçada';

  @override
  String get font => 'Fonte';

  @override
  String get searchFonts => 'Pesquisar fontes';

  @override
  String get noMatchingFonts => 'Nenhuma fonte correspondente';

  @override
  String get systemFontsCouldNotBeLoaded =>
      'Não foi possível carregar as fontes do sistema';

  @override
  String get cancel => 'Cancelar';

  @override
  String get noLatinLetters => 'Sem letras latinas';

  @override
  String couldNotReadTimeAndDateFormats({required Object failure}) {
    return 'Não foi possível ler os formatos de data e hora: $failure';
  }

  @override
  String couldNotSaveTimeAndDateFormats({required Object failure}) {
    return 'Não foi possível salvar os formatos de data e hora: $failure';
  }

  @override
  String invalidTimeAndDateFormats({required String message}) {
    return 'Formatos de data e hora inválidos: $message';
  }

  @override
  String get justNow => 'agora';

  @override
  String minAgo({required int minutes}) {
    return 'há $minutes min';
  }

  @override
  String hAgo({required int hours}) {
    return 'há $hours h';
  }

  @override
  String get yesterday => 'ontem';

  @override
  String daysAgo({required int days}) {
    String _temp0 = intl.Intl.pluralLogic(
      days,
      locale: localeName,
      other: 'há $days dias',
      one: 'há $days dia',
    );
    return '$_temp0';
  }

  @override
  String get lastWeek => 'semana passada';

  @override
  String itemCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count itens',
      one: '$count item',
    );
    return '$_temp0';
  }

  @override
  String itemCountOrMore({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count+ itens',
      one: '$count+ item',
    );
    return '$_temp0';
  }

  @override
  String get emptyFolder => 'Pasta vazia';

  @override
  String get place => 'Local';

  @override
  String get folder => 'Pasta';

  @override
  String executable({required String mime}) {
    return '$mime (executável)';
  }

  @override
  String get symbolicLink => 'Link simbólico';

  @override
  String get executableFile => 'Arquivo executável';

  @override
  String get file => 'Arquivo';

  @override
  String get type => 'Tipo';

  @override
  String get size => 'Tamanho';

  @override
  String get modified => 'Modificado';

  @override
  String get hidden => 'Oculto';

  @override
  String get yes => 'Sim';

  @override
  String get loadingPreview => 'Carregando prévia';

  @override
  String get empty => 'Vazio';

  @override
  String lineCount({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count linhas',
      one: '$count linha',
    );
    return '$_temp0';
  }

  @override
  String lineRange({required Object start, required Object end}) {
    return 'Linhas $start–$end';
  }

  @override
  String lineNumber({required Object number}) {
    return 'Linha $number';
  }

  @override
  String get emptyFile => 'Arquivo vazio';

  @override
  String get image => 'Imagem';

  @override
  String get imagePreviewExceeds4MibLimit =>
      'A prévia da imagem passa de 4 MiB';

  @override
  String get imagePreviewUnavailable => 'Prévia da imagem indisponível';

  @override
  String moreCount({required Object count}) {
    return '+$count a mais';
  }

  @override
  String get moreItems => 'Mais itens…';

  @override
  String moreLines({required int count}) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '+$count linhas a mais',
      one: '+$count linha a mais',
    );
    return '$_temp0';
  }

  @override
  String get unableToOpenTheRepository =>
      'Não foi possível abrir o repositório.';

  @override
  String get repository => 'Repositório';

  @override
  String get thirdPartyLicenses => 'Licenças de terceiros';

  @override
  String get viewLicensesForFlutterAndDependencies =>
      'Ver licenças do Flutter e das dependências';

  @override
  String get projectLicense => 'Licença do projeto';

  @override
  String unableToSelectAvatar({required Object error}) {
    return 'Não foi possível selecionar o avatar: $error';
  }

  @override
  String get changeAvatar => 'Alterar avatar';

  @override
  String get sharedAcrossRemyaApps =>
      'Compartilhado entre os aplicativos Remy\'a.';

  @override
  String get savedAccountAvatar => 'Avatar salvo da conta';

  @override
  String unableToReadSavedAvatar({required String error}) {
    return 'Não foi possível ler o avatar salvo: $error';
  }

  @override
  String get accountAvatar => 'Avatar da conta';

  @override
  String unableToLoadImage({required Object error}) {
    return 'Não foi possível carregar a imagem: $error';
  }

  @override
  String get cropAvatar => 'Recortar avatar';

  @override
  String get dragToRepositionPinchScrollOrUse =>
      'Arraste para reposicionar. Use pinça, rolagem ou o controle deslizante para ampliar.';

  @override
  String get saveAvatar => 'Salvar avatar';

  @override
  String couldNotReadTheCodeThemes({required Object error}) {
    return 'Não foi possível ler os temas de código. $error';
  }

  @override
  String couldNotUseThisTheme({required Object error}) {
    return 'Não foi possível usar este tema. $error';
  }

  @override
  String get codeThemes => 'Temas de código';

  @override
  String get lightCodeTheme => 'Tema de código claro';

  @override
  String get darkCodeTheme => 'Tema de código escuro';

  @override
  String get custom => 'Personalizado';

  @override
  String get notDownloadedCodeShowsMaterialColors =>
      'Não baixado. O código mostra as cores do Material.';

  @override
  String get couldNotReadTheThemeFile =>
      'Não foi possível ler o arquivo do tema.';

  @override
  String get download => 'Baixar';

  @override
  String get enterAnHttpsUrl => 'Informe uma URL https://';

  @override
  String get themeUrl => 'URL do tema';

  @override
  String get aVsCodeThemeJsonOrTextmate =>
      'Um tema do VS Code (.json) ou do TextMate (.tmTheme)';

  @override
  String get light => 'Claro';

  @override
  String get dark => 'Escuro';

  @override
  String get timeAndDateFormats => 'Formatos de data e hora';

  @override
  String get appliesToAllApps =>
      'As alterações valem para todos os aplicativos Remy\'a.';

  @override
  String get retry => 'Tentar novamente';

  @override
  String get monday => 'Segunda-feira';

  @override
  String get sunday => 'Domingo';

  @override
  String get saturday => 'Sábado';

  @override
  String regionalFormat({required Object value}) {
    return 'Formato regional ($value)';
  }

  @override
  String get timeFormat => 'Formato da hora';

  @override
  String get n24Hour => '24 horas';

  @override
  String get n12Hour => '12 horas';

  @override
  String get firstDayOfWeek => 'Primeiro dia da semana';

  @override
  String get shortDate => 'Data curta';

  @override
  String patternOf({required Object label}) {
    return 'Padrão de $label';
  }

  @override
  String preview({required String preview}) {
    return 'Prévia: $preview';
  }

  @override
  String get patternSyntaxUnicodeUts35 => 'Sintaxe do padrão: Unicode UTS #35';

  @override
  String get unableToLoadLicenses => 'Não foi possível carregar as licenças.';

  @override
  String get noLicensesFound => 'Nenhuma licença encontrada.';

  @override
  String get materialTheme => 'Tema Material';

  @override
  String couldNotReadTheMaterialTheme({required Object error}) {
    return 'Não foi possível ler o tema Material. $error';
  }

  @override
  String couldNotSaveTheMaterialTheme({required Object error}) {
    return 'Não foi possível salvar o tema Material. $error';
  }

  @override
  String get accentColor => 'Cor de destaque';

  @override
  String get shades => 'Tons';

  @override
  String get colors => 'Cores';

  @override
  String couldNotSampleTheBackgroundTheLast({required String error}) {
    return 'Não foi possível ler a cor do plano de fundo. A última cor foi mantida. $error';
  }

  @override
  String get themeMode => 'Modo do tema';

  @override
  String get accentColorSource => 'Origem da cor de destaque';

  @override
  String get fromBackground => 'Do plano de fundo';

  @override
  String get chooseColor => 'Escolher cor';

  @override
  String get materialStyleVariant => 'Variante do estilo Material';

  @override
  String get tonalSpot => 'Mancha tonal';

  @override
  String get fidelity => 'Fidelidade';

  @override
  String get monochrome => 'Monocromático';

  @override
  String get neutral => 'Neutro';

  @override
  String get vibrant => 'Vibrante';

  @override
  String get expressive => 'Expressivo';

  @override
  String get content => 'Conteúdo';

  @override
  String get rainbow => 'Arco-íris';

  @override
  String get fruitSalad => 'Salada de frutas';

  @override
  String get contrast => 'Contraste';

  @override
  String get standard => 'Padrão';

  @override
  String get medium => 'Médio';

  @override
  String get high => 'Alto';

  @override
  String get loading => 'Carregando';

  @override
  String get connections => 'Conexões';

  @override
  String get personalization => 'Personalização';

  @override
  String get deviceSystem => 'Dispositivo e sistema';

  @override
  String get accountsPrivacy => 'Contas e privacidade';

  @override
  String get languageAccessibility => 'Idioma e acessibilidade';

  @override
  String get findASetting => 'Encontrar uma configuração';

  @override
  String get clearSearch => 'Limpar pesquisa';

  @override
  String get back => 'Voltar';

  @override
  String get decrease => 'Diminuir';

  @override
  String get increase => 'Aumentar';

  @override
  String get advanced => 'Avançado';

  @override
  String get close => 'Fechar';

  @override
  String get displayFonts => 'Fontes da interface';

  @override
  String get monospaceFonts => 'Fontes monoespaçadas';

  @override
  String get emojiFonts => 'Fontes de emoji';

  @override
  String couldNotReadTheFonts({required Object error}) {
    return 'Não foi possível ler as fontes. $error';
  }

  @override
  String get fonts => 'Fontes';

  @override
  String couldNotSaveTheFonts({required Object error}) {
    return 'Não foi possível salvar as fontes. $error';
  }

  @override
  String get addFont => 'Adicionar fonte';

  @override
  String get reset => 'Redefinir';

  @override
  String get done => 'Concluir';

  @override
  String get notInstalled => 'Não instalada';

  @override
  String get moveUp => 'Mover para cima';

  @override
  String get remove => 'Remover';

  @override
  String get settingsServiceError => 'Erro do serviço de configurações';

  @override
  String get language => 'Idioma';

  @override
  String get systemLanguage => 'Idioma do sistema';

  @override
  String languageError({required String error}) {
    return 'Não foi possível mudar o idioma: $error';
  }

  @override
  String get images => 'Imagens';
}
