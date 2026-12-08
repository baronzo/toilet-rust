# Toilet Tracker (backend)

JSON REST API in Rust (Axum + SQLite). See [docs/design.md](docs/design.md).

## Prerequisites (Windows)

Rust via rustup, plus Visual Studio C++ Build Tools (needed to compile bundled SQLite).

## Run

```
cargo run
```

| Variable | Default | Meaning |
|---|---|---|
| `BIND_ADDR` | `0.0.0.0:3000` | Address and port to listen on |
| `DATABASE_PATH` | `toilet-tracker.db` | SQLite file, created if missing (relative to the working directory) |

If the port is in use or the database path is not writable, the app prints an error and exits.
