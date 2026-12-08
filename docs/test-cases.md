# Toilet Tracker - QA Test Cases

- Source: [design.md](design.md) v0.2 only
- Date: 2026-12-08

## Conventions

- **Type:** C = core, E = edge. **Priority:** P1 = must pass to release, P2 = should pass, P3 = nice to have.
- **Phase** follows design.md section 5.
- **Now** is `2026-12-08T10:00:00+07:00` unless a case says otherwise. Time-dependent cases need a
  controllable clock (domain tests pass "now" as a parameter).
- Each case starts with an empty database unless data is listed.
- All paths are under `/api/v1`.
- `Qn` marks an expected result that design.md does not fully define. See [Open questions](#open-questions).
  Confirm it before reporting a failure as a bug.

## 1. Create entry - `POST /entries` (phase 1)

| ID | Type | Pri | Case | Input | Expected |
|---|---|---|---|---|---|
| CR-01 | C | P1 | Quick log stool | `{"kind":"stool"}` | 201; `id` set; `occurred_at` = now in +07:00; no bristol, no symptoms, `note` = `""` (Q1) |
| CR-02 | C | P1 | Quick log urine | `{"kind":"urine"}` | 201; `kind` = `urine` |
| CR-03 | C | P1 | Full stool entry | All fields: past time, bristol 4, `["pain","straining"]`, note | 201; values echoed; `created_at`, `updated_at` present |
| CR-04 | C | P1 | Created entry is persisted | CR-03, then `GET /entries/{id}` | 200; same data |
| CR-05 | E | P1 | Bristol lower and upper bound | stool, bristol 1; stool, bristol 7 | 201 for both |
| CR-06 | E | P1 | Bristol out of range | bristol 0, 8, -1 | 422 `validation_failed`; nothing stored |
| CR-07 | E | P2 | Bristol wrong type | `"4"`, `4.5`, `999999999999` | 422; nothing stored |
| CR-08 | C | P1 | Bristol on urine | `{"kind":"urine","bristol":4}` | 422 `validation_failed` |
| CR-09 | E | P3 | Bristol null on urine | `{"kind":"urine","bristol":null}` | 201 (Q2) |
| CR-10 | C | P1 | Missing kind | `{}` | 422 |
| CR-11 | E | P1 | Invalid kind | `"poop"`, `"Stool"`, `""`, `null`, `1` | 422 for each |
| CR-12 | C | P1 | Each symptom alone | `["normal"]`, `["pain"]`, `["straining"]`, `["blood"]` | 201; returned unchanged |
| CR-13 | C | P1 | All non-normal symptoms | `["pain","straining","blood"]` | 201 |
| CR-14 | C | P1 | `normal` combined | `["normal","pain"]`, `["normal","straining"]`, `["blood","normal"]` | 422 for each |
| CR-15 | E | P2 | Unknown symptom | `["fever"]`, `["pain","fever"]` | 422; nothing stored |
| CR-16 | E | P3 | Duplicate symptom | `["pain","pain"]` | 201 with one `pain`, or 422 (Q3) |
| CR-17 | E | P2 | Empty or wrong-typed symptoms | `[]`; `"pain"` | `[]` gives 201; string gives 422 |
| CR-18 | E | P2 | Symptoms on urine | urine with `["pain","blood"]` | 201 |
| CR-19 | E | P1 | Note at limit | 500 ASCII characters | 201; stored in full |
| CR-20 | E | P1 | Note over limit | 501 characters | 422; nothing stored |
| CR-21 | E | P1 | Multi-byte note at limit | 500 Thai characters; 500 emoji | 201; not truncated; counted as characters, not bytes (Q4) |
| CR-22 | E | P2 | Note with special content | quotes, newlines, `'; DROP TABLE entries;--`, `<script>` | 201; returned byte for byte; table intact |
| CR-23 | E | P2 | Note null | `"note": null` | 201 with `""`, or 422 (Q2) |
| CR-24 | C | P1 | Future time | `2026-12-09T07:00:00+07:00` | 422 |
| CR-25 | E | P1 | Future boundary | now; now + 1 second | now gives 201; +1s gives 422 (Q5) |
| CR-26 | E | P1 | Offset affects future check | `2026-12-08T04:00:00Z` (= 11:00 +07:00); `2026-12-08T02:00:00Z` (= 09:00) | first 422; second 201 |
| CR-27 | E | P1 | Other offset is converted | `2026-12-07T20:00:00Z` | 201; returned as `2026-12-08T03:00:00+07:00` |
| CR-28 | E | P2 | Not RFC 3339 | `2026-12-08`, `2026-12-08T07:30:00` (no offset), `08/12/2026`, `""`, unix number | 422 for each |
| CR-29 | E | P2 | Impossible date or time | `2026-02-30T...`, `2027-02-29T...`, hour `25` | 422 |
| CR-30 | E | P2 | Fractional seconds | `2026-12-08T07:30:00.999+07:00` | 201; stored to whole seconds |
| CR-31 | E | P3 | Very old date | `1969-12-31T00:00:00+07:00` | Handled without 500 (Q6) |
| CR-32 | E | P2 | Server-owned or unknown fields | `"id": 999`, `"created_at": ...`, `"foo": 1` | Ignored or 422; client never controls `id` (Q7) |

## 2. List entries - `GET /entries` (phase 1)

| ID | Type | Pri | Case | Input / data | Expected |
|---|---|---|---|---|---|
| LS-01 | C | P1 | List a month, newest first | 3 December entries created out of time order | 200; ordered by `occurred_at` descending, not by creation |
| LS-02 | C | P1 | Default month | No `month`; data in November and December | Only December entries |
| LS-03 | C | P1 | Other months excluded | `month=2026-11` | Only November entries |
| LS-04 | C | P2 | Empty month | Month with no data | 200; empty list, not 404 |
| LS-05 | E | P1 | Month start boundary in +07:00 | Entries at `2026-11-30T23:59:59+07:00` and `2026-12-01T00:00:00+07:00` | `2026-12` has only the second; `2026-11` only the first |
| LS-06 | E | P1 | UTC date differs from local date | `2026-11-30T17:00:00Z` | Listed in `2026-12` |
| LS-07 | E | P1 | Year boundary | `2025-12-31T23:59:59+07:00`, `2026-01-01T00:00:00+07:00` | Each only in its own month |
| LS-08 | E | P2 | Leap day | `2028-02-29T23:59:59+07:00`, now in 2028-03 | In `2028-02`, not `2028-03` |
| LS-09 | E | P1 | Invalid month | `2026-13`, `2026-00`, `2026-1`, `26-12`, `2026-12-01`, `abc`, empty | 400 for each |
| LS-10 | E | P3 | Future month | `month=2027-01` | 200, empty list (Q8) |
| LS-11 | E | P3 | Same `occurred_at` | Two entries with identical time | Both listed; order stable between calls (Q9) |
| LS-12 | E | P3 | Large month | 2,000 entries in one month | All returned; no error (Q10) |

## 3. Get, update, delete - `/entries/{id}` (phase 1)

| ID | Type | Pri | Case | Input / data | Expected |
|---|---|---|---|---|---|
| ID-01 | C | P1 | Get existing | Valid id | 200; times in +07:00 |
| ID-02 | C | P1 | Get unknown id | `/entries/99999` | 404 with error body |
| ID-03 | E | P2 | Odd ids | `0`, `-1`, `abc`, `1.5`, value above i64 max | 4xx, never 500 (Q11) |
| ID-04 | C | P1 | Replace entry | PUT with all fields changed | 200; new values; `GET` agrees |
| ID-05 | C | P1 | PUT replaces, not merges | Entry has bristol, symptoms, note; PUT only `occurred_at` + `kind` | bristol, symptoms, note are cleared |
| ID-06 | C | P1 | PUT without `occurred_at` | `{"kind":"stool"}` | 422; entry unchanged |
| ID-07 | C | P1 | PUT runs the same validation | Repeat CR-06, 08, 14, 20, 24 as PUT | 422; entry unchanged |
| ID-08 | E | P1 | Change stool to urine | PUT `kind:urine` without bristol; then with bristol | first 200 and bristol cleared; second 422 |
| ID-09 | E | P2 | Timestamps on update | Advance clock, PUT | `created_at` unchanged; `updated_at` newer (Q12) |
| ID-10 | E | P1 | Move entry to another month | PUT December entry to a November time | Gone from December list and summary; present in November |
| ID-11 | C | P1 | PUT unknown id | Valid body, id 99999 | 404; no entry created |
| ID-12 | C | P1 | Delete | Existing id | 204, empty body; then GET gives 404 |
| ID-13 | C | P1 | Delete unknown or repeated | id 99999; same id twice | 404 |
| ID-14 | E | P2 | Delete affects only one entry | Delete 1 of 3 | Other 2 unchanged; summary total = 2 |
| ID-15 | E | P3 | Id not reused | Delete newest, create another | New id is greater than the deleted id |

## 4. Summary totals - `GET /summary` (phase 1)

| ID | Type | Pri | Case | Input / data | Expected |
|---|---|---|---|---|---|
| SM-01 | C | P1 | Current month totals | 8 stool, 12 urine in Dec 1-8 | `month` = `2026-12`; total 20, stool 8, urine 12, average 2.5 |
| SM-02 | C | P1 | Past month average | 15 entries, `month=2026-11` | average 0.5 (15 / 30) |
| SM-03 | C | P1 | Empty month | No data | 200; all counts and average are 0 |
| SM-04 | E | P1 | First day of month | Now `2026-12-01T00:00:00+07:00`, 1 entry at that time | average 1.0 |
| SM-05 | E | P1 | "Today" follows +07:00 | Now `2026-12-07T18:00:00Z` (Dec 8 01:00 local), 16 entries in Dec | average 2.0 (divide by 8) |
| SM-06 | E | P1 | Days in past month | `2026-04` (30), `2026-01` (31), `2026-02` (28), `2028-02` (29, now in 2028-03) | Divisor matches each length |
| SM-07 | E | P2 | Non-terminating average | 10 entries, Now `2026-12-03` | about 3.333; rounding per Q13 |
| SM-08 | E | P1 | Month boundaries | Data from LS-05 and LS-07 | Counts match the list endpoint for each month |
| SM-09 | E | P1 | Future month | `month=2027-01` | 200 with zeros; no 500, `NaN`, or `null` from divide by zero (Q8) |
| SM-10 | C | P1 | Invalid month | Same values as LS-09 | 400 |

## 5. Daily counts (phase 2)

| ID | Type | Pri | Case | Input / data | Expected |
|---|---|---|---|---|---|
| DY-01 | C | P1 | Counts per day | Mixed kinds on several days | Each day's `stool` / `urine` correct |
| DY-02 | C | P1 | Every day listed | Current month with 1 entry | 31 items for `2026-12`, ascending, including zeros and days after today |
| DY-03 | E | P2 | Month lengths | `2026-11`, `2026-02`, `2028-02` | 30, 28, 29 items |
| DY-04 | E | P1 | Midnight split | `2026-12-01T23:59:59+07:00` and `2026-12-02T00:00:00+07:00` | Counted on Dec 1 and Dec 2 |
| DY-05 | E | P1 | Consistency | Any data set | Sum of `daily` = `stool` and `urine` totals |

## 6. Comparison with previous month (phase 2)

| ID | Type | Pri | Case | Now / month | Expected `previous_period` |
|---|---|---|---|---|---|
| CP-01 | C | P1 | Current month, same day span | Now Dec 8; 20 in Dec 1-8, 18 in Nov 1-8, 5 in Nov 9-30 | `from` 11-01, `to` 11-08, total 18, difference 2 |
| CP-02 | C | P1 | Past month vs whole previous | `month=2026-11` | `from` 10-01, `to` 10-31 |
| CP-03 | C | P2 | Difference sign | Fewer than previous; equal | negative; 0 |
| CP-04 | E | P1 | Cap at shorter month | Now `2026-12-31` | `from` 11-01, `to` 11-30 |
| CP-05 | E | P1 | Cap at February | Now `2027-03-31`; now `2028-03-31` | `to` 02-28; `to` 02-29 |
| CP-06 | E | P1 | Previous month in previous year | Now `2027-01-05` | `from` 2026-12-01, `to` 2026-12-05 |
| CP-07 | E | P2 | First day of month | Now Dec 1 | `from` = `to` = 11-01 |
| CP-08 | E | P2 | Past short month vs longer one | `month=2027-02`, now in 2027-03 | Whole January, 01-01 to 01-31 |
| CP-09 | E | P1 | Edge of the compared range | Now Dec 8; entries `11-08T23:59:59` and `11-09T00:00:00` | Only the first counted |
| CP-10 | E | P2 | No previous data | Previous month empty | total 0; difference = current total |

## 7. Time of day (phase 2)

design.md refers to the ranges in the requirements and does not list them (Q14), so boundary
values cannot be written from this source.

| ID | Type | Pri | Case | Input / data | Expected |
|---|---|---|---|---|---|
| TD-01 | C | P1 | One entry well inside each bucket | 07:00, 12:00, 18:00, 02:00 (+07:00) | morning, midday, evening, night = 1 each (Q14) |
| TD-02 | C | P1 | Buckets add up | Any data set | morning + midday + evening + night = `total` |
| TD-03 | E | P1 | Bucket uses local time | `2026-12-01T00:00:00Z` (07:00 local) | Counted as morning |
| TD-04 | E | P1 | Bucket boundaries | Last second and first second at every edge | Blocked until Q14 is answered |
| TD-05 | E | P2 | Empty month | No data | All four keys present with 0 |

## 8. Alerts - `GET /alerts` (phase 2)

| ID | Type | Pri | Case | Data (today = Dec 8) | Expected |
|---|---|---|---|---|---|
| AL-01 | C | P1 | Empty database | none | 200 `{"alerts":[]}` |
| AL-02 | C | P1 | `no_stool` fires | Latest stool Dec 4 (4 days) | `no_stool` present |
| AL-03 | E | P1 | `no_stool` threshold | Latest stool Dec 5 (3 days) | not present |
| AL-04 | E | P1 | Uses dates, not 72 hours | Latest stool `12-05T00:00:00`, then `12-04T23:59:59` | first: no alert; second: alert |
| AL-05 | E | P1 | Only urine entries | Many urine, never stool | no `no_stool` |
| AL-06 | E | P1 | Urine does not reset | Stool Dec 1, urine today | `no_stool` present |
| AL-07 | E | P2 | Backdated stool clears it | AL-02, then add stool Dec 7 | `no_stool` gone |
| AL-08 | C | P1 | `loose_stool` fires | 3 stools today with bristol 6, 7, 6 | present |
| AL-09 | E | P1 | Below threshold | 2 loose today; plus bristol 5 and no-bristol stools | not present |
| AL-10 | E | P2 | Above threshold | 5 loose today | present exactly once |
| AL-11 | E | P1 | Today only | 2 loose today, 1 at `12-07T23:59:59` | not present |
| AL-12 | E | P2 | Midnight start of today | 3 loose including one at `12-08T00:00:00` | present |
| AL-13 | C | P1 | `blood` fires | 1 entry today with `blood` | present with English message |
| AL-14 | E | P2 | Blood on urine | urine with `blood` | `blood` present |
| AL-15 | E | P1 | Inside the window | Blood on Dec 2 (6 days ago) | present |
| AL-16 | E | P1 | Window edge | Blood on Dec 1 (7 days ago) | per Q15 |
| AL-17 | E | P1 | Outside the window | Blood on Nov 30 (8 days ago) | not present |
| AL-18 | E | P2 | Window crosses a month | Now Dec 2; blood on Nov 28 | present |
| AL-19 | C | P1 | `loose_stool` with `blood` | 3 loose stools today, one with `blood` | both present; `no_stool` absent (all three can never fire together) |
| AL-20 | C | P2 | `no_stool` with `blood` | Latest stool Dec 4, with `blood` | `no_stool` and `blood` |
| AL-21 | E | P1 | Alerts follow data changes | Delete or edit the entry that caused an alert | alert disappears on next call |

## 9. Errors and protocol

| ID | Type | Pri | Case | Input | Expected |
|---|---|---|---|---|---|
| ER-01 | C | P1 | Malformed JSON | `{"kind":` ; empty body | 400 |
| ER-02 | C | P1 | Wrong content type | `text/plain`; form encoded; no header (POST and PUT) | 415; nothing stored |
| ER-03 | E | P3 | Content type with charset | `application/json; charset=utf-8` | 201 |
| ER-04 | E | P2 | Valid JSON, wrong shape | `[]`, `"stool"`, `123` | 422 |
| ER-05 | C | P1 | Error body shape | Trigger 400, 404, 415, 422 | All return `{"error":{"code","message"}}`, including framework rejections |
| ER-06 | C | P1 | Internal error hides detail | Make the database unavailable or corrupt | 500; generic message; no SQL or file path; detail in log |
| ER-07 | E | P2 | Oversized body | 10 MB JSON | Rejected with 4xx; server stays up (Q16) |
| ER-08 | E | P3 | Unknown route or method | `GET /nope`; `PATCH /entries/1` | 404; 405 (Q17) |

## 10. Security and operations

| ID | Type | Pri | Case | Steps | Expected |
|---|---|---|---|---|---|
| OP-01 | C | P1 | Default bind | Start with no env vars | Listens on `0.0.0.0:3000` |
| OP-02 | C | P2 | Overrides | Set `BIND_ADDR`, `DATABASE_PATH` | Both honored |
| OP-03 | E | P2 | Bad config | Invalid address; port in use; unwritable path | Startup fails with a clear message |
| OP-04 | C | P1 | Migrations on first start | Start with no database file | File and schema created |
| OP-05 | C | P1 | Restart keeps data | Create, stop, start | Data intact; migrations do not fail on second run |
| OP-06 | C | P2 | Backup and restore | Stop, copy file, start from the copy | Same data |
| OP-07 | C | P1 | CORS disabled | Send `Origin` header; send `OPTIONS` preflight | No `Access-Control-Allow-Origin` |
| OP-08 | E | P2 | Database constraints | Insert directly: bad `kind`, bristol 8, bristol on urine | `CHECK` rejects each |
| OP-09 | E | P2 | Concurrent writes | 50 parallel POSTs | All 201; unique ids; no `database is locked` errors |
| OP-10 | C | P2 | LAN access | Allow port in Windows Firewall, call from another device | Reachable |

## Suggested smoke set

CR-01, CR-03, CR-08, CR-14, CR-24, LS-01, ID-04, ID-12, SM-01, ER-01, OP-05.
Phase 2 adds DY-02, CP-01, AL-02, AL-08, AL-13.

## Open questions

| # | Question |
|---|---|
| Q1 | In responses, are empty `bristol` and `symptoms` omitted, `null`, or `[]`? |
| Q2 | Is an explicit `null` on an optional field the same as omitting it? |
| Q3 | Are duplicate symptoms de-duplicated or rejected? |
| Q4 | Does "500 characters" mean Unicode code points or user-visible characters? |
| Q5 | Is there any tolerance for client clocks running ahead of the server? |
| Q6 | Is there an earliest allowed `occurred_at`? |
| Q7 | Are unknown or server-owned fields ignored or rejected? |
| Q8 | Is a future `month` valid? What are `average_per_day` and `previous_period` for it? |
| Q9 | What is the tie-break order for equal `occurred_at`? |
| Q10 | Is the month list ever paginated? |
| Q11 | Is a non-numeric id 400 or 404? The error table covers only unknown ids. |
| Q12 | Confirm `created_at` is preserved on PUT. |
| Q13 | Is `average_per_day` rounded? To how many decimals? |
| Q14 | What are the time-of-day ranges? design.md does not state them. |
| Q15 | Does "last 7 days" include the date 7 days ago, or only today and the 6 days before? |
| Q16 | Is there a request body size limit, and which status does it return? |
| Q17 | Should unknown routes and methods use the standard error body? |
