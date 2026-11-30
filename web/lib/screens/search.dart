import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../api.dart';
import '../format.dart';
import '../l10n/es.dart';
import '../session.dart';
import '../theme.dart';
import '../widgets/common.dart';
import '../widgets/cover.dart';
import 'detail.dart' show openDetail;

/// Buscar entre lo escuchado (artistas, álbumes y canciones) para abrir su ficha.
class SearchScreen extends StatefulWidget {
  const SearchScreen({super.key, this.initial = ''});
  final String initial;

  @override
  State<SearchScreen> createState() => _SearchScreenState();
}

class _SearchScreenState extends State<SearchScreen> {
  late final _ctrl = TextEditingController(text: widget.initial);
  Timer? _debounce;
  SearchResults? _res;
  Object? _error;
  bool _loading = false;
  int _req = 0;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_req == 0 && widget.initial.trim().length >= 2) _run(widget.initial);
  }

  @override
  void dispose() {
    _debounce?.cancel();
    _ctrl.dispose();
    super.dispose();
  }

  void _changed(String q) {
    setState(() {}); // botón de borrar
    _debounce?.cancel();
    _debounce = Timer(const Duration(milliseconds: 250), () => _run(q));
  }

  Future<void> _run(String q) async {
    final req = ++_req;
    if (q.trim().length < 2) {
      setState(() {
        _res = null;
        _error = null;
        _loading = false;
      });
      return;
    }
    setState(() => _loading = true);
    try {
      final r = await context.api.search(q.trim());
      if (mounted && req == _req) {
        setState(() {
          _res = r;
          _error = null;
        });
      }
    } catch (e) {
      if (mounted && req == _req) setState(() => _error = e);
    } finally {
      if (mounted && req == _req) setState(() => _loading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final r = _res;
    return ListView(
      padding: const EdgeInsets.fromLTRB(16, 8, 16, 32),
      children: [
        ContentWidth(
          max: 820,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const Text(
                T.buscar,
                style: TextStyle(fontFamily: 'InterDisplay', fontSize: 28, fontWeight: FontWeight.w900),
              ),
              const SizedBox(height: 12),
              TextField(
                controller: _ctrl,
                autofocus: true,
                textInputAction: TextInputAction.search,
                onChanged: _changed,
                onSubmitted: _run,
                decoration: InputDecoration(
                  hintText: T.buscarPista,
                  prefixIcon: const Icon(Icons.search_rounded),
                  suffixIcon: _loading
                      ? const Padding(
                          padding: EdgeInsets.all(14),
                          child: SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2)),
                        )
                      : (_ctrl.text.isEmpty
                            ? null
                            : IconButton(
                                icon: const Icon(Icons.close_rounded),
                                onPressed: () {
                                  _ctrl.clear();
                                  _run('');
                                },
                              )),
                ),
              ),
              const SizedBox(height: 8),
              if (_error != null)
                ErrorBox(error: _error!, onRetry: () => _run(_ctrl.text))
              else if (r == null)
                const Padding(
                  padding: EdgeInsets.symmetric(vertical: 24),
                  child: Text(
                    T.buscarExplica,
                    textAlign: TextAlign.center,
                    style: TextStyle(color: C.muted),
                  ),
                )
              else if (r.isEmpty)
                const Padding(
                  padding: EdgeInsets.symmetric(vertical: 24),
                  child: Text(
                    T.sinResultados,
                    textAlign: TextAlign.center,
                    style: TextStyle(color: C.muted),
                  ),
                )
              else ...[
                if (r.artists.isNotEmpty) _Section(title: T.artistas, items: r.artists),
                if (r.albums.isNotEmpty) _Section(title: T.albumes, items: r.albums),
                if (r.tracks.isNotEmpty) _Section(title: T.canciones, items: r.tracks),
              ],
            ],
          ),
        ),
      ],
    );
  }
}

class _Section extends StatelessWidget {
  const _Section({required this.title, required this.items});
  final String title;
  final List<TopItem> items;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Padding(
        padding: const EdgeInsets.only(top: 20, bottom: 8),
        child: Text(title, style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w700)),
      ),
      Panel(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
        child: Column(children: [for (final it in items) _HitRow(item: it)]),
      ),
    ],
  );
}

class _HitRow extends StatelessWidget {
  const _HitRow({required this.item});
  final TopItem item;

  @override
  Widget build(BuildContext context) {
    final sub = [item.artist, '${fmtInt(item.plays)} ${T.escuchas}'].whereType<String>().join(' · ');
    return InkWell(
      borderRadius: BorderRadius.circular(10),
      onTap: () => openDetail(context, item.kind, item.id),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 6),
        child: Row(
          children: [
            if (item.kind == 'artists')
              ArtistAvatar(name: item.title, image: item.cover, size: 44)
            else
              Cover(url: item.cover, seed: item.title, size: 44),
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
                  Text(
                    sub,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(color: C.muted, fontSize: 13),
                  ),
                ],
              ),
            ),
            const Icon(Icons.chevron_right_rounded, color: C.muted),
          ],
        ),
      ),
    );
  }
}
