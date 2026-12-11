# Toilet Tracker (backend)

JSON REST API in Rust (Axum). Stores data in Supabase (PostgreSQL), or in a local SQLite file for development. See [docs/design.md](docs/design.md).

## Prerequisites (Windows)

Rust via rustup, plus Visual Studio C++ Build Tools (needed to compile bundled SQLite).

## Run

```
cargo run
```

| Variable | Default | Meaning |
|---|---|---|
| `BIND_ADDR` | `0.0.0.0:3000` | Address and port to listen on |
| `DATABASE_URL` | unset | PostgreSQL connection string (Supabase). When set, SQLite is not used |
| `DATABASE_CA_CERT` | unset | Optional PEM file with the CA that signed the database certificate |
| `API_KEY` | unset | Bearer key required on `/api/v1` (see Authentication) |
| `CORS_ALLOWED_ORIGINS` | unset | Comma-separated browser origins allowed to call the API, e.g. `https://app.example.com,http://localhost:5173`. Unset keeps CORS off |
| `DATABASE_PATH` | `toilet-tracker.db` | SQLite file, used only when `DATABASE_URL` is unset; created if missing |

If the port is in use or the database path is not writable, the app prints an error and exits.

## Supabase

1. Create a project. Under Connect, copy the **direct connection** or **session pooler** string (port 5432). Do not use the transaction pooler (port 6543): the client uses prepared statements.
2. If TLS verification fails, download the CA certificate from Project Settings > Database and set `DATABASE_CA_CERT` to its path.
3. Run with the string in the environment (it contains the password; never commit it):

```
$env:DATABASE_URL = "postgresql://postgres.<ref>:<password>@<host>:5432/postgres"
cargo run
```

The table is created on start-up with row level security enabled and no policies, so the public anon key cannot read or write it. The app connects as the database owner, which bypasses RLS.

Tests use SQLite. To also run the repository contract test against PostgreSQL, point `TEST_DATABASE_URL` (and optionally `TEST_DATABASE_CA_CERT`) at a **throwaway** database: the test creates and drops its own schema.

## Authentication

Set `API_KEY` to require `Authorization: Bearer <key>` on every `/api/v1` request (401 otherwise). `GET /health` stays open for platform health checks. If `API_KEY` is unset the API is open and the app prints a warning, so only do that locally.

```
curl -H "Authorization: Bearer <key>" https://<service>.onrender.com/api/v1/entries
```

`PORT` is used for the listen address when `BIND_ADDR` is unset (Render sets it). `NOW_OVERRIDE` (fixed clock for testing) only works in debug builds; release builds and the Docker image ignore it.

## Deploy to Render

1. Push the repository to GitHub.
2. In Render: New > Blueprint, pick the repository. It reads [render.yaml](render.yaml) and builds the [Dockerfile](Dockerfile).
3. When asked, set `DATABASE_URL` to the Supabase **session pooler** string (port 5432). `API_KEY` is generated; copy it from the service's Environment tab.
4. The CA certificate in [certs/supabase-ca.crt](certs/supabase-ca.crt) is public and already referenced by the image through `DATABASE_CA_CERT`.

The free plan sleeps the service after inactivity, so the first request after a pause takes about a minute. Data is not affected because it lives in Supabase.

## CORS (browser frontends)

Set `CORS_ALLOWED_ORIGINS` to the exact origins of your frontend (`scheme://host[:port]`, no path, no `*`). Preflight requests are answered before the API key check, and error responses such as 401 also carry the CORS headers so the page can read them. Allowed methods: GET, POST, PUT, DELETE; allowed headers: `Authorization`, `Content-Type`. An invalid value stops the app at start-up.

CORS does not hide the API key: a key shipped inside public JavaScript can be read by anyone. Use it from a private app, or keep the key on a server that proxies requests.
