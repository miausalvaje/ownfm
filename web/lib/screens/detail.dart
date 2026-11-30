import 'package:flutter_animate/flutter_animate.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../format.dart';
import '../l10n/es.dart';
import '../platform/browser.dart';
import '../session.dart';
import '../theme.dart';
import '../widgets/common.dart';
import '../widgets/cover.dart';
import '../widgets/top_items.dart';
import 'home.dart' show PlaysChart;

/// Ruta de la ficha de un artista, álbum o canción (`kind` como en la API: artists, albums, tracks).
String detailPath(String kind, int id) => switch (kind) {
  'artists' => '/artista/$id',
  'albums' => '/album/$id',
  _ => '/cancion/$id',
};

void openDetail(BuildContext context, String kind, int id) => context.go(detailPath(kind, id));

/// Ficha con todo el historial de un artista, álbum o canción.
class DetailScreen extends StatefulWidget {
  const DetailScreen({super.key, required this.kind, required this.id});
  final String kind;
  final int id;

  @override
  State<DetailScreen> createState() => _DetailScreenState();
}

class _DetailScreenState extends State<DetailScreen> {
  Detail? _d;
  Object? _error;
  int _req = 0;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_d == null && _error == null && _req == 0) _load();
  }

  @override
  void didUpdateWidget(DetailScreen old) {
    super.didUpdateWidget(old);
    if (old.kind != widget.kind || old.id != widget.id) _load();
  }

  Future<void> _load() async {
    final req = ++_req;
    setState(() {
      _d = null;
      _error = null;
    });
    try {
      final d = await context.api.detail(widget.kind, widget.id);
      if (mounted && req == _req) setState(() => _d = d);
    } catch (e) {
      if (mounted && req == _req) setState(() => _error = e);
    }
  }

  void _back() {
    if (!historyBack()) context.go('/');
  }

  @override
  Widget build(BuildContext context) {
    final d = _d;
    return RefreshIndicator(
      onRefresh: _load,
      child: ListView(
        padding: const EdgeInsets.fromLTRB(16, 4, 16, 32),
        children: [
          ContentWidth(
            max: 980,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Align(
                  alignment: Alignment.centerLeft,
                  child: TextButton.icon(
                    onPressed: _back,
                    icon: const Icon(Icons.arrow_back_rounded, size: 20),
                    label: const Text(T.volver),
                    style: TextButton.styleFrom(padding: const EdgeInsets.symmetric(horizontal: 4)),
                  ),
                ),
                if (d != null)
                  _Body(d: d)
                else if (_error != null)
                  ErrorBox(
                    error: _error is ApiException && (_error as ApiException).status == 404
                        ? ApiException(404, 'not_found', T.noEncontrado)
                        : _error!,
                    onRetry: _load,
                  )
                else
                  const Loading(),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _Body extends StatelessWidget {
  const _Body({required this.d});
  final Detail d;

  @override
  Widget build(BuildContext context) {
    final wide = MediaQuery.sizeOf(context).width >= 1000;
    final tiles = <(String, String, IconData)>[
      (T.escuchasMayus, fmtInt(d.plays), Icons.headphones_rounded),
      (T.tiempoEscuchado, fmtDuration(d.listeningMs), Icons.schedule_rounded),
      (T.fichaPuesto, '#${fmtInt(d.rank)}', Icons.emoji_events_rounded),
      (T.fichaPrimera, fmtMediumDate(fromUnix(d.firstPlayed)), Icons.flag_rounded),
      (T.fichaUltima, fmtRelative(fromUnix(d.lastPlayed)), Icons.history_rounded),
    ];

    final tracks = d.topTracks.isEmpty
        ? null
        : Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const SectionHeader(title: T.fichaCanciones),
              Panel(
                padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                child: Column(
                  children: [
                    for (final (i, t) in d.topTracks.indexed)
                      _SubRow(
                        rank: i + 1,
                        title: t.title,
                        plays: t.plays,
                        maxPlays: d.topTracks.first.plays,
                        onTap: () => openDetail(context, 'tracks', t.id),
                      ),
                  ],
                ),
              ),
            ],
          );

    final albums = d.topAlbums.isEmpty
        ? null
        : Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              SectionHeader(title: d.kind == 'tracks' ? T.fichaApareceEn : T.fichaAlbumes),
              SizedBox(
                height: 212,
                child: ListView.separated(
                  scrollDirection: Axis.horizontal,
                  clipBehavior: Clip.none,
                  itemCount: d.topAlbums.length,
                  separatorBuilder: (_, _) => const SizedBox(width: 14),
                  itemBuilder: (_, i) {
                    final a = d.topAlbums[i];
                    return AlbumCard(
                      item: TopItem(
                        kind: 'albums',
                        rank: i + 1,
                        id: a.id,
                        title: a.title,
                        plays: a.plays,
                        artist: d.kind == 'artists' ? d.title : d.artist,
                        cover: a.cover,
                      ),
                      width: 140,
                      index: i,
                    );
                  },
                ),
              ),
            ],
          );

    final recent = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        const SectionHeader(title: T.fichaRecientes),
        Panel(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          child: Column(
            children: [
              for (final r in d.recent)
                _RecentRow(r: r, onTap: d.kind == 'tracks' ? null : () => openDetail(context, 'tracks', r.trackId)),
            ],
          ),
        ),
      ],
    );

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Header(d: d).animate().fadeIn(duration: 250.ms),
        const SizedBox(height: 18),
        LayoutBuilder(
          builder: (context, c) {
            final cols = c.maxWidth >= 760 ? 5 : 2;
            const gap = 10.0;
            final w = (c.maxWidth - gap * (cols - 1)) / cols;
            return Wrap(
              spacing: gap,
              runSpacing: gap,
              children: [
                for (final (i, t) in tiles.indexed)
                  SizedBox(
                    // En dos columnas, la última ocupa toda la fila si queda sola.
                    width: cols == 2 && tiles.length.isOdd && i == tiles.length - 1 ? c.maxWidth : w,
                    child: _Tile(label: t.$1, value: t.$2, icon: t.$3),
                  ).animate().fadeIn(duration: 250.ms, delay: (40 * i).ms),
              ],
            );
          },
        ),
        if (d.chart.length > 1) ...[
          const SizedBox(height: 14),
          Panel(
            title: T.fichaPorUnidad(d.unit),
            child: SizedBox(
              height: 200,
              child: PlaysChart(points: d.chart, unit: d.unit),
            ),
          ),
        ],
        ?albums,
        if (wide && tracks != null)
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Expanded(child: tracks),
              const SizedBox(width: 20),
              Expanded(child: recent),
            ],
          )
        else ...[
          ?tracks,
          recent,
        ],
      ],
    );
  }
}

