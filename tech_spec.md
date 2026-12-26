# Technical Specification — Elyvienne Panel

## 1. Stack

- Rust 2021
- Axum 0.7 for HTTP routing and middleware
- Tokio runtime
- SQLx 0.8 with SQLite
- Vanilla JavaScript (`app.js`)
- Server-composed HTML fragments in `pages/`
- UUID v4 project IDs via `uuid`
- Argon2 password hashing; SHA-256 token hashing

## 2. Runtime configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `DATABASE_URL` | `sqlite://elyvienne.db?mode=rwc` | SQLite connection string |
| `HOST` | `127.0.0.1` | Bind address |
| `PORT` | `3000` | Bind port |
| `COOKIE_SECURE` | `false` | Adds `Secure` to session cookie when true; enable behind HTTPS |

## 3. Frontend/page composition

- `src/main.rs` combines `pages/layout.html` with one page fragment through `page()` or `auth_page()`.
- Route fragments: `overview.html`, `projects.html`, `project-detail.html`, `calendar.html`, `settings.html`, `profile.html`, `login.html`, and `register.html`.
- `app.js` calls APIs and renders dynamic data into IDs supplied by each route fragment.
- Route links use full navigation. Browser `popstate` reloads the route to avoid stale page DOM.
- Event listeners for shared/detail controls must be attached outside page-specific blocks or guarded with optional selectors.

## 4. HTTP routes

### HTML and frontend

| Method | Path | Access |
| --- | --- | --- |
| GET | `/`, `/index.html` | Public shell + Projects fragment |
| GET | `/overview` | Public shell + Overview fragment; API data requires auth |
| GET | `/projects` | Public shell + Projects fragment; API data requires auth |
| GET | `/projects/:id` | Public shell + project detail mount; UUID route |
| GET | `/calendar` | Public shell + Calendar fragment |
| GET | `/settings` | Public shell + Settings fragment |
| GET | `/profile` | Public shell + Profile fragment |
| GET | `/login`, `/register` | Public auth pages |
| GET | `/app.js` | Frontend JavaScript |

### Authentication APIs

| Method | Path | Purpose |
| --- | --- | --- |
| POST | `/api/auth/register` | Create account and session |
| POST | `/api/auth/login` | Authenticate and create session |
| POST | `/api/auth/logout` | Revoke session and expire cookie |
| GET | `/api/auth/me` | Return authenticated user |

### Protected APIs

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/api/overview` | Aggregate project counts |
| GET | `/api/projects` | List projects |
| POST | `/api/projects` | Create project; status defaults to `Off` |
| PUT | `/api/projects/:id` | Update project fields/status |
| DELETE | `/api/projects/:id` | Permanently delete project |
| POST | `/api/projects/:id/archive` | Mark project archived |
| POST | `/api/projects/:id/status` | Set status to `On` or `Off` |
| GET | `/api/settings` | Read workspace settings |
| PUT | `/api/settings` | Update workspace settings |
| GET | `/api/activities` | Read recent activity |

All protected routes use the `require_auth` middleware. Project `:id` values are UUID strings.

## 5. Data model

### `projects`

| Column | Type | Notes |
| --- | --- | --- |
| `id` | TEXT PRIMARY KEY | UUID v4 string |
| `name` | TEXT NOT NULL | Project name |
| `client` | TEXT NOT NULL | Client name |
| `status` | TEXT NOT NULL | `On` or `Off`; default `Off` |
| `due` | TEXT NOT NULL | Date string from form |
| `tone` | TEXT NOT NULL | UI tone key, default `t1` |
| `category` | TEXT NOT NULL | Default `Design & Development` |
| `description` | TEXT NOT NULL | Default empty string |
| `archived` | INTEGER NOT NULL | Boolean 0/1, default 0 |
| `created_at` | TEXT NOT NULL | RFC 3339 timestamp |
| `updated_at` | TEXT NOT NULL | RFC 3339 timestamp |

### Other tables

- `users`: integer internal ID, name, unique email, Argon2 password hash, creation timestamp.
- `sessions`: SHA-256 token hash primary key, user reference, expiration timestamp, creation timestamp.
- `settings`: singleton row (`id=1`) for workspace, email, timezone, notification flags, public-workspace flag.
- `activities`: integer internal ID, actor, action, target, timestamp.

## 6. Migration behavior

- Startup inspects SQLite `projects` table schema.
- If project primary key is not the UUID text schema, old table is renamed and recreated.
- Each legacy project receives a generated UUID; supported fields are copied and prior `In progress` status maps to `On`, other legacy status values map to `Off` except existing `On`.
- Missing legacy tone/category/description values use defaults; archived flag defaults to 0 if absent.
- Legacy table is dropped after rows copy successfully.
- Treat the database as persistent user data. Do not delete/reset it during development or tests.

## 7. Project API behavior

- Create handler generates UUID server-side; client does not choose IDs.
- Update validates non-empty name, client, and deadline; status accepts only `On`/`Off`.
- Archive sets `archived=1` and updates timestamp; project remains in database.
- Status endpoint updates status and timestamp.
- Delete permanently removes project after UI confirmation.
- Activity records are created for project changes. Existing activity schema stores target as text.

## 8. Security and UI safety

- Session cookie: HttpOnly, SameSite=Lax, Path `/`, seven-day max age; Secure controlled by env.
- Session tokens are hashed before database storage.
- Passwords use Argon2.
- Escape dynamic strings in frontend via `esc()` before HTML insertion.
- Clipboard action uses `navigator.clipboard.writeText`; browser requires secure context or localhost.
- Permanent deletion uses a confirmation dialog.

## 9. Validation commands

```sh
node --check app.js
cargo check --offline
cargo test --offline
cargo build --offline
```
