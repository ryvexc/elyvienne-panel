use axum::{
    extract::{Extension, Path, Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use argon2::{password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString}, Argon2};
use rand_core::OsRng;
use chrono::Utc;
use sha2::{Digest, Sha256};
use serde::{Deserialize, Serialize};
use sqlx::{sqlite::SqlitePoolOptions, Row, SqlitePool};
use std::{
    env,
    io::ErrorKind,
    net::SocketAddr,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    task::JoinSet,
    time::timeout,
};
use tower_http::trace::TraceLayer;

#[derive(Clone)]
struct AppState { db: SqlitePool }

#[derive(Debug, Clone, Serialize)]
struct AuthUser { id: i64, name: String, email: String }

#[derive(Deserialize)]
struct RegisterInput { name: String, email: String, password: String }

#[derive(Deserialize)]
struct LoginInput { email: String, password: String }

const SESSION_SECONDS: i64 = 7 * 24 * 60 * 60;

#[derive(Debug, Serialize)]
struct Project {
    id: String,
    name: String,
    client: String,
    status: String,
    due: String,
    tone: String,
    category: String,
    description: String,
    archived: bool,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Deserialize)]
struct ProjectInput {
    name: String,
    client: String,
    #[serde(default)]
    status: Option<String>,
    due: String,
    #[serde(default = "default_tone")]
    tone: String,
    #[serde(default = "default_category")]
    category: String,
    #[serde(default)]
    description: String,
}
#[derive(Deserialize)]
struct ProjectStatusInput { status: String }

#[derive(Debug, Serialize)]
struct LocalService {
    id: String,
    name: String,
    ip: String,
    port: String,
    protocol: String,
    route_path: String,
    status: String,
    tone: String,
    description: String,
    last_checked_at: String,
    last_latency_ms: Option<i64>,
    last_check_info: String,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Deserialize)]
struct LocalServiceInput {
    name: String,
    ip: String,
    #[serde(default)]
    port: String,
    #[serde(default = "default_protocol")]
    protocol: String,
    #[serde(default)]
    route_path: String,
    #[serde(default)]
    status: Option<String>,
    #[serde(default = "default_tone")]
    tone: String,
    #[serde(default)]
    description: String,
}

struct ProbeResult {
    status: String,
    latency_ms: Option<i64>,
    info: String,
    checked_at: String,
}

const PROBE_TIMEOUT: Duration = Duration::from_millis(1500);

#[derive(Debug, Serialize, Deserialize)]
struct Settings {
    workspace: String,
    email: String,
    timezone: String,
    notifications_project: bool,
    notifications_weekly: bool,
    workspace_public: bool,
}

#[derive(Debug, Serialize)]
struct Activity { id: i64, actor: String, action: String, target: String, created_at: String }

#[derive(Debug, Serialize)]
struct Overview { total_projects: i64, on_projects: i64, off_projects: i64 }

fn default_tone() -> String { "t1".into() }
fn default_protocol() -> String { "http".into() }
fn default_category() -> String { "Design & Development".into() }
fn now() -> String { Utc::now().to_rfc3339() }

fn project_from_row(row: sqlx::sqlite::SqliteRow) -> Project {
    Project {
        id: row.get("id"), name: row.get("name"), client: row.get("client"),
        status: row.get("status"), due: row.get("due"), tone: row.get("tone"),
        category: row.get("category"), description: row.get("description"), archived: row.get::<i64,_>("archived") != 0,
        created_at: row.get("created_at"), updated_at: row.get("updated_at"),
    }
}

