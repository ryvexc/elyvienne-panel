# Product Requirements Document — Elyvienne Panel

## 1. Product summary

Elyvienne Panel is a modern, white-mode admin panel for managing a shared workspace’s projects. It provides authentication, project lifecycle controls, activity visibility, deadline calendar, and workspace/account settings.

## 2. Goals

- Let workspace admins review project health and recent activity.
- Create, search, filter, edit, and inspect projects.
- Give each project a stable UUID App ID.
- Control project activation, archiving, and permanent deletion.
- Keep pages separate by route while sharing a consistent shell.
- Protect workspace APIs behind authenticated sessions.

## 3. Users and access

- Admin users register and sign in with name, email, and password.
- All registered accounts currently share access to the same workspace and project data.
- Unauthenticated users must sign in before accessing protected API data.

## 4. Functional requirements

### Authentication

- Support registration, login, logout, and current-user lookup.
- Store password hashes, never plaintext passwords.
- Use HttpOnly session cookies with a seven-day lifetime.
- Redirect authenticated visitors away from login/register to Overview.

### Project management

- Create projects with name, client, deadline, optional description, category, and tone.
- New projects default to `Off` (shown as Inactive in detail UI).
- Store project IDs as UUID strings; display UUID as **APP ID** on project detail.
- Provide a copy button beside APP ID and confirm successful copy.
- Search projects by name/client and filter by status.
- Edit project fields and status.
- Show project details, status, client, deadline, creation/update dates, description, and related activity.
- Provide a green **Edit Project** action.
- Provide a Danger zone with:
  - Activate or deactivate project (`On`/`Off`).
  - Archive project.
  - Permanently delete project after confirmation.
- Archived projects are omitted from the normal projects list and overview project list.

### Overview

- Show total, active, inactive, and current-month deadline counts.
- Show recent projects, recent activity, and status summaries.

### Calendar

- Show project deadlines by month.
- Allow previous month, next month, and return-to-today controls.
- Allow opening a project from a calendar event.

### Settings and profile

- Show and update workspace name, admin email, timezone, notification preferences, and workspace-public preference.
- Show current account and workspace details on Profile.

### Navigation and page structure

- Provide distinct routes: `/overview`, `/projects`, `/projects/:uuid`, `/calendar`, `/settings`, `/profile`, `/login`, and `/register`.
- Use shared layout with separate page HTML files; do not collapse routes into one page file.
- Sidebar and browser Back/Forward navigation must load the matching route reliably.

## 5. Non-functional requirements

- Use a light/white visual theme with responsive layouts.
- Escape untrusted project/user text before DOM insertion.
- Keep protected API access authenticated.
- Preserve existing data during schema migrations.
- Keep project actions clear and confirm destructive permanent deletion.
- Avoid page-specific JavaScript failing when optional elements are absent.

## 6. Out of scope / current limitations

- Per-user workspace isolation and role-based authorization.
- Team collaboration or invitations.
- External cloud deployment or managed database.
- Restoring archived projects, unless added as a later requirement.
- Pagination behavior beyond the current visual controls.

## 7. Acceptance criteria

- Existing numeric project IDs migrate to valid UUID strings without losing project fields.
- New project IDs are valid UUIDs and are accepted by API and detail routes.
- Detail screen displays the UUID and copy control.
- Edit, activate/deactivate, archive, and delete actions work from detail page.
- Project list and overview exclude archived projects.
- Separate HTML route files remain in use and route navigation remains functional.
- `node --check app.js`, `cargo check --offline`, and `cargo test --offline` pass.
