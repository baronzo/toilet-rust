# T01 - Project setup

Phase 1. Depends on: nothing. Design: sections 2, 3, 5 (Errors), 7.

## Goal

A running Axum server with configuration and a consistent error format.

## Scope

- Cargo project with axum, tokio, serde, serde_json, rusqlite (`bundled`), chrono, thiserror.
- Folder layout from design section 3.
- Configuration: `BIND_ADDR` (default `0.0.0.0:3000`), `DATABASE_PATH` (choose a default file and document it).
- `AppError` mapped to `{ "error": { "code", "message" } }`.
- Do not enable CORS.

| Status | Code |
|---|---|
| 400 | `bad_request` |
| 404 | `not_found` |
| 415 | `unsupported_media_type` |
| 422 | `validation_failed` |
| 500 | `internal_error` |

- 500 responses log the cause and do not return it.
- Prerequisite on Windows: Rust via rustup, plus Visual Studio C++ Build Tools (needed to compile bundled SQLite).

## Acceptance criteria

- [ ] `cargo run` starts the server on the default address.
- [ ] `BIND_ADDR` and `DATABASE_PATH` override the defaults.
- [ ] Each error variant produces the status and code in the table.
- [ ] An internal error response contains no internal details.
- [ ] A start-up failure (port in use, database path not writable) exits with a clear message (checked manually).
