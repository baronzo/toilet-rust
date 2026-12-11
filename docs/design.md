# Toilet Tracker - System Design (Backend)

- Version: 0.2 (draft)
- Date: 2026-12-08
- Based on: [requirements.md](requirements.md) v0.1

## 1. Scope

This project is **backend only**: a JSON REST API. No HTML, CSS, or JavaScript is written here.
UI items in the requirements (screens, calendar layout, banners, Thai UI text, delete confirmation)
belong to a client outside this project; the API provides the data they need.

## 2. Architecture

One Rust binary serving JSON. Data is stored in PostgreSQL (Supabase) when `DATABASE_URL` is set, otherwise in a local SQLite file.

```
API client --HTTP/JSON--> Axum --> domain rules
                            |
                            +--> repository --> PostgreSQL (Supabase) or SQLite file
```

| Concern | Choice | Reason |
|---|---|---|
| HTTP | axum + tokio | Per requirements |
| Serialization | serde, serde_json | Standard for JSON |
| Database | `postgres` (blocking client, native-tls) for Supabase; rusqlite with `bundled` for local use and tests | Hosted data survives redeploys; SQLite needs no install |
| Date and time | chrono with a fixed +07:00 offset | Thailand has no daylight saving |
| Errors | thiserror, one `AppError` mapped to HTTP responses | Explicit error handling |

Database calls are blocking, so they run in `tokio::task::spawn_blocking`.

## 3. Project structure

```
Cargo.toml
migrations/sqlite/001_create_entries.sql
migrations/postgres/001_create_entries.sql   # also enables row level security
src/
  main.rs            # config, startup
  error.rs           # AppError
  domain/
    entry.rs         # Entry, EntryKind, validation
    summary.rs       # monthly totals, daily counts, comparison, time of day
    alerts.rs        # alert rules
  repository.rs      # all SQL
  api/
    mod.rs           # router
    entries.rs       # entry handlers
    summary.rs       # summary and alert handlers
```

`domain/` has no HTTP or SQL code and takes "now" as a parameter, so date rules are testable.

## 4. Data model

One table.

| Column | Type | Rule |
|---|---|---|
| id | INTEGER PK AUTOINCREMENT | |
| occurred_at | INTEGER NOT NULL | Unix seconds, UTC |
| kind | TEXT NOT NULL | `stool` or `urine` |
| bristol | INTEGER NULL | 1-7, only when kind is `stool` |
| is_normal | INTEGER NOT NULL DEFAULT 0 | 0/1 |
| has_pain | INTEGER NOT NULL DEFAULT 0 | 0/1 |
| has_straining | INTEGER NOT NULL DEFAULT 0 | 0/1 |
| has_blood | INTEGER NOT NULL DEFAULT 0 | 0/1 |
| note | TEXT NOT NULL DEFAULT '' | Up to 500 characters |
| created_at | INTEGER NOT NULL | |
| updated_at | INTEGER NOT NULL | |

- `CHECK` constraints enforce the rules for `kind` and `bristol`.
- Index on `occurred_at`.

## 5. API

Base path: `/api/v1`

| Method | Path | Purpose | Success | Phase |
|---|---|---|---|---|
| POST | `/entries` | Create (also used for quick log) | 201 | 1 |
| GET | `/entries?month=YYYY-MM` | List a month, newest first | 200 | 1 |
| GET | `/entries/{id}` | Get one | 200 | 1 |
| PUT | `/entries/{id}` | Replace | 200 | 1 |
| DELETE | `/entries/{id}` | Delete | 204 | 1 |
| GET | `/summary?month=YYYY-MM` | Monthly summary | 200 | 1, 2 |
| GET | `/alerts` | Current alerts | 200 | 2 |

`month` defaults to the current month.

### Entry

Request body for POST and PUT. Only `kind` is required, so quick log is `{"kind":"stool"}`.

```json
{
  "occurred_at": "2026-12-08T07:30:00+07:00",
  "kind": "stool",
  "bristol": 4,
  "symptoms": ["pain", "straining"],
  "note": ""
}
```