class _Header extends StatelessWidget {
  const _Header({required this.d});
  final Detail d;

  @override
  Widget build(BuildContext context) {
    final narrow = MediaQuery.sizeOf(context).width < 600;
    final size = narrow ? 104.0 : 150.0;
    final art = d.kind == 'artists'
        ? ArtistAvatar(name: d.title, image: d.image, covers: d.covers, size: size)
        : Cover(url: d.cover, seed: d.album ?? d.title, size: size, radius: 16);
    final links = <Widget>[
      if (d.artist != null && d.artistId != null)
        _Link(
          text: d.artist!,
          icon: Icons.mic_external_on_rounded,
          onTap: () => openDetail(context, 'artists', d.artistId!),
        ),
      if (d.album != null && d.albumId != null)
        _Link(text: d.album!, icon: Icons.album_rounded, onTap: () => openDetail(context, 'albums', d.albumId!)),
    ];
    return Row(
      crossAxisAlignment: CrossAxisAlignment.center,
      children: [
        art,
        const SizedBox(width: 18),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                [
                  T.tipoFicha[d.kind] ?? '',
                  if (d.durationMs != null) fmtTrackLength(d.durationMs!),
                ].join(' · ').toUpperCase(),
                style: const TextStyle(color: C.muted, fontSize: 12, fontWeight: FontWeight.w700, letterSpacing: 1.2),
              ),
              const SizedBox(height: 4),
              Text(
                d.title,
                maxLines: 3,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  fontFamily: 'InterDisplay',
                  fontSize: narrow ? 26 : 36,
                  fontWeight: FontWeight.w900,
                  height: 1.1,
                ),
              ),
              if (links.isNotEmpty) ...[const SizedBox(height: 8), Wrap(spacing: 8, runSpacing: 6, children: links)],
            ],
          ),
        ),
      ],
    );
  }
}

class _Link extends StatelessWidget {
  const _Link({required this.text, required this.icon, required this.onTap});
  final String text;
  final IconData icon;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => Material(
    color: C.surface2,
    borderRadius: BorderRadius.circular(10),
    child: InkWell(
      borderRadius: BorderRadius.circular(10),
      onTap: onTap,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: 15, color: C.accent2),
            const SizedBox(width: 6),
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 260),
              child: Text(
                text,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 13.5),
              ),
            ),
          ],
        ),
      ),
    ),
  );
}

class _Tile extends StatelessWidget {
  const _Tile({required this.label, required this.value, required this.icon});
  final String label;
  final String value;
  final IconData icon;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.all(14),
    decoration: BoxDecoration(color: C.surface, borderRadius: BorderRadius.circular(16)),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Icon(icon, size: 16, color: C.accent2),
            const SizedBox(width: 6),
            Expanded(
              child: Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(color: C.muted, fontSize: 12.5),
              ),
            ),
          ],
        ),
        const SizedBox(height: 8),
        Text(
          value,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: const TextStyle(
            fontSize: 17,
            fontWeight: FontWeight.w700,
            fontFeatures: [FontFeature.tabularFigures()],
          ),
        ),
      ],
    ),
  );
}

class _SubRow extends StatelessWidget {
  const _SubRow({
    required this.rank,
    required this.title,
    required this.plays,
    required this.maxPlays,
    required this.onTap,
  });
  final int rank;
  final String title;
  final int plays;
  final int maxPlays;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => InkWell(
    borderRadius: BorderRadius.circular(10),
    onTap: onTap,
    child: Padding(
      padding: const EdgeInsets.symmetric(vertical: 8),
      child: Row(
        children: [
          RankText(rank),
          const SizedBox(width: 8),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  title,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(fontWeight: FontWeight.w600),
                ),
                const SizedBox(height: 6),
                PlaysBar(value: plays, max: maxPlays),
              ],
            ),
          ),
          const SizedBox(width: 12),
          PlaysCount(plays),
        ],
      ),
    ),
  );
}

class _RecentRow extends StatelessWidget {
  const _RecentRow({required this.r, this.onTap});
  final DetailRecent r;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) => InkWell(
    borderRadius: BorderRadius.circular(10),
    onTap: onTap,
    child: Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Row(
        children: [
          Cover(url: r.cover, seed: r.album ?? r.track, size: 40),
          const SizedBox(width: 12),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  r.track,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(fontWeight: FontWeight.w600),
                ),
                if (r.album != null)
                  Text(
                    r.album!,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(color: C.muted, fontSize: 13),
                  ),
              ],
            ),
          ),
          const SizedBox(width: 8),
          Text(fmtRelative(fromUnix(r.playedAt)), style: const TextStyle(color: C.muted, fontSize: 12.5)),
        ],
      ),
    ),
  );
}
