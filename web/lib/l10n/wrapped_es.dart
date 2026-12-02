// Textos del Wrapped.
import '../format.dart';

class TW {
  TW._();
  static const titulo = 'Wrapped';
  static const explica = 'Tu resumen anual animado, con pruebas y tu música de fondo.';
  static const sinAnios = 'Todavía no hay escuchas. Cuando las haya, aquí aparecerá tu Wrapped.';
  static const definitivo = 'Definitivo';
  static const vistaPrevia = 'Vista previa';
  static const sinGenerar = 'Se genera al abrirlo';
  static const desactualizado = 'Hay escuchas nuevas de este año';
  static const rehacer = 'Rehacer';
  static const ver = 'Ver';
  static const generar = 'Generar';
  static String escuchasAnio(String n) => '$n escuchas';
  static const vistaPreviaExplica = 'Vista previa: el definitivo se genera el 1 de enero.';
  static const generando = 'Preparando tu año…';

  // Inicio
  static String tuWrapped(int y) => 'Tu $y en música';
  static const subeVolumen = 'Con música de tu Navidrome. Sube el volumen.';
  static const anterior = 'Diapositiva anterior';
  static const sinMusica = 'Tus canciones no están en Navidrome: esta vez irá sin música.';
  static const empezar = 'Empezar';

  // Diapositivas
  static String hola(String u) => 'Hola, $u.';
  static const intro2 = 'Esto es lo que más ha sonado en tu año.';
  static String lePisteAlPlay(int y) => 'En $y le diste al play';
  static const veces = 'veces';
  static String frenteA(String pct, bool up, int y) => 'Un $pct ${up ? 'más' : 'menos'} que en $y';
  static String mediaDia(String n) => 'Una media de $n al día';
  static const tePasaste = 'Te pasaste';
  static const minutosEscuchando = 'minutos escuchando música';
  static const aprox = '(aproximado)';
  static String diasSeguidos(String n) => 'Eso son $n días enteros sin parar';
  static String horas(String n) => 'Eso son $n horas';
  static String diasConMusica(int n, int total) => 'Sonó música $n de los $total días';
  static String horaPunta(int h) => 'Tu hora punta: las ${h.toString().padLeft(2, '0')}:00';

  static const pregunta = {
    'artist': '¿Quién ha sido tu artista del año?',
    'album': '¿Cuál ha sido tu álbum del año?',
    'track': '¿Cuál ha sido tu canción del año?',
  };
  static const elige = 'Elige una y confirma';
  static const confirmar = 'Confirmar';
  static const redoble = 'Y la respuesta es…';
  static const acierto = '¡Lo sabías!';
  static String fallo(String w) => '¡Casi! Era $w';
  static const tocaSeguir = 'Toca para seguir';

  static const ganador = {'artist': 'Tu artista del año', 'album': 'Tu álbum del año', 'track': 'Tu canción del año'};
  static String escuchas(int n) => '${fmtInt(n)} ${n == 1 ? 'escucha' : 'escuchas'}';
  static String pctDeTodo(String p) => 'El $p % de todo lo que escuchaste';
  static String laPusiste(int n) => 'La pusiste ${fmtInt(n)} veces';

  static const top5 = {'artist': 'Tus artistas', 'album': 'Tus álbumes', 'track': 'Tus canciones'};
  static const asiFue = 'Así fue tu año';
  static const trimestres = ['Ene – Mar', 'Abr – Jun', 'Jul – Sep', 'Oct – Dic'];
  static const tuMes = 'Tu mes más musical fue';
  static const loQueMas = 'Lo que más sonó ese mes';

  static String resumenTitulo(int y) => 'Mi $y en OwnFM';
  static const topArtistas = 'Top artistas';
  static const topCanciones = 'Top canciones';
  static const minutos = 'Minutos';
  static const escuchasTit = 'Escuchas';
  static String acertaste(int n, int t) => '¡Has acertado $n de $t!';
  static const compartir = 'Compartir';
  static const exportarTodo = 'Exportar todo';
  static const otraVez = 'Ver otra vez';
  static String exportando(int i, int n) => 'Exportando $i de $n…';
  static const exportado = 'Imágenes descargadas';
  static const silenciar = 'Silenciar';
  static const activarSonido = 'Activar sonido';
  static const cerrar = 'Cerrar';

  // Wrapped de todos los años
  static String historiaTitulo(int a, int b) => a == b ? 'Wrapped $a' : 'Wrapped $a–$b';
  static const historiaExplica = 'Todos tus años juntos, ordenados por tipo de pregunta y no por año.';
  static const historiaTarjeta = 'Todos tus años';
  static const historiaVacia = 'Todavía no hay escuchas. Cuando las haya, aquí aparecerá tu historia.';
  static const secDatos = 'Los datos';
  static const secEvolucion = 'Cómo has cambiado';
  static const secMomentos = 'Momentos concretos';
  static const deSiempre = 'De siempre';
  static const tiempo = 'Tiempo escuchado';
  static const artistas = 'Artistas';
  static const canciones = 'Canciones';
  static const albumes = 'Álbumes';
  static const diasConMusicaEtiqueta = 'Días con música';
  static const topArtistasSiempre = 'Tus artistas de siempre';
  static const topAlbumesSiempre = 'Tus álbumes de siempre';
  static const topCancionesSiempre = 'Tus canciones de siempre';
  static const anioAAnio = 'Año a año';
  static const lineaTiempo = 'Tu música mes a mes';
  static const artistaDelAnio = 'Artista del año';
  static String artistasNuevos(int n) => n == 1 ? '1 artista nuevo' : '${fmtInt(n)} artistas nuevos';
  static const companeros = 'Los que siempre han estado';
  static const companerosExplica = 'Artistas que han sonado en más años distintos.';
  static String enAnios(int n, int t) => n == t ? 'Todos los años ($t)' : '$n de $t años';
  static const primeraDeSiempre = 'Lo primero que escuchaste';
  static const cancionDelAnio = 'Canción del año';
  static String laPusisteDesde(int n, String fecha) =>
      'La pusiste ${fmtInt(n)} ${n == 1 ? 'vez' : 'veces'}; la primera, el $fecha';
  static const diaMasMusical = 'Tu día con más escuchas';
  static String escuchasEseDia(int n) => '${fmtInt(n)} ${n == 1 ? 'escucha' : 'escuchas'}';
  static String sobreTodo(String a) => 'Sobre todo $a';
  static const primeraDelAnio = 'Tu primera escucha del año';
  static const frenteAlAnterior = 'frente al año anterior';
  static const tiempoEstimado = 'Tiempo estimado: hay escuchas sin duración conocida.';
}
