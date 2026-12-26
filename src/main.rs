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
use std::{env, net::SocketAddr};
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

async fn initialize(db: &SqlitePool) -> Result<(), sqlx::Error> {
    let previous_schema: Option<String> = sqlx::query_scalar("SELECT sql FROM sqlite_master WHERE type='table' AND name='projects'").fetch_optional(db).await?;
    let migrate_projects = previous_schema.as_deref().is_some_and(|schema| !schema.contains("id TEXT PRIMARY KEY"));
    let legacy_projects = if migrate_projects {
        let rows = sqlx::query("SELECT * FROM projects").fetch_all(db).await?;
        sqlx::query("ALTER TABLE projects RENAME TO projects_legacy_v1").execute(db).await?;
        Some(rows)
    } else { None };
    sqlx::query("CREATE TABLE IF NOT EXISTS projects (
        id TEXT PRIMARY KEY, name TEXT NOT NULL, client TEXT NOT NULL,
        status TEXT NOT NULL DEFAULT 'Off' CHECK(status IN ('On','Off')),
        due TEXT NOT NULL, tone TEXT NOT NULL DEFAULT 't1', category TEXT NOT NULL DEFAULT 'Design & Development',
        description TEXT NOT NULL DEFAULT '', archived INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
    )").execute(db).await?;
    if let Some(rows) = legacy_projects {
        for row in rows {
            let id = uuid::Uuid::new_v4().to_string();
            let status: String = row.get("status");
            let archived = row.try_get::<i64,_>("archived").unwrap_or(0);
            sqlx::query("INSERT INTO projects(id,name,client,status,due,tone,category,description,archived,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,?,?)")
                .bind(id).bind(row.get::<String,_>("name")).bind(row.get::<String,_>("client"))
                .bind(if status == "In progress" { "On" } else if status == "On" { "On" } else { "Off" })
                .bind(row.get::<String,_>("due")).bind(row.try_get::<String,_>("tone").unwrap_or_else(|_| default_tone()))
                .bind(row.try_get::<String,_>("category").unwrap_or_else(|_| default_category()))
                .bind(row.try_get::<String,_>("description").unwrap_or_default()).bind(archived)
                .bind(row.get::<String,_>("created_at")).bind(row.get::<String,_>("updated_at"))
                .execute(db).await?;
        }
        sqlx::query("DROP TABLE projects_legacy_v1").execute(db).await?;
    }
    sqlx::query("CREATE TABLE IF NOT EXISTS settings (
        id INTEGER PRIMARY KEY CHECK(id = 1), workspace TEXT NOT NULL, email TEXT NOT NULL,
        timezone TEXT NOT NULL, notifications_project INTEGER NOT NULL DEFAULT 1,
        notifications_weekly INTEGER NOT NULL DEFAULT 0, workspace_public INTEGER NOT NULL DEFAULT 0
    )").execute(db).await?;
    sqlx::query("INSERT OR IGNORE INTO settings(id,workspace,email,timezone) VALUES(1,'Studio workspace','admin@studio.design','Asia/Jakarta (WIB)')")
        .execute(db).await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS activities (
        id INTEGER PRIMARY KEY AUTOINCREMENT, actor TEXT NOT NULL, action TEXT NOT NULL,
        target TEXT NOT NULL, created_at TEXT NOT NULL
    )").execute(db).await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS users (
        id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, email TEXT NOT NULL UNIQUE,
        password_hash TEXT NOT NULL, created_at TEXT NOT NULL
    )").execute(db).await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS sessions (
        token_hash TEXT PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        expires_at INTEGER NOT NULL, created_at TEXT NOT NULL
    )").execute(db).await?;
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
    let token = create_session(&s.db, user_id).await?;
    let mut response = (StatusCode::CREATED, Json(AuthUser { id: user_id, name: name.into(), email })).into_response();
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

async fn list_projects(State(s): State<AppState>) -> Result<Json<Vec<Project>>, (StatusCode, String)> {
    let rows = sqlx::query("SELECT * FROM projects ORDER BY created_at DESC, id DESC").fetch_all(&s.db).await.map_err(internal)?;
    Ok(Json(rows.into_iter().map(project_from_row).collect()))
}

async fn create_project(State(s): State<AppState>, Extension(user): Extension<AuthUser>, Json(input): Json<ProjectInput>) -> Result<(StatusCode, Json<Project>), (StatusCode, String)> {
    validate_project(&input)?;
    let timestamp = now();
    // Status is intentionally omitted from the create form and defaults to Off.
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO projects(id,name,client,due,tone,category,description,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?)")
        .bind(&id).bind(input.name.trim()).bind(input.client.trim()).bind(&input.due).bind(&input.tone)
        .bind(&input.category).bind(&input.description).bind(&timestamp).bind(&timestamp)
        .execute(&s.db).await.map_err(internal)?;
    add_activity(&s.db, &user.name, "menambahkan project", input.name.trim()).await?;
    let row = sqlx::query("SELECT * FROM projects WHERE id=?").bind(id).fetch_one(&s.db).await.map_err(internal)?;
    Ok((StatusCode::CREATED, Json(project_from_row(row))))
}

