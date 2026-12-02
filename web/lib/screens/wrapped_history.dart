import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../format.dart';
import '../l10n/wrapped_es.dart';
import '../session.dart';
import '../theme.dart';
import '../widgets/common.dart';
import '../widgets/cover.dart';
import 'detail.dart' show openDetail;
import 'home.dart' show PlaysChart;

/// «Wrapped 2020–2026»: todos los años juntos, organizado por tipo de pregunta (los datos, cómo has
/// cambiado y momentos concretos) en vez de por año. No se guarda: lo calcula el servidor al pedirlo.
class WrappedHistoryScreen extends StatefulWidget {
  const WrappedHistoryScreen({super.key});

  @override
  State<WrappedHistoryScreen> createState() => _WrappedHistoryScreenState();
}

class _WrappedHistoryScreenState extends State<WrappedHistoryScreen> {
  Map<String, dynamic>? _data;
  Object? _error;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_data == null && _error == null) _load();
  }

  Future<void> _load() async {
    try {
      final r = await context.api.get('/api/v1/wrapped/history');
      if (mounted) setState(() => _data = r as Map<String, dynamic>);
    } catch (e) {
      if (mounted) setState(() => _error = e);
    }
  }

  @override
  Widget build(BuildContext context) {
    final d = _data;
    if (d == null) return _error != null ? ErrorBox(error: _error!, onRetry: _load) : const Loading();
    final years = (d['base']['years'] as List).cast<Map<String, dynamic>>();
    final first = d['first_year'] as int?;
    final last = d['last_year'] as int?;
    return ListView(
      padding: const EdgeInsets.fromLTRB(16, 8, 16, 40),
      children: [
        ContentWidth(
          max: 820,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                first == null || last == null ? TW.titulo : TW.historiaTitulo(first, last),
                style: const TextStyle(fontFamily: 'InterDisplay', fontSize: 28, fontWeight: FontWeight.w900),
              ),
              const SizedBox(height: 4),
              const Text(TW.historiaExplica, style: TextStyle(color: C.muted)),
              if (years.isEmpty) ...[
                const SizedBox(height: 16),
                const Text(TW.historiaVacia, style: TextStyle(color: C.muted)),
              ] else ...[
                const SectionHeader(title: TW.secDatos),
                _BaseSection(base: d['base'] as Map<String, dynamic>, years: years),
                const SectionHeader(title: TW.secEvolucion),
                _EvolutionSection(evolution: d['evolution'] as Map<String, dynamic>),
                const SectionHeader(title: TW.secMomentos),
                _MomentsSection(moments: d['moments'] as Map<String, dynamic>),
              ],
            ],
          ),
        ),
      ],
    );
  }
}

int _n(Object? v) => v is num ? v.toInt() : 0;

String _date(Object? ts) => fmtLongDate(fromUnix(_n(ts)));

// ---------- Los datos ----------

class _BaseSection extends StatelessWidget {
  const _BaseSection({required this.base, required this.years});
  final Map<String, dynamic> base;
  final List<Map<String, dynamic>> years;

  @override
  Widget build(BuildContext context) {
    final t = base['totals'] as Map<String, dynamic>;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Panel(
          title: TW.deSiempre,
          child: Wrap(
            spacing: 28,
            runSpacing: 14,
            children: [
              _Stat(TW.escuchasTit, fmtInt(_n(t['plays']))),
              _Stat(TW.tiempo, fmtDuration(_n(t['ms']))),
              _Stat(TW.artistas, fmtInt(_n(t['artists']))),
              _Stat(TW.albumes, fmtInt(_n(t['albums']))),
              _Stat(TW.canciones, fmtInt(_n(t['tracks']))),
            ],
          ),
        ),
        const SizedBox(height: 12),
        Panel(
          title: TW.topArtistasSiempre,
          child: _TopList(items: base['top_artists'] as List, kind: 'artists'),
        ),
        const SizedBox(height: 12),
        Panel(
          title: TW.topAlbumesSiempre,
          child: _TopList(items: base['top_albums'] as List, kind: 'albums'),
        ),
        const SizedBox(height: 12),
        Panel(
          title: TW.topCancionesSiempre,
          child: _TopList(items: base['top_tracks'] as List, kind: 'tracks'),
        ),
        const Padding(
          padding: EdgeInsets.only(top: 22, bottom: 4),
          child: Text(TW.anioAAnio, style: TextStyle(fontSize: 17, fontWeight: FontWeight.w700)),
        ),
        for (final y in years.reversed) ...[const SizedBox(height: 8), _YearPanel(year: y)],
      ],
    );
  }
}