- `occurred_at`: RFC 3339. If omitted on POST, the server uses the current time. Required on PUT.
- `symptoms`: any of `normal`, `pain`, `straining`, `blood`.
- Responses add `id`, `created_at`, `updated_at`; times are returned in +07:00.

### Summary

```json
{
  "month": "2026-12",
  "total": 20,
  "stool": 8,
  "urine": 12,
  "average_per_day": 2.5,
  "daily": [{ "date": "2026-12-01", "stool": 1, "urine": 2 }],
  "previous_period": { "from": "2026-11-01", "to": "2026-11-08", "total": 18, "difference": 2 },
  "time_of_day": { "morning": 9, "midday": 5, "evening": 4, "night": 2 }
}
```

Phase 1 returns `month`, `total`, `stool`, `urine`, `average_per_day`. Phase 2 adds `daily`,
`previous_period`, and `time_of_day`. `daily` lists every day of the month, including zero counts.

### Alerts

```json
{ "alerts": [{ "code": "blood", "message": "Blood was recorded. Please consider seeing a doctor." }] }
```

Codes: `no_stool`, `loose_stool`, `blood`. The client may translate by code.

### Errors

```json
{ "error": { "code": "validation_failed", "message": "bristol is only allowed for stool" } }
```

| Status | Case |
|---|---|
| 400 | Malformed JSON or invalid `month` |
| 404 | Unknown id |
| 415 | Content type is not JSON |
| 422 | Valid JSON that breaks a validation rule |
| 500 | Unexpected error; details are logged, not returned |

## 6. Business rules

### Validation

- `occurred_at` must not be in the future.
- Bristol sent with a urine entry is rejected.
- `normal` cannot be combined with any other symptom.
- `note` is at most 500 characters.

### Summary

- Month boundaries are computed in +07:00, then converted to UTC for queries.
- Average per day = total / elapsed days (current month, including today) or / days in month (past months).
- Comparison for the current month: days 1..N against days 1..N of the previous month, capped at that month's length. A past month is compared with the whole previous month.
- Time of day uses the ranges in the requirements.

### Alerts (phase 2)

| Code | Condition |
|---|---|
| `no_stool` | Today minus the date of the latest stool entry is more than 3 days. No alert if there is no stool entry at all. |
| `loose_stool` | 3 or more Bristol 6-7 entries today |
| `blood` | Any entry with blood in the last 7 days |

## 7. Security and operations

- Listens on `0.0.0.0:3000` by default; `BIND_ADDR` and `DATABASE_PATH` override the defaults.
- No authentication. Do not expose the port to the internet.
- CORS is not enabled, so pages from other origins cannot read the API or send JSON writes to it. A browser client on another origin would need its origin allowed.
- Windows Firewall must allow the port on private networks for other devices to connect.
- Backup: stop the app and copy the database file.
- Migrations run automatically at startup.

## 8. Testing

- Unit tests for `domain/`: validation, month boundaries around midnight, leap years, average, comparison, each alert threshold.
- Repository tests with in-memory SQLite. The same contract test runs against PostgreSQL when `TEST_DATABASE_URL` is set.
- API tests for each endpoint and error case.
- `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check`.

## 9. Work breakdown

**Phase 1**

1. Project setup, config, error type.
2. Migration, domain entry and validation, repository.
3. Entry endpoints: create, list, get, update, delete.
4. Summary endpoint with monthly totals.

**Phase 2**

5. Daily counts.
6. Previous-month comparison and time of day.
7. Alerts endpoint.

## 10. Decisions made in this design (not in the requirements)

Confirmed by the product owner on 2026-12-08. Further decisions made while writing tasks are listed in [tasks/README.md](tasks/README.md).

- Future date-times are rejected.
- Notes are limited to 500 characters.
- `normal` is exclusive of other symptoms.
- Bristol on a urine entry is rejected.
- Loose stool alert looks at today only; blood alert covers the last 7 days.
- API messages are in English.