async fn update_project(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>, Json(input): Json<ProjectInput>) -> Result<Json<Project>, (StatusCode, String)> {
    validate_project(&input)?;
    let status = input.status.as_deref().unwrap_or("Off");
    if !["On", "Off"].contains(&status) { return Err((StatusCode::BAD_REQUEST, "Status project harus On atau Off".into())); }
    let timestamp = now();
    let result = sqlx::query("UPDATE projects SET name=?,client=?,status=?,due=?,tone=?,category=?,description=?,updated_at=? WHERE id=?")
        .bind(input.name.trim()).bind(input.client.trim()).bind(status).bind(&input.due).bind(&input.tone)
        .bind(&input.category).bind(&input.description).bind(timestamp).bind(&id)
        .execute(&s.db).await.map_err(internal)?;
    if result.rows_affected() == 0 { return Err((StatusCode::NOT_FOUND, "Project tidak ditemukan".into())); }
    add_activity(&s.db, &user.name, "memperbarui project", input.name.trim()).await?;
    let row = sqlx::query("SELECT * FROM projects WHERE id=?").bind(&id).fetch_one(&s.db).await.map_err(internal)?;
    Ok(Json(project_from_row(row)))
}

async fn delete_project(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<StatusCode, (StatusCode, String)> {
    let row = sqlx::query("SELECT name FROM projects WHERE id=?").bind(&id).fetch_optional(&s.db).await.map_err(internal)?;
    let Some(row) = row else { return Err((StatusCode::NOT_FOUND, "Project tidak ditemukan".into())); };
    let name: String = row.get("name");
    sqlx::query("DELETE FROM projects WHERE id=?").bind(&id).execute(&s.db).await.map_err(internal)?;
    add_activity(&s.db, &user.name, "menghapus project", &name).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn archive_project(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>) -> Result<StatusCode, (StatusCode, String)> {
    let result = sqlx::query("UPDATE projects SET archived=1,updated_at=? WHERE id=?").bind(now()).bind(&id).execute(&s.db).await.map_err(internal)?;
    if result.rows_affected() == 0 { return Err((StatusCode::NOT_FOUND, "Project tidak ditemukan".into())); }
    add_activity(&s.db, &user.name, "mengarsipkan project", &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn set_project_status(Path(id): Path<String>, State(s): State<AppState>, Extension(user): Extension<AuthUser>, Json(input): Json<ProjectStatusInput>) -> Result<StatusCode, (StatusCode, String)> {
    if !["On", "Off"].contains(&input.status.as_str()) { return Err((StatusCode::BAD_REQUEST, "Status project harus On atau Off".into())); }
    let result = sqlx::query("UPDATE projects SET status=?,updated_at=? WHERE id=?").bind(&input.status).bind(now()).bind(&id).execute(&s.db).await.map_err(internal)?;
    if result.rows_affected() == 0 { return Err((StatusCode::NOT_FOUND, "Project tidak ditemukan".into())); }
    add_activity(&s.db, &user.name, if input.status == "On" { "mengaktifkan project" } else { "menonaktifkan project" }, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn validate_project(p: &ProjectInput) -> Result<(), (StatusCode, String)> {
    if p.name.trim().is_empty() || p.client.trim().is_empty() || p.due.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Nama, client, dan deadline wajib diisi".into()));
    }
    Ok(())
}

async fn get_settings(State(s): State<AppState>) -> Result<Json<Settings>, (StatusCode, String)> {
    let r = sqlx::query("SELECT workspace,email,timezone,notifications_project,notifications_weekly,workspace_public FROM settings WHERE id=1").fetch_one(&s.db).await.map_err(internal)?;
    Ok(Json(Settings { workspace:r.get("workspace"), email:r.get("email"), timezone:r.get("timezone"), notifications_project:r.get::<i64,_>("notifications_project")!=0, notifications_weekly:r.get::<i64,_>("notifications_weekly")!=0, workspace_public:r.get::<i64,_>("workspace_public")!=0 }))
}

async fn put_settings(State(s): State<AppState>, Json(p): Json<Settings>) -> Result<StatusCode, (StatusCode, String)> {
    sqlx::query("UPDATE settings SET workspace=?,email=?,timezone=?,notifications_project=?,notifications_weekly=?,workspace_public=? WHERE id=1")
        .bind(p.workspace.trim()).bind(p.email.trim()).bind(p.timezone.trim()).bind(p.notifications_project as i64)
        .bind(p.notifications_weekly as i64).bind(p.workspace_public as i64).execute(&s.db).await.map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_activities(State(s): State<AppState>) -> Result<Json<Vec<Activity>>, (StatusCode, String)> {
    let rows=sqlx::query("SELECT * FROM activities ORDER BY id DESC LIMIT 20").fetch_all(&s.db).await.map_err(internal)?;
    Ok(Json(rows.into_iter().map(|r| Activity { id:r.get("id"), actor:r.get("actor"), action:r.get("action"), target:r.get("target"), created_at:r.get("created_at") }).collect()))
}

async fn add_activity(db: &SqlitePool, actor: &str, action: &str, target: &str) -> Result<(), (StatusCode, String)> {
    sqlx::query("INSERT INTO activities(actor,action,target,created_at) VALUES(?,?,?,?)").bind(actor).bind(action).bind(target).bind(now()).execute(db).await.map_err(internal)?;
    Ok(())
}

async fn overview(State(s): State<AppState>) -> Result<Json<Overview>, (StatusCode, String)> {
    let r=sqlx::query("SELECT COUNT(*) total, SUM(status='On') on_count, SUM(status='Off') off_count FROM projects").fetch_one(&s.db).await.map_err(internal)?;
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
        .route("/api/settings",get(get_settings).put(put_settings))
        .route("/api/activities",get(list_activities))
        .route("/api/auth/me",get(me))
        .route_layer(middleware::from_fn_with_state(AppState{db: db.clone()}, require_auth));
    let app=Router::new()
        .route("/",get(index)).route("/index.html",get(index)).route("/app.js",get(frontend_script))
        .route("/login",get(login_page)).route("/register",get(register_page))
        .route("/overview",get(overview_page)).route("/projects",get(projects_page)).route("/calendar",get(calendar_page))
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
