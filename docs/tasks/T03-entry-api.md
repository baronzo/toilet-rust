# T03 - Entry API

Phase 1. Depends on: T02. Design: section 5.

## Goal

Create, list, read, update, and delete entries over `/api/v1`.

## Endpoints

| Method | Path | Success |
|---|---|---|
| POST | `/entries` | 201 with the entry |
| GET | `/entries?month=YYYY-MM` | 200 with `{ "entries": [ ... ] }` |
| GET | `/entries/{id}` | 200 with the entry |
| PUT | `/entries/{id}` | 200 with the entry |
| DELETE | `/entries/{id}` | 204, no body |

## Behaviour

- Request and response format: design section 5 (Entry).
- POST: only `kind` is required. Omitted `occurred_at` means now; `bristol` is null, `symptoms` empty, `note` empty.
- PUT replaces the entry: `occurred_at` and `kind` are required, omitted optional fields are cleared. `created_at` is unchanged and `updated_at` is set.
- List: `month` defaults to the current month in +07:00. Order by `occurred_at` descending, then `id` descending.
- All times in responses are RFC 3339 in +07:00.
- Database calls run in `spawn_blocking`.
- Axum's default JSON rejections must be converted to the error format from T01.

## Acceptance criteria

- [x] `{"kind":"stool"}` creates an entry with the current time.
- [x] Input in another offset (for example `Z`) is returned converted to +07:00.
- [x] An entry at 00:00 +07:00 on the 1st is listed in that month; one at 23:59:59 on the last day of the previous month is not.
- [x] An empty month returns `{"entries":[]}`.
- [x] Unknown id returns 404 for GET, PUT, and DELETE.
- [x] Malformed JSON returns 400; wrong content type returns 415.
- [x] Missing `kind`, unknown symptom, or a broken validation rule returns 422.
- [x] `month=2026-13` or `month=abc` returns 400.
- [x] PUT without `occurred_at` returns 422.
