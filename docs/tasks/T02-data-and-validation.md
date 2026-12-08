# T02 - Data layer and validation

Phase 1. Depends on: T01. Design: sections 3, 4, 6 (Validation).

## Goal

Entries can be validated and stored.

## Scope

- `migrations/001_create_entries.sql`: table, `CHECK` constraints, and index from design section 4. Runs automatically at start-up and is safe to run again.
- `domain/entry.rs`: `Entry`, `EntryKind` (`stool`, `urine`), symptoms, validation. No HTTP or SQL code; "now" is a parameter.
- `repository.rs`: insert, find by id, list by UTC time range, update, delete. All SQL uses bound parameters.

## Validation rules

| Field | Rule |
|---|---|
| `kind` | `stool` or `urine` |
| `occurred_at` | Not later than now |
| `bristol` | Optional; 1-7; rejected for `urine` |
| `symptoms` | `normal`, `pain`, `straining`, `blood`; `normal` cannot be combined with others |
| `note` | At most 500 characters (characters, not bytes: Thai text must count correctly) |

## Acceptance criteria

- [ ] A fresh database is created by the migration; a second start keeps the data.
- [ ] Bristol 1 and 7 are accepted; 0 and 8 are rejected.
- [ ] Bristol on a urine entry is rejected.
- [ ] `normal` plus any other symptom is rejected.
- [ ] A 500-character Thai note is accepted; 501 is rejected.
- [ ] `occurred_at` equal to now is accepted; later than now is rejected.
- [ ] The database rejects an invalid `kind` or `bristol` even without domain validation.
- [ ] Repository round trip preserves every field (in-memory SQLite).
