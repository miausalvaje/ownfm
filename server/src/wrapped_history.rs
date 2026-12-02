//! «Wrapped 2020–2026»: todos los años juntos, organizado por tipo de pregunta y no por año.
//!
//! A diferencia del Wrapped anual no se guarda: se calcula al pedirlo (con la caché de estadísticas,
//! que una escucha nueva invalida) y usa las portadas en vivo. Secciones:
//! - `base`: totales de siempre y datos año a año (tiempo, tops).
//! - `evolution`: línea de tiempo mes a mes, artista de cada año, artistas nuevos y compañeros de siempre.
//! - `moments`: por año, la canción del año, el día con más escuchas y la primera escucha.

use std::collections::HashMap;

use axum::{Json, extract::State};
use chrono::{Datelike, NaiveDate, Utc};
use serde_json::{Value, json};

use crate::{
    auth::CurrentUser,
    db::{Db, now},
    error::AppResult,
    periods,
    state::AppState,
    stats::{self, data_version, user_tz},
    wrapped::top_artist_in,
};

/// Elementos de cada top anual.
const TOP_N: i64 = 5;
/// Artistas que más años te han acompañado.
const COMPANIONS_N: usize = 8;
const DAY: i64 = 86_400;

/// Artistas distintos con escuchas en un rango.
async fn artist_ids_in(db: &Db, user_id: i64, from: i64, to: i64) -> sqlx::Result<Vec<i64>> {
    let rows: Vec<(i64,)> = sqlx::query_as(
        "SELECT DISTINCT artist_id FROM scrobbles WHERE user_id = ? AND played_at >= ? AND played_at < ?",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Primera escucha de un rango: (instante, título, artista).
async fn first_play_in(db: &Db, user_id: i64, from: i64, to: i64) -> sqlx::Result<Option<(i64, String, String)>> {
    sqlx::query_as(
        "SELECT s.played_at, t.title, ar.name FROM scrobbles s JOIN tracks t ON t.id = s.track_id \
         JOIN artists ar ON ar.id = s.artist_id WHERE s.user_id = ? AND s.played_at >= ? AND s.played_at < ? \
         ORDER BY s.played_at ASC, s.id ASC LIMIT 1",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .fetch_optional(db)
    .await
}

/// Días distintos (hora local) con alguna escucha, a partir de las horas con escuchas.
async fn days_with_music(db: &Db, user_id: i64, tz: &chrono_tz::Tz, from: i64, to: i64) -> sqlx::Result<i64> {
    let rows: Vec<(i64,)> = sqlx::query_as(
        "SELECT DISTINCT played_at / 3600 FROM scrobbles WHERE user_id = ? AND played_at >= ? AND played_at < ?",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await?;
    let days: std::collections::HashSet<NaiveDate> =
        rows.into_iter().map(|(h,)| periods::local_date(tz, h * 3600)).collect();
    Ok(days.len() as i64)
}

pub async fn build(st: &AppState, user_id: i64, timezone: &str) -> AppResult<Value> {
    let db = &st.db;
    let tz = user_tz(timezone);
    let ts_now = now();
    let cy = Utc::now().with_timezone(&tz).year();
    let (first, last): (Option<i64>, Option<i64>) =
        sqlx::query_as("SELECT MIN(played_at), MAX(played_at) FROM scrobbles WHERE user_id = ?")
            .bind(user_id)
            .fetch_one(db)
            .await?;
    let (Some(first), Some(last)) = (first, last) else {
        return Ok(json!({"years": [], "base": {"years": []}, "evolution": null, "moments": []}));
    };
    let first_year = periods::local_date(&tz, first).year();
    let last_year = periods::local_date(&tz, last).year().min(cy);

    // Primera escucha de cada artista, para saber cuántos descubriste cada año.
    let firsts: Vec<(i64,)> =
        sqlx::query_as("SELECT MIN(played_at) FROM scrobbles WHERE user_id = ? GROUP BY artist_id")
            .bind(user_id)
            .fetch_all(db)
            .await?;
    let mut new_by_year: HashMap<i32, i64> = HashMap::new();
    for (t,) in firsts {
        *new_by_year.entry(periods::local_date(&tz, t).year()).or_default() += 1;
    }

    let mut base_years = vec![];
    let mut moments = vec![];
    let mut timeline = vec![];
    let mut year_artists = vec![];
    // Artista -> años distintos en los que sonó.
    let mut seen_years: HashMap<i64, i64> = HashMap::new();
    let mut years = vec![];

    for y in first_year..=last_year {
        let p = periods::year(tz, y, Utc::now());
        let (chart, totals) = stats::chart_and_totals(db, user_id, &p, tz, ts_now).await?;
        if totals.plays == 0 {
            continue;
        }
        years.push(y);
        let (from, to) = (p.from, p.to);
        let top_artists = stats::top_artists(db, user_id, from, to, TOP_N, 0).await?;
        let top_albums = stats::top_albums(db, user_id, from, to, TOP_N, 0).await?;
        let top_tracks = stats::top_tracks(db, user_id, from, to, TOP_N, 0).await?;
        let days = days_with_music(db, user_id, &tz, from, to).await?;
        for id in artist_ids_in(db, user_id, from, to).await? {
            *seen_years.entry(id).or_default() += 1;
        }

        base_years.push(json!({
            "year": y,
            "current": y == cy,
            "plays": totals.plays,
            "ms": totals.listening_ms,
            "ms_estimated": totals.plays_without_duration > 0,
            "artists": totals.artists,
            "albums": totals.albums,
            "tracks": totals.tracks,
            "days_with_music": days,
            "change_pct": totals.change_pct,
            "top_artists": top_artists,
            "top_albums": top_albums,
            "top_tracks": top_tracks,
        }));

        // Línea de tiempo: solo meses desde la primera escucha hasta hoy.
        for (i, b) in chart.iter().enumerate() {
            if b.end <= first || b.start > ts_now {
                continue;
            }
            let top = if b.plays > 0 { top_artist_in(db, user_id, b.start, b.end, 1).await? } else { vec![] };
            timeline.push(json!({
                "year": y,
                "month": i + 1,
                "plays": b.plays,
                "top_artist": top.first().map(|t| t.1.clone()),
            }));
        }
        year_artists.push(json!({
            "year": y,
            "top_artist": top_artists.first().map(|a| json!({"name": a.name, "plays": a.plays, "image": a.image, "covers": a.covers})),
            "new_artists": new_by_year.get(&y).copied().unwrap_or(0),
            "plays": totals.plays,
        }));

        // Momentos: canción del año, día con más escuchas y primera escucha.
        let song = match top_tracks.first() {
            Some(t) => {
                let (first_t,): (Option<i64>,) = sqlx::query_as(
                    "SELECT MIN(played_at) FROM scrobbles WHERE user_id = ? AND track_id = ? AND played_at >= ? AND played_at < ?",
                )
                .bind(user_id)
                .bind(t.id)
                .bind(from)
                .bind(to)
                .fetch_one(db)
                .await?;
                json!({"id": t.id, "title": t.title, "artist": t.artist, "album": t.album, "cover": t.cover,
                       "plays": t.plays, "first_played": first_t})
            }
            None => Value::Null,
        };
        let top_day = match &totals.top_day {
            Some(d) => {
                let date = NaiveDate::parse_from_str(&d.date, "%Y-%m-%d").ok();
                let (s, e) = match date {
                    Some(dt) => {
                        (periods::local_midnight(&tz, dt), periods::local_midnight(&tz, dt.succ_opt().unwrap_or(dt)))
                    }
                    None => (from, from),
                };
                let artist = if e > s { top_artist_in(db, user_id, s, e, 1).await? } else { vec![] };
                json!({"date": d.date, "plays": d.plays, "top_artist": artist.first().map(|a| a.1.clone())})
            }
            None => Value::Null,
        };
        let first_play = first_play_in(db, user_id, from, to)
            .await?
            .map(|(at, title, artist)| json!({"at": at, "title": title, "artist": artist}))
            .unwrap_or(Value::Null);
        moments.push(json!({"year": y, "song": song, "top_day": top_day, "first_play": first_play}));
    }

    // Compañeros de siempre: artistas que han sonado en más años (empate: más escuchas totales).
    let n_years = years.len() as i64;
    let mut companions: Vec<(i64, i64)> = seen_years.into_iter().collect();
    let plays_of: HashMap<i64, i64> = {
        let rows: Vec<(i64, i64)> =
            sqlx::query_as("SELECT artist_id, COUNT(*) FROM scrobbles WHERE user_id = ? GROUP BY artist_id")
                .bind(user_id)
                .fetch_all(db)
                .await?;
        rows.into_iter().collect()
    };
    companions.sort_by(|a, b| b.1.cmp(&a.1).then(plays_of.get(&b.0).cmp(&plays_of.get(&a.0))).then(a.0.cmp(&b.0)));
    let mut companions_json = vec![];
    for (id, ys) in companions.into_iter().take(COMPANIONS_N) {
        let name: Option<(String,)> =
            sqlx::query_as("SELECT name FROM artists WHERE id = ?").bind(id).fetch_optional(db).await?;
        if let Some((name,)) = name {
            companions_json
                .push(json!({"id": id, "name": name, "years": ys, "plays": plays_of.get(&id).copied().unwrap_or(0)}));
        }
    }

    // Totales de siempre y tops de todo el historial.
    let all_to = ts_now + DAY;
    let (plays, ms, artists, albums, tracks): (i64, Option<i64>, i64, i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), SUM(COALESCE(s.duration_ms, t.duration_ms)), COUNT(DISTINCT s.artist_id), \
                COUNT(DISTINCT s.album_id), COUNT(DISTINCT s.track_id) \
         FROM scrobbles s JOIN tracks t ON t.id = s.track_id WHERE s.user_id = ?",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;
    let all_artists = stats::top_artists(db, user_id, 0, all_to, TOP_N, 0).await?;
    let all_albums = stats::top_albums(db, user_id, 0, all_to, TOP_N, 0).await?;
    let all_tracks = stats::top_tracks(db, user_id, 0, all_to, TOP_N, 0).await?;
    let first_ever = first_play_in(db, user_id, 0, all_to)
        .await?
        .map(|(at, title, artist)| json!({"at": at, "title": title, "artist": artist}))
        .unwrap_or(Value::Null);

    Ok(json!({
        "first_year": years.first(),
        "last_year": years.last(),
        "timezone": tz.name(),
        "base": {
            "totals": {"plays": plays, "ms": ms.unwrap_or(0), "artists": artists, "albums": albums, "tracks": tracks,
                       "years": n_years},
            "top_artists": all_artists,
            "top_albums": all_albums,
            "top_tracks": all_tracks,
            "years": base_years,
        },
        "evolution": {
            "timeline": timeline,
            "years": year_artists,
            "companions": companions_json,
        },
        "moments": {
            "first_ever": first_ever,
            "years": moments,
        },
    }))
}

/// GET /api/v1/wrapped/history — «Wrapped 2020–2026»: todos los años juntos.
pub async fn get(State(st): State<AppState>, CurrentUser(u): CurrentUser) -> AppResult<Json<Value>> {
    let (n, maxid) = data_version(&st.db, u.id).await?;
    let ck = format!("wrapped-history:{}:{}:{}:{n}:{maxid}", u.id, u.timezone, Utc::now().year());
    if let Some(v) = st.stats_cache.get(&ck) {
        return Ok(Json(v));
    }
    let v = build(&st, u.id, &u.timezone).await?;
    st.stats_cache.put(ck, v.clone());
    Ok(Json(v))
}
