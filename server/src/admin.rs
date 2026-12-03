//! Administración: key de Last.fm de la instancia y aprobación de usuarios.

use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;

use crate::{
    auth::CurrentUser,
    error::{AppError, AppResult},
    lastfm::{
        self,
        client::{Key, LfmError},
    },
    settings,
    state::AppState,
};

fn require_admin(u: &crate::auth::User) -> AppResult<()> {
    if u.is_admin { Ok(()) } else { Err(AppError::Forbidden("solo para administradores".into())) }
}

/// GET /api/v1/admin/lastfm
pub async fn get_lastfm(State(st): State<AppState>, CurrentUser(u): CurrentUser) -> AppResult<Json<Value>> {
    require_admin(&u)?;
    let from_config = st.cfg.lastfm.api_key.is_some() && st.cfg.lastfm.api_secret.is_some();
    let key = lastfm::instance_key(&st).await?;
    Ok(Json(json!({
        "configured": key.is_some(),
        "source": if from_config { "config" } else if key.is_some() { "settings" } else { "none" },
        "api_key": key.map(|k| k.api_key),
    })))
}

#[derive(Deserialize)]
pub struct LastfmKeyReq {
    pub api_key: String,
    pub api_secret: String,
}

/// PUT /api/v1/admin/lastfm — guarda la key de la instancia (el secret, cifrado).
pub async fn put_lastfm(
    State(st): State<AppState>,
    CurrentUser(u): CurrentUser,
    Json(req): Json<LastfmKeyReq>,
) -> AppResult<Json<Value>> {
    require_admin(&u)?;
    let (k, s) = (req.api_key.trim(), req.api_secret.trim());
    if k.len() != 32 || s.len() != 32 || !k.chars().chain(s.chars()).all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::BadRequest("la key y el secret de Last.fm son 32 caracteres hexadecimales".into()));
    }
    match st.lastfm.user_exists(&Key { api_key: k.into(), secret: s.into() }, "rj").await {
        Ok(_) | Err(LfmError::NotFound(_)) => {}
        Err(LfmError::Auth(m)) => return Err(AppError::BadRequest(format!("Last.fm no acepta esa key: {m}"))),
        Err(e) => return Err(AppError::BadGateway(e.to_string())),
    }
    settings::set(&st.db, "lastfm_api_key", k).await?;
    settings::set_secret(&st.db, &st.crypto, "lastfm_api_secret", s).await?;
    Ok(Json(json!({"ok": true})))
}

/// DELETE /api/v1/admin/lastfm
pub async fn delete_lastfm(State(st): State<AppState>, CurrentUser(u): CurrentUser) -> AppResult<Json<Value>> {
    require_admin(&u)?;
    settings::delete(&st.db, "lastfm_api_key").await?;
    settings::delete(&st.db, "lastfm_api_secret").await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Serialize, FromRow)]
pub struct AdminUser {
    pub id: i64,
    pub username: String,
    pub is_admin: bool,
    pub is_approved: bool,
    pub created_at: i64,
    pub last_login_at: Option<i64>,
    /// Navidrome propio del usuario (`null`: el de la instancia).
    pub navidrome_url: Option<String>,
    pub scrobbles: i64,
}

/// GET /api/v1/admin/users
pub async fn users(State(st): State<AppState>, CurrentUser(u): CurrentUser) -> AppResult<Json<Vec<AdminUser>>> {
    require_admin(&u)?;
    Ok(Json(
        sqlx::query_as(
            "SELECT u.id, u.username, u.is_admin, u.is_approved, u.created_at, u.last_login_at, u.navidrome_url, \
                    (SELECT COUNT(*) FROM scrobbles s WHERE s.user_id = u.id) AS scrobbles FROM users u ORDER BY u.id",
        )
        .fetch_all(&st.db)
        .await?,
    ))
}

/// Normaliza la URL de un Navidrome: http(s), con servidor, sin credenciales ni barra final.
fn clean_url(raw: &str) -> AppResult<String> {
    let bad = || AppError::BadRequest("la URL de Navidrome debe ser http(s)://servidor[:puerto][/ruta]".into());
    let u = reqwest::Url::parse(raw.trim()).map_err(|_| bad())?;
    if !matches!(u.scheme(), "http" | "https")
        || u.host_str().is_none()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return Err(bad());
    }
    Ok(u.as_str().trim_end_matches('/').to_string())
}