class _Stat extends StatelessWidget {
  const _Stat(this.label, this.value);
  final String label;
  final String value;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    mainAxisSize: MainAxisSize.min,
    children: [
      Text(value, style: const TextStyle(fontSize: 22, fontWeight: FontWeight.w800)),
      Text(label, style: const TextStyle(color: C.muted, fontSize: 12.5)),
    ],
  );
}

/// Lista corta de un top: posición, imagen, nombre y escuchas. Pulsable: abre la ficha.
class _TopList extends StatelessWidget {
  const _TopList({required this.items, required this.kind});
  final List items;
  final String kind;

  @override
  Widget build(BuildContext context) =>
      Column(children: [for (final raw in items) _TopRow(item: TopItem.fromJson(kind, raw as Map<String, dynamic>))]);
}

class _TopRow extends StatelessWidget {
  const _TopRow({required this.item});
  final TopItem item;

  @override
  Widget build(BuildContext context) {
    final sub = [item.artist, item.album].whereType<String>().where((s) => s.isNotEmpty).join(' · ');
    final Widget image = item.kind == 'artists'
        ? ArtistAvatar(name: item.title, image: item.cover, covers: item.covers, size: 44)
        : Cover(url: item.cover, seed: item.album ?? item.title, size: 44);
    return Material(
      type: MaterialType.transparency,
      child: InkWell(
        borderRadius: BorderRadius.circular(12),
        onTap: item.id > 0 ? () => openDetail(context, item.kind, item.id) : null,
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 5),
          child: Row(
            children: [
              RankText(item.rank),
              const SizedBox(width: 8),
              image,
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      item.title,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(fontWeight: FontWeight.w600),
                    ),
                    if (sub.isNotEmpty)
                      Text(
                        sub,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: const TextStyle(color: C.muted, fontSize: 13),
                      ),
                  ],
                ),
              ),
              const SizedBox(width: 8),
              Text(TW.escuchas(item.plays), style: const TextStyle(color: C.muted, fontSize: 13)),
            ],
          ),
        ),
      ),
    );
  }
}

class _YearPanel extends StatelessWidget {
  const _YearPanel({required this.year});
  final Map<String, dynamic> year;

  @override
  Widget build(BuildContext context) {
    final change = year['change_pct'];
    final names = <String, String>{
      TW.artistas: _names(year['top_artists'] as List, 'name'),
      TW.albumes: _names(year['top_albums'] as List, 'title'),
    };
    return Panel(
      title: '${year['year']}',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Wrap(
            spacing: 28,
            runSpacing: 14,
            children: [
              _Stat(TW.escuchasTit, fmtInt(_n(year['plays']))),
              _Stat(TW.tiempo, fmtDuration(_n(year['ms']))),
              _Stat(TW.artistas, fmtInt(_n(year['artists']))),
              _Stat(TW.diasConMusicaEtiqueta, fmtInt(_n(year['days_with_music']))),
              if (change is num) _Stat(TW.frenteAlAnterior, fmtChange(change.toDouble())),
            ],
          ),
          if (year['ms_estimated'] == true)
            const Padding(
              padding: EdgeInsets.only(top: 8),
              child: Text(TW.tiempoEstimado, style: TextStyle(color: C.muted, fontSize: 12.5)),
            ),
          const SizedBox(height: 12),
          _TopList(items: year['top_tracks'] as List, kind: 'tracks'),
          for (final e in names.entries)
            if (e.value.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 10),
                child: Text.rich(
                  TextSpan(
                    children: [
                      TextSpan(
                        text: '${e.key}: ',
                        style: const TextStyle(color: C.muted),
                      ),
                      TextSpan(text: e.value),
                    ],
                  ),
                  style: const TextStyle(fontSize: 14, height: 1.35),
                ),
              ),
        ],
      ),
    );
  }

  static String _names(List items, String key) =>
      [for (final i in items) (i as Map<String, dynamic>)[key] as String].join(', ');
}

// ---------- Cómo has cambiado ----------

class _EvolutionSection extends StatelessWidget {
  const _EvolutionSection({required this.evolution});
  final Map<String, dynamic> evolution;

  @override
  Widget build(BuildContext context) {
    final timeline = (evolution['timeline'] as List).cast<Map<String, dynamic>>();
    final years = (evolution['years'] as List).cast<Map<String, dynamic>>();
    final companions = (evolution['companions'] as List).cast<Map<String, dynamic>>();
    final points = [
      for (final m in timeline)
        ChartPoint('${m['year']}-${_n(m['month']).toString().padLeft(2, '0')}', 0, _n(m['plays'])),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Panel(
          title: TW.lineaTiempo,
          child: SizedBox(
            height: 220,
            child: PlaysChart(points: points, unit: 'month'),
          ),
        ),
        const SizedBox(height: 12),
        Panel(
          title: TW.artistaDelAnio,
          child: Column(children: [for (final y in years.reversed) _YearArtistRow(year: y)]),
        ),
        if (companions.isNotEmpty) ...[
          const SizedBox(height: 12),
          Panel(
            title: TW.companeros,
            subtitle: TW.companerosExplica,
            child: Column(
              children: [
                for (final c in companions)
                  Padding(
                    padding: const EdgeInsets.symmetric(vertical: 5),
                    child: Row(
                      children: [
                        Expanded(
                          child: Text(
                            c['name'] as String,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: const TextStyle(fontWeight: FontWeight.w600),
                          ),
                        ),
                        const SizedBox(width: 8),
                        Text(
                          TW.enAnios(_n(c['years']), years.length),
                          style: const TextStyle(color: C.muted, fontSize: 13),
                        ),
                      ],
                    ),
                  ),
              ],
            ),
          ),
        ],
      ],
    );
  }
}

