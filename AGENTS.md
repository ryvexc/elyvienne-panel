# Agent Guidance

## Project overview

Elyvienne Panel is a project-management admin panel. Backend uses Rust, Axum, SQLx, and SQLite. Frontend uses route-specific HTML fragments plus shared `pages/layout.html` and vanilla JavaScript in `app.js`.

## Repository structure

- `src/main.rs`: HTTP routes, authentication, database initialization, API handlers.
- `app.js`: browser behavior, rendering, navigation, forms, and API calls.
- `pages/layout.html`: shared shell, CSS, modal, toast, and authentication mount point.
- `pages/*.html`: separate markup for login, register, overview, projects, calendar, settings, profile, and project detail.
- `elyvienne.db`: local SQLite data. Treat as user data; never delete or reset without explicit authorization.

## Conventions

- Keep page markup in its corresponding `pages/*.html` file. Do not combine page markup into one HTML document fragment.
- Keep route handlers and schema changes in `src/main.rs` unless a clear module extraction is requested.
- Use UUID strings for project IDs and route paths (`/projects/:id`). Do not parse project IDs as integers.
- Projects default to status `Off`; valid statuses are `On` and `Off` in storage/API. UI labels may render these as Active and Inactive.
- Escape dynamic text before inserting it into HTML. Preserve existing `esc()` usage in `app.js`.
- Keep API requests behind authenticated middleware, except auth endpoints and public HTML routes.
- Preserve existing data during schema changes. Startup migrations must be safe for existing SQLite databases.
- Page-specific DOM may not exist on every route. Guard optional selectors and attach global handlers outside page-specific initialization blocks.
- Use existing API and UI patterns; keep route paths, request methods, and response formats consistent.

## Validation

Run after changes:

```sh
node --check app.js
cargo check --offline
cargo test --offline
```

For a runnable binary, also run:

```sh
cargo build --offline
```

Do not remove, overwrite, reset, or recreate local database files as part of testing.

## Configuration

`.env` supports `DATABASE_URL`, `HOST`, `PORT`, and `COOKIE_SECURE`. Defaults are documented in `README.md`. Passwords use Argon2; session tokens are stored hashed and sent using HttpOnly cookies.
