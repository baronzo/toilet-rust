# Toilet Tracker - Tasks

Source: [design.md](../design.md) v0.2. Where this folder and `requirements.md` differ on UI, the design wins: this project is backend only.

## Index

| ID | Task | Phase | Depends on | Status |
|---|---|---|---|---|
| T01 | [Project setup](T01-project-setup.md) | 1 | - | Todo |
| T02 | [Data layer and validation](T02-data-and-validation.md) | 1 | T01 | Todo |
| T03 | [Entry API](T03-entry-api.md) | 1 | T02 | Todo |
| T04 | [Monthly totals](T04-summary-totals.md) | 1 | T02 | Todo |
| T05 | [Daily counts](T05-daily-counts.md) | 2 | T04 | Todo |
| T06 | [Comparison and time of day](T06-comparison-and-time-of-day.md) | 2 | T04 | Todo |
| T07 | [Alerts API](T07-alerts-api.md) | 2 | T02, T03 | Todo |

## Definition of done (every task)

- All acceptance criteria are covered by automated tests, unless a criterion says it is checked manually.
- These commands pass:
  - `cargo fmt --check`
  - `cargo clippy -- -D warnings`
  - `cargo test`
- The status in the index above is updated.

## Pending confirmation

The product owner has not yet confirmed these. Raise any change before building the affected task.

From design.md section 10:

| Decision | Task |
|---|---|
| Future date-times are rejected | T02 |
| Notes are limited to 500 characters | T02 |
| `normal` is exclusive of other symptoms | T02 |
| Bristol on a urine entry is rejected | T02 |
| API messages are in English | T01 |
| Loose stool alert looks at today; blood alert covers 7 days | T07 |

Added while writing these tasks, because the design does not cover them:

| Decision | Task |
|---|---|
| Error codes other than `validation_failed` | T01 |
| List response shape and tie ordering | T03 |
| A future `month` in the summary returns 400 | T04 |
| `average_per_day` is rounded to 2 decimals | T04 |

Still open in requirements: data export and automatic backup. Not part of any task.