fn local_service_from_row(row: sqlx::sqlite::SqliteRow) -> LocalService {
    LocalService {
        id: row.get("id"),
        name: row.get("name"),
        ip: row.get("ip"),
        port: row.get("port"),
        protocol: row.get("protocol"),
        route_path: row.try_get("route_path").unwrap_or_default(),
        status: row.get("status"),
        tone: row.get("tone"),
        description: row.get("description"),
        last_checked_at: row.try_get("last_checked_at").unwrap_or_default(),
        last_latency_ms: row.try_get("last_latency_ms").ok().flatten(),
        last_check_info: row.try_get("last_check_info").unwrap_or_default(),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

async fn table_columns(db: &SqlitePool, table: &str) -> Result<Vec<String>, sqlx::Error> {
    let query = format!("PRAGMA table_info({table})");
    Ok(sqlx::query(&query)
        .fetch_all(db)
        .await?
        .into_iter()
        .map(|row| row.get::<String, _>("name"))
        .collect())
}

async fn initialize(db: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query("CREATE TABLE IF NOT EXISTS users (
        id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, email TEXT NOT NULL UNIQUE,
        password_hash TEXT NOT NULL, created_at TEXT NOT NULL
    )").execute(db).await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS sessions (
        token_hash TEXT PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        expires_at INTEGER NOT NULL, created_at TEXT NOT NULL
    )").execute(db).await?;

    let first_user_id: Option<i64> = sqlx::query_scalar("SELECT id FROM users ORDER BY id ASC LIMIT 1")
        .fetch_optional(db)
        .await?;

    let previous_schema: Option<String> = sqlx::query_scalar("SELECT sql FROM sqlite_master WHERE type='table' AND name='projects'").fetch_optional(db).await?;
    let migrate_projects = previous_schema.as_deref().is_some_and(|schema| !schema.contains("id TEXT PRIMARY KEY"));
    if migrate_projects {
        let mut tx = db.begin().await?;
        let rows = sqlx::query("SELECT * FROM projects").fetch_all(&mut *tx).await?;
        sqlx::query("ALTER TABLE projects RENAME TO projects_legacy_v1").execute(&mut *tx).await?;
        sqlx::query("CREATE TABLE projects (
            id TEXT PRIMARY KEY, user_id INTEGER REFERENCES users(id) ON DELETE CASCADE,
            name TEXT NOT NULL, client TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'Off' CHECK(status IN ('On','Off')),
            due TEXT NOT NULL, tone TEXT NOT NULL DEFAULT 't1', category TEXT NOT NULL DEFAULT 'Design & Development',
            description TEXT NOT NULL DEFAULT '', archived INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
        )").execute(&mut *tx).await?;
        for row in rows {
            let id = uuid::Uuid::new_v4().to_string();
            let status: String = row.get("status");
            let archived = row.try_get::<i64, _>("archived").unwrap_or(0);
            let owner_id = row.try_get::<Option<i64>, _>("user_id").ok().flatten().or(first_user_id);
            sqlx::query("INSERT INTO projects(id,user_id,name,client,status,due,tone,category,description,archived,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)")
                .bind(id).bind(owner_id).bind(row.get::<String, _>("name")).bind(row.get::<String, _>("client"))
                .bind(if status == "In progress" || status == "On" { "On" } else { "Off" })
                .bind(row.get::<String, _>("due")).bind(row.try_get::<String, _>("tone").unwrap_or_else(|_| default_tone()))
                .bind(row.try_get::<String, _>("category").unwrap_or_else(|_| default_category()))
                .bind(row.try_get::<String, _>("description").unwrap_or_default()).bind(archived)
                .bind(row.get::<String, _>("created_at")).bind(row.get::<String, _>("updated_at"))
                .execute(&mut *tx).await?;
        }
        sqlx::query("DROP TABLE projects_legacy_v1").execute(&mut *tx).await?;
        tx.commit().await?;
    } else {
        sqlx::query("CREATE TABLE IF NOT EXISTS projects (
            id TEXT PRIMARY KEY, user_id INTEGER REFERENCES users(id) ON DELETE CASCADE,
            name TEXT NOT NULL, client TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'Off' CHECK(status IN ('On','Off')),
            due TEXT NOT NULL, tone TEXT NOT NULL DEFAULT 't1', category TEXT NOT NULL DEFAULT 'Design & Development',
            description TEXT NOT NULL DEFAULT '', archived INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
        )").execute(db).await?;
    }
    let project_cols = table_columns(db, "projects").await?;
    if !project_cols.iter().any(|col| col == "user_id") {
        sqlx::query("ALTER TABLE projects ADD COLUMN user_id INTEGER REFERENCES users(id) ON DELETE CASCADE")
            .execute(db).await?;
        if let Some(uid) = first_user_id {
            sqlx::query("UPDATE projects SET user_id=? WHERE user_id IS NULL")
                .bind(uid)
                .execute(db).await?;
        }
    }
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_projects_user_id ON projects(user_id)").execute(db).await?;

    let previous_settings_schema: Option<String> = sqlx::query_scalar("SELECT sql FROM sqlite_master WHERE type='table' AND name='settings'").fetch_optional(db).await?;
    let migrate_settings = previous_settings_schema.as_deref().is_some_and(|schema| !schema.contains("user_id INTEGER PRIMARY KEY"));
    if migrate_settings {
        let mut tx = db.begin().await?;
        let legacy_row = sqlx::query("SELECT workspace,email,timezone,notifications_project,notifications_weekly,workspace_public FROM settings LIMIT 1")
            .fetch_optional(&mut *tx)
            .await?;
        sqlx::query("ALTER TABLE settings RENAME TO settings_legacy_v1").execute(&mut *tx).await?;
        sqlx::query("CREATE TABLE settings (
            user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
            workspace TEXT NOT NULL, email TEXT NOT NULL,
            timezone TEXT NOT NULL, notifications_project INTEGER NOT NULL DEFAULT 1,
            notifications_weekly INTEGER NOT NULL DEFAULT 0, workspace_public INTEGER NOT NULL DEFAULT 0
        )").execute(&mut *tx).await?;
        if let (Some(row), Some(uid)) = (legacy_row, first_user_id) {
            sqlx::query("INSERT OR IGNORE INTO settings(user_id,workspace,email,timezone,notifications_project,notifications_weekly,workspace_public) VALUES(?,?,?,?,?,?,?)")
                .bind(uid)
                .bind(row.get::<String, _>("workspace"))
                .bind(row.get::<String, _>("email"))
                .bind(row.get::<String, _>("timezone"))
                .bind(row.get::<i64, _>("notifications_project"))
                .bind(row.get::<i64, _>("notifications_weekly"))
                .bind(row.get::<i64, _>("workspace_public"))
                .execute(&mut *tx).await?;
        }
        sqlx::query("INSERT OR IGNORE INTO settings(user_id,workspace,email,timezone) SELECT id,'Studio workspace',email,'Asia/Jakarta (WIB)' FROM users")
            .execute(&mut *tx).await?;
        sqlx::query("DROP TABLE settings_legacy_v1").execute(&mut *tx).await?;
        tx.commit().await?;
    } else {
        sqlx::query("CREATE TABLE IF NOT EXISTS settings (
            user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
            workspace TEXT NOT NULL, email TEXT NOT NULL,
            timezone TEXT NOT NULL, notifications_project INTEGER NOT NULL DEFAULT 1,
            notifications_weekly INTEGER NOT NULL DEFAULT 0, workspace_public INTEGER NOT NULL DEFAULT 0
        )").execute(db).await?;
    }

    sqlx::query("CREATE TABLE IF NOT EXISTS activities (
        id INTEGER PRIMARY KEY AUTOINCREMENT, user_id INTEGER REFERENCES users(id) ON DELETE CASCADE,
        actor TEXT NOT NULL, action TEXT NOT NULL,
        target TEXT NOT NULL, created_at TEXT NOT NULL
    )").execute(db).await?;
    let activity_cols = table_columns(db, "activities").await?;
    if !activity_cols.iter().any(|col| col == "user_id") {
        sqlx::query("ALTER TABLE activities ADD COLUMN user_id INTEGER REFERENCES users(id) ON DELETE CASCADE")
            .execute(db).await?;
        sqlx::query("UPDATE activities SET user_id=(SELECT users.id FROM users WHERE users.name=activities.actor ORDER BY users.id ASC LIMIT 1) WHERE user_id IS NULL")
            .execute(db).await?;
        if let Some(uid) = first_user_id {
            sqlx::query("UPDATE activities SET user_id=? WHERE user_id IS NULL")
                .bind(uid)
                .execute(db).await?;
        }
    }
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_activities_user_id ON activities(user_id)").execute(db).await?;

    sqlx::query("CREATE TABLE IF NOT EXISTS local_services (
        id TEXT PRIMARY KEY,
        user_id INTEGER REFERENCES users(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        ip TEXT NOT NULL,
        port TEXT NOT NULL DEFAULT '',
        protocol TEXT NOT NULL DEFAULT 'http',
        route_path TEXT NOT NULL DEFAULT '',
        status TEXT NOT NULL DEFAULT 'Off' CHECK(status IN ('On','Off')),
        tone TEXT NOT NULL DEFAULT 't1',
        description TEXT NOT NULL DEFAULT '',
        last_checked_at TEXT NOT NULL DEFAULT '',
        last_latency_ms INTEGER,
        last_check_info TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    )").execute(db).await?;
    let existing_cols = table_columns(db, "local_services").await?;
    for (col, ddl) in [
        ("route_path", "ALTER TABLE local_services ADD COLUMN route_path TEXT NOT NULL DEFAULT ''"),
        ("last_checked_at", "ALTER TABLE local_services ADD COLUMN last_checked_at TEXT NOT NULL DEFAULT ''"),
        ("last_latency_ms", "ALTER TABLE local_services ADD COLUMN last_latency_ms INTEGER"),
        ("last_check_info", "ALTER TABLE local_services ADD COLUMN last_check_info TEXT NOT NULL DEFAULT ''"),
    ] {
        if !existing_cols.iter().any(|existing| existing == col) {
            sqlx::query(ddl).execute(db).await?;
        }
    }
    if !existing_cols.iter().any(|existing| existing == "user_id") {
        sqlx::query("ALTER TABLE local_services ADD COLUMN user_id INTEGER REFERENCES users(id) ON DELETE CASCADE")
            .execute(db).await?;
        if let Some(uid) = first_user_id {
            sqlx::query("UPDATE local_services SET user_id=? WHERE user_id IS NULL")
                .bind(uid)
                .execute(db).await?;
        }
    }
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_local_services_user_id ON local_services(user_id)").execute(db).await?;
    Ok(())
}

fn session_cookie(token: &str) -> HeaderValue {
    let secure = env::var("COOKIE_SECURE").map(|value| value == "true").unwrap_or(false);
    let mut value = format!("elyvienne_session={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={SESSION_SECONDS}");
    if secure { value.push_str("; Secure"); }
    HeaderValue::from_str(&value).expect("valid session cookie")
}

fn expired_cookie() -> HeaderValue {
    let secure = env::var("COOKIE_SECURE").map(|value| value == "true").unwrap_or(false);
    let mut value = "elyvienne_session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0".to_owned();
    if secure { value.push_str("; Secure"); }
    HeaderValue::from_str(&value).expect("valid expired cookie")
}

fn cookie_token(headers: &axum::http::HeaderMap) -> Option<String> {
    headers.get(header::COOKIE)?.to_str().ok()?.split(';').find_map(|part| {
        let (key, value) = part.trim().split_once('=')?;
        (key == "elyvienne_session").then(|| value.to_owned())
    })
}

fn token_hash(token: &str) -> String { format!("{:x}", Sha256::digest(token.as_bytes())) }

async fn create_session(db: &SqlitePool, user_id: i64) -> Result<String, (StatusCode, String)> {
    let token = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO sessions(token_hash,user_id,expires_at,created_at) VALUES(?,?,?,?)")
        .bind(token_hash(&token)).bind(user_id).bind(Utc::now().timestamp() + SESSION_SECONDS).bind(now())
        .execute(db).await.map_err(internal)?;
    Ok(token)
}

async fn ensure_user_settings(db: &SqlitePool, user: &AuthUser) -> Result<(), (StatusCode, String)> {
    sqlx::query("INSERT OR IGNORE INTO settings(user_id,workspace,email,timezone) VALUES(?,?,?,?)")
        .bind(user.id)
        .bind("Studio workspace")
        .bind(&user.email)
        .bind("Asia/Jakarta (WIB)")
        .execute(db)
        .await
        .map_err(internal)?;
    Ok(())
}

async fn register(State(s): State<AppState>, Json(input): Json<RegisterInput>) -> Result<Response, (StatusCode, String)> {
    let name = input.name.trim();
    let email = input.email.trim().to_lowercase();
    if name.is_empty() || email.is_empty() || !email.contains('@') || input.password.len() < 8 {
        return Err((StatusCode::BAD_REQUEST, "Isi nama dan email yang valid. Password minimal 8 karakter.".into()));
    }
    let salt = SaltString::generate(&mut OsRng);
    let password_hash = Argon2::default().hash_password(input.password.as_bytes(), &salt)
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Gagal mengamankan password".into()))?.to_string();
    let inserted = sqlx::query("INSERT INTO users(name,email,password_hash,created_at) VALUES(?,?,?,?)")
        .bind(name).bind(&email).bind(password_hash).bind(now()).execute(&s.db).await;
    let user_id = match inserted {
        Ok(result) => result.last_insert_rowid(),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => return Err((StatusCode::CONFLICT, "Email sudah terdaftar".into())),
        Err(error) => return Err(internal(error)),
    };
    let auth_user = AuthUser { id: user_id, name: name.into(), email };
    ensure_user_settings(&s.db, &auth_user).await?;
    let token = create_session(&s.db, user_id).await?;
    let mut response = (StatusCode::CREATED, Json(auth_user)).into_response();
    response.headers_mut().insert(header::SET_COOKIE, session_cookie(&token));
    Ok(response)
}

async fn login(State(s): State<AppState>, Json(input): Json<LoginInput>) -> Result<Response, (StatusCode, String)> {
    let email = input.email.trim().to_lowercase();
    let row = sqlx::query("SELECT id,name,email,password_hash FROM users WHERE email=?").bind(email).fetch_optional(&s.db).await.map_err(internal)?;
    let Some(row) = row else { return Err((StatusCode::UNAUTHORIZED, "Email atau password salah".into())); };
    let stored: String = row.get("password_hash");
    let valid = PasswordHash::new(&stored).ok().is_some_and(|hash| Argon2::default().verify_password(input.password.as_bytes(), &hash).is_ok());
    if !valid { return Err((StatusCode::UNAUTHORIZED, "Email atau password salah".into())); }
    let user_id: i64 = row.get("id");
    let token = create_session(&s.db, user_id).await?;
    let mut response = Json(AuthUser { id: user_id, name: row.get("name"), email: row.get("email") }).into_response();
    response.headers_mut().insert(header::SET_COOKIE, session_cookie(&token));
    Ok(response)
}

async fn logout(State(s): State<AppState>, request: Request) -> Response {
    if let Some(token) = cookie_token(request.headers()) {
        let _ = sqlx::query("DELETE FROM sessions WHERE token_hash=?").bind(token_hash(&token)).execute(&s.db).await;
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().insert(header::SET_COOKIE, expired_cookie());
    response
}

async fn require_auth(State(s): State<AppState>, mut request: Request, next: Next) -> Response {
    let Some(token) = cookie_token(request.headers()) else { return StatusCode::UNAUTHORIZED.into_response(); };
    let row = sqlx::query("SELECT users.id,users.name,users.email FROM sessions JOIN users ON users.id=sessions.user_id WHERE sessions.token_hash=? AND sessions.expires_at>? ")
        .bind(token_hash(&token)).bind(Utc::now().timestamp()).fetch_optional(&s.db).await;
    let Ok(Some(row)) = row else { return StatusCode::UNAUTHORIZED.into_response(); };
    request.extensions_mut().insert(AuthUser { id: row.get("id"), name: row.get("name"), email: row.get("email") });
    next.run(request).await
}

async fn me(axum::Extension(user): axum::Extension<AuthUser>) -> Json<AuthUser> { Json(user) }

async fn list_projects(State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<Json<Vec<Project>>, (StatusCode, String)> {
    let rows = sqlx::query("SELECT * FROM projects WHERE user_id=? ORDER BY created_at DESC, id DESC")
        .bind(user.id)
        .fetch_all(&s.db).await.map_err(internal)?;
    Ok(Json(rows.into_iter().map(project_from_row).collect()))
}

async fn create_project(State(s): State<AppState>, Extension(user): Extension<AuthUser>, Json(input): Json<ProjectInput>) -> Result<(StatusCode, Json<Project>), (StatusCode, String)> {
    validate_project(&input)?;
    let timestamp = now();
    // Status is intentionally omitted from the create form and defaults to Off.
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO projects(id,user_id,name,client,due,tone,category,description,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,?)")
        .bind(&id).bind(user.id).bind(input.name.trim()).bind(input.client.trim()).bind(&input.due).bind(&input.tone)
        .bind(&input.category).bind(&input.description).bind(&timestamp).bind(&timestamp)
        .execute(&s.db).await.map_err(internal)?;
    add_activity(&s.db, user.id, &user.name, "menambahkan project", input.name.trim()).await?;
    let row = sqlx::query("SELECT * FROM projects WHERE id=? AND user_id=?").bind(&id).bind(user.id).fetch_one(&s.db).await.map_err(internal)?;
    Ok((StatusCode::CREATED, Json(project_from_row(row))))
}

async fn update_project(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>, Json(input): Json<ProjectInput>) -> Result<Json<Project>, (StatusCode, String)> {
    validate_project(&input)?;
    let status = input.status.as_deref().unwrap_or("Off");
    if !["On", "Off"].contains(&status) { return Err((StatusCode::BAD_REQUEST, "Status project harus On atau Off".into())); }
    let timestamp = now();
    let result = sqlx::query("UPDATE projects SET name=?,client=?,status=?,due=?,tone=?,category=?,description=?,updated_at=? WHERE id=? AND user_id=?")
        .bind(input.name.trim()).bind(input.client.trim()).bind(status).bind(&input.due).bind(&input.tone)
        .bind(&input.category).bind(&input.description).bind(timestamp).bind(&id).bind(user.id)
        .execute(&s.db).await.map_err(internal)?;
    if result.rows_affected() == 0 { return Err((StatusCode::NOT_FOUND, "Project tidak ditemukan".into())); }
    add_activity(&s.db, user.id, &user.name, "memperbarui project", input.name.trim()).await?;
    let row = sqlx::query("SELECT * FROM projects WHERE id=? AND user_id=?").bind(&id).bind(user.id).fetch_one(&s.db).await.map_err(internal)?;
    Ok(Json(project_from_row(row)))
}

async fn delete_project(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<StatusCode, (StatusCode, String)> {
    let row = sqlx::query("SELECT name FROM projects WHERE id=? AND user_id=?").bind(&id).bind(user.id).fetch_optional(&s.db).await.map_err(internal)?;
    let Some(row) = row else { return Err((StatusCode::NOT_FOUND, "Project tidak ditemukan".into())); };
    let name: String = row.get("name");
    sqlx::query("DELETE FROM projects WHERE id=? AND user_id=?").bind(&id).bind(user.id).execute(&s.db).await.map_err(internal)?;
    add_activity(&s.db, user.id, &user.name, "menghapus project", &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn archive_project(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<StatusCode, (StatusCode, String)> {
    let result = sqlx::query("UPDATE projects SET archived=1,updated_at=? WHERE id=? AND user_id=?").bind(now()).bind(&id).bind(user.id).execute(&s.db).await.map_err(internal)?;
    if result.rows_affected() == 0 { return Err((StatusCode::NOT_FOUND, "Project tidak ditemukan".into())); }
    add_activity(&s.db, user.id, &user.name, "mengarsipkan project", &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_project_status(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>, Json(input): Json<ProjectStatusInput>) -> Result<StatusCode, (StatusCode, String)> {
    if !["On", "Off"].contains(&input.status.as_str()) { return Err((StatusCode::BAD_REQUEST, "Status project harus On atau Off".into())); }
    let result = sqlx::query("UPDATE projects SET status=?,updated_at=? WHERE id=? AND user_id=?").bind(&input.status).bind(now()).bind(&id).bind(user.id).execute(&s.db).await.map_err(internal)?;
    if result.rows_affected() == 0 { return Err((StatusCode::NOT_FOUND, "Project tidak ditemukan".into())); }
    add_activity(&s.db, user.id, &user.name, if input.status == "On" { "mengaktifkan project" } else { "menonaktifkan project" }, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn validate_project(p: &ProjectInput) -> Result<(), (StatusCode, String)> {
    if p.name.trim().is_empty() || p.client.trim().is_empty() || p.due.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Nama, client, dan deadline wajib diisi".into()));
    }
    Ok(())
}

fn validate_local_service(input: &LocalServiceInput) -> Result<(String, String, String, String, String, String, String), (StatusCode, String)> {
    let name = input.name.trim();
    let ip = input.ip.trim();
    if name.is_empty() || ip.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Nama dan IP Address wajib diisi".into()));
    }
    if !ip.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-')) {
        return Err((StatusCode::BAD_REQUEST, "Format IP Address atau host tidak valid".into()));
    }
    let port_raw = input.port.trim();
    let port = if port_raw.is_empty() {
        String::new()
    } else {
        match port_raw.parse::<u16>() {
            Ok(n) if n >= 1 => n.to_string(),
            _ => return Err((StatusCode::BAD_REQUEST, "Port harus berupa angka antara 1 sampai 65535".into())),
        }
    };
    let protocol_raw = input.protocol.trim().to_lowercase();
    let protocol = if protocol_raw.is_empty() { "http".to_owned() } else { protocol_raw };
    if !["http", "https", "ssh", "tcp"].contains(&protocol.as_str()) {
        return Err((StatusCode::BAD_REQUEST, "Protokol harus http, https, ssh, atau tcp".into()));
    }
    let route_raw = input.route_path.trim();
    if route_raw.len() > 256 || !route_raw.chars().all(|c| !c.is_whitespace() && !c.is_control() && !matches!(c, '"' | '\'' | '<' | '>')) {
        return Err((StatusCode::BAD_REQUEST, "Format route/path tidak valid".into()));
    }
    let route_path = if route_raw.is_empty() || route_raw == "/" {
        String::new()
    } else if route_raw.starts_with('/') {
        route_raw.to_owned()
    } else {
        format!("/{route_raw}")
    };
    let status = input.status.as_deref().unwrap_or("Off");
    if !["On", "Off"].contains(&status) {
        return Err((StatusCode::BAD_REQUEST, "Status layanan harus On atau Off".into()));
    }
    let tone = if ["t1", "t2", "t3", "t4", "t5"].contains(&input.tone.as_str()) {
        input.tone.clone()
    } else {
        default_tone()
    };
    Ok((name.to_owned(), ip.to_owned(), port, protocol, route_path, status.to_owned(), tone))
}

fn resolve_target_port(protocol: &str, port: &str) -> Option<u16> {
    if !port.is_empty() {
        return port.parse::<u16>().ok().filter(|n| *n >= 1);
    }
    match protocol {
        "http" => Some(80),
        "https" => Some(443),
        "ssh" => Some(22),
        _ => None,
    }
}

fn parse_http_status(bytes: &[u8]) -> Option<u16> {
    let text = std::str::from_utf8(bytes).ok()?;
    let line = text.lines().next()?;
    let mut parts = line.split_whitespace();
    let version = parts.next()?;
    if !version.starts_with("HTTP/") {
        return None;
    }
    parts.next()?.parse::<u16>().ok()
}

async fn probe_local_service(ip: &str, port: &str, protocol: &str, route_path: &str) -> ProbeResult {
    let checked_at = now();
    let Some(target_port) = resolve_target_port(protocol, port) else {
        return ProbeResult {
            status: "Off".into(),
            latency_ms: None,
            info: "Port wajib untuk TCP".into(),
            checked_at,
        };
    };

    let addr = if ip.contains(':') {
        format!("[{ip}]:{target_port}")
    } else {
        format!("{ip}:{target_port}")
    };

    let start = Instant::now();
    let stream = match timeout(PROBE_TIMEOUT, TcpStream::connect(&addr)).await {
        Err(_) => {
            return ProbeResult {
                status: "Off".into(),
                latency_ms: None,
                info: "Timeout".into(),
                checked_at,
            };
        }
        Ok(Err(err)) => {
            let info = match err.kind() {
                ErrorKind::ConnectionRefused => "Connection refused",
                ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable => "Host unreachable",
                ErrorKind::TimedOut => "Timeout",
                _ => "Tidak dapat diakses",
            };
            return ProbeResult {
                status: "Off".into(),
                latency_ms: None,
                info: info.into(),
                checked_at,
            };
        }
        Ok(Ok(stream)) => stream,
    };

    if protocol == "http" {
        let mut stream = stream;
        let path = if route_path.is_empty() { "/" } else { route_path };
        let host_header = if ip.contains(':') {
            format!("[{ip}]:{target_port}")
        } else if target_port == 80 {
            ip.to_owned()
        } else {
            format!("{ip}:{target_port}")
        };
        let req = format!("GET {path} HTTP/1.1\r\nHost: {host_header}\r\nUser-Agent: elyvienne-panel\r\nConnection: close\r\n\r\n");
        if timeout(PROBE_TIMEOUT, stream.write_all(req.as_bytes())).await.is_err() {
            return ProbeResult {
                status: "Off".into(),
                latency_ms: None,
                info: "HTTP timeout".into(),
                checked_at,
            };
        }
        let mut buf = [0u8; 256];
        match timeout(PROBE_TIMEOUT, stream.read(&mut buf)).await {
            Ok(Ok(n)) if n > 0 => {
                let latency = start.elapsed().as_millis().max(1) as i64;
                if let Some(code) = parse_http_status(&buf[..n]) {
                    let has_custom_path = !route_path.is_empty() && route_path != "/";
                    let ok = if has_custom_path {
                        (200..=399).contains(&code) || matches!(code, 401 | 403 | 405)
                    } else {
                        (100..=499).contains(&code)
                    };
                    return ProbeResult {
                        status: if ok { "On".into() } else { "Off".into() },
                        latency_ms: Some(latency),
                        info: format!("HTTP {code}"),
                        checked_at,
                    };
                }
                return ProbeResult {
                    status: "Off".into(),
                    latency_ms: None,
                    info: "Bukan respons HTTP".into(),
                    checked_at,
                };
            }
            Ok(Ok(_)) => {
                return ProbeResult {
                    status: "Off".into(),
                    latency_ms: None,
                    info: "Koneksi ditutup".into(),
                    checked_at,
                };
            }
            Ok(Err(_)) => {
                return ProbeResult {
                    status: "Off".into(),
                    latency_ms: None,
                    info: "HTTP error".into(),
                    checked_at,
                };
            }
            Err(_) => {
                return ProbeResult {
                    status: "Off".into(),
                    latency_ms: None,
                    info: "HTTP timeout".into(),
                    checked_at,
                };
            }
        }
    }

    let latency = start.elapsed().as_millis().max(1) as i64;
    let info = match protocol {
        "ssh" => "SSH open",
        "https" => "Port terbuka",
        _ => "TCP open",
    };
    ProbeResult {
        status: "On".into(),
        latency_ms: Some(latency),
        info: info.into(),
        checked_at,
    }
}

async fn persist_probe(db: &SqlitePool, id: &str, user_id: i64, probe: &ProbeResult) -> Result<(), (StatusCode, String)> {
    sqlx::query("UPDATE local_services SET status=?,last_checked_at=?,last_latency_ms=?,last_check_info=? WHERE id=? AND user_id=?")
        .bind(&probe.status)
        .bind(&probe.checked_at)
        .bind(probe.latency_ms)
        .bind(&probe.info)
        .bind(id)
        .bind(user_id)
        .execute(db)
        .await
        .map_err(internal)?;
    Ok(())
}

async fn list_local_services(State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<Json<Vec<LocalService>>, (StatusCode, String)> {
    let rows = sqlx::query("SELECT * FROM local_services WHERE user_id=? ORDER BY created_at DESC, id DESC")
        .bind(user.id)
        .fetch_all(&s.db).await.map_err(internal)?;
    Ok(Json(rows.into_iter().map(local_service_from_row).collect()))
}

async fn create_local_service(State(s): State<AppState>, Extension(user): Extension<AuthUser>, Json(input): Json<LocalServiceInput>) -> Result<(StatusCode, Json<LocalService>), (StatusCode, String)> {
    let (name, ip, port, protocol, route_path, _status, tone) = validate_local_service(&input)?;
    let probe = probe_local_service(&ip, &port, &protocol, &route_path).await;
    let timestamp = now();
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO local_services(id,user_id,name,ip,port,protocol,route_path,status,tone,description,last_checked_at,last_latency_ms,last_check_info,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")
        .bind(&id).bind(user.id).bind(&name).bind(&ip).bind(&port).bind(&protocol).bind(&route_path)
        .bind(&probe.status).bind(&tone).bind(input.description.trim())
        .bind(&probe.checked_at).bind(probe.latency_ms).bind(&probe.info)
        .bind(&timestamp).bind(&timestamp)
        .execute(&s.db).await.map_err(internal)?;
    add_activity(&s.db, user.id, &user.name, "menambahkan local service", &name).await?;
    let row = sqlx::query("SELECT * FROM local_services WHERE id=? AND user_id=?").bind(&id).bind(user.id).fetch_one(&s.db).await.map_err(internal)?;
    Ok((StatusCode::CREATED, Json(local_service_from_row(row))))
}

async fn update_local_service(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>, Json(input): Json<LocalServiceInput>) -> Result<Json<LocalService>, (StatusCode, String)> {
    let (name, ip, port, protocol, route_path, _status, tone) = validate_local_service(&input)?;
    let probe = probe_local_service(&ip, &port, &protocol, &route_path).await;
    let timestamp = now();
    let result = sqlx::query("UPDATE local_services SET name=?,ip=?,port=?,protocol=?,route_path=?,status=?,tone=?,description=?,last_checked_at=?,last_latency_ms=?,last_check_info=?,updated_at=? WHERE id=? AND user_id=?")
        .bind(&name).bind(&ip).bind(&port).bind(&protocol).bind(&route_path)
        .bind(&probe.status).bind(&tone).bind(input.description.trim())
        .bind(&probe.checked_at).bind(probe.latency_ms).bind(&probe.info)
        .bind(&timestamp).bind(&id).bind(user.id)
        .execute(&s.db).await.map_err(internal)?;
    if result.rows_affected() == 0 { return Err((StatusCode::NOT_FOUND, "Layanan lokal tidak ditemukan".into())); }
    add_activity(&s.db, user.id, &user.name, "memperbarui local service", &name).await?;
    let row = sqlx::query("SELECT * FROM local_services WHERE id=? AND user_id=?").bind(&id).bind(user.id).fetch_one(&s.db).await.map_err(internal)?;
    Ok(Json(local_service_from_row(row)))
}

async fn check_local_service(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<Json<LocalService>, (StatusCode, String)> {
    let row = sqlx::query("SELECT * FROM local_services WHERE id=? AND user_id=?").bind(&id).bind(user.id).fetch_optional(&s.db).await.map_err(internal)?;
    let Some(row) = row else { return Err((StatusCode::NOT_FOUND, "Layanan lokal tidak ditemukan".into())); };
    let service = local_service_from_row(row);
    let probe = probe_local_service(&service.ip, &service.port, &service.protocol, &service.route_path).await;
    persist_probe(&s.db, &service.id, user.id, &probe).await?;
    let updated = sqlx::query("SELECT * FROM local_services WHERE id=? AND user_id=?").bind(&id).bind(user.id).fetch_one(&s.db).await.map_err(internal)?;
    Ok(Json(local_service_from_row(updated)))
}

async fn check_all_local_services(State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<Json<Vec<LocalService>>, (StatusCode, String)> {
    let rows = sqlx::query("SELECT * FROM local_services WHERE user_id=? ORDER BY created_at DESC, id DESC")
        .bind(user.id)
        .fetch_all(&s.db).await.map_err(internal)?;
    let services: Vec<LocalService> = rows.into_iter().map(local_service_from_row).collect();
    for chunk in services.chunks(16) {
        let mut set = JoinSet::new();
        for service in chunk {
            let id = service.id.clone();
            let ip = service.ip.clone();
            let port = service.port.clone();
            let protocol = service.protocol.clone();
            let route_path = service.route_path.clone();
            set.spawn(async move {
                let probe = probe_local_service(&ip, &port, &protocol, &route_path).await;
                (id, probe)
            });
        }
        while let Some(joined) = set.join_next().await {
            if let Ok((id, probe)) = joined {
                persist_probe(&s.db, &id, user.id, &probe).await?;
            }
        }
    }
    let updated_rows = sqlx::query("SELECT * FROM local_services WHERE user_id=? ORDER BY created_at DESC, id DESC")
        .bind(user.id)
        .fetch_all(&s.db).await.map_err(internal)?;
    Ok(Json(updated_rows.into_iter().map(local_service_from_row).collect()))
}

async fn delete_local_service(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<StatusCode, (StatusCode, String)> {
    let row = sqlx::query("SELECT name FROM local_services WHERE id=? AND user_id=?").bind(&id).bind(user.id).fetch_optional(&s.db).await.map_err(internal)?;
    let Some(row) = row else { return Err((StatusCode::NOT_FOUND, "Layanan lokal tidak ditemukan".into())); };
    let name: String = row.get("name");
    sqlx::query("DELETE FROM local_services WHERE id=? AND user_id=?").bind(&id).bind(user.id).execute(&s.db).await.map_err(internal)?;
    add_activity(&s.db, user.id, &user.name, "menghapus local service", &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_local_service_status(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>, Json(input): Json<ProjectStatusInput>) -> Result<StatusCode, (StatusCode, String)> {
    if !["On", "Off"].contains(&input.status.as_str()) { return Err((StatusCode::BAD_REQUEST, "Status layanan harus On atau Off".into())); }
    let row = sqlx::query("SELECT name FROM local_services WHERE id=? AND user_id=?").bind(&id).bind(user.id).fetch_optional(&s.db).await.map_err(internal)?;
    let Some(row) = row else { return Err((StatusCode::NOT_FOUND, "Layanan lokal tidak ditemukan".into())); };
    let name: String = row.get("name");
    sqlx::query("UPDATE local_services SET status=?,updated_at=? WHERE id=? AND user_id=?").bind(&input.status).bind(now()).bind(&id).bind(user.id).execute(&s.db).await.map_err(internal)?;
    add_activity(&s.db, user.id, &user.name, if input.status == "On" { "mengaktifkan local service" } else { "menonaktifkan local service" }, &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_settings(State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<Json<Settings>, (StatusCode, String)> {
    ensure_user_settings(&s.db, &user).await?;
    let r = sqlx::query("SELECT workspace,email,timezone,notifications_project,notifications_weekly,workspace_public FROM settings WHERE user_id=?")
        .bind(user.id)
        .fetch_one(&s.db).await.map_err(internal)?;
    Ok(Json(Settings { workspace:r.get("workspace"), email:r.get("email"), timezone:r.get("timezone"), notifications_project:r.get::<i64,_>("notifications_project")!=0, notifications_weekly:r.get::<i64,_>("notifications_weekly")!=0, workspace_public:r.get::<i64,_>("workspace_public")!=0 }))
}

async fn put_settings(State(s): State<AppState>, Extension(user): Extension<AuthUser>, Json(p): Json<Settings>) -> Result<StatusCode, (StatusCode, String)> {
    sqlx::query(
        "INSERT INTO settings(user_id,workspace,email,timezone,notifications_project,notifications_weekly,workspace_public)
         VALUES(?,?,?,?,?,?,?)
         ON CONFLICT(user_id) DO UPDATE SET
           workspace=excluded.workspace,
           email=excluded.email,
           timezone=excluded.timezone,
           notifications_project=excluded.notifications_project,
           notifications_weekly=excluded.notifications_weekly,
           workspace_public=excluded.workspace_public"
    )
        .bind(user.id)
        .bind(p.workspace.trim())
        .bind(p.email.trim())
        .bind(p.timezone.trim())
        .bind(p.notifications_project as i64)
        .bind(p.notifications_weekly as i64)
        .bind(p.workspace_public as i64)
        .execute(&s.db).await.map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_activities(State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<Json<Vec<Activity>>, (StatusCode, String)> {
    let rows=sqlx::query("SELECT * FROM activities WHERE user_id=? ORDER BY id DESC LIMIT 20")
        .bind(user.id)
        .fetch_all(&s.db).await.map_err(internal)?;
    Ok(Json(rows.into_iter().map(|r| Activity { id:r.get("id"), actor:r.get("actor"), action:r.get("action"), target:r.get("target"), created_at:r.get("created_at") }).collect()))
}

async fn add_activity(db: &SqlitePool, user_id: i64, actor: &str, action: &str, target: &str) -> Result<(), (StatusCode, String)> {
    sqlx::query("INSERT INTO activities(user_id,actor,action,target,created_at) VALUES(?,?,?,?,?)")
        .bind(user_id).bind(actor).bind(action).bind(target).bind(now()).execute(db).await.map_err(internal)?;
    Ok(())
}

async fn overview(State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<Json<Overview>, (StatusCode, String)> {
    let r=sqlx::query("SELECT COUNT(*) total, SUM(status='On') on_count, SUM(status='Off') off_count FROM projects WHERE user_id=?")
        .bind(user.id)
        .fetch_one(&s.db).await.map_err(internal)?;
    Ok(Json(Overview { total_projects:r.get("total"), on_projects:r.get::<Option<i64>,_>("on_count").unwrap_or(0), off_projects:r.get::<Option<i64>,_>("off_count").unwrap_or(0) }))
}

fn page(fragment: &str) -> Html<String> {
    Html(include_str!("../pages/layout.html").replace("<!-- PAGE_CONTENT -->", fragment).replace("<!-- AUTH_CONTENT -->", ""))
}
fn auth_page(fragment: &str) -> Html<String> {
    Html(include_str!("../pages/layout.html").replace("<!-- PAGE_CONTENT -->", "").replace("<!-- AUTH_CONTENT -->", fragment))
}
async fn index() -> Html<String> { page(include_str!("../pages/projects.html")) }
async fn overview_page() -> Html<String> { page(include_str!("../pages/overview.html")) }
async fn projects_page() -> Html<String> { page(include_str!("../pages/projects.html")) }
async fn local_development_page() -> Html<String> { page(include_str!("../pages/local-development.html")) }
async fn calendar_page() -> Html<String> { page(include_str!("../pages/calendar.html")) }
async fn settings_page() -> Html<String> { page(include_str!("../pages/settings.html")) }
async fn profile_page() -> Html<String> { page(include_str!("../pages/profile.html")) }
async fn detail_page() -> Html<String> { page(include_str!("../pages/project-detail.html")) }
async fn login_page() -> Html<String> { auth_page(include_str!("../pages/login.html")) }
async fn register_page() -> Html<String> { auth_page(include_str!("../pages/register.html")) }
async fn frontend_script() -> impl axum::response::IntoResponse {
    ([(axum::http::header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../app.js"))
}
fn internal<E: std::fmt::Display>(e:E)->(StatusCode,String){(StatusCode::INTERNAL_SERVER_ERROR,e.to_string())}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let database_url=env::var("DATABASE_URL").unwrap_or_else(|_|"sqlite://elyvienne.db?mode=rwc".into());
    let db=SqlitePoolOptions::new().max_connections(5).connect(&database_url).await?;
    initialize(&db).await?;
    let protected=Router::new()
        .route("/api/overview",get(overview))
        .route("/api/projects",get(list_projects).post(create_project))
        .route("/api/projects/:id",put(update_project).delete(delete_project))
        .route("/api/projects/:id/archive",post(archive_project))
        .route("/api/projects/:id/status",post(set_project_status))
        .route("/api/local-services",get(list_local_services).post(create_local_service))
        .route("/api/local-services/check",post(check_all_local_services))
        .route("/api/local-services/:id",put(update_local_service).delete(delete_local_service))
        .route("/api/local-services/:id/check",post(check_local_service))
        .route("/api/local-services/:id/status",post(set_local_service_status))
        .route("/api/settings",get(get_settings).put(put_settings))
        .route("/api/activities",get(list_activities))
        .route("/api/auth/me",get(me))
        .route_layer(middleware::from_fn_with_state(AppState{db: db.clone()}, require_auth));
    let app=Router::new()
        .route("/",get(index)).route("/index.html",get(index)).route("/app.js",get(frontend_script))
        .route("/login",get(login_page)).route("/register",get(register_page))
        .route("/overview",get(overview_page)).route("/projects",get(projects_page)).route("/local-development",get(local_development_page)).route("/calendar",get(calendar_page))
        .route("/settings",get(settings_page)).route("/profile",get(profile_page)).route("/projects/:id",get(detail_page))
        .route("/api/auth/register",post(register)).route("/api/auth/login",post(login)).route("/api/auth/logout",post(logout))
        .merge(protected)
        .layer(TraceLayer::new_for_http()).with_state(AppState{db});
    let host=env::var("HOST").unwrap_or_else(|_|"127.0.0.1".into());
    let port=env::var("PORT").unwrap_or_else(|_|"3000".into()).parse::<u16>()?;
    let address:SocketAddr=format!("{host}:{port}").parse()?;
    let listener=tokio::net::TcpListener::bind(address).await?;
    println!("Elyvienne Panel running at http://{address}");
    axum::serve(listener,app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    fn sample_input(name: &str, ip: &str, port: &str, protocol: &str, route_path: &str) -> LocalServiceInput {
        LocalServiceInput {
            name: name.into(),
            ip: ip.into(),
            port: port.into(),
            protocol: protocol.into(),
            route_path: route_path.into(),
            status: None,
            tone: "t1".into(),
            description: "Homelab hypervisor".into(),
        }
    }

    #[test]
    fn validate_local_service_accepts_valid_inputs() {
        let valid = validate_local_service(&sample_input(" Proxmox ", " 192.168.1.10 ", " 8006 ", "HTTPS", "api/health")).unwrap();
        assert_eq!(valid.0, "Proxmox");
        assert_eq!(valid.1, "192.168.1.10");
        assert_eq!(valid.2, "8006");
        assert_eq!(valid.3, "https");
        assert_eq!(valid.4, "/api/health");

        let no_port = validate_local_service(&sample_input("Router", "192.168.1.1", "", "http", "/")).unwrap();
        assert_eq!(no_port.2, "");
        assert_eq!(no_port.4, "");

        let ipv6 = validate_local_service(&sample_input("Localhost v6", "::1", "3000", "tcp", "")).unwrap();
        assert_eq!(ipv6.1, "::1");
    }

    #[test]
    fn validate_local_service_rejects_invalid_inputs() {
        assert!(validate_local_service(&sample_input("", "192.168.1.10", "8006", "http", "")).is_err());
        assert!(validate_local_service(&sample_input("Proxmox", "", "8006", "http", "")).is_err());
        assert!(validate_local_service(&sample_input("Proxmox", "192.168.1.10/bad", "8006", "http", "")).is_err());
        assert!(validate_local_service(&sample_input("Proxmox", "192.168.1.10", "0", "http", "")).is_err());
        assert!(validate_local_service(&sample_input("Proxmox", "192.168.1.10", "70000", "http", "")).is_err());
        assert!(validate_local_service(&sample_input("Proxmox", "192.168.1.10", "abc", "http", "")).is_err());
        assert!(validate_local_service(&sample_input("Proxmox", "192.168.1.10", "8006", "ftp", "")).is_err());
        assert!(validate_local_service(&sample_input("Proxmox", "192.168.1.10", "8006", "http", "/bad path")).is_err());
        assert!(validate_local_service(&sample_input("Proxmox", "192.168.1.10", "8006", "http", "/bad\r\nHeader: 1")).is_err());
    }

    #[tokio::test]
    async fn probe_checks_real_http_and_closed_ports() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port().to_string();

        let server = tokio::spawn(async move {
            for _ in 0..2 {
                if let Ok((mut socket, _)) = listener.accept().await {
                    let mut buf = [0u8; 512];
                    let n = socket.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let resp = if req.starts_with("GET /health ") {
                        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
                    } else {
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    };
                    let _ = socket.write_all(resp.as_bytes()).await;
                }
            }
        });

        let ok_probe = probe_local_service("127.0.0.1", &port, "http", "/health").await;
        assert_eq!(ok_probe.status, "On");
        assert_eq!(ok_probe.info, "HTTP 200");
        assert!(ok_probe.latency_ms.is_some());

        let missing_probe = probe_local_service("127.0.0.1", &port, "http", "/missing").await;
        assert_eq!(missing_probe.status, "Off");
        assert_eq!(missing_probe.info, "HTTP 404");

        server.await.unwrap();

        let closed_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed_port = closed_listener.local_addr().unwrap().port().to_string();
        drop(closed_listener);

        let closed_probe = probe_local_service("127.0.0.1", &closed_port, "http", "/").await;
        assert_eq!(closed_probe.status, "Off");
        assert!(closed_probe.latency_ms.is_none());
    }

    #[tokio::test]
    async fn initialize_migrates_legacy_local_services_and_checks_routes() {
        let db = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        // Simulate existing database created before health-check columns existed.
        sqlx::query("CREATE TABLE local_services (
            id TEXT PRIMARY KEY, name TEXT NOT NULL, ip TEXT NOT NULL,
            port TEXT NOT NULL DEFAULT '', protocol TEXT NOT NULL DEFAULT 'http',
            status TEXT NOT NULL DEFAULT 'On' CHECK(status IN ('On','Off')),
            tone TEXT NOT NULL DEFAULT 't1', description TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL, updated_at TEXT NOT NULL
        )").execute(&db).await.unwrap();
        initialize(&db).await.unwrap();

        let live_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let live_port = live_listener.local_addr().unwrap().port().to_string();
        let live_task = tokio::spawn(async move {
            for _ in 0..3 {
                if let Ok((_sock, _)) = live_listener.accept().await {}
            }
        });

        let closed_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed_port = closed_listener.local_addr().unwrap().port().to_string();
        drop(closed_listener);

        sqlx::query("INSERT INTO users(id,name,email,password_hash,created_at) VALUES(1,'Tester','test@local','hash',?)")
            .bind(now()).execute(&db).await.unwrap();
        let state = AppState { db };
        let user = AuthUser { id: 1, name: "Tester".into(), email: "test@local".into() };

        let (status, Json(created_live)) = create_local_service(
            State(state.clone()),
            Extension(user.clone()),
            Json(sample_input("Proxmox", "127.0.0.1", &live_port, "https", "")),
        ).await.unwrap();
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(created_live.status, "On");
        assert!(created_live.last_latency_ms.is_some());

        let (_, Json(created_dead)) = create_local_service(
            State(state.clone()),
            Extension(user.clone()),
            Json(sample_input("Offline Node", "127.0.0.1", &closed_port, "tcp", "")),
        ).await.unwrap();
        assert_eq!(created_dead.status, "Off");

        let Json(checked_all) = check_all_local_services(State(state.clone()), Extension(user.clone())).await.unwrap();
        assert_eq!(checked_all.len(), 2);
        assert_eq!(checked_all.iter().find(|s| s.id == created_live.id).unwrap().status, "On");
        assert_eq!(checked_all.iter().find(|s| s.id == created_dead.id).unwrap().status, "Off");

        let Json(checked_one) = check_local_service(Path(created_live.id.clone()), State(state.clone()), Extension(user.clone())).await.unwrap();
        assert_eq!(checked_one.status, "On");

        let del_status = delete_local_service(Path(created_dead.id.clone()), State(state.clone()), Extension(user)).await.unwrap();
        assert_eq!(del_status, StatusCode::NO_CONTENT);

        live_task.abort();
    }

    fn sample_project(name: &str, client: &str) -> ProjectInput {
        ProjectInput {
            name: name.into(),
            client: client.into(),
            status: None,
            due: "2026-12-31".into(),
            tone: "t1".into(),
            category: "Design & Development".into(),
            description: "Scoped project".into(),
        }
    }

    #[tokio::test]
    async fn user_data_is_isolated_per_owner() {
        let db = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        initialize(&db).await.unwrap();

        sqlx::query("INSERT INTO users(id,name,email,password_hash,created_at) VALUES(1,'Alice','alice@example.com','hash',?)")
            .bind(now()).execute(&db).await.unwrap();
        sqlx::query("INSERT INTO users(id,name,email,password_hash,created_at) VALUES(2,'Bob','bob@example.com','hash',?)")
            .bind(now()).execute(&db).await.unwrap();

        let state = AppState { db };
        let alice = AuthUser { id: 1, name: "Alice".into(), email: "alice@example.com".into() };
        let bob = AuthUser { id: 2, name: "Bob".into(), email: "bob@example.com".into() };

        let (_, Json(alice_proj)) = create_project(State(state.clone()), Extension(alice.clone()), Json(sample_project("Alpha App", "Client A"))).await.unwrap();
        let (_, Json(bob_proj)) = create_project(State(state.clone()), Extension(bob.clone()), Json(sample_project("Beta App", "Client B"))).await.unwrap();

        let closed = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed_port = closed.local_addr().unwrap().port().to_string();
        drop(closed);

        let (_, Json(alice_svc)) = create_local_service(State(state.clone()), Extension(alice.clone()), Json(sample_input("Alice Node", "127.0.0.1", &closed_port, "tcp", ""))).await.unwrap();
        let (_, Json(bob_svc)) = create_local_service(State(state.clone()), Extension(bob.clone()), Json(sample_input("Bob Node", "127.0.0.1", &closed_port, "tcp", ""))).await.unwrap();

        put_settings(State(state.clone()), Extension(alice.clone()), Json(Settings {
            workspace: "Alice Workspace".into(),
            email: "alice@example.com".into(),
            timezone: "Asia/Jakarta (WIB)".into(),
            notifications_project: true,
            notifications_weekly: true,
            workspace_public: false,
        })).await.unwrap();
        put_settings(State(state.clone()), Extension(bob.clone()), Json(Settings {
            workspace: "Bob Workspace".into(),
            email: "bob@example.com".into(),
            timezone: "Asia/Makassar (WITA)".into(),
            notifications_project: false,
            notifications_weekly: false,
            workspace_public: true,
        })).await.unwrap();

        // Lists only include own data.
        let Json(alice_projects) = list_projects(State(state.clone()), Extension(alice.clone())).await.unwrap();
        assert_eq!(alice_projects.len(), 1);
        assert_eq!(alice_projects[0].id, alice_proj.id);

        let Json(bob_projects) = list_projects(State(state.clone()), Extension(bob.clone())).await.unwrap();
        assert_eq!(bob_projects.len(), 1);
        assert_eq!(bob_projects[0].id, bob_proj.id);

        let Json(alice_svcs) = list_local_services(State(state.clone()), Extension(alice.clone())).await.unwrap();
        assert_eq!(alice_svcs.len(), 1);
        assert_eq!(alice_svcs[0].id, alice_svc.id);

        let Json(bob_svcs) = list_local_services(State(state.clone()), Extension(bob.clone())).await.unwrap();
        assert_eq!(bob_svcs.len(), 1);
        assert_eq!(bob_svcs[0].id, bob_svc.id);

        let Json(bob_checked) = check_all_local_services(State(state.clone()), Extension(bob.clone())).await.unwrap();
        assert_eq!(bob_checked.len(), 1);
        assert_eq!(bob_checked[0].id, bob_svc.id);

        // Cross-user mutation/probe/delete attempts must fail with NOT_FOUND.
        let mut hijack_proj = sample_project("Hacked", "Evil");
        hijack_proj.status = Some("On".into());
        assert_eq!(update_project(Path(alice_proj.id.clone()), State(state.clone()), Extension(bob.clone()), Json(hijack_proj)).await.unwrap_err().0, StatusCode::NOT_FOUND);
        assert_eq!(set_project_status(Path(alice_proj.id.clone()), State(state.clone()), Extension(bob.clone()), Json(ProjectStatusInput { status: "On".into() })).await.unwrap_err().0, StatusCode::NOT_FOUND);
        assert_eq!(archive_project(Path(alice_proj.id.clone()), State(state.clone()), Extension(bob.clone())).await.unwrap_err().0, StatusCode::NOT_FOUND);
        assert_eq!(delete_project(Path(alice_proj.id.clone()), State(state.clone()), Extension(bob.clone())).await.unwrap_err().0, StatusCode::NOT_FOUND);

        assert_eq!(update_local_service(Path(alice_svc.id.clone()), State(state.clone()), Extension(bob.clone()), Json(sample_input("Hacked", "127.0.0.1", &closed_port, "tcp", ""))).await.unwrap_err().0, StatusCode::NOT_FOUND);
        assert_eq!(check_local_service(Path(alice_svc.id.clone()), State(state.clone()), Extension(bob.clone())).await.unwrap_err().0, StatusCode::NOT_FOUND);
        assert_eq!(set_local_service_status(Path(alice_svc.id.clone()), State(state.clone()), Extension(bob.clone()), Json(ProjectStatusInput { status: "On".into() })).await.unwrap_err().0, StatusCode::NOT_FOUND);
        assert_eq!(delete_local_service(Path(alice_svc.id.clone()), State(state.clone()), Extension(bob.clone())).await.unwrap_err().0, StatusCode::NOT_FOUND);

        // Overview, activities, and settings remain isolated.
        set_project_status(Path(alice_proj.id.clone()), State(state.clone()), Extension(alice.clone()), Json(ProjectStatusInput { status: "On".into() })).await.unwrap();
        let Json(alice_ov) = overview(State(state.clone()), Extension(alice.clone())).await.unwrap();
        assert_eq!((alice_ov.total_projects, alice_ov.on_projects, alice_ov.off_projects), (1, 1, 0));
        let Json(bob_ov) = overview(State(state.clone()), Extension(bob.clone())).await.unwrap();
        assert_eq!((bob_ov.total_projects, bob_ov.on_projects, bob_ov.off_projects), (1, 0, 1));

        let Json(alice_acts) = list_activities(State(state.clone()), Extension(alice.clone())).await.unwrap();
        assert!(alice_acts.iter().all(|a| a.actor == "Alice"));
        assert!(!alice_acts.is_empty());

        let Json(bob_acts) = list_activities(State(state.clone()), Extension(bob.clone())).await.unwrap();
        assert!(bob_acts.iter().all(|a| a.actor == "Bob"));
        assert!(!bob_acts.is_empty());

        let Json(alice_settings) = get_settings(State(state.clone()), Extension(alice)).await.unwrap();
        assert_eq!(alice_settings.workspace, "Alice Workspace");
        let Json(bob_settings) = get_settings(State(state.clone()), Extension(bob)).await.unwrap();
        assert_eq!(bob_settings.workspace, "Bob Workspace");
    }

    #[tokio::test]
    async fn initialize_migrates_legacy_shared_tables_safely() {
        let db = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        let ts = now();
        // Simulate existing pre-isolation schema matching production elyvienne.db.
        sqlx::query("CREATE TABLE users (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, email TEXT NOT NULL UNIQUE, password_hash TEXT NOT NULL, created_at TEXT NOT NULL)").execute(&db).await.unwrap();
        sqlx::query("INSERT INTO users(id,name,email,password_hash,created_at) VALUES(1,'Alice','alice@example.com','hash',?)").bind(&ts).execute(&db).await.unwrap();
        sqlx::query("CREATE TABLE projects (id TEXT PRIMARY KEY, name TEXT NOT NULL, client TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'Off' CHECK(status IN ('On','Off')), due TEXT NOT NULL, tone TEXT NOT NULL DEFAULT 't1', category TEXT NOT NULL DEFAULT 'Design & Development', description TEXT NOT NULL DEFAULT '', archived INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)").execute(&db).await.unwrap();
        sqlx::query("INSERT INTO projects(id,name,client,status,due,created_at,updated_at) VALUES('p-1','Legacy Proj','Client','On','2026-12-31',?,?)").bind(&ts).bind(&ts).execute(&db).await.unwrap();
        sqlx::query("CREATE TABLE local_services (id TEXT PRIMARY KEY, name TEXT NOT NULL, ip TEXT NOT NULL, port TEXT NOT NULL DEFAULT '', protocol TEXT NOT NULL DEFAULT 'http', route_path TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'Off' CHECK(status IN ('On','Off')), tone TEXT NOT NULL DEFAULT 't1', description TEXT NOT NULL DEFAULT '', last_checked_at TEXT NOT NULL DEFAULT '', last_latency_ms INTEGER, last_check_info TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL, updated_at TEXT NOT NULL)").execute(&db).await.unwrap();
        sqlx::query("INSERT INTO local_services(id,name,ip,port,created_at,updated_at) VALUES('ls-1','Proxmox','192.168.1.10','8006',?,?)").bind(&ts).bind(&ts).execute(&db).await.unwrap();
        sqlx::query("CREATE TABLE activities (id INTEGER PRIMARY KEY AUTOINCREMENT, actor TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL, created_at TEXT NOT NULL)").execute(&db).await.unwrap();
        sqlx::query("INSERT INTO activities(actor,action,target,created_at) VALUES('Alice','menambahkan project','Legacy Proj',?)").bind(&ts).execute(&db).await.unwrap();
        sqlx::query("CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK(id = 1), workspace TEXT NOT NULL, email TEXT NOT NULL, timezone TEXT NOT NULL, notifications_project INTEGER NOT NULL DEFAULT 1, notifications_weekly INTEGER NOT NULL DEFAULT 0, workspace_public INTEGER NOT NULL DEFAULT 0)").execute(&db).await.unwrap();
        sqlx::query("INSERT INTO settings(id,workspace,email,timezone) VALUES(1,'Legacy Workspace','legacy@studio.design','Asia/Jakarta (WIB)')").execute(&db).await.unwrap();

        // Run initialize twice to verify migration and idempotency.
        initialize(&db).await.unwrap();
        initialize(&db).await.unwrap();

        sqlx::query("INSERT INTO users(id,name,email,password_hash,created_at) VALUES(2,'Bob','bob@example.com','hash',?)").bind(&ts).execute(&db).await.unwrap();

        let state = AppState { db };
        let alice = AuthUser { id: 1, name: "Alice".into(), email: "alice@example.com".into() };
        let bob = AuthUser { id: 2, name: "Bob".into(), email: "bob@example.com".into() };

        assert_eq!(list_projects(State(state.clone()), Extension(alice.clone())).await.unwrap().0.len(), 1);
        assert_eq!(list_local_services(State(state.clone()), Extension(alice.clone())).await.unwrap().0.len(), 1);
        assert_eq!(list_activities(State(state.clone()), Extension(alice.clone())).await.unwrap().0.len(), 1);
        assert_eq!(get_settings(State(state.clone()), Extension(alice)).await.unwrap().0.workspace, "Legacy Workspace");

        assert!(list_projects(State(state.clone()), Extension(bob.clone())).await.unwrap().0.is_empty());
        assert!(list_local_services(State(state.clone()), Extension(bob.clone())).await.unwrap().0.is_empty());
        assert!(list_activities(State(state.clone()), Extension(bob.clone())).await.unwrap().0.is_empty());
        let bob_settings = get_settings(State(state), Extension(bob)).await.unwrap().0;
        assert_eq!(bob_settings.workspace, "Studio workspace");
        assert_eq!(bob_settings.email, "bob@example.com");
    }
}
