# T05 - Daily counts

Phase 2. Depends on: T04. Design: section 5 (Summary).

## Goal

The summary response includes `daily`, so a client can draw a calendar.

## Response addition

```json
"daily": [{ "date": "2026-12-01", "stool": 1, "urine": 2 }]
```

## Behaviour

- One item for every day of the month in ascending order, including days with zero counts and, for the current month, days after today.
- Days are determined in +07:00.

## Acceptance criteria

- [x] The list length equals the number of days in the month (28, 29, 30, 31).
- [x] Days without entries show zeros.
- [x] An entry at 00:30 +07:00 counts on that local day, not the previous UTC day.
- [x] The sum of `daily` equals the monthly `stool` and `urine` totals.
