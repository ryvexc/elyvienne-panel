# Elyvienne Panel

Admin panel untuk manajemen project dengan backend Rust, Axum, SQLx, dan SQLite.

## Menjalankan aplikasi

1. Pastikan Rust stable dan Cargo tersedia.
2. Salin konfigurasi contoh jika belum ada: `cp .env.example .env`.
3. Sesuaikan `DATABASE_URL`, `HOST`, dan `PORT` di `.env`.
4. Jalankan server:

   ```sh
   cargo run
   ```

5. Buka `http://127.0.0.1:3000`.

## Halaman

- `/overview`
- `/projects`
- `/projects/:id` untuk detail project
- `/calendar`
- `/settings`
- `/profile`
- `/login` dan `/register`

Markup dipisah per halaman: `layout.html` berisi shell bersama, sedangkan tiap route memakai file HTML-nya sendiri (`login.html`, `register.html`, `overview.html`, `projects.html`, `calendar.html`, `settings.html`, `profile.html`, dan `project-detail.html`). Route Rust menyusun shell bersama dengan file halaman yang sesuai; JavaScript hanya mengisi data yang berubah.

`DATABASE_URL` bawaan menggunakan SQLite dan membuat file `elyvienne.db` secara otomatis saat aplikasi pertama kali dijalankan.

## Konfigurasi `.env`

```env
DATABASE_URL=sqlite://elyvienne.db?mode=rwc
HOST=127.0.0.1
PORT=3000
COOKIE_SECURE=false
```

Schema database dibuat otomatis saat startup. Project, pengaturan workspace, aktivitas, akun, dan sesi login disimpan di database. Password di-hash dengan Argon2. Sesi memakai cookie HttpOnly yang berlaku 7 hari; set `COOKIE_SECURE=true` saat aplikasi disajikan melalui HTTPS. Buat akun pertama melalui `/register`. Semua akun yang terdaftar saat ini mengakses workspace bersama. Project baru otomatis berstatus `Off`; saat mengedit, status hanya bisa diubah ke `On` atau `Off`.

## Endpoint

- `GET /api/overview`
- `GET /api/projects`, `POST /api/projects` (status baru default `Off`)
- `PUT /api/projects/:id`, `DELETE /api/projects/:id`
- `GET /api/settings`, `PUT /api/settings`
- `GET /api/activities`
- `POST /api/auth/register`, `POST /api/auth/login`, `POST /api/auth/logout`
- `GET /api/auth/me`
