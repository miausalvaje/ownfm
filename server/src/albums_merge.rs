//! Álbumes repartidos por colaboraciones.
//!
//! Navidrome y Last.fm guardan una colaboración como un artista más («half•alive; Kimbra»), y OwnFM
//! identifica el álbum por (artista de la canción, título): «Now, Not Yet» salía tres veces. Aquí se
//! reconoce que el artista del álbum es una de las partes del nombre y se juntan los álbumes.
//! Es solo por nombres, sin Navidrome: sirve también con escuchas importadas.

use std::{collections::HashMap, time::Duration};

use sqlx::{Sqlite, Transaction};

use crate::{db::Db, state::AppState};

const SEPARADORES: [&str; 10] = [";", ",", " & ", " + ", " • ", " feat. ", " feat ", " ft. ", " ft ", " featuring "];

/// Clave de comparación: la normal más los guiones raros (‐ U+2010…) plegados a `-`.
fn fold(name_key: &str) -> String {
    name_key.chars().map(|c| if ('\u{2010}'..='\u{2015}').contains(&c) || c == '\u{2212}' { '-' } else { c }).collect()
}

/// Partes de un nombre de artista con colaboradores (ya plegado). Sin separadores, una sola parte.
fn parts(folded: &str) -> Vec<String> {
    let mut s = folded.to_string();
    for sep in SEPARADORES {
        s = s.replace(sep, "\u{1}");
    }
    s.split('\u{1}').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

/// ¿`artist` (clave de nombre) es el mismo artista que `album_artist` o una colaboración suya?
pub fn is_collab_of(artist: &str, album_artist: &str) -> bool {
    let (a, b) = (fold(artist), fold(album_artist));
    if a == b {
        return true;
    }
    let p = parts(&a);
    p.len() > 1 && p.contains(&b)
}

/// Si ya hay un álbum con ese título cuyo artista es una parte de `artist_key`, su artista.
pub async fn existing_album_artist(
    tx: &mut Transaction<'_, Sqlite>,
    artist_key: &str,
    title_key: &str,
) -> sqlx::Result<Option<i64>> {
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT al.artist_id, ar.name_key FROM albums al JOIN artists ar ON ar.id = al.artist_id \
         WHERE al.title_key = ? ORDER BY al.id",
    )
    .bind(title_key)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows.into_iter().find(|(_, k)| is_collab_of(artist_key, k)).map(|(id, _)| id))
}

struct Row {
    id: i64,
    artist_key: String,
}

/// Junta los álbumes del mismo título cuyos artistas son el mismo o una colaboración. Devuelve cuántos
/// álbumes ha fundido en otro.
pub async fn consolidate(db: &Db) -> sqlx::Result<usize> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT al.id, al.title_key, ar.name_key FROM albums al JOIN artists ar ON ar.id = al.artist_id \
         WHERE al.title_key IN (SELECT title_key FROM albums GROUP BY title_key HAVING COUNT(*) > 1) \
         ORDER BY al.title_key, al.id",
    )
    .fetch_all(db)
    .await?;
    let mut groups: HashMap<String, Vec<Row>> = HashMap::new();
    for (id, title_key, artist_key) in rows {
        groups.entry(title_key).or_default().push(Row { id, artist_key });
    }
    let mut merges: Vec<(i64, i64)> = Vec::new(); // (desde, hacia)
    for g in groups.values_mut() {
        // El álbum «principal» es el del artista más simple (menos partes, nombre más corto).
        g.sort_by_key(|r| (parts(&fold(&r.artist_key)).len(), r.artist_key.len(), r.id));
        let mut done = vec![false; g.len()];
        for i in 0..g.len() {
            if done[i] {
                continue;
            }
            for j in i + 1..g.len() {
                if !done[j] && is_collab_of(&g[j].artist_key, &g[i].artist_key) {
                    done[j] = true;
                    merges.push((g[j].id, g[i].id));
                }
            }
        }
    }
    let n = merges.len();
    if n == 0 {
        return Ok(0);
    }
    let mut tx = db.begin().await?;
    for (from, into) in merges {
        merge(&mut tx, from, into).await?;
    }
    tx.commit().await?;
    Ok(n)
}

