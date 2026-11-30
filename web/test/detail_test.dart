import 'package:flutter_test/flutter_test.dart';
import 'package:ownfm/api.dart';
import 'package:ownfm/screens/detail.dart' show detailPath;

void main() {
  test('ficha de una canción', () {
    final d = Detail.fromJson({
      'kind': 'tracks',
      'id': 7,
      'title': 'Saoko',
      'artist': {'id': 2, 'name': 'Rosalía'},
      'album': {'id': 3, 'title': 'Motomami'},
      'cover': '/api/v1/media/cover/3',
      'image': null,
      'covers': <String>[],
      'duration_ms': 137000,
      'plays': 3,
      'listening_ms': 411000,
      'first_played': 1700000000,
      'last_played': 1710000000,
      'rank': 1,
      'chart': {
        'unit': 'month',
        'points': [
          {'label': '2026-10', 'plays': 1},
          {'label': '2026-11', 'plays': 2},
        ],
      },
      'top_tracks': <Object>[],
      'top_albums': [
        {'id': 3, 'title': 'Motomami', 'plays': 3, 'cover': '/api/v1/media/cover/3'},
      ],
      'recent': [
        {'played_at': 1710000000, 'track_id': 7, 'track': 'Saoko', 'album_id': 3, 'album': 'Motomami', 'cover': null},
      ],
    });
    expect(d.artist, 'Rosalía');
    expect(d.artistId, 2);
    expect(d.albumId, 3);
    expect(d.chart.map((p) => p.plays), [1, 2]);
    expect(d.unit, 'month');
    expect(d.topAlbums.single.cover, '/api/v1/media/cover/3');
    expect(d.recent.single.trackId, 7);
  });

  test('ficha de un artista sin álbum ni artista', () {
    final d = Detail.fromJson({
      'kind': 'artists',
      'id': 2,
      'title': 'Rosalía',
      'artist': null,
      'album': null,
      'plays': 5,
      'listening_ms': 0,
      'first_played': 1,
      'last_played': 2,
      'rank': 1,
    });
    expect(d.artist, isNull);
    expect(d.album, isNull);
    expect(d.chart, isEmpty);
    expect(d.recent, isEmpty);
  });

  test('rutas de las fichas', () {
    expect(detailPath('artists', 2), '/artista/2');
    expect(detailPath('albums', 3), '/album/3');
    expect(detailPath('tracks', 7), '/cancion/7');
  });
}
