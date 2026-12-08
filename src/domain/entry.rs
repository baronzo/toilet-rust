#![allow(dead_code)] // used by the endpoint tasks (T03 onwards)

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::error::AppError;

pub const MAX_NOTE_CHARS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Stool,
    Urine,
}

impl EntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EntryKind::Stool => "stool",
            EntryKind::Urine => "urine",
        }
    }

    pub fn from_str_value(value: &str) -> Option<Self> {
        match value {
            "stool" => Some(EntryKind::Stool),
            "urine" => Some(EntryKind::Urine),
            _ => None,
        }
    }
}

/// Declaration order is the canonical order used when symptoms are read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Symptom {
    Normal,
    Pain,
    Straining,
    Blood,
}

/// The fields a client can write.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryData {
    pub occurred_at: DateTime<Utc>,
    pub kind: EntryKind,
    pub bristol: Option<u8>,
    pub symptoms: Vec<Symptom>,
    pub note: String,
}

/// A stored entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: i64,
    pub data: EntryData,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ValidationError {
    #[error("occurred_at must not be in the future")]
    FutureTime,
    #[error("bristol must be between 1 and 7")]
    BristolOutOfRange,
    #[error("bristol is only allowed for stool")]
    BristolOnUrine,
    #[error("normal cannot be combined with other symptoms")]
    NormalWithOtherSymptoms,
    #[error("note must be at most {MAX_NOTE_CHARS} characters")]
    NoteTooLong,
}

impl From<ValidationError> for AppError {
    fn from(error: ValidationError) -> Self {
        AppError::ValidationFailed(error.to_string())
    }
}

impl EntryData {
    /// Checks every rule. `now` is a parameter so the rules are testable.
    pub fn validate(&self, now: DateTime<Utc>) -> Result<(), ValidationError> {
        if self.occurred_at > now {
            return Err(ValidationError::FutureTime);
        }
        if let Some(bristol) = self.bristol {
            if self.kind == EntryKind::Urine {
                return Err(ValidationError::BristolOnUrine);
            }
            if !(1..=7).contains(&bristol) {
                return Err(ValidationError::BristolOutOfRange);
            }
        }
        let has_normal = self.symptoms.contains(&Symptom::Normal);
        if has_normal
            && self
                .symptoms
                .iter()
                .any(|symptom| *symptom != Symptom::Normal)
        {
            return Err(ValidationError::NormalWithOtherSymptoms);
        }
        if self.note.chars().count() > MAX_NOTE_CHARS {
            return Err(ValidationError::NoteTooLong);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 8, 3, 0, 0).unwrap()
    }

    fn stool() -> EntryData {
        EntryData {
            occurred_at: now(),
            kind: EntryKind::Stool,
            bristol: None,
            symptoms: vec![],
            note: String::new(),
        }
    }

    #[test]
    fn bristol_bounds() {
        for accepted in [1, 4, 7] {
            let data = EntryData {
                bristol: Some(accepted),
                ..stool()
            };
            assert_eq!(data.validate(now()), Ok(()));
        }
        for rejected in [0, 8, 255] {
            let data = EntryData {
                bristol: Some(rejected),
                ..stool()
            };
            assert_eq!(
                data.validate(now()),
                Err(ValidationError::BristolOutOfRange)
            );
        }
    }

    #[test]
    fn bristol_on_urine_is_rejected() {
        let data = EntryData {
            kind: EntryKind::Urine,
            bristol: Some(4),
            ..stool()
        };
        assert_eq!(data.validate(now()), Err(ValidationError::BristolOnUrine));
    }

    #[test]
    fn urine_without_bristol_is_accepted() {
        let data = EntryData {
            kind: EntryKind::Urine,
            ..stool()
        };
        assert_eq!(data.validate(now()), Ok(()));
    }

    #[test]
    fn normal_cannot_be_combined() {
        for other in [Symptom::Pain, Symptom::Straining, Symptom::Blood] {
            let data = EntryData {
                symptoms: vec![Symptom::Normal, other],
                ..stool()
            };
            assert_eq!(
                data.validate(now()),
                Err(ValidationError::NormalWithOtherSymptoms)
            );
        }
    }

    #[test]
    fn normal_alone_and_other_combinations_are_accepted() {
        let alone = EntryData {
            symptoms: vec![Symptom::Normal],
            ..stool()
        };
        assert_eq!(alone.validate(now()), Ok(()));
        let combined = EntryData {
            symptoms: vec![Symptom::Pain, Symptom::Straining, Symptom::Blood],
            ..stool()
        };
        assert_eq!(combined.validate(now()), Ok(()));
    }

    #[test]
    fn note_counts_characters_not_bytes() {
        let thai_500 = "ก".repeat(500); // 1500 bytes
        let data = EntryData {
            note: thai_500,
            ..stool()
        };
        assert_eq!(data.validate(now()), Ok(()));
        let thai_501 = "ก".repeat(501);
        let data = EntryData {
            note: thai_501,
            ..stool()
        };
        assert_eq!(data.validate(now()), Err(ValidationError::NoteTooLong));
    }

    #[test]
    fn occurred_at_must_not_be_after_now() {
        let at_now = EntryData {
            occurred_at: now(),
            ..stool()
        };
        assert_eq!(at_now.validate(now()), Ok(()));
        let later = EntryData {
            occurred_at: now() + chrono::Duration::seconds(1),
            ..stool()
        };
        assert_eq!(later.validate(now()), Err(ValidationError::FutureTime));
    }

    #[test]
    fn validation_error_becomes_422_app_error() {
        let error: AppError = ValidationError::BristolOnUrine.into();
        assert!(
            matches!(error, AppError::ValidationFailed(message) if message == "bristol is only allowed for stool")
        );
    }
}
