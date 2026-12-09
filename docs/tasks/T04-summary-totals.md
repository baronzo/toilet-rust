# T04 - Monthly totals

Phase 1. Depends on: T02. Design: sections 5 (Summary), 6 (Summary).

## Goal

`GET /api/v1/summary?month=YYYY-MM` returns the monthly totals.

## Response

```json
{ "month": "2026-12", "total": 20, "stool": 8, "urine": 12, "average_per_day": 2.5 }
```

## Behaviour

- `month` defaults to the current month in +07:00.
- `total` = `stool` + `urine`.
- `average_per_day`: current month = total / elapsed days including today; past month = total / days in that month. Rounded to 2 decimals.
- A month later than the current month returns 400.
- Calculation lives in `domain/summary.rs` and takes "now" as a parameter.

## Acceptance criteria

- [x] Counts are correct for a month with both kinds.
- [x] An empty month returns zeros.
- [x] On the 1st of the current month the divisor is 1.
- [x] February uses 29 days in 2028 and 28 days in 2026.
- [x] Entries around midnight at month boundaries are counted in the correct +07:00 month.
- [x] Invalid or future `month` returns 400.
