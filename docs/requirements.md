# Toilet Tracker - Requirements

- Version: 0.1 (draft, pending confirmation)
- Date: 2026-12-08

## Goal

A single-user, mobile-friendly web app to log bowel and urination events and review a monthly summary.

## 1. Logging

| Field | Details | Required |
|---|---|---|
| Date and time | Defaults to now, can be backdated | Yes |
| Type | Stool / Urine (one per entry; log two entries if both happen) | Yes |
| Stool form | Bristol Stool Scale 1-7, shown only for stool entries | No |
| Symptoms | Normal, Abdominal pain, Straining, Blood present (multi-select) | No |
| Note | Free text | No |

- Quick log: one tap on "Stool" or "Urine" saves an entry; details can be added later.
- View history, edit entries, and delete entries.

## 2. Monthly dashboard (month is selectable)

- Total count, split by stool and urine, and average per day.
- Calendar showing the count for each day.
- Comparison with the previous month (the current month is compared over the same day range).
- Most frequent time of day: morning 05:00-10:59, midday 11:00-15:59, evening 16:00-20:59, night 21:00-04:59.

## 3. Alerts (proposed)

Shown as banners inside the web page. No push notifications.

- No stool entry for more than 3 days.
- 3 or more entries with Bristol 6-7 in a single day.
- An entry with blood present (recommend seeing a doctor).

Alert messages are basic observations, not a medical diagnosis.

## 4. Proposed technology

- Backend: Rust + Axum
- Database: SQLite (single file, easy to back up)
- Frontend: server-rendered HTML, responsive, UI text in Thai

## 5. Assumptions and constraints

- Days and months are counted in Thai time (UTC+7).
- There is no login, so the app is intended only for the home Wi-Fi network of the machine running it. Anyone on that network can open it.
- Access from outside the home would require password protection and hosting.

## 6. Phases

1. **Phase 1:** logging, history, edit/delete, monthly totals.
2. **Phase 2:** calendar, previous-month comparison, time-of-day analysis, alerts.

## 7. Open questions

These are not yet defined:

- Is data export or automatic backup needed?
