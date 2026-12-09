//! Monthly totals, daily counts, previous-period comparison and time of day (T04-T06).
//! Pure functions: no SQL, no HTTP, and "now" is a parameter.

use chrono::{DateTime, Datelike, Duration, NaiveDate, Timelike, Utc};
use serde::Serialize;

use super::calendar::{local_date, offset, Month};
use super::entry::{Entry, EntryKind};

#[derive(Debug, PartialEq, Serialize)]
pub struct Summary {
    pub month: String,
    pub total: u32,
    pub stool: u32,
    pub urine: u32,
    pub average_per_day: f64,
    pub daily: Vec<DailyCount>,
    pub previous_period: PreviousPeriod,
    pub time_of_day: TimeOfDay,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct DailyCount {
    pub date: String,
    pub stool: u32,
    pub urine: u32,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct PreviousPeriod {
    pub from: String,
    pub to: String,
    pub total: u32,
    pub difference: i64,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct TimeOfDay {
    pub morning: u32,
    pub midday: u32,
    pub evening: u32,
    pub night: u32,
}

/// Inclusive dates of the period that `month` is compared with.
/// Current month: days 1..N of the previous month (N = today, capped at its length).
/// Past month: the whole previous month.
pub fn previous_period_dates(month: Month, now: DateTime<Utc>) -> (NaiveDate, NaiveDate) {
    let previous = month.previous();
    let last_day = if month == Month::containing(now) {
        local_date(now).day().min(previous.days())
    } else {
        previous.days()
    };
    let from = previous.first_day();
    (from, from + Duration::days(i64::from(last_day) - 1))
}

/// `entries` are the entries of `month`; `previous_entries` are the entries of the period
/// returned by [`previous_period_dates`]. `month` must not be after the current month.
pub fn summarize(
    month: Month,
    now: DateTime<Utc>,
    entries: &[Entry],
    previous_entries: &[Entry],
) -> Summary {
    let mut daily: Vec<DailyCount> = (0..month.days())
        .map(|offset_days| DailyCount {
            date: (month.first_day() + Duration::days(i64::from(offset_days))).to_string(),
            stool: 0,
            urine: 0,
        })
        .collect();
    let mut time_of_day = TimeOfDay::default();
    let (mut stool, mut urine) = (0, 0);

    for entry in entries {
        let local = entry.data.occurred_at.with_timezone(&offset());
        let Some(day) = daily.get_mut(local.day0() as usize) else {
            continue;
        };
        match entry.data.kind {
            EntryKind::Stool => {
                stool += 1;
                day.stool += 1;
            }
            EntryKind::Urine => {
                urine += 1;
                day.urine += 1;
            }
        }
        match local.hour() {
            5..=10 => time_of_day.morning += 1,
            11..=15 => time_of_day.midday += 1,
            16..=20 => time_of_day.evening += 1,
            _ => time_of_day.night += 1,
        }
    }

    let total = stool + urine;
    let divisor = if month == Month::containing(now) {
        local_date(now).day()
    } else {
        month.days()
    };
    let (from, to) = previous_period_dates(month, now);
    let previous_total = previous_entries.len() as u32;

    Summary {
        month: month.label(),
        total,
        stool,
        urine,
        average_per_day: round_to_two_decimals(f64::from(total) / f64::from(divisor)),
        daily,
        previous_period: PreviousPeriod {
            from: from.to_string(),
            to: to.to_string(),
            total: previous_total,
            difference: i64::from(total) - i64::from(previous_total),
        },
        time_of_day,
    }
}

fn round_to_two_decimals(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entry::EntryData;
    use chrono::{FixedOffset, TimeZone};

    /// A local (+07:00) time on the given date.
    fn local(
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> DateTime<Utc> {
        FixedOffset::east_opt(7 * 3600)
            .unwrap()
            .with_ymd_and_hms(year, month, day, hour, minute, second)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn entry(kind: EntryKind, occurred_at: DateTime<Utc>) -> Entry {
        Entry {
            id: 1,
            data: EntryData {
                occurred_at,
                kind,
                bristol: None,
                symptoms: vec![],
                note: String::new(),
            },
            created_at: occurred_at,
            updated_at: occurred_at,
        }
    }

    fn december() -> Month {
        Month {
            year: 2026,
            month: 12,
        }
    }

    fn summarize_december(now: DateTime<Utc>, entries: &[Entry], previous: &[Entry]) -> Summary {
        summarize(december(), now, entries, previous)
    }

    #[test]
    fn counts_both_kinds() {
        let now = local(2026, 12, 8, 12, 0, 0);
        let entries = [
            entry(EntryKind::Stool, local(2026, 12, 1, 8, 0, 0)),
            entry(EntryKind::Urine, local(2026, 12, 1, 9, 0, 0)),
            entry(EntryKind::Urine, local(2026, 12, 2, 9, 0, 0)),
        ];
        let summary = summarize_december(now, &entries, &[]);
        assert_eq!((summary.total, summary.stool, summary.urine), (3, 1, 2));
        assert_eq!(summary.month, "2026-12");
    }

    #[test]
    fn empty_month_is_all_zeros() {
        let summary = summarize_december(local(2026, 12, 8, 12, 0, 0), &[], &[]);
        assert_eq!((summary.total, summary.stool, summary.urine), (0, 0, 0));
        assert_eq!(summary.average_per_day, 0.0);
        assert_eq!(summary.time_of_day, TimeOfDay::default());
    }

    #[test]
    fn average_divides_by_elapsed_days_and_rounds() {
        let entries: Vec<Entry> = (0..5)
            .map(|_| entry(EntryKind::Stool, local(2026, 12, 1, 8, 0, 0)))
            .collect();
        // 5 entries over 3 elapsed days = 1.666...
        let summary = summarize_december(local(2026, 12, 3, 12, 0, 0), &entries, &[]);
        assert_eq!(summary.average_per_day, 1.67);
    }

    #[test]
    fn on_the_first_the_divisor_is_one() {
        let entries = [entry(EntryKind::Stool, local(2026, 12, 1, 0, 0, 0))];
        let summary = summarize_december(local(2026, 12, 1, 0, 30, 0), &entries, &[]);
        assert_eq!(summary.average_per_day, 1.0);
    }

    #[test]
    fn past_month_divides_by_its_length() {
        let entries: Vec<Entry> = (0..31)
            .map(|_| entry(EntryKind::Urine, local(2026, 12, 5, 8, 0, 0)))
            .collect();
        let summary = summarize_december(local(2027, 2, 10, 12, 0, 0), &entries, &[]);
        assert_eq!(summary.average_per_day, 1.0);
    }

    #[test]
    fn february_length_follows_leap_years() {
        let now = local(2028, 3, 15, 12, 0, 0);
        let leap = summarize(
            Month {
                year: 2028,
                month: 2,
            },
            now,
            &[],
            &[],
        );
        assert_eq!(leap.daily.len(), 29);
        let common = summarize(
            Month {
                year: 2026,
                month: 2,
            },
            local(2026, 3, 15, 12, 0, 0),
            &[],
            &[],
        );
        assert_eq!(common.daily.len(), 28);
    }

    #[test]
    fn daily_covers_every_day_with_zeros_and_ascending_dates() {
        let now = local(2026, 12, 8, 12, 0, 0);
        let entries = [entry(EntryKind::Stool, local(2026, 12, 3, 8, 0, 0))];
        let summary = summarize_december(now, &entries, &[]);
        assert_eq!(summary.daily.len(), 31);
        assert_eq!(summary.daily[0].date, "2026-12-01");
        assert_eq!(summary.daily[30].date, "2026-12-31");
        assert_eq!(summary.daily[2].stool, 1);
        assert_eq!(summary.daily[0].stool + summary.daily[0].urine, 0);
        // days after today are present too
        assert_eq!(summary.daily[20].urine, 0);
    }

    #[test]
    fn entry_after_local_midnight_counts_on_the_local_day() {
        // 00:30 +07:00 on the 2nd is still the 1st in UTC.
        let entries = [entry(EntryKind::Stool, local(2026, 12, 2, 0, 30, 0))];
        let summary = summarize_december(local(2026, 12, 8, 12, 0, 0), &entries, &[]);
        assert_eq!(summary.daily[1].stool, 1);
        assert_eq!(summary.daily[0].stool, 0);
    }

    #[test]
    fn daily_sums_equal_monthly_totals() {
        let entries = [
            entry(EntryKind::Stool, local(2026, 12, 1, 0, 0, 0)),
            entry(EntryKind::Stool, local(2026, 12, 31, 23, 59, 59)),
            entry(EntryKind::Urine, local(2026, 12, 15, 12, 0, 0)),
        ];
        let summary = summarize(december(), local(2027, 1, 5, 0, 0, 0), &entries, &[]);
        let stool: u32 = summary.daily.iter().map(|day| day.stool).sum();
        let urine: u32 = summary.daily.iter().map(|day| day.urine).sum();
        assert_eq!((stool, urine), (summary.stool, summary.urine));
        assert_eq!((stool, urine), (2, 1));
    }

    fn dates(month: Month, now: DateTime<Utc>) -> (String, String) {
        let (from, to) = previous_period_dates(month, now);
        (from.to_string(), to.to_string())
    }

    #[test]
    fn previous_period_for_the_current_month_is_the_same_days() {
        let now = local(2026, 12, 8, 12, 0, 0);
        assert_eq!(
            dates(december(), now),
            ("2026-11-01".to_string(), "2026-11-08".to_string())
        );
    }

    #[test]
    fn previous_period_is_capped_at_the_previous_month_length() {
        let now = local(2027, 3, 31, 12, 0, 0);
        let march = Month {
            year: 2027,
            month: 3,
        };
        assert_eq!(
            dates(march, now),
            ("2027-02-01".to_string(), "2027-02-28".to_string())
        );
    }

    #[test]
    fn january_compares_with_december_of_the_previous_year() {
        let now = local(2027, 1, 10, 12, 0, 0);
        let january = Month {
            year: 2027,
            month: 1,
        };
        assert_eq!(
            dates(january, now),
            ("2026-12-01".to_string(), "2026-12-10".to_string())
        );
    }

    #[test]
    fn past_month_compares_with_the_full_previous_month() {
        let now = local(2027, 2, 10, 12, 0, 0);
        assert_eq!(
            dates(december(), now),
            ("2026-11-01".to_string(), "2026-11-30".to_string())
        );
    }

    #[test]
    fn difference_is_this_total_minus_previous_total() {
        let now = local(2026, 12, 8, 12, 0, 0);
        let this_month = [
            entry(EntryKind::Stool, local(2026, 12, 1, 8, 0, 0)),
            entry(EntryKind::Urine, local(2026, 12, 2, 8, 0, 0)),
            entry(EntryKind::Urine, local(2026, 12, 3, 8, 0, 0)),
        ];
        let last_month = [entry(EntryKind::Stool, local(2026, 11, 1, 8, 0, 0))];
        let summary = summarize_december(now, &this_month, &last_month);
        assert_eq!(summary.previous_period.total, 1);
        assert_eq!(summary.previous_period.difference, 2);
        let fewer = summarize_december(now, &last_month, &this_month);
        assert_eq!(fewer.previous_period.difference, -2);
    }

    #[test]
    fn time_of_day_boundaries() {
        let now = local(2026, 12, 20, 12, 0, 0);
        let cases = [
            ((4, 59), "night"),
            ((5, 0), "morning"),
            ((10, 59), "morning"),
            ((11, 0), "midday"),
            ((15, 59), "midday"),
            ((16, 0), "evening"),
            ((20, 59), "evening"),
            ((21, 0), "night"),
            ((0, 0), "night"),
        ];
        for ((hour, minute), expected) in cases {
            let entries = [entry(EntryKind::Stool, local(2026, 12, 5, hour, minute, 0))];
            let time_of_day = summarize_december(now, &entries, &[]).time_of_day;
            let actual = [
                ("morning", time_of_day.morning),
                ("midday", time_of_day.midday),
                ("evening", time_of_day.evening),
                ("night", time_of_day.night),
            ];
            for (key, count) in actual {
                assert_eq!(count, u32::from(key == expected), "{hour}:{minute} {key}");
            }
        }
    }

    #[test]
    fn time_of_day_counts_add_up_to_the_total() {
        let entries: Vec<Entry> = [0, 6, 12, 18, 22]
            .into_iter()
            .map(|hour| entry(EntryKind::Urine, local(2026, 12, 5, hour, 0, 0)))
            .collect();
        let summary = summarize_december(local(2026, 12, 20, 12, 0, 0), &entries, &[]);
        let parts = &summary.time_of_day;
        assert_eq!(
            parts.morning + parts.midday + parts.evening + parts.night,
            summary.total
        );
    }
}
