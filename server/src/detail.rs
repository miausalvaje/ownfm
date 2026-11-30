//! Ficha de un artista, álbum o canción: totales de siempre, evolución por mes (o año), lo más escuchado
//! dentro de él y sus últimas escuchas.

use std::collections::BTreeMap;

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{DateTime, Datelike, Utc};
use chrono_tz::Tz;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::FromRow;

use crate::{
    auth::CurrentUser,
    db::Db,
    error::{AppError, AppResult},
    state::AppState,
    stats::{data_version, first_rank, user_tz},
};

/// Con más meses que estos, la gráfica pasa a años.
const MAX_MONTHS: usize = 36;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Artist,
    Album,
    Track,
}

impl Kind {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "artists" => Some(Kind::Artist),
            "albums" => Some(Kind::Album),
            "tracks" => Some(Kind::Track),
            _ => None,
        }
    }

    /// Columna de `scrobbles` (constante nuestra, nunca del usuario).
    fn col(self) -> &'static str {
        match self {
            Kind::Artist => "artist_id",
            Kind::Album => "album_id",
            Kind::Track => "track_id",
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Point {
    pub label: String,
    pub plays: i64,
}

/// Agrupa escuchas (instante → nº) en meses locales consecutivos desde el primero hasta `now`;
/// si salen más de [`MAX_MONTHS`], en años. Devuelve la unidad (`month`/`year`) y los puntos.
pub fn monthly(slots: &[(i64, i64)], tz: Tz, now: i64) -> (&'static str, Vec<Point>) {
    let mut by_month: BTreeMap<(i32, u32), i64> = BTreeMap::new();
    for (t, n) in slots {
        let d = DateTime::from_timestamp(*t, 0).unwrap_or_default().with_timezone(&tz);
        *by_month.entry((d.year(), d.month())).or_default() += n;
    }
    let Some(&(y0, m0)) = by_month.keys().next() else { return ("month", vec![]) };
    let end = DateTime::from_timestamp(now, 0).unwrap_or_default().with_timezone(&tz);
    let last = by_month.keys().next_back().copied().unwrap_or((y0, m0)).max((end.year(), end.month()));
    let months = ((last.0 - y0) * 12 + last.1 as i32 - m0 as i32 + 1).max(1) as usize;
    if months > MAX_MONTHS {
        let mut by_year: BTreeMap<i32, i64> = BTreeMap::new();
        for ((y, _), n) in &by_month {
            *by_year.entry(*y).or_default() += n;
        }
        let pts = (y0..=last.0)
            .map(|y| Point { label: y.to_string(), plays: by_year.get(&y).copied().unwrap_or(0) })
            .collect();
        return ("year", pts);
    }
    let (mut y, mut m) = (y0, m0);
    let mut pts = Vec::with_capacity(months);
    for _ in 0..months {
        pts.push(Point { label: format!("{y:04}-{m:02}"), plays: by_month.get(&(y, m)).copied().unwrap_or(0) });
        (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    }
    ("month", pts)
}

#[derive(FromRow)]
struct Head {
    title: String,
    artist_id: Option<i64>,
    artist: Option<String>,
    image_ref: Option<String>,
    cover_ref: Option<String>,
    duration_ms: Option<i64>,
}

#[derive(FromRow, Serialize)]
struct Sub {
    id: i64,
    title: String,
    plays: i64,
    #[serde(skip)]
    cover_ref: Option<String>,
    #[sqlx(skip)]
    cover: Option<String>,
}

#[derive(FromRow, Serialize)]
struct Recent {
    played_at: i64,
    track_id: i64,
    track: String,
    album_id: Option<i64>,
    album: Option<String>,
    #[serde(skip)]
    cover_ref: Option<String>,
    #[sqlx(skip)]
    cover: Option<String>,
}

fn cover(id: Option<i64>, r: &Option<String>) -> Option<String> {
    match (id, r) {
        (Some(id), Some(_)) => Some(format!("/api/v1/media/cover/{id}")),
        _ => None,
    }
}

async fn head(db: &Db, kind: Kind, id: i64) -> sqlx::Result<Option<Head>> {
    let sql = match kind {
        Kind::Artist => {
            "SELECT name AS title, NULL AS artist_id, NULL AS artist, image_ref, NULL AS cover_ref, \
             NULL AS duration_ms FROM artists WHERE id = ?"
        }
        Kind::Album => {
            "SELECT al.title, ar.id AS artist_id, ar.name AS artist, NULL AS image_ref, al.cover_ref, \
             NULL AS duration_ms FROM albums al JOIN artists ar ON ar.id = al.artist_id WHERE al.id = ?"
        }
        Kind::Track => {
            "SELECT t.title, ar.id AS artist_id, ar.name AS artist, NULL AS image_ref, NULL AS cover_ref, \
             t.duration_ms FROM tracks t JOIN artists ar ON ar.id = t.artist_id WHERE t.id = ?"
        }
    };
    sqlx::query_as(sql).bind(id).fetch_optional(db).await
}

/// GET /api/v1/detail/{artists|albums|tracks}/{id}
pub async fn get_detail(
    State(st): State<AppState>,
    CurrentUser(u): CurrentUser,
    Path((kind, id)): Path<(String, i64)>,
) -> AppResult<Json<Value>> {
    let kind = Kind::parse(&kind).ok_or(AppError::NotFound)?;
    let col = kind.col();
    let db = &st.db;
    // Misma caché que las estadísticas: una escucha nueva cambia la versión y la invalida.
    let (n, maxid) = data_version(db, u.id).await?;
    let ck = format!("detail:{}:{}:{id}:{}:{n}:{maxid}", u.id, col, u.timezone);
    if let Some(v) = st.stats_cache.get(&ck) {
        return Ok(Json(v));
    }
    let h = head(db, kind, id).await?.ok_or(AppError::NotFound)?;

    let (plays, first, last, ms): (i64, Option<i64>, Option<i64>, Option<i64>) =
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT COUNT(*), MIN(s.played_at), MAX(s.played_at), SUM(COALESCE(s.duration_ms, t.duration_ms)) \
             FROM scrobbles s JOIN tracks t ON t.id = s.track_id WHERE s.user_id = ? AND s.{col} = ?"
        )))
        .bind(u.id)
        .bind(id)
        .fetch_one(db)
        .await?;
    // Un elemento que existe pero que este usuario nunca ha escuchado no se enseña (son datos de otros).
    if plays == 0 {
        return Err(AppError::NotFound);
    }
    let rank = first_rank(db, col, u.id, 0, i64::MAX, plays).await?;

    let slots: Vec<(i64, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT (played_at / 3600) * 3600 AS h, COUNT(*) FROM scrobbles WHERE user_id = ? AND {col} = ? GROUP BY h"
    )))
    .bind(u.id)
    .bind(id)
    .fetch_all(db)
    .await?;
    let (unit, chart) = monthly(&slots, user_tz(&u.timezone), Utc::now().timestamp());

    let top_tracks: Vec<Sub> = if kind == Kind::Track {
        vec![]
    } else {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT t.id, t.title, x.plays, NULL AS cover_ref FROM \
               (SELECT track_id, COUNT(*) AS plays, MAX(played_at) AS last FROM scrobbles \
                WHERE user_id = ? AND {col} = ? GROUP BY track_id ORDER BY plays DESC, last DESC LIMIT 10) x \
             JOIN tracks t ON t.id = x.track_id ORDER BY x.plays DESC, x.last DESC"
        )))
        .bind(u.id)
        .bind(id)
        .fetch_all(db)
        .await?
    };
    let mut top_albums: Vec<Sub> = if kind == Kind::Album {
        vec![]
    } else {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT al.id, al.title, x.plays, al.cover_ref FROM \
               (SELECT album_id, COUNT(*) AS plays, MAX(played_at) AS last FROM scrobbles \
                WHERE user_id = ? AND {col} = ? AND album_id IS NOT NULL GROUP BY album_id \
                ORDER BY plays DESC, last DESC LIMIT 10) x \
             JOIN albums al ON al.id = x.album_id ORDER BY x.plays DESC, x.last DESC"
        )))
        .bind(u.id)
        .bind(id)
        .fetch_all(db)
        .await?
    };
    for a in &mut top_albums {
        a.cover = cover(Some(a.id), &a.cover_ref);
    }

    let mut recent: Vec<Recent> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT s.played_at, t.id AS track_id, t.title AS track, al.id AS album_id, al.title AS album, al.cover_ref \
         FROM scrobbles s JOIN tracks t ON t.id = s.track_id LEFT JOIN albums al ON al.id = s.album_id \
         WHERE s.user_id = ? AND s.{col} = ? ORDER BY s.played_at DESC, s.id DESC LIMIT 20"
    )))
    .bind(u.id)
    .bind(id)
    .fetch_all(db)
    .await?;
    for r in &mut recent {
        r.cover = cover(r.album_id, &r.cover_ref);
    }

    // Portada: la del álbum; para una canción, la del álbum con el que más se ha escuchado.
    let main_cover = match kind {
        Kind::Album => cover(Some(id), &h.cover_ref),
        Kind::Track => top_albums.iter().find_map(|a| a.cover.clone()),
        Kind::Artist => None,
    };
    let image = (kind == Kind::Artist && h.image_ref.is_some()).then(|| format!("/api/v1/media/artist/{id}"));
    let covers: Vec<String> =
        if kind == Kind::Artist { top_albums.iter().filter_map(|a| a.cover.clone()).take(4).collect() } else { vec![] };
    let album = (kind == Kind::Track).then(|| top_albums.first().map(|a| json!({"id": a.id, "title": a.title})));

    let v = json!({
        "kind": match kind { Kind::Artist => "artists", Kind::Album => "albums", Kind::Track => "tracks" },
        "id": id,
        "title": h.title,
        "artist": h.artist_id.map(|aid| json!({"id": aid, "name": h.artist})),
        "album": album.flatten(),
        "cover": main_cover,
        "image": image,
        "covers": covers,
        "duration_ms": h.duration_ms,
        "plays": plays,
        "listening_ms": ms.unwrap_or(0),
        "first_played": first,
        "last_played": last,
        "rank": rank,
        "chart": {"unit": unit, "points": chart},
        "top_tracks": top_tracks,
        "top_albums": top_albums,
        "recent": recent,
    });
    st.stats_cache.put(ck, v.clone());
    Ok(Json(v))
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn at(y: i32, m: u32, d: u32) -> i64 {
        chrono_tz::Europe::Madrid.with_ymd_and_hms(y, m, d, 12, 0, 0).unwrap().timestamp()
    }

    #[test]
    fn meses_seguidos_hasta_hoy() {
        let tz = chrono_tz::Europe::Madrid;
        let (unit, pts) =
            monthly(&[(at(2026, 9, 3), 2), (at(2026, 9, 20), 1), (at(2026, 11, 1), 4)], tz, at(2026, 12, 5));
        assert_eq!(unit, "month");
        let got: Vec<_> = pts.iter().map(|p| (p.label.as_str(), p.plays)).collect();
        assert_eq!(got, vec![("2026-09", 3), ("2026-10", 0), ("2026-11", 4), ("2026-12", 0)]);
    }

    #[test]
    fn hora_local_decide_el_mes() {
        // 31 de octubre a las 23:30 UTC ya es noviembre en Madrid (UTC+1).
        let t = Utc.with_ymd_and_hms(2026, 10, 31, 23, 30, 0).unwrap().timestamp();
        let (_, pts) = monthly(&[(t, 1)], chrono_tz::Europe::Madrid, t);
        assert_eq!(pts, vec![Point { label: "2026-11".into(), plays: 1 }]);
    }

    #[test]
    fn muchos_meses_pasan_a_años() {
        let tz = chrono_tz::Europe::Madrid;
        let (unit, pts) = monthly(&[(at(2020, 5, 1), 3), (at(2023, 1, 1), 2)], tz, at(2026, 2, 1));
        assert_eq!(unit, "year");
        let got: Vec<_> = pts.iter().map(|p| (p.label.as_str(), p.plays)).collect();
        assert_eq!(
            got,
            vec![("2020", 3), ("2021", 0), ("2022", 0), ("2023", 2), ("2024", 0), ("2025", 0), ("2026", 0)]
        );
    }

    #[test]
    fn sin_escuchas() {
        assert!(monthly(&[], chrono_tz::Europe::Madrid, 0).1.is_empty());
    }
}