#[derive(Deserialize)]
pub struct NewUser {
    pub username: String,
    #[serde(default)]
    pub is_admin: bool,
    /// Navidrome propio del usuario; sin él usa el de la instancia.
    pub navidrome_url: Option<String>,
}

/// POST /api/v1/admin/users — da de alta y aprueba a un usuario antes de su primer inicio de sesión.
/// OwnFM no guarda contraseñas: entra con las de su Navidrome (el de la instancia o el suyo propio).
pub async fn create_user(
    State(st): State<AppState>,
    CurrentUser(u): CurrentUser,
    Json(req): Json<NewUser>,
) -> AppResult<Json<Value>> {
    require_admin(&u)?;
    let username = req.username.trim();
    if username.is_empty() || username.chars().count() > 100 || username.chars().any(char::is_control) {
        return Err(AppError::BadRequest("escribe un nombre de usuario válido".into()));
    }
    let url = match req.navidrome_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(clean_url(raw)?),
        None => None,
    };
    let exists: Option<(i64,)> = sqlx::query_as("SELECT id FROM users WHERE username = ? COLLATE NOCASE")
        .bind(username)
        .fetch_optional(&st.db)
        .await?;
    if exists.is_some() {
        return Err(AppError::BadRequest("ese usuario ya existe".into()));
    }
    let (id,): (i64,) = sqlx::query_as(
        "INSERT INTO users (username, display_name, is_admin, is_approved, timezone, created_at, navidrome_url) \
         VALUES (?, ?, ?, 1, ?, ?, ?) RETURNING id",
    )
    .bind(username)
    .bind(username)
    .bind(req.is_admin)
    .bind(&st.cfg.default_timezone)
    .bind(crate::db::now())
    .bind(&url)
    .fetch_one(&st.db)
    .await?;
    tracing::info!(usuario = %username, admin = req.is_admin, navidrome = ?url, por = %u.username, "usuario creado por un administrador");
    Ok(Json(json!({"ok": true, "id": id})))
}

#[derive(Deserialize)]
pub struct UserPatch {
    pub is_approved: Option<bool>,
    pub is_admin: Option<bool>,
    /// URL de su Navidrome propio; cadena vacía para volver al de la instancia.
    pub navidrome_url: Option<String>,
}

/// PATCH /api/v1/admin/users/{id}
pub async fn patch_user(
    State(st): State<AppState>,
    CurrentUser(u): CurrentUser,
    Path(id): Path<i64>,
    Json(req): Json<UserPatch>,
) -> AppResult<Json<Value>> {
    require_admin(&u)?;
    if id == u.id && (req.is_admin == Some(false) || req.is_approved == Some(false)) {
        return Err(AppError::BadRequest("no puedes quitarte a ti mismo el admin ni la aprobación".into()));
    }
    let new_url = match req.navidrome_url.as_deref().map(str::trim) {
        Some("") => Some(None),
        Some(raw) => Some(Some(clean_url(raw)?)),
        None => None,
    };
    let r = sqlx::query(
        "UPDATE users SET is_approved = COALESCE(?, is_approved), is_admin = COALESCE(?, is_admin) WHERE id = ?",
    )
    .bind(req.is_approved)
    .bind(req.is_admin)
    .bind(id)
    .execute(&st.db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    if let Some(url) = &new_url {
        sqlx::query("UPDATE users SET navidrome_url = ? WHERE id = ?").bind(url).bind(id).execute(&st.db).await?;
        // Las credenciales guardadas apuntan al Navidrome anterior: que vuelva a entrar.
        sqlx::query("UPDATE navidrome_credentials SET status = 'invalid', updated_at = ? WHERE user_id = ?")
            .bind(crate::db::now())
            .bind(id)
            .execute(&st.db)
            .await?;
    }
    if req.is_approved == Some(false) || new_url.is_some() {
        sqlx::query("DELETE FROM sessions WHERE user_id = ?").bind(id).execute(&st.db).await?;
    }
    Ok(Json(json!({"ok": true})))
}
