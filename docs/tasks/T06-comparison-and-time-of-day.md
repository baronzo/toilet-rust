# T06 - Previous-month comparison and time of day

Phase 2. Depends on: T04. Design: sections 5 (Summary), 6 (Summary).

## Goal

The summary response includes `previous_period` and `time_of_day`.

## Response addition

```json
"previous_period": { "from": "2026-11-01", "to": "2026-11-08", "total": 18, "difference": 2 },
"time_of_day": { "morning": 9, "midday": 5, "evening": 4, "night": 2 }
```

## Behaviour

- Current month, today is day N: compare with days 1..N of the previous month, capped at that month's length.
- Past month: compare with the whole previous month.
- `from` and `to` are inclusive. `difference` = this month's `total` - previous `total`.
- Time of day, in +07:00:

| Key | Range |
|---|---|
| `morning` | 05:00-10:59 |
| `midday` | 11:00-15:59 |
| `evening` | 16:00-20:59 |
| `night` | 21:00-04:59 |

## Acceptance criteria

- [x] On 2026-12-08 the previous period is 2026-11-01 to 2026-11-08.
- [x] On 2027-03-31 the previous period ends on 2027-02-28.
- [x] January compares with December of the previous year.
- [x] A past month compares with the full previous month.
- [x] Boundaries 04:59, 05:00, 10:59, 11:00, 15:59, 16:00, 20:59, 21:00 fall in the correct ranges.
- [x] The four time-of-day counts add up to `total`.
