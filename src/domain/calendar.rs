//! Date helpers. All calendar rules use the fixed +07:00 offset (Thailand has no daylight saving).

use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, TimeZone, Utc};

use crate::error::AppError;

const OFFSET_SECONDS: i32 = 7 * 3600;

pub fn offset() -> FixedOffset {
    FixedOffset::east_opt(OFFSET_SECONDS).expect("+07:00 is a valid offset")
}

pub fn local_date(instant: DateTime<Utc>) -> NaiveDate {
    instant.with_timezone(&offset()).date_naive()
}

/// 00:00 +07:00 of `date`, as a UTC instant.
pub fn start_of_day(date: NaiveDate) -> DateTime<Utc> {
    offset()
        .from_local_datetime(&date.and_hms_opt(0, 0, 0).expect("midnight exists"))
        .single()
        .expect("a fixed offset has no ambiguous local times")
        .with_timezone(&Utc)
}

/// A calendar month. Field order makes the derived ordering chronological.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Month {
    pub year: i32,
    pub month: u32,
}

impl Month {
    pub fn containing(instant: DateTime<Utc>) -> Self {
        let date = local_date(instant);
        Month {
            year: date.year(),
            month: date.month(),
        }
    }

    /// Strict `YYYY-MM`.
    pub fn parse(text: &str) -> Result<Self, AppError> {
        let invalid = || AppError::BadRequest("month must be in the format YYYY-MM".to_string());
        let bytes = text.as_bytes();
        if bytes.len() != 7 || bytes[4] != b'-' {
            return Err(invalid());
        }
        if !bytes[..4].iter().chain(&bytes[5..]).all(u8::is_ascii_digit) {
            return Err(invalid());
        }
        let year: i32 = text[..4].parse().map_err(|_| invalid())?;
        let month: u32 = text[5..].parse().map_err(|_| invalid())?;
        if !(1..=12).contains(&month) {
            return Err(invalid());
        }
        Ok(Month { year, month })
    }

    /// The requested month, or the current one when `raw` is `None`.
    /// A month after the current one is rejected.
    pub fn resolve(raw: Option<&str>, now: DateTime<Utc>) -> Result<Self, AppError> {
        let current = Self::containing(now);
        let month = match raw {
            Some(text) => Self::parse(text)?,
            None => current,
        };
        if month > current {
            return Err(AppError::BadRequest(
                "month must not be in the future".to_string(),
            ));
        }
        Ok(month)
    }

    pub fn label(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    pub fn first_day(self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.year, self.month, 1).expect("month is validated")
    }

    pub fn next(self) -> Self {
        if self.month == 12 {
            Month {
                year: self.year + 1,
                month: 1,
            }
        } else {
            Month {
                month: self.month + 1,
                ..self
            }
        }
    }

    pub fn previous(self) -> Self {
        if self.month == 1 {
            Month {
                year: self.year - 1,
                month: 12,
            }
        } else {
            Month {
                month: self.month - 1,
                ..self
            }
        }
    }

    pub fn days(self) -> u32 {
        (self.next().first_day() - self.first_day()).num_days() as u32
    }

    /// `[start, end)` as UTC instants, where both edges are midnight +07:00.
    pub fn bounds(self) -> (DateTime<Utc>, DateTime<Utc>) {
        (
            start_of_day(self.first_day()),
            start_of_day(self.next().first_day()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_accepts_only_year_dash_month() {
        assert_eq!(
            Month::parse("2026-12").unwrap(),
            Month {
                year: 2026,
                month: 12
            }
        );
        for bad in [
            "2026-13", "2026-00", "abc", "2026-1", "2026-123", "2026/12", "", "+026-12", " 026-12",
        ] {
            assert!(
                matches!(Month::parse(bad), Err(AppError::BadRequest(_))),
                "{bad}"
            );
        }
    }

    #[test]
    fn days_handles_leap_years() {
        let february = |year| Month { year, month: 2 };
        assert_eq!(february(2028).days(), 29);
        assert_eq!(february(2026).days(), 28);
        assert_eq!(
            Month {
                year: 2026,
                month: 12
            }
            .days(),
            31
        );
    }

    #[test]
    fn previous_and_next_cross_year_boundaries() {
        let january = Month {
            year: 2027,
            month: 1,
        };
        assert_eq!(
            january.previous(),
            Month {
                year: 2026,
                month: 12
            }
        );
        assert_eq!(january.previous().next(), january);
    }

    #[test]
    fn bounds_are_midnight_plus_seven() {
        let (start, end) = Month {
            year: 2026,
            month: 12,
        }
        .bounds();
        assert_eq!(start.to_rfc3339(), "2026-11-30T17:00:00+00:00");
        assert_eq!(end.to_rfc3339(), "2026-12-31T17:00:00+00:00");
    }
}
