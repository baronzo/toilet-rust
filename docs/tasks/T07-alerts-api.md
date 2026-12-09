# T07 - Alerts API

Phase 2. Depends on: T02, T03. Design: sections 5 (Alerts), 6 (Alerts).

## Goal

`GET /api/v1/alerts` returns the alerts that currently apply.

## Response

```json
{ "alerts": [{ "code": "blood", "message": "Blood was recorded. Please consider seeing a doctor." }] }
```

## Rules (dates in +07:00)

| Code | Condition |
|---|---|
| `no_stool` | Today minus the date of the latest stool entry is more than 3 days (4 or more). No alert if no stool entry exists. |
| `loose_stool` | 3 or more entries with Bristol 6 or 7 today |
| `blood` | Any entry (stool or urine) with `blood` today or in the 6 days before |

- Several alerts can apply at once. No alerts returns `{"alerts":[]}`.
- Messages are observations, not a diagnosis.
- Rules live in `domain/alerts.rs` and take "now" as a parameter.
- The latest stool entry must be found regardless of month.

## Acceptance criteria

- [x] Latest stool 3 days ago: no `no_stool`; 4 days ago: `no_stool`.
- [x] Empty database: no alerts.
- [x] 2 loose entries today: no alert; 3: `loose_stool`. Entries from yesterday do not count.
- [x] Blood 6 days ago: `blood`; 7 days ago: no alert.
- [x] Editing or deleting the triggering entry removes the alert.
- [x] All three alerts can be returned together. (Checked in the domain unit test only: through the API a stool entry today makes `no_stool` impossible while `loose_stool` applies.)
