# Elyvienne Panel

A modern, light-mode admin panel for project management and local development service monitoring, built with Rust, Axum, SQLx, SQLite, and vanilla JavaScript.

## Features

- **Per-User Workspace Isolation**: Every registered account has its own isolated projects, local development services, activity feed, and workspace settings. Cross-user access or modification attempts return `404 Not Found`.
- **Authentication & Sessions**: Registration, login, and logout backed by Argon2 password hashing and SHA-256 hashed session tokens stored in SQLite, delivered via `HttpOnly` (`SameSite=Lax`) cookies with a 7-day lifetime.
- **Overview Dashboard**: Workspace metrics (total, active, inactive, and due-this-month projects), recent projects, recent activity timeline, status distribution bar, and upcoming deadlines.
- **Project Management**:
  - Create, edit, search (`/` keyboard shortcut), filter (`All`, `Active`, `Inactive`), and switch between table and card-grid views.
  - Server-generated UUID v4 App IDs with one-click copy to clipboard.
  - New projects default to `Off` (rendered as `Inactive` in the UI); valid statuses are `On` (`Active`) and `Off` (`Inactive`).
  - Dedicated project detail page (`/projects/:id`) featuring description, project-scoped activity, properties panel, and a Danger Zone to activate/deactivate, archive (hides from main lists without deleting data), or permanently delete projects.
- **Local Development Monitor**:
  - Track local and homelab services by name, IP/host (IPv4, IPv6, or hostname), optional port (`1–65535`), protocol (`http`, `https`, `ssh`, `tcp`), optional route/path (e.g. `/health`), and notes.
  - Live server-side health checks (1.5s timeout): performs HTTP GET requests for `http` endpoints and TCP connection probes for `https`, `ssh`, and `tcp`, recording reachability (`On`/`Off`), latency in milliseconds, status info, and check timestamp.
  - Automatic probing on create/update, manual single or concurrent bulk checks, and 30-second background polling while the page is visible.
  - Search, status filtering, table/card-grid toggle, endpoint copy, and quick external launch links for HTTP/HTTPS services.
- **Deadline Calendar**: Monthly calendar view of project deadlines with previous/next month and today controls, linking directly to project details.
- **Settings & Profile**: Per-user workspace name, email, timezone, notification preferences, public workspace toggle, and account profile view.

## Getting Started

1. Ensure the Rust stable toolchain and Cargo are installed.
2. Copy the example environment file if you do not have one yet:

   ```sh
   cp .env.example .env
   ```

3. Adjust `DATABASE_URL`, `HOST`, `PORT`, and `COOKIE_SECURE` in `.env` as needed.
4. Start the server:

   ```sh
   cargo run
   ```

5. Open `http://127.0.0.1:3000` in your browser and create an account via `/register`.

## Configuration (`.env`)

```env
# SQLite file is created automatically on first run.
DATABASE_URL=sqlite://elyvienne.db?mode=rwc
HOST=127.0.0.1
PORT=3000
# Set true when serving over HTTPS.
COOKIE_SECURE=false
```

| Variable | Default | Description |
| --- | --- | --- |
| `DATABASE_URL` | `sqlite://elyvienne.db?mode=rwc` | SQLite connection URL (`elyvienne.db` is created automatically on first startup). |
| `HOST` | `127.0.0.1` | Bind host address. |
| `PORT` | `3000` | Bind TCP port. |
| `COOKIE_SECURE` | `false` | Adds the `Secure` attribute to session cookies when set to `true` (enable behind HTTPS). |

## Project Structure

- `src/main.rs`: Axum router, authentication middleware, SQLite schema and startup migrations, local service probing, API handlers, and tests.
- `app.js`: Frontend rendering, API client, modals, keyboard shortcuts (`/` to search, `Escape` to close modals/menus), and clipboard actions.
- `pages/layout.html`: Shared light-mode shell, styles, sidebar, topbar, project modal, and toast container.
- `pages/*.html`: Route-specific HTML fragments (`login.html`, `register.html`, `overview.html`, `projects.html`, `project-detail.html`, `local-development.html`, `calendar.html`, `settings.html`, `profile.html`). Rust routes compose `layout.html` with each page fragment; JavaScript hydrates dynamic data.
- `elyvienne.db`: Local SQLite database created at runtime.

## Pages & Routes

| Path | Description |
| --- | --- |
| `/`, `/index.html`, `/projects` | Project workspace (table & card views) |
| `/projects/:id` | Project detail view (UUID v4 App ID & Danger Zone) |
| `/overview` | Workspace dashboard, metrics, status distribution, and recent activity |
| `/local-development` | Local service endpoints and live reachability monitor |
| `/calendar` | Monthly project deadline calendar |
| `/settings` | Per-user workspace, notification, and general settings |
| `/profile` | Account and workspace summary |
| `/login`, `/register` | Authentication pages |

## Database & Migrations

The SQLite schema (`users`, `sessions`, `projects`, `local_services`, `settings`, `activities`) is initialized automatically on startup. Startup migrations are idempotent and preserve existing data across upgrades, including:

- Migrating legacy numeric project IDs to UUID v4 strings.
- Adding health-check metadata columns (`route_path`, `last_checked_at`, `last_latency_ms`, `last_check_info`) to `local_services`.
- Migrating legacy shared tables and singleton `settings` to per-user (`user_id`-scoped) ownership without data loss.

## API Endpoints

### Authentication

- `POST /api/auth/register` — Register a new user (password minimum 8 characters), initialize user settings, and issue a session cookie.
- `POST /api/auth/login` — Authenticate and issue a session cookie.
- `POST /api/auth/logout` — Revoke the current session and clear the cookie.
- `GET /api/auth/me` — Return the currently authenticated user *(requires auth)*.

### Protected Endpoints

All endpoints below require an authenticated session cookie and are strictly scoped to the signed-in user:

- **Overview**
  - `GET /api/overview` — Return total, `On`, and `Off` project counts.
- **Projects**
  - `GET /api/projects` — List projects.
  - `POST /api/projects` — Create a project (status defaults to `Off`).
  - `PUT /api/projects/:id` — Update a project (valid status values: `On`, `Off`).
  - `DELETE /api/projects/:id` — Permanently delete a project.
  - `POST /api/projects/:id/archive` — Archive a project.
  - `POST /api/projects/:id/status` — Toggle/set a project status (`On` or `Off`).
- **Local Services**
  - `GET /api/local-services` — List saved local services.
  - `POST /api/local-services` — Create a local service and immediately probe its reachability.
  - `PUT /api/local-services/:id` — Update a local service and re-probe its reachability.
  - `DELETE /api/local-services/:id` — Delete a local service.
  - `POST /api/local-services/check` — Concurrently probe all saved local services.
  - `POST /api/local-services/:id/check` — Probe a single local service.
  - `POST /api/local-services/:id/status` — Set a local service status (`On` or `Off`).
- **Settings & Activity**
  - `GET /api/settings`, `PUT /api/settings` — Read or update per-user workspace settings.
  - `GET /api/activities` — List the latest 20 activity entries for the current user.

## Validation & Testing

Run syntax checks, compilation checks, and tests (tests use in-memory SQLite databases and do not modify `elyvienne.db`):

```sh
node --check app.js
cargo check --offline
cargo test --offline
cargo build --offline
```
