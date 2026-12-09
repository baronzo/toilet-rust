# Toilet Tracker - QA Report (first test run)

- Test cases: [test-cases.md](test-cases.md) (design.md v0.2)
- Build under test: commit `bb5d330` + clean working tree, `cargo build` (debug) `target/debug/toilet-tracker.exe`
- Run: 2026-12-09T19:23:04.033409+07:00 to 2026-12-09T19:24:42.709781+07:00 (machine clock, +07:00)
- Evidence: [qa-evidence.json](qa-evidence.json) holds every request sent and response received (status + body) per case, plus each check with its observed value.

## 1. Result summary

128 cases in test-cases.md; all 128 have a result.

| Result | Count | Meaning |
|---|---|---|
| PASS | 123 | every check met the expected result |
| FAIL | 3 | at least one check did not meet the expected result |
| OBSERVED | 1 | expected result is an open question (Qn); behavior recorded, no verdict |
| BLOCKED | 1 | could not be run in this environment |

14 cases were run in an adapted form (see section 4): CR-26, SM-01, SM-07, CP-01, CP-08, CP-09, AL-02, AL-03, AL-04, AL-07, AL-15, AL-16, AL-17, AL-20.

## 2. Defects found (FAIL)

### D1 - CR-11 (P1): `kind` of `null` or a number returns 400, expected 422

