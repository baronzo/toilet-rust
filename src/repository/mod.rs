//! Storage. All SQL lives in the store implementations.
//!
//! - `PostgresStore` (Supabase) is used when `DATABASE_URL` is set.
//! - `SqliteStore` is the local file database used otherwise, and for most tests.
//!
//! Calls block, so async code must run them in `spawn_blocking`.

mod postgres_store;
mod sqlite_store;

use std::path::Path;
use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::domain::entry::{Entry, EntryData};
use crate::error::AppError;

pub trait EntryStore: Send + Sync {
    fn insert(&self, data: &EntryData, now: DateTime<Utc>) -> Result<Entry, AppError>;
    fn find(&self, id: i64) -> Result<Option<Entry>, AppError>;
    /// Entries with `from <= occurred_at < to`, newest first (ties: highest id first).
    fn list_between(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<Vec<Entry>, AppError>;
    /// Time of the newest stool entry in any month, or `None` if there is none.
    fn latest_stool_at(&self) -> Result<Option<DateTime<Utc>>, AppError>;
    /// Replaces every writable field. Returns `None` if the id does not exist.
    fn update(
        &self,
        id: i64,
        data: &EntryData,
        now: DateTime<Utc>,
    ) -> Result<Option<Entry>, AppError>;
    /// Returns `false` if the id does not exist.
    fn delete(&self, id: i64) -> Result<bool, AppError>;
}

/// Cheap to clone; shares one underlying store.
#[derive(Clone)]
pub struct Repository {
    store: Arc<dyn EntryStore>,
}

impl Repository {
    /// Opens (creating if needed) a SQLite file and applies the migration.
    pub fn open_sqlite(path: &Path) -> Result<Self, AppError> {
        Ok(Self::from_store(sqlite_store::SqliteStore::open(path)?))
    }

    /// Connects to PostgreSQL over TLS and applies the migration. `ca_certificate` is an
    /// optional PEM file added to the trusted roots (Supabase uses its own CA).
    pub fn open_postgres(url: &str, ca_certificate: Option<&Path>) -> Result<Self, AppError> {
        let pem = ca_certificate
            .map(|path| {
                std::fs::read(path).map_err(|error| {
                    AppError::Internal(format!(
                        "cannot read CA certificate '{}': {error}",
                        path.display()
                    ))
                })
            })
            .transpose()?;
        Ok(Self::from_store(postgres_store::PostgresStore::open(
            url, pem,
        )?))
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        Ok(Self::from_store(
            sqlite_store::SqliteStore::open_in_memory()?
        ))
    }

    fn from_store(store: impl EntryStore + 'static) -> Self {
        Repository {
            store: Arc::new(store),
        }
    }

    pub fn insert(&self, data: &EntryData, now: DateTime<Utc>) -> Result<Entry, AppError> {
        self.store.insert(data, now)
    }

    pub fn find(&self, id: i64) -> Result<Option<Entry>, AppError> {
        self.store.find(id)
    }

    pub fn list_between(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<Vec<Entry>, AppError> {
        self.store.list_between(from, to)
    }

    pub fn latest_stool_at(&self) -> Result<Option<DateTime<Utc>>, AppError> {
        self.store.latest_stool_at()
    }

    pub fn update(
        &self,
        id: i64,
        data: &EntryData,
        now: DateTime<Utc>,
    ) -> Result<Option<Entry>, AppError> {
        self.store.update(id, data, now)
    }

    pub fn delete(&self, id: i64) -> Result<bool, AppError> {
        self.store.delete(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entry::{EntryKind, Symptom};
    use chrono::TimeZone;

    fn at(hour: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 8, hour, 0, 0).unwrap()
    }

    fn stool(occurred_at: DateTime<Utc>) -> EntryData {
        EntryData {
            occurred_at,
            kind: EntryKind::Stool,
            bristol: Some(4),
            symptoms: vec![Symptom::Pain, Symptom::Blood],
            note: "สวัสดี".to_string(),
        }
    }

    fn urine(occurred_at: DateTime<Utc>) -> EntryData {
        EntryData {
            occurred_at,
            kind: EntryKind::Urine,
            bristol: None,
            symptoms: vec![],
            note: String::new(),
        }
    }

    /// Behaviour every store must have. The store must start empty.
    fn assert_store_contract(repository: &Repository) {
        // round trip keeps every field
        let inserted = repository.insert(&stool(at(1)), at(2)).unwrap();
        assert_eq!(repository.find(inserted.id).unwrap().unwrap(), inserted);
        assert_eq!(inserted.data, stool(at(1)));
        assert_eq!((inserted.created_at, inserted.updated_at), (at(2), at(2)));
        let plain = repository.insert(&urine(at(1)), at(2)).unwrap();
        assert_eq!(plain.data, urine(at(1)));
        assert_eq!(repository.find(i64::MAX).unwrap(), None);

        // half-open range, newest first, ties by highest id
        let before = repository.insert(&urine(at(0)), at(5)).unwrap();
        let tie_low = repository.insert(&urine(at(2)), at(5)).unwrap();
        let tie_high = repository.insert(&urine(at(2)), at(5)).unwrap();
        let at_end = repository.insert(&urine(at(3)), at(5)).unwrap();
        let ids: Vec<i64> = repository
            .list_between(at(1), at(3))
            .unwrap()
            .iter()
            .map(|entry| entry.id)
            .collect();
        assert_eq!(ids, vec![tie_high.id, tie_low.id, plain.id, inserted.id]);
        assert!(!ids.contains(&before.id) && !ids.contains(&at_end.id));

        // latest stool ignores urine
        assert_eq!(repository.latest_stool_at().unwrap(), Some(at(1)));

        // update replaces everything and keeps created_at
        let updated = repository
            .update(inserted.id, &urine(at(3)), at(4))
            .unwrap()
            .unwrap();
        assert_eq!(updated.data, urine(at(3)));
        assert_eq!((updated.created_at, updated.updated_at), (at(2), at(4)));
        assert_eq!(repository.latest_stool_at().unwrap(), None);
        assert_eq!(
            repository.update(i64::MAX, &urine(at(1)), at(2)).unwrap(),
            None
        );

        // delete
        assert!(repository.delete(inserted.id).unwrap());
        assert_eq!(repository.find(inserted.id).unwrap(), None);
        assert!(!repository.delete(inserted.id).unwrap());
    }

    #[test]
    fn sqlite_store_meets_the_contract() {
        assert_store_contract(&Repository::open_in_memory().unwrap());
    }

    /// Runs against a real PostgreSQL when `TEST_DATABASE_URL` is set (and optionally
    /// `TEST_DATABASE_CA_CERT`). Uses a temporary schema that is dropped afterwards.
    #[test]
    fn postgres_store_meets_the_contract() {
        let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
            eprintln!("skipped: TEST_DATABASE_URL is not set");
            return;
        };
        let pem = std::env::var("TEST_DATABASE_CA_CERT")
            .ok()
            .map(|path| std::fs::read(path).unwrap());
        let (store, schema) = postgres_store::PostgresStore::open_in_new_schema(&url, pem).unwrap();
        assert_store_contract(&Repository::from_store(store));
        postgres_store::drop_schema(&url, &schema);
    }
}
