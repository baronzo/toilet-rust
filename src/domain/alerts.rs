//! Alert rules (T07). Pure functions: "now" is a parameter. Messages are observations,
//! not a diagnosis.

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;

use super::calendar::{local_date, start_of_day};
use super::entry::{Entry, Symptom};

const NO_STOOL_AFTER_DAYS: i64 = 3;
const LOOSE_STOOL_THRESHOLD: usize = 3;
const BLOOD_LOOKBACK_DAYS: i64 = 6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Alert {
    pub code: &'static str,
    pub message: &'static str,
}

/// Start of the window `evaluate` needs entries from: today and the 6 days before (+07:00).
pub fn recent_window_start(now: DateTime<Utc>) -> DateTime<Utc> {
    start_of_day(local_date(now) - Duration::days(BLOOD_LOOKBACK_DAYS))
}

/// `latest_stool_at` is the newest stool entry of any month; `recent` holds the entries from
/// [`recent_window_start`] up to now.
pub fn evaluate(
    now: DateTime<Utc>,
    latest_stool_at: Option<DateTime<Utc>>,
    recent: &[Entry],
) -> Vec<Alert> {
    let today = local_date(now);
    let mut alerts = Vec::new();

    if let Some(latest) = latest_stool_at {
        if (today - local_date(latest)).num_days() > NO_STOOL_AFTER_DAYS {
            alerts.push(Alert {
                code: "no_stool",
                message: "No stool has been recorded for more than 3 days.",
            });
        }
    }

    let loose_today = recent
        .iter()
        .filter(|entry| local_date(entry.data.occurred_at) == today)
        .filter(|entry| matches!(entry.data.bristol, Some(6 | 7)))
        .count();
    if loose_today >= LOOSE_STOOL_THRESHOLD {
        alerts.push(Alert {
            code: "loose_stool",
            message: "Loose stool was recorded 3 or more times today.",
        });
    }

    let window_start = today - Duration::days(BLOOD_LOOKBACK_DAYS);
    let has_recent_blood = recent.iter().any(|entry| {
        let date = local_date(entry.data.occurred_at);
        entry.data.symptoms.contains(&Symptom::Blood) && date >= window_start && date <= today
    });
    if has_recent_blood {
        alerts.push(Alert {
            code: "blood",
            message: "Blood was recorded. Please consider seeing a doctor.",
        });
    }

    alerts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entry::{EntryData, EntryKind};
    use chrono::{FixedOffset, TimeZone};

    fn local(day: u32, hour: u32) -> DateTime<Utc> {
        FixedOffset::east_opt(7 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 12, day, hour, 0, 0)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn now() -> DateTime<Utc> {
        local(20, 12)
    }

    fn entry(occurred_at: DateTime<Utc>, bristol: Option<u8>, symptoms: Vec<Symptom>) -> Entry {
        Entry {
            id: 1,
            data: EntryData {
                occurred_at,
                kind: if bristol.is_some() || !symptoms.contains(&Symptom::Blood) {
                    EntryKind::Stool
                } else {
                    EntryKind::Urine
                },
                bristol,
                symptoms,
                note: String::new(),
            },
            created_at: occurred_at,
            updated_at: occurred_at,
        }
    }

    fn codes(alerts: &[Alert]) -> Vec<&'static str> {
        alerts.iter().map(|alert| alert.code).collect()
    }

    #[test]
    fn no_stool_threshold_is_more_than_three_days() {
        assert!(evaluate(now(), Some(local(17, 23)), &[]).is_empty());
        assert_eq!(
            codes(&evaluate(now(), Some(local(16, 23)), &[])),
            ["no_stool"]
        );
    }

    #[test]
    fn no_stool_compares_calendar_dates_not_hours() {
        // 3 days and 23 hours earlier by the clock, but 4 calendar days ago.
        let latest = local(16, 0);
        assert_eq!(
            codes(&evaluate(local(20, 0), Some(latest), &[])),
            ["no_stool"]
        );
    }

    #[test]
    fn empty_database_has_no_alerts() {
        assert!(evaluate(now(), None, &[]).is_empty());
    }

    #[test]
    fn loose_stool_needs_three_entries_today() {
        let loose = |day, hour| entry(local(day, hour), Some(6), vec![]);
        let two = [loose(20, 1), loose(20, 2)];
        assert!(evaluate(now(), Some(local(20, 2)), &two).is_empty());
        let three = [
            loose(20, 1),
            loose(20, 2),
            entry(local(20, 3), Some(7), vec![]),
        ];
        assert_eq!(
            codes(&evaluate(now(), Some(local(20, 3)), &three)),
            ["loose_stool"]
        );
    }

    #[test]
    fn loose_stool_ignores_yesterday_and_other_bristol_types() {
        let entries = [
            entry(local(19, 23), Some(6), vec![]),
            entry(local(19, 22), Some(6), vec![]),
            entry(local(20, 1), Some(6), vec![]),
            entry(local(20, 2), Some(5), vec![]),
            entry(local(20, 3), None, vec![]),
        ];
        assert!(evaluate(now(), Some(local(20, 3)), &entries).is_empty());
    }

    #[test]
    fn blood_window_is_today_and_six_days_before() {
        let blood = |day| vec![entry(local(day, 8), None, vec![Symptom::Blood])];
        assert_eq!(
            codes(&evaluate(now(), Some(local(20, 8)), &blood(14))),
            ["blood"]
        );
        assert!(evaluate(now(), Some(local(20, 8)), &blood(13)).is_empty());
        assert_eq!(
            codes(&evaluate(now(), Some(local(20, 8)), &blood(20))),
            ["blood"]
        );
    }

    #[test]
    fn window_start_matches_the_blood_rule() {
        assert_eq!(recent_window_start(now()), local(14, 0));
    }

    #[test]
    fn every_alert_can_be_returned_together() {
        let entries = [
            entry(local(20, 1), Some(6), vec![Symptom::Blood]),
            entry(local(20, 2), Some(6), vec![]),
            entry(local(20, 3), Some(7), vec![]),
        ];
        let alerts = evaluate(now(), Some(local(10, 8)), &entries);
        assert_eq!(codes(&alerts), ["no_stool", "loose_stool", "blood"]);
    }
}