async fn merge(tx: &mut Transaction<'_, Sqlite>, from: i64, into: i64) -> sqlx::Result<()> {
    sqlx::query("UPDATE scrobbles SET album_id = ? WHERE album_id = ?")
        .bind(into)
        .bind(from)
        .execute(&mut **tx)
        .await?;
    sqlx::query("UPDATE OR IGNORE track_navidrome SET album_id = ? WHERE album_id = ?")
        .bind(into)
        .bind(from)
        .execute(&mut **tx)
        .await?;
    sqlx::query("DELETE FROM track_navidrome WHERE album_id = ?").bind(from).execute(&mut **tx).await?;
    // Datos del álbum que se va: se conserva lo que el principal no tenga; la portada de Navidrome gana.
    sqlx::query(
        "UPDATE albums SET \
           mbid = COALESCE(mbid, (SELECT mbid FROM albums WHERE id = ?1)), \
           navidrome_id = COALESCE(navidrome_id, (SELECT navidrome_id FROM albums WHERE id = ?1)), \
           cover_ref = CASE WHEN cover_ref LIKE 'nd:%' THEN cover_ref \
                            WHEN (SELECT cover_ref FROM albums WHERE id = ?1) LIKE 'nd:%' \
                              THEN (SELECT cover_ref FROM albums WHERE id = ?1) \
                            ELSE COALESCE(cover_ref, (SELECT cover_ref FROM albums WHERE id = ?1)) END \
         WHERE id = ?2",
    )
    .bind(from)
    .bind(into)
    .execute(&mut **tx)
    .await?;
    sqlx::query("DELETE FROM albums WHERE id = ?").bind(from).execute(&mut **tx).await?;
    Ok(())
}

