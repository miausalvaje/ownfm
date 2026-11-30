//! Búsqueda dentro del historial propio: artistas, álbumes y canciones que el usuario ha escuchado.

use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;

use crate::{auth::CurrentUser, error::AppResult, normalize, state::AppState};

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
    pub limit: Option<i64>,
}

/// Patrón `LIKE` que busca `q` en cualquier parte, con `%`, `_` y `\` escapados.
pub fn like_pattern(q: &str) -> String {
    let mut p = String::with_capacity(q.len() + 2);
    p.push('%');
    for c in normalize::key(q).chars() {
        if matches!(c, '%' | '_' | '\\') {
            p.push('\\');
        }
        p.push(c);
    }
    p.push('%');
    p
}

#[derive(FromRow, Serialize)]
struct Hit {
    id: i64,
    title: String,
    artist: Option<String>,
    plays: i64,
    #[serde(skip)]
    image_ref: Option<String>,
    #[serde(skip)]
    album_id: Option<i64>,
    #[serde(skip)]
    cover_ref: Option<String>,
    #[sqlx(skip)]
    cover: Option<String>,
}

/// GET /api/v1/search?q=&limit=8 — como mucho `limit` de cada tipo, de más a menos escuchado.
pub async fn search(
    State(st): State<AppState>,
    CurrentUser(u): CurrentUser,
    Query(q): Query<SearchQuery>,
) -> AppResult<Json<Value>> {
    let text = q.q.unwrap_or_default();
    let limit = q.limit.unwrap_or(8).clamp(1, 50);
    // Con menos de 2 caracteres casi todo coincide: no se busca.
    if normalize::key(&text).chars().count() < 2 {
        return Ok(Json(json!({"artists": [], "albums": [], "tracks": []})));
    }
    let pat = like_pattern(&text);
    let db = &st.db;

    // Primero se filtra por nombre (tablas pequeñas) y luego se cuentan las escuchas propias por índice.
    let mut artists: Vec<Hit> = sqlx::query_as(
        "SELECT * FROM (SELECT ar.id, ar.name AS title, NULL AS artist, ar.image_ref, NULL AS album_id, \
                NULL AS cover_ref, (SELECT COUNT(*) FROM scrobbles s WHERE s.user_id = ? AND s.artist_id = ar.id) AS plays \
         FROM artists ar WHERE ar.name_key LIKE ? ESCAPE '\\') WHERE plays > 0 ORDER BY plays DESC, title LIMIT ?",
    )
    .bind(u.id)
    .bind(&pat)
    .bind(limit)
    .fetch_all(db)
    .await?;
    for a in &mut artists {
        a.cover = a.image_ref.as_ref().map(|_| format!("/api/v1/media/artist/{}", a.id));
    }

    let mut albums: Vec<Hit> = sqlx::query_as(
        "SELECT * FROM (SELECT al.id, al.title, ar.name AS artist, NULL AS image_ref, al.id AS album_id, al.cover_ref, \
                (SELECT COUNT(*) FROM scrobbles s WHERE s.user_id = ? AND s.album_id = al.id) AS plays \
         FROM albums al JOIN artists ar ON ar.id = al.artist_id WHERE al.title_key LIKE ? ESCAPE '\\') \
         WHERE plays > 0 ORDER BY plays DESC, title LIMIT ?",
    )
    .bind(u.id)
    .bind(&pat)
    .bind(limit)
    .fetch_all(db)
    .await?;

    let mut tracks: Vec<Hit> = sqlx::query_as(
        "SELECT x.*, al.cover_ref FROM (SELECT * FROM (SELECT t.id, t.title, ar.name AS artist, NULL AS image_ref, \
                (SELECT s.album_id FROM scrobbles s WHERE s.user_id = ? AND s.track_id = t.id AND s.album_id IS NOT NULL \
                 ORDER BY s.played_at DESC LIMIT 1) AS album_id, \
                (SELECT COUNT(*) FROM scrobbles s WHERE s.user_id = ? AND s.track_id = t.id) AS plays \
         FROM tracks t JOIN artists ar ON ar.id = t.artist_id WHERE t.title_key LIKE ? ESCAPE '\\') \
         WHERE plays > 0 ORDER BY plays DESC, title LIMIT ?) x LEFT JOIN albums al ON al.id = x.album_id \
         ORDER BY x.plays DESC, x.title",
    )
    .bind(u.id)
    .bind(u.id)
    .bind(&pat)
    .bind(limit)
    .fetch_all(db)
    .await?;
    for h in albums.iter_mut().chain(tracks.iter_mut()) {
        if let (Some(id), Some(_)) = (h.album_id, &h.cover_ref) {
            h.cover = Some(format!("/api/v1/media/cover/{id}"));
        }
    }

    Ok(Json(json!({"artists": artists, "albums": albums, "tracks": tracks})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patron_escapado_y_normalizado() {
        assert_eq!(like_pattern("  Bad   GYAL "), "%bad gyal%");
        assert_eq!(like_pattern("100%_a\\b"), "%100\\%\\_a\\\\b%");
    }
}