| Request body | Status | Response |
|---|---|---|
| `{"kind": "poop"}` | 422 | `{"error":{"code":"validation_failed","message":"Failed to deserialize the JSON body into the target type: kind: unknown variant `…` |
| `{"kind": "Stool"}` | 422 | `{"error":{"code":"validation_failed","message":"Failed to deserialize the JSON body into the target type: kind: unknown variant `…` |
| `{"kind": ""}` | 422 | `{"error":{"code":"validation_failed","message":"Failed to deserialize the JSON body into the target type: kind: unknown variant `…` |
| `{"kind": null}` | 400 | `{"error":{"code":"bad_request","message":"request body is not valid JSON"}}` |
| `{"kind": 1}` | 400 | `{"error":{"code":"bad_request","message":"request body is not valid JSON"}}` |

`"poop"`, `"Stool"` and `""` return 422 `validation_failed` as expected. `null` and `1` return 400 `bad_request` with the message "request body is not valid JSON", which is wrong: the JSON is valid, and design.md section 5 says 400 is for malformed JSON only. The same 400 shows up in the ER-05 probe `{"kind":1}`. Likely cause (not verified in code): serde_json reports a non-string enum value as a syntax error, and `JsonRejection::JsonSyntaxError` is mapped to `BadRequest` in [api/mod.rs](../src/api/mod.rs).

### D2 - ER-05 (P1): 405 response has no error body

- `PATCH /api/v1/entries/1` -> status 405, body `''`, no `Content-Type` header.
- ER-05 requires every error, "including framework rejections", to be `{"error":{"code","message"}}`. All 8 other probes (400 malformed JSON, 400 invalid month, 400 non-numeric id, 404 unknown id, 404 unknown route, 415, 422 rule violation, and `{"kind":1}` which returned 400, see D1) have the correct shape.
- ER-08 / Q17 asks whether unknown methods should use the standard body. Confirm Q17; ER-05 as written says yes.

### D3 - SM-09 (P1): future month on `/summary` returns 400, expected 200 with zeros

- `GET /api/v1/summary?month=2027-01` -> 400 `{"error":{"code":"bad_request","message":"month must not be in the future"}}`
- `GET /api/v1/entries?month=2027-01` -> 200 `{"entries":[]}` (LS-10, passed)
- This case is tagged Q8 (is a future month valid?). Confirm Q8 before treating as a bug. Either way the two endpoints disagree on the same input: `/entries?month=2027-01` is 200 with an empty list, `/summary?month=2027-01` is 400. The 400 is a deliberate rule in [api/summary.rs](../src/api/summary.rs) and is not stated in design.md.

## 3. Not fully verified

| ID | Pri | Status | Why |
|---|---|---|---|
| OP-10 | P2 | BLOCKED | needs a second device on the LAN and a Windows Firewall rule; not possible from this session |

Second pass: the first pass could not set "now" (binary used `Utc::now` only), so 8 cases and the 2028/2027 sub-cases of SM-06, DY-03, CP-08 were BLOCKED/PARTIAL. After approval I added an env var `NOW_OVERRIDE` (RFC 3339) to [main.rs](../src/main.rs) that freezes the clock, rebuilt, and ran those cases once with the original "now" values from test-cases.md. All passed; their evidence is in qa-evidence.json (notes mention the second pass). Only OP-10 remains unrun.

## 4. Deviations from test-cases.md

- **Product change during QA.** `NOW_OVERRIDE` was added to main.rs (uncommitted) between the two passes. Pass 1 results (all cases except those listed in section 3) ran on the build without it; pass 2 ran on the build with it. The code change was not re-verified by re-running pass 1.
- **Clock (pass 1).** test-cases.md assumes now = 2026-12-08T10:00+07:00. The binary uses the machine clock, which was 2026-12-09 about 19:20 +07:00 during the run. Cases marked ADAPTED use the same scenario shifted to the real date; expected values were recomputed (for example SM-01: 20 entries / 9 elapsed days, not 20 / 8). Original expectations that depend on a fixed date were not changed otherwise.
- **Database per case.** Each case ran against a fresh server process with an empty SQLite file (the "empty database" convention). "Stop" in OP-05 / OP-06 is process termination, not a graceful shutdown.
- **Time-of-day ranges (TD-01, TD-04).** The test cases say the ranges are not in design.md (Q14). I took them from [requirements.md](requirements.md) line 28 (morning 05:00-10:59, midday 11:00-15:59, evening 16:00-20:59, night 21:00-04:59) and ran TD-04 with it. That is a source outside the one named in test-cases.md.
- **ER-06.** The database was made unusable while the server ran by dropping table `entries` through a second SQLite connection. The server returned the 500 and wrote the cause to stderr.
- **OP-01** ran the binary from an empty scratch directory with `BIND_ADDR` / `DATABASE_PATH` unset, so the default file `toilet-tracker.db` was created there, not in the project.
- **Single run.** Every case was executed once. Two exceptions, both harness bugs in my script (a missing import) that aborted the case before any request reached the product: **OP-09** and **OP-03** were executed a second time after the fix, and the result above is from that first real execution. Before the run, a plumbing self-test started a server and sent one `GET /summary` to an empty database; it was not part of any case.
- **Timing-sensitive cases.** CR-25 (+1 second) uses the real clock, so it can pass or fail by about one request latency; it returned 422 as expected in this run.

## 5. Answers observed for open questions

These are what the build does today. They are not verdicts, because test-cases.md leaves them open.

| Q | Observed behavior | Evidence |
|---|---|---|
| Q1 | Empty `bristol` is `null`; empty `symptoms` is `[]` | CR-01 |
| Q2 | `null` note is stored as `""` (201); `bristol: null` on urine is accepted (201) | CR-23, CR-09 |
| Q3 | Duplicate symptoms are de-duplicated (`["pain"]`) | CR-16 |
| Q4 | Limit counts Unicode code points: 500 emoji accepted, 501 rejected | CR-21 |
| Q5 | No tolerance seen: now+1s rejected (one sample, real clock) | CR-25 |
| Q6 | 1969-12-31 is accepted (201) and returned unchanged | CR-31 |
| Q7 | Unknown fields and client-sent `id` / `created_at` are ignored (201, server values used) | CR-32 |
| Q8 | `/entries` future month: 200 empty. `/summary` future month: 400 | LS-10, SM-09 |
| Q9 | Equal `occurred_at`: higher id first, stable over 3 calls | LS-11 |
| Q10 | No pagination; 2,000 entries returned in one response | LS-12 |
| Q11 | `0` and `-1` -> 404; `abc`, `1.5`, above-i64 -> 400 | ID-03 |
| Q12 | `created_at` preserved on PUT, `updated_at` advances | ID-09 |
| Q13 | Average is rounded to 2 decimals (10/9 returned `1.11`); one sample only | SM-07 |
| Q14 | Answered by requirements.md line 28, see section 4 | TD-04 |
| Q15 | Blood entry 7 days 7 hours before now (Dec 2 12:00) did **not** raise `blood`; one 6 days 7 hours before (AL-15) did. One sample cannot tell a date-based window from a 168-hour window | AL-16, AL-15 |
| Q16 | 10 MB body -> 400 `bad_request` "length limit exceeded" (not 413); server stayed up | ER-07 |
| Q17 | Unknown route: 404 with standard body. Unknown method: 405 with empty body | ER-08 |

## 6. Full results

Evidence column is a short excerpt; the full requests and responses are in qa-evidence.json.

| ID | Pri | Case | Result | Evidence |
|---|---|---|---|---|
| CR-01 | P1 | Quick log stool | PASS | 7 checks ok; e.g. note is empty string — note='' \| Q1 observed: bristol=None, symptoms=[] |
| CR-02 | P1 | Quick log urine | PASS | 2 checks ok; e.g. status 201 — got 201 |
| CR-03 | P1 | Full stool entry | PASS | 6 checks ok; e.g. symptoms echoed — ["pain", "straining"] |
| CR-04 | P1 | Created entry is persisted | PASS | 3 checks ok; e.g. GET 200 — got 200 |
| CR-05 | P1 | Bristol lower and upper bound | PASS | 2 checks ok; e.g. bristol 7 -> 201 — got 201 |
| CR-06 | P1 | Bristol out of range | PASS | 4 checks ok; e.g. nothing stored — db rows=0 |
| CR-07 | P2 | Bristol wrong type | PASS | 4 checks ok; e.g. nothing stored — db rows=0 |
| CR-08 | P1 | Bristol on urine | PASS | 1 checks ok; e.g. urine + bristol 4 -> 422 validation_failed — got 422 {"error":{"code":"validation_failed","message":"bristol is only allowed for stool"}} |
| CR-09 | P3 | Bristol null on urine | PASS | 1 checks ok; e.g. urine + bristol null -> 201 (Q2) — got 201 {"id":1,"occurred_at":"2026-12-09T19:23:09+07:00","kind":"urine","bristol":null,"symptoms":[],"note":"","created_at":"2026-12-09T19:23:09+07 |
| CR-10 | P1 | Missing kind | PASS | 1 checks ok; e.g. {} -> 422 — got 422 {"error":{"code":"validation_failed","message":"Failed to deserialize the JSON body into the target type: missing field `kind` at line 1 col |
| CR-11 | P1 | Invalid kind | FAIL | kind None -> 422 — got 400 {"error":{"code":"bad_request","message":"request body is not valid JSON"}}; kind 1 -> 422 — got 400 {"error":{"code":"bad_request","message":"request body is not valid JSON"}} |
| CR-12 | P1 | Each symptom alone | PASS | 4 checks ok; e.g. [blood] -> 201 unchanged — got 201 ['blood'] |
| CR-13 | P1 | All non-normal symptoms | PASS | 1 checks ok; e.g. -> 201 — got 201 {"id":1,"occurred_at":"2026-12-09T19:23:11+07:00","kind":"stool","bristol":null,"symptoms":["pain","straining","blood"],"note":"","created_a |
| CR-14 | P1 | `normal` combined | PASS | 3 checks ok; e.g. symptoms ['blood', 'normal'] -> 422 validation_failed — got 422 {"error":{"code":"validation_failed","message":"normal cannot be combined with other symptoms"}} |
| CR-15 | P2 | Unknown symptom | PASS | 3 checks ok; e.g. nothing stored — db rows=0 |
| CR-16 | P3 | Duplicate symptom | PASS | 1 checks ok; e.g. 201 with a single 'pain', or 422 (Q3) — got 201, symptoms=['pain'] |
| CR-17 | P2 | Empty or wrong-typed symptoms | PASS | 2 checks ok; e.g. 'pain' string -> 422 — got 422 {"error":{"code":"validation_failed","message":"Failed to deserialize the JSON body into the target type: symptoms: invalid type: string \"p |
| CR-18 | P2 | Symptoms on urine | PASS | 1 checks ok; e.g. urine with pain+blood -> 201 — got 201 {"id":1,"occurred_at":"2026-12-09T19:23:14+07:00","kind":"urine","bristol":null,"symptoms":["pain","blood"],"note":"","created_at":"2026-12- |
| CR-19 | P1 | Note at limit | PASS | 2 checks ok; e.g. stored in full — len=500 |
| CR-20 | P1 | Note over limit | PASS | 2 checks ok; e.g. nothing stored — db rows=0 |
| CR-21 | P1 | Multi-byte note at limit | PASS | 6 checks ok; e.g. 501 emoji chars -> 422 (counted as characters) — got 422 \| Q4 observed: limit counted in Unicode code points (emoji x500 accepted, x501 rejected) |
| CR-22 | P2 | Note with special content | PASS | 7 checks ok; e.g. table intact, all rows present — db rows=3 |
| CR-23 | P2 | Note null | PASS | 1 checks ok; e.g. 201 with '' or 422 (Q2) — got 201 note='' |
| CR-24 | P1 | Future time | PASS | 1 checks ok; e.g. tomorrow 07:00 -> 422 — got 422 {"error":{"code":"validation_failed","message":"occurred_at must not be in the future"}} |
| CR-25 | P1 | Future boundary | PASS | 2 checks ok; e.g. now + 1s -> 422 (Q5) — sent 2026-12-09T19:23:19+07:00 got 422 |
| CR-26 | P1 | Offset affects future check | PASS (adapted) | 2 checks ok; e.g. 2026-12-09T11:23:19Z (now-1h) -> 201 — got 201 \| ADAPTED: times are now+1h / now-1h written in UTC (original is relative to a fixed now) |
| CR-27 | P1 | Other offset is converted | PASS | 2 checks ok; e.g. returned as +07:00 — 2026-12-08T03:00:00+07:00 |
| CR-28 | P2 | Not RFC 3339 | PASS | 5 checks ok; e.g. occurred_at 1796000000 -> 422 — got 422 {"error":{"code":"validation_failed","message":"Failed to deserialize the JSON body into the target type: occurred_at: i |
| CR-29 | P2 | Impossible date or time | PASS | 3 checks ok; e.g. 2026-12-08T25:00:00+07:00 -> 422 — got 422 {"error":{"code":"validation_failed","message":"Failed to deserialize the JSON body into the target type: occurred_at: i |
| CR-30 | P2 | Fractional seconds | PASS | 2 checks ok; e.g. stored to whole seconds — 2026-12-08T07:30:00+07:00 |
| CR-31 | P3 | Very old date | PASS | 1 checks ok; e.g. handled without 500 (Q6) — got 201 {"id":1,"occurred_at":"1969-12-31T00:00:00+07:00","kind":"stool","bristol":null,"symptoms":[],"note":"","created_at":"2026-12-09T19:23:22+07:00","updated_at":"2026-12-09T19:23:22+07:00"} \| Q6 observed: status 201, occurred_at=1969-12-31T00:00:00+07:00 |
| CR-32 | P2 | Server-owned or unknown fields | PASS | 3 checks ok; e.g. unknown field ignored or 422 — got 201 \| Q7 observed: id->201, created_at->201, foo->201 |
| LS-01 | P1 | List a month, newest first | PASS | 2 checks ok; e.g. ordered by occurred_at descending — got ['2026-12-07T10:00:00+07:00', '2026-12-05T10:00:00+07:00', '2026-12-03T10:00:00+07:00'] |
| LS-02 | P1 | Default month | PASS | 1 checks ok; e.g. only December entries with no month param — got ['2026-12-05T10:00:00+07:00'] |
| LS-03 | P1 | Other months excluded | PASS | 1 checks ok; e.g. only November entries — got ['2026-11-20T10:00:00+07:00'] |
| LS-04 | P2 | Empty month | PASS | 1 checks ok; e.g. 200 with empty list — got 200 {"entries":[]} |
| LS-05 | P1 | Month start boundary in +07:00 | PASS | 2 checks ok; e.g. 2026-11 has only 11-30T23:59:59 — got ['2026-11-30T23:59:59+07:00'] |
| LS-06 | P1 | UTC date differs from local date | PASS | 1 checks ok; e.g. listed in 2026-12 only — dec=1 nov=0 occurred_at=2026-12-01T00:00:00+07:00 |
| LS-07 | P1 | Year boundary | PASS | 2 checks ok; e.g. 2026-01 only the second — got ['2026-01-01T00:00:00+07:00'] |
| LS-08 | P2 | Leap day | PASS | 1 checks ok; e.g. leap day entry in 2028-02, not in 2028-03 — feb=['2028-02-29T23:59:59+07:00'] mar=[] |
| LS-09 | P1 | Invalid month | PASS | 7 checks ok; e.g. month='' -> 400 — got 400 {"error":{"code":"bad_request","message":"month must be in the format YYYY-MM"}} |
| LS-10 | P3 | Future month | PASS | 1 checks ok; e.g. 200 with empty list (Q8) — got 200 {"entries":[]} |
| LS-11 | P3 | Same `occurred_at` | PASS | 2 checks ok; e.g. order stable between calls — orders=[[2, 1], [2, 1], [2, 1]] \| Q9 observed tie-break order: [2, 1] (created ids [1, 2]) |
| LS-12 | P3 | Large month | PASS | 1 checks ok; e.g. all 2000 returned, 200 — got 200 len=2000 in 0.02s, body=378906 bytes \| Q10 observed: no pagination, single response |
| ID-01 | P1 | Get existing | PASS | 2 checks ok; e.g. all times in +07:00 — {"occurred_at": "2026-12-09T07:30:00+07:00", "created_at": "2026-12-09T19:23:41+07:00", "updated_at": "2026-12-09T19:23:41+07:00"} |
| ID-02 | P1 | Get unknown id | PASS | 1 checks ok; e.g. 404 with error body — got 404 {"error":{"code":"not_found","message":"entry 99999 not found"}} |
| ID-03 | P2 | Odd ids | PASS | 5 checks ok; e.g. /entries/9223372036854775808 -> 4xx — got 400 {"error":{"code":"bad_request","message":"id must be a whole number"}} \| Q11 observed: 0->404, -1->404, abc->400, 1.5->400, 9223372036854775808->400 |
| ID-04 | P1 | Replace entry | PASS | 3 checks ok; e.g. new values returned — {"id":1,"occurred_at":"2026-12-08T09:15:00+07:00","kind":"stool","bristol":6,"symptoms":["blood"],"note":"changed","created_at":"2026-12-09T19:23:43+07:00","updated_at":"2026-12-09T19:23:43+07:00"} |
| ID-05 | P1 | PUT replaces, not merges | PASS | 3 checks ok; e.g. bristol, symptoms, note cleared — {"id":1,"occurred_at":"2026-12-09T07:30:00+07:00","kind":"stool","bristol":null,"symptoms":[],"note":"","created_at":"2026-12-09T19:23:44+07:00","updated_at":"2026-12-09T19:23:44+07:00"} |
| ID-06 | P1 | PUT without `occurred_at` | PASS | 2 checks ok; e.g. PUT without occurred_at -> 422 — got 422 {"error":{"code":"validation_failed","message":"occurred_at is required"}} |
| ID-07 | P1 | PUT runs the same validation | PASS | 10 checks ok; e.g. PUT future time -> 422 validation_failed — got 422 {"error":{"code":"validation_failed","message":"occurred_at must not be in the future"}} |
| ID-08 | P1 | Change stool to urine | PASS | 2 checks ok; e.g. urine with bristol -> 422 — got 422 |
| ID-09 | P2 | Timestamps on update | PASS | 3 checks ok; e.g. updated_at newer — 2026-12-09T19:23:46+07:00 -> 2026-12-09T19:23:48+07:00 \| clock advanced by real sleep 2.2s |
| ID-10 | P1 | Move entry to another month | PASS | 4 checks ok; e.g. gone from December list, present in November — dec=0 nov=1 |
| ID-11 | P1 | PUT unknown id | PASS | 2 checks ok; e.g. no entry created — db rows=0 |
| ID-12 | P1 | Delete | PASS | 2 checks ok; e.g. 204 with empty body — got 204 body=b'' |
| ID-13 | P1 | Delete unknown or repeated | PASS | 3 checks ok; e.g. second delete -> 404 — got 404 |
| ID-14 | P2 | Delete affects only one entry | PASS | 3 checks ok; e.g. summary total = 2 — total=2 |
| ID-15 | P3 | Id not reused | PASS | 1 checks ok; e.g. new id greater than deleted id — deleted=2 new=3 |
| SM-01 | P1 | Current month totals | PASS (adapted) | 3 checks ok; e.g. average_per_day = 20/9 — 2.22 \| ADAPTED: real today is Dec 9, so 20 entries / 9 elapsed days = 2.2222 (original expects 2.5 for Dec 8) |
| SM-02 | P1 | Past month average | PASS | 1 checks ok; e.g. total 15, average 0.5 (15/30) — total=15 avg=0.5 |
| SM-03 | P1 | Empty month | PASS | 1 checks ok; e.g. 200, all counts and average are 0 — got 200 {"month":"2026-12","total":0,"stool":0,"urine":0,"average_per_day":0.0,"daily":[{"date":"2026-12-01","stool":0,"urine":0},{"date":"2026-12-02","stool":0,"urine":0},{"date":"2026-12-03","stool":0,"urin |
| SM-04 | P1 | First day of month | PASS | 1 checks ok; e.g. average 1.0 on first day — total=1 avg=1.0 |
| SM-05 | P1 | "Today" follows +07:00 | PASS | 1 checks ok; e.g. 16 entries / 8 elapsed days = 2.0 (today is Dec 8 local) — month=2026-12 total=16 avg=2.0 |
| SM-06 | P1 | Days in past month | PASS | 4 checks ok; e.g. 2028-02: 29 entries / 29 days = 1.0 — total=29 avg=1.0 |
| SM-07 | P2 | Non-terminating average | PASS (adapted) | 1 checks ok; e.g. average approximately total/elapsed days — 1.11 \| ADAPTED: original now=Dec 3 (10/3=3.333); real today Dec 9, so 10/9=1.1111. Q13 observed average_per_day=1.11 |
| SM-08 | P1 | Month boundaries | PASS | 4 checks ok; e.g. 2026-12: summary total == list count == 1 — summary=1 list=1 |
| SM-09 | P1 | Future month | FAIL | 200 with zeros (Q8) — got 400 {"error":{"code":"bad_request","message":"month must not be in the future"}} |
| SM-10 | P1 | Invalid month | PASS | 7 checks ok; e.g. month='' -> 400 — got 400 |
| DY-01 | P1 | Counts per day | PASS | 3 checks ok; e.g. Dec 5: stool 1, urine 2 — {"date": "2026-12-05", "stool": 1, "urine": 2} |
| DY-02 | P1 | Every day listed | PASS | 3 checks ok; e.g. ascending, 12-01 .. 12-31 (includes days after today) — first=['2026-12-01'] last=['2026-12-31'] |
| DY-03 | P2 | Month lengths | PASS | 3 checks ok; e.g. 2028-02: 29 items — len=29 |
| DY-04 | P1 | Midnight split | PASS | 2 checks ok; e.g. Dec 2 has the 00:00:00 entry — {"date": "2026-12-02", "stool": 1, "urine": 0} |
| DY-05 | P1 | Consistency | PASS | 1 checks ok; e.g. sum of daily = stool and urine totals — daily stool=4 urine=3; totals stool=4 urine=3 |
| CP-01 | P1 | Current month, same day span | PASS (adapted) | 2 checks ok; e.g. total 18, difference 2 — {"from": "2026-11-01", "to": "2026-11-09", "total": 18, "difference": 2} \| ADAPTED: real today is Dec 9; Nov 1-9 holds 18 entries, Nov 10-30 holds 5 (original uses Dec 8) |
| CP-02 | P1 | Past month vs whole previous | PASS | 1 checks ok; e.g. from 10-01 to 10-31 — {"from": "2026-10-01", "to": "2026-10-31", "total": 1, "difference": 0} |
| CP-03 | P2 | Difference sign | PASS | 2 checks ok; e.g. equal -> 0 (3 vs 3) — {"from": "2026-11-01", "to": "2026-11-09", "total": 3, "difference": 0} |
| CP-04 | P1 | Cap at shorter month | PASS | 1 checks ok; e.g. now=2026-12-31T10:00:00+07:00: from 2026-11-01 to 2026-11-30 — {"from": "2026-11-01", "to": "2026-11-30", "total": 0, "difference": 0} |
| CP-05 | P1 | Cap at February | PASS | 2 checks ok; e.g. now=2028-03-31T10:00:00+07:00: from 2028-02-01 to 2028-02-29 — {"from": "2028-02-01", "to": "2028-02-29", "total": 0, "difference": 0} |
| CP-06 | P1 | Previous month in previous year | PASS | 1 checks ok; e.g. now=2027-01-05T10:00:00+07:00: from 2026-12-01 to 2026-12-05 — {"from": "2026-12-01", "to": "2026-12-05", "total": 0, "difference": 0} |
| CP-07 | P2 | First day of month | PASS | 1 checks ok; e.g. now=2026-12-01T10:00:00+07:00: from 2026-11-01 to 2026-11-01 — {"from": "2026-11-01", "to": "2026-11-01", "total": 0, "difference": 0} |
| CP-08 | P2 | Past short month vs longer one | PASS (adapted) | 3 checks ok; e.g. month=2027-02, now 2027-03: whole January — {"from": "2027-01-01", "to": "2027-01-31", "total": 0, "difference": 0} \| ADAPTED: original month=2027-02 with now in 2027-03 is not reproducible; ran past-month analogues on the real clock |
| CP-09 | P1 | Edge of the compared range | PASS (adapted) | 1 checks ok; e.g. only 11-09T23:59:59 counted (total 1) — {"from": "2026-11-01", "to": "2026-11-09", "total": 1, "difference": 0} \| ADAPTED: edge moved to Nov 9/10 because real today is Dec 9 |
| CP-10 | P2 | No previous data | PASS | 1 checks ok; e.g. total 0, difference = current total (3) — {"from": "2026-11-01", "to": "2026-11-09", "total": 0, "difference": 3} |
| TD-01 | P1 | One entry well inside each bucket | PASS | 1 checks ok; e.g. 1 each — {"morning": 1, "midday": 1, "evening": 1, "night": 1} \| ranges taken from requirements.md line 28 (morning 05:00-10:59, midday 11:00-15:59, evening 16:00-20:59, night 21:00-04:59) |
| TD-02 | P1 | Buckets add up | PASS | 1 checks ok; e.g. buckets add up to total (13) — {'morning': 3, 'midday': 3, 'evening': 3, 'night': 4} total=13 |
| TD-03 | P1 | Bucket uses local time | PASS | 1 checks ok; e.g. 00:00Z (07:00 local) -> morning — {"morning": 1, "midday": 0, "evening": 0, "night": 0} |
| TD-04 | P1 | Bucket boundaries | PASS | 10 checks ok; e.g. 00:00:00 -> night — {"morning": 0, "midday": 0, "evening": 0, "night": 1} \| source of ranges: requirements.md line 28 (Q14 is answered there, not in design.md) |
| TD-05 | P2 | Empty month | PASS | 2 checks ok; e.g. month=None: all four keys present with 0 — {"morning": 0, "midday": 0, "evening": 0, "night": 0} |
| AL-01 | P1 | Empty database | PASS | 1 checks ok; e.g. empty database -> 200 {"alerts":[]} — got 200 {"alerts":[]} |
| AL-02 | P1 | `no_stool` fires | PASS (adapted) | 1 checks ok \| ADAPTED: dates shifted by +1 day (real today is Dec 9, original today is Dec 8) |
| AL-03 | P1 | `no_stool` threshold | PASS (adapted) | 1 checks ok \| ADAPTED: dates shifted by +1 day (real today is Dec 9, original today is Dec 8) |
| AL-04 | P1 | Uses dates, not 72 hours | PASS (adapted) | 2 checks ok \| ADAPTED: dates shifted by +1 day (real today is Dec 9, original today is Dec 8) |
| AL-05 | P1 | Only urine entries | PASS | 1 checks ok |
| AL-06 | P1 | Urine does not reset | PASS | 1 checks ok |
| AL-07 | P2 | Backdated stool clears it | PASS (adapted) | 2 checks ok \| ADAPTED: dates shifted by +1 day (real today is Dec 9, original today is Dec 8) |
| AL-08 | P1 | `loose_stool` fires | PASS | 1 checks ok |
| AL-09 | P1 | Below threshold | PASS | 1 checks ok |
| AL-10 | P2 | Above threshold | PASS | 1 checks ok; e.g. 5 loose today -> present exactly once — codes=['loose_stool'] |
| AL-11 | P1 | Today only | PASS | 1 checks ok |
| AL-12 | P2 | Midnight start of today | PASS | 1 checks ok |
| AL-13 | P1 | `blood` fires | PASS | 2 checks ok; e.g. English (ASCII) message — 'Blood was recorded. Please consider seeing a doctor.' |
| AL-14 | P2 | Blood on urine | PASS | 1 checks ok |
| AL-15 | P1 | Inside the window | PASS (adapted) | 1 checks ok \| ADAPTED: dates shifted by +1 day (real today is Dec 9, original today is Dec 8) |
| AL-16 | P1 | Window edge | OBSERVED (adapted) | 0 checks ok \| ADAPTED: dates shifted by +1 day (real today is Dec 9, original today is Dec 8) \| Q15 observed: blood exactly 7 days ago (Dec 2 12:00) -> alerts ['no_stool'] |
| AL-17 | P1 | Outside the window | PASS (adapted) | 1 checks ok \| ADAPTED: dates shifted by +1 day (real today is Dec 9, original today is Dec 8) |
| AL-18 | P2 | Window crosses a month | PASS | 1 checks ok |
| AL-19 | P1 | `loose_stool` with `blood` | PASS | 1 checks ok; e.g. loose_stool + blood present; no_stool absent — codes=['loose_stool', 'blood'] |
| AL-20 | P2 | `no_stool` with `blood` | PASS (adapted) | 1 checks ok; e.g. no_stool and blood both present — codes=['no_stool', 'blood'] \| ADAPTED: dates shifted by +1 day (real today is Dec 9, original today is Dec 8) |
| AL-21 | P1 | Alerts follow data changes | PASS | 4 checks ok |
| ER-01 | P1 | Malformed JSON | PASS | 2 checks ok; e.g. empty body -> 400 — got 400 {"error":{"code":"bad_request","message":"request body is not valid JSON"}} |
| ER-02 | P1 | Wrong content type | PASS | 8 checks ok; e.g. nothing stored — rows 1 -> 1 |
| ER-03 | P3 | Content type with charset | PASS | 1 checks ok; e.g. charset content type -> 201 — got 201 |
| ER-04 | P2 | Valid JSON, wrong shape | PASS | 3 checks ok; e.g. 123 -> 422 — got 422 {"error":{"code":"validation_failed","message":"Failed to deserialize the JSON body into the target type: invalid type: |
| ER-05 | P1 | Error body shape | FAIL | 405 method not allowed: body is {error:{code,message}} (status 405) — content-type=None body='' |
| ER-06 | P1 | Internal error hides detail | PASS | 4 checks ok; e.g. detail written to server log (stderr) — stderr: 'internal error: no such table: entries' \| database made unusable by dropping table 'entries' while the server runs |
| ER-07 | P2 | Oversized body | PASS | 2 checks ok; e.g. server stays up (GET /entries -> 200) — got 200 \| Q16 observed: 10 MB body -> 400 |
| ER-08 | P3 | Unknown route or method | PASS | 2 checks ok; e.g. PATCH /entries/1 -> 405 — got 405 body='' allow=GET,HEAD,PUT,DELETE \| Q17 observed: 405 body is '' |
| OP-01 | P1 | Default bind | PASS | 5 checks ok; e.g. API reachable on port 3000 — got 200 |
| OP-02 | P2 | Overrides | PASS | 3 checks ok; e.g. stdout banner shows overrides — listening on 127.0.0.1:41119 (database: C:\Users\udoms\AppData\Local\Temp\claude\e37b5cd7d1040f5b\c73e1e89-6ee8-4ae8-b5f8-d47f656cd7a9\scratchpad\run\op02-custom.db) |
| OP-03 | P2 | Bad config | PASS | 3 checks ok; e.g. unwritable path: exits non-zero, message names the path — exit=1 stderr="error: cannot use database at 'C:\\Users\\udoms\\AppData\\Local\\Temp\\claude\\e37b5cd7d1040f5b\\c73e1e89-6ee8-4ae8-b5f8-d47f656cd7a9\\scratchpad\\run\\no-such-dir\\x.db': unable to open database file: C:\\Users\\udoms\\AppData\\Local\\Te… |
| OP-04 | P1 | Migrations on first start | PASS | 5 checks ok; e.g. index on occurred_at exists — [["table", "entries"], ["index", "idx_entries_occurred_at"]] |
| OP-05 | P1 | Restart keeps data | PASS | 2 checks ok; e.g. second start: no migration/startup error — (stderr empty) \| 'stop' = terminate the process (Windows TerminateProcess), not a graceful shutdown |
| OP-06 | P2 | Backup and restore | PASS | 1 checks ok; e.g. same data from the copied file — {"id":1,"occurred_at":"2026-12-09T07:30:00+07:00","kind":"stool","bristol":4,"symptoms":["pain","straining"],"note":"full entry note","created_at":"2026-12-09T1 \| sidecar files present after stop: none |
| OP-07 | P1 | CORS disabled | PASS | 2 checks ok; e.g. OPTIONS preflight: no Access-Control-Allow-Origin — status=405 headers=['allow', 'content-length', 'date'] |
| OP-08 | P2 | Database constraints | PASS | 4 checks ok; e.g. bristol 4 on urine rejected by CHECK — CHECK constraint failed: bristol IS NULL OR (bristol BETWEEN 1 AND 7 AND kind = 'stool') |
| OP-09 | P2 | Concurrent writes | PASS | 4 checks ok; e.g. 50 rows in database — rows=50 \| first attempt aborted by a harness bug (missing import); this is the first real execution against the product |
| OP-10 | P2 | LAN access | BLOCKED | needs a second device on the LAN and a Windows Firewall rule; not possible from this session |