class _YearArtistRow extends StatelessWidget {
  const _YearArtistRow({required this.year});
  final Map<String, dynamic> year;

  @override
  Widget build(BuildContext context) {
    final a = year['top_artist'] as Map<String, dynamic>?;
    final name = a == null ? '—' : a['name'] as String;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Row(
        children: [
          SizedBox(
            width: 52,
            child: Text('${year['year']}', style: const TextStyle(fontWeight: FontWeight.w800, fontSize: 15)),
          ),
          if (a != null)
            ArtistAvatar(
              name: name,
              image: a['image'] as String?,
              covers: [for (final c in (a['covers'] as List? ?? const [])) c as String],
              size: 40,
            ),
          const SizedBox(width: 12),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  name,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(fontWeight: FontWeight.w600),
                ),
                Text(TW.artistasNuevos(_n(year['new_artists'])), style: const TextStyle(color: C.muted, fontSize: 13)),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

// ---------- Momentos concretos ----------

class _MomentsSection extends StatelessWidget {
  const _MomentsSection({required this.moments});
  final Map<String, dynamic> moments;

  @override
  Widget build(BuildContext context) {
    final ever = moments['first_ever'] as Map<String, dynamic>?;
    final years = (moments['years'] as List).cast<Map<String, dynamic>>();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (ever != null)
          Panel(
            title: TW.primeraDeSiempre,
            child: _Line(title: ever['title'] as String, sub: '${ever['artist']} · ${_date(ever['at'])}'),
          ),
        for (final y in years.reversed) ...[const SizedBox(height: 12), _YearMoments(year: y)],
      ],
    );
  }
}

class _Line extends StatelessWidget {
  const _Line({required this.title, required this.sub, this.cover, this.seed});
  final String title;
  final String sub;
  final String? cover;
  final String? seed;

  @override
  Widget build(BuildContext context) => Row(
    children: [
      if (seed != null) ...[Cover(url: cover, seed: seed!, size: 52), const SizedBox(width: 12)],
      Expanded(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(title, style: const TextStyle(fontWeight: FontWeight.w700, fontSize: 15.5)),
            const SizedBox(height: 2),
            Text(sub, style: const TextStyle(color: C.muted, fontSize: 13.5, height: 1.35)),
          ],
        ),
      ),
    ],
  );
}

class _YearMoments extends StatelessWidget {
  const _YearMoments({required this.year});
  final Map<String, dynamic> year;

  @override
  Widget build(BuildContext context) {
    final song = year['song'] as Map<String, dynamic>?;
    final day = year['top_day'] as Map<String, dynamic>?;
    final first = year['first_play'] as Map<String, dynamic>?;
    return Panel(
      title: '${year['year']}',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (song != null) ...[
            const _Label(TW.cancionDelAnio),
            _Line(
              title: song['title'] as String,
              sub:
                  '${song['artist']}\n${TW.laPusisteDesde(_n(song['plays']), song['first_played'] == null ? '—' : _date(song['first_played']))}',
              cover: song['cover'] as String?,
              seed: (song['album'] ?? song['title']) as String,
            ),
          ],
          if (day != null) ...[
            const _Label(TW.diaMasMusical),
            _Line(
              title: fmtLongDate(DateTime.parse(day['date'] as String)),
              sub: [
                TW.escuchasEseDia(_n(day['plays'])),
                if (day['top_artist'] != null) TW.sobreTodo(day['top_artist'] as String),
              ].join(' · '),
            ),
          ],
          if (first != null) ...[
            const _Label(TW.primeraDelAnio),
            _Line(title: first['title'] as String, sub: '${first['artist']} · ${_date(first['at'])}'),
          ],
        ],
      ),
    );
  }
}

class _Label extends StatelessWidget {
  const _Label(this.text);
  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 12, bottom: 6),
    child: Text(
      text.toUpperCase(),
      style: const TextStyle(color: C.muted, fontSize: 11.5, letterSpacing: 0.8, fontWeight: FontWeight.w700),
    ),
  );
}
