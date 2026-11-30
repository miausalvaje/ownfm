import 'dart:typed_data';

import 'package:flutter/foundation.dart';

/// Lista de canciones que suena de fondo sin reiniciarse entre diapositivas.
class BackgroundMusic {
  BackgroundMusic(List<String> urls);

  bool get muted => true;
  bool get available => false;

  /// Posición de la canción que suena.
  final ValueNotifier<int> index = ValueNotifier(0);

  /// Pasa a la canción de la diapositiva `slide` (una distinta en cada una).
  void jump(int slide) {}

  /// Empieza a sonar. Hay que llamarla dentro de un toque del usuario (los navegadores bloquean el audio
  /// automático).
  void start() {}
  void setMuted(bool m) {}
  void pause() {}
  void resume() {}
  void dispose() {
    index.dispose();
  }
}

/// Comparte el fichero (Web Share API) si el navegador puede; si no, lo descarga. Devuelve true si se compartió.
Future<bool> shareOrDownload(Uint8List bytes, String filename, String mime, {bool share = true}) async => false;