/// Tarea de fondo: al arrancar y cada hora (una colaboración puede llegar antes que el álbum principal).
pub async fn run(st: AppState) {
    loop {
        {
            let _turno = st.write_lock.lock().await;
            match consolidate(&st.db).await {
                Ok(0) => {}
                Ok(n) => tracing::info!(albumes = n, "álbumes de colaboraciones unidos con el del artista principal"),
                Err(e) => tracing::warn!(error = %e, "uniendo álbumes de colaboraciones"),
            }
        }
        tokio::time::sleep(Duration::from_secs(3600)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normalize;

    #[test]
    fn colaboraciones() {
        assert!(is_collab_of("half•alive; kimbra", "half•alive"));
        assert!(is_collab_of("s3rl feat charlotte", "s3rl"));
        assert!(is_collab_of("s3rl & pinkii", "s3rl"));
        assert!(is_collab_of("かめりあ • camellia", "camellia"));
        assert!(is_collab_of("the weeknd & ariana grande", "the weeknd"));
        assert!(is_collab_of("xi + sta", "xi"));
        assert!(is_collab_of("f‐777", "f-777"), "guion U+2010 y guion normal");
        assert!(is_collab_of("half•alive", "half•alive"));
    }

    #[test]
    fn no_son_colaboraciones() {
        assert!(!is_collab_of("half•alive", "half•alive; kimbra"), "al revés no");
        assert!(!is_collab_of("black eyed peas", "wolfgang gartner"));
        assert!(!is_collab_of("alan walker", "teminite"));
        // Sin separador no se parte por la mitad: «half•alive» no contiene «half».
        assert!(!is_collab_of("half•alive", "half"));
        assert!(!is_collab_of("sta", "t+pazolite"));
        assert!(!is_collab_of("t+pazolite", "t"), "sin espacios no se parte");
    }

    async fn album(db: &Db, artist: &str, title: &str) -> (i64, i64) {
        let (a,): (i64,) = sqlx::query_as(
            "INSERT INTO artists (name, name_key) VALUES (?1, ?2) ON CONFLICT(name_key) DO UPDATE SET name = name RETURNING id",
        )
        .bind(artist)
        .bind(normalize::key(artist))
        .fetch_one(db)
        .await
        .unwrap();
        let (al,): (i64,) =
            sqlx::query_as("INSERT INTO albums (title, title_key, artist_id) VALUES (?1, ?2, ?3) RETURNING id")
                .bind(title)
                .bind(normalize::key(title))
                .bind(a)
                .fetch_one(db)
                .await
                .unwrap();
        (a, al)
    }

    async fn escucha(db: &Db, artist_id: i64, album_id: i64, title: &str, at: i64) {
        sqlx::query(
            "INSERT INTO users (username, display_name, created_at) VALUES ('ana', 'ana', 0) ON CONFLICT DO NOTHING",
        )
        .execute(db)
        .await
        .unwrap();
        let (t,): (i64,) = sqlx::query_as(
            "INSERT INTO tracks (title, title_key, artist_id) VALUES (?1, ?2, ?3) \
             ON CONFLICT(artist_id, title_key) DO UPDATE SET title = title RETURNING id",
        )
        .bind(title)
        .bind(normalize::key(title))
        .bind(artist_id)
        .fetch_one(db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO scrobbles (user_id, track_id, album_id, artist_id, played_at, source, created_at) \
             VALUES ((SELECT id FROM users WHERE username = 'ana'), ?, ?, ?, ?, 'navidrome', 0)",
        )
        .bind(t)
        .bind(album_id)
        .bind(artist_id)
        .bind(at)
        .execute(db)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn junta_los_tres_now_not_yet_y_deja_los_ajenos() {
        let db = crate::db::open_memory().await.unwrap();
        let (a1, al1) = album(&db, "half•alive", "Now, Not Yet").await;
        let (a2, al2) = album(&db, "half•alive; Samm Henshaw", "Now, Not Yet").await;
        let (a3, al3) = album(&db, "half•alive; Kimbra", "Now, Not Yet").await;
        let (b1, bl1) = album(&db, "Black Eyed Peas", "Remixes").await;
        let (b2, bl2) = album(&db, "Wolfgang Gartner", "Remixes").await;
        escucha(&db, a1, al1, "RUNAWAY", 1).await;
        escucha(&db, a2, al2, "Rest", 2).await;
        escucha(&db, a3, al3, "ice cold.", 3).await;
        escucha(&db, b1, bl1, "X", 4).await;
        escucha(&db, b2, bl2, "Y", 5).await;
        sqlx::query("UPDATE albums SET cover_ref = 'nd:abc' WHERE id = ?").bind(al3).execute(&db).await.unwrap();

        assert_eq!(consolidate(&db).await.unwrap(), 2);
        let (n, ids): (i64, String) =
            sqlx::query_as("SELECT COUNT(*), GROUP_CONCAT(id) FROM albums WHERE title_key = 'now, not yet'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!((n, ids), (1, al1.to_string()));
        let (e,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM scrobbles WHERE album_id = ?").bind(al1).fetch_one(&db).await.unwrap();
        assert_eq!(e, 3, "las escuchas pasan al álbum principal");
        let (cover,): (Option<String>,) =
            sqlx::query_as("SELECT cover_ref FROM albums WHERE id = ?").bind(al1).fetch_one(&db).await.unwrap();
        assert_eq!(cover.as_deref(), Some("nd:abc"), "se conserva la portada de Navidrome");
        let (r,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM albums WHERE title_key = 'remixes'").fetch_one(&db).await.unwrap();
        assert_eq!(r, 2, "artistas sin relación no se juntan");
        let (t,): (i64,) = sqlx::query_as("SELECT COUNT(DISTINCT artist_id) FROM scrobbles WHERE album_id = ?")
            .bind(al1)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(t, 3, "cada escucha conserva el artista de su canción");
        assert_eq!(consolidate(&db).await.unwrap(), 0, "idempotente");
    }
}
