//! SQLite store: local development and tests. Every query uses bound parameters.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use chrono::{DateTime, Utc};
use rusqlite::types::Type;
use rusqlite::{params, Connection, Row};

use super::EntryStore;
use crate::domain::entry::{Entry, EntryData, EntryKind, Symptom};
use crate::error::AppError;

const MIGRATION: &str = include_str!("../../migrations/sqlite/001_create_entries.sql");

const COLUMNS: &str = "id, occurred_at, kind, bristol, is_normal, has_pain, has_straining, \
                       has_blood, note, created_at, updated_at";

/// Cheap to clone. Calls block, so async code must run them in `spawn_blocking`.
#[derive(Clone)]
pub struct SqliteStore {
    connection: Arc<Mutex<Connection>>,
}

impl SqliteStore {
    /// Opens (creating if needed) the database and applies the migration.
    pub fn open(path: &Path) -> Result<Self, AppError> {
        Self::from_connection(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(connection: Connection) -> Result<Self, AppError> {
        connection.execute_batch(MIGRATION)?;
        Ok(SqliteStore {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, AppError> {
        self.connection
            .lock()
            .map_err(|_| AppError::Internal("database lock poisoned".to_string()))
    }
}

impl EntryStore for SqliteStore {
    fn insert(&self, data: &EntryData, now: DateTime<Utc>) -> Result<Entry, AppError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO entries (occurred_at, kind, bristol, is_normal, has_pain, \
             has_straining, has_blood, note, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
            params![
                data.occurred_at.timestamp(),
                data.kind.as_str(),
                data.bristol,
                data.symptoms.contains(&Symptom::Normal),
                data.symptoms.contains(&Symptom::Pain),
                data.symptoms.contains(&Symptom::Straining),
                data.symptoms.contains(&Symptom::Blood),
                data.note,
                now.timestamp(),
            ],
        )?;
        let id = connection.last_insert_rowid();
        find_with(&connection, id)?
            .ok_or_else(|| AppError::Internal("inserted entry not found".to_string()))
    }

    fn find(&self, id: i64) -> Result<Option<Entry>, AppError> {
        let connection = self.lock()?;
        find_with(&connection, id)
    }

    /// Entries with `from <= occurred_at < to`, newest first (ties: highest id first).
    fn list_between(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<Vec<Entry>, AppError> {
        let connection = self.lock()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {COLUMNS} FROM entries WHERE occurred_at >= ?1 AND occurred_at < ?2 \
             ORDER BY occurred_at DESC, id DESC"
        ))?;
        let rows =
            statement.query_map(params![from.timestamp(), to.timestamp()], entry_from_row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    /// Time of the newest stool entry in any month, or `None` if there is none.
    fn latest_stool_at(&self) -> Result<Option<DateTime<Utc>>, AppError> {
        let connection = self.lock()?;
        let seconds: Option<i64> = connection.query_row(
            "SELECT MAX(occurred_at) FROM entries WHERE kind = 'stool'",
            [],
            |row| row.get(0),
        )?;
        seconds
            .map(|value| {
                DateTime::from_timestamp(value, 0)
                    .ok_or_else(|| AppError::Internal("bad timestamp".to_string()))
            })
            .transpose()
    }

    /// Replaces every writable field. Returns `None` if the id does not exist.
    fn update(
        &self,
        id: i64,
        data: &EntryData,
        now: DateTime<Utc>,
    ) -> Result<Option<Entry>, AppError> {
        let connection = self.lock()?;
        let changed = connection.execute(
            "UPDATE entries SET occurred_at = ?1, kind = ?2, bristol = ?3, is_normal = ?4, \
             has_pain = ?5, has_straining = ?6, has_blood = ?7, note = ?8, updated_at = ?9 \
             WHERE id = ?10",
            params![
                data.occurred_at.timestamp(),
                data.kind.as_str(),
                data.bristol,
                data.symptoms.contains(&Symptom::Normal),
                data.symptoms.contains(&Symptom::Pain),
                data.symptoms.contains(&Symptom::Straining),
                data.symptoms.contains(&Symptom::Blood),
                data.note,
                now.timestamp(),
                id,
            ],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        find_with(&connection, id)
    }

    /// Returns `false` if the id does not exist.
    fn delete(&self, id: i64) -> Result<bool, AppError> {
        let changed = self
            .lock()?
            .execute("DELETE FROM entries WHERE id = ?1", params![id])?;
        Ok(changed > 0)
    }
}

fn find_with(connection: &Connection, id: i64) -> Result<Option<Entry>, AppError> {
    let mut statement =
        connection.prepare(&format!("SELECT {COLUMNS} FROM entries WHERE id = ?1"))?;
    let mut rows = statement.query_map(params![id], entry_from_row)?;
    Ok(rows.next().transpose()?)
}

fn conversion_error(index: usize, message: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(index, Type::Integer, message.to_string().into())
}

fn timestamp_column(row: &Row, index: usize) -> rusqlite::Result<DateTime<Utc>> {
    let seconds: i64 = row.get(index)?;
    DateTime::from_timestamp(seconds, 0).ok_or_else(|| conversion_error(index, "bad timestamp"))
}

fn entry_from_row(row: &Row) -> rusqlite::Result<Entry> {
    let kind_text: String = row.get(2)?;
    let kind =
        EntryKind::from_str_value(&kind_text).ok_or_else(|| conversion_error(2, "unknown kind"))?;
    let mut symptoms = Vec::new();
    for (index, symptom) in [
        (4, Symptom::Normal),
        (5, Symptom::Pain),
        (6, Symptom::Straining),
        (7, Symptom::Blood),
    ] {
        if row.get::<_, bool>(index)? {
            symptoms.push(symptom);
        }
    }
    Ok(Entry {
        id: row.get(0)?,
        data: EntryData {
            occurred_at: timestamp_column(row, 1)?,
            kind,
            bristol: row.get(3)?,
            symptoms,
            note: row.get(8)?,
        },
        created_at: timestamp_column(row, 9)?,
        updated_at: timestamp_column(row, 10)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(hour: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 8, hour, 0, 0).unwrap()
    }

    fn sample(occurred_at: DateTime<Utc>) -> EntryData {
        EntryData {
            occurred_at,
            kind: EntryKind::Stool,
            bristol: Some(4),
            symptoms: vec![Symptom::Pain, Symptom::Blood],
            note: "สวัสดี".to_string(),
        }
    }

    #[test]
    fn round_trip_preserves_every_field() {
        let repository = SqliteStore::open_in_memory().unwrap();
        let inserted = repository.insert(&sample(at(1)), at(2)).unwrap();
        let found = repository.find(inserted.id).unwrap().unwrap();
        assert_eq!(found, inserted);
        assert_eq!(found.data, sample(at(1)));
        assert_eq!(found.created_at, at(2));
        assert_eq!(found.updated_at, at(2));
    }

    #[test]
    fn urine_entry_without_optional_fields_round_trips() {
        let repository = SqliteStore::open_in_memory().unwrap();
        let data = EntryData {
            occurred_at: at(1),
            kind: EntryKind::Urine,
            bristol: None,
            symptoms: vec![],
            note: String::new(),
        };
        let inserted = repository.insert(&data, at(1)).unwrap();
        assert_eq!(repository.find(inserted.id).unwrap().unwrap().data, data);
    }

    #[test]
    fn find_unknown_id_returns_none() {
        let repository = SqliteStore::open_in_memory().unwrap();
        assert_eq!(repository.find(99).unwrap(), None);
    }

    #[test]
    fn list_between_is_half_open_and_newest_first() {
        let repository = SqliteStore::open_in_memory().unwrap();
        let before = repository.insert(&sample(at(0)), at(5)).unwrap();
        let first = repository.insert(&sample(at(1)), at(5)).unwrap();
        let tie_low = repository.insert(&sample(at(2)), at(5)).unwrap();
        let tie_high = repository.insert(&sample(at(2)), at(5)).unwrap();
        let at_end = repository.insert(&sample(at(3)), at(5)).unwrap();

        let listed = repository.list_between(at(1), at(3)).unwrap();
        let ids: Vec<i64> = listed.iter().map(|entry| entry.id).collect();
        assert_eq!(ids, vec![tie_high.id, tie_low.id, first.id]);
        assert!(!ids.contains(&before.id) && !ids.contains(&at_end.id));
    }

    #[test]
    fn update_replaces_all_fields_and_keeps_created_at() {
        let repository = SqliteStore::open_in_memory().unwrap();
        let inserted = repository.insert(&sample(at(1)), at(2)).unwrap();
        let replacement = EntryData {
            occurred_at: at(3),
            kind: EntryKind::Urine,
            bristol: None,
            symptoms: vec![],
            note: String::new(),
        };
        let updated = repository
            .update(inserted.id, &replacement, at(4))
            .unwrap()
            .unwrap();
        assert_eq!(updated.data, replacement);
        assert_eq!(updated.created_at, at(2));
        assert_eq!(updated.updated_at, at(4));
    }

    #[test]
    fn update_and_delete_unknown_id() {
        let repository = SqliteStore::open_in_memory().unwrap();
        assert_eq!(repository.update(99, &sample(at(1)), at(2)).unwrap(), None);
        assert!(!repository.delete(99).unwrap());
    }

    #[test]
    fn latest_stool_ignores_urine_and_month() {
        let repository = SqliteStore::open_in_memory().unwrap();
        assert_eq!(repository.latest_stool_at().unwrap(), None);
        repository.insert(&sample(at(1)), at(5)).unwrap();
        repository.insert(&sample(at(3)), at(5)).unwrap();
        let urine = EntryData {
            occurred_at: at(4),
            kind: EntryKind::Urine,
            bristol: None,
            symptoms: vec![],
            note: String::new(),
        };
        repository.insert(&urine, at(5)).unwrap();
        assert_eq!(repository.latest_stool_at().unwrap(), Some(at(3)));
    }

    #[test]
    fn delete_removes_the_entry() {
        let repository = SqliteStore::open_in_memory().unwrap();
        let inserted = repository.insert(&sample(at(1)), at(2)).unwrap();
        assert!(repository.delete(inserted.id).unwrap());
        assert_eq!(repository.find(inserted.id).unwrap(), None);
    }

    fn raw_insert(repository: &SqliteStore, kind: &str, bristol: Option<i64>) -> bool {
        repository
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO entries (occurred_at, kind, bristol, created_at, updated_at) \
                 VALUES (0, ?1, ?2, 0, 0)",
                params![kind, bristol],
            )
            .is_ok()
    }

    #[test]
    fn database_rejects_invalid_kind_and_bristol() {
        let repository = SqliteStore::open_in_memory().unwrap();
        assert!(!raw_insert(&repository, "other", None));
        assert!(!raw_insert(&repository, "stool", Some(0)));
        assert!(!raw_insert(&repository, "stool", Some(8)));
        assert!(!raw_insert(&repository, "urine", Some(4)));
        assert!(raw_insert(&repository, "stool", Some(1)));
        assert!(raw_insert(&repository, "stool", Some(7)));
        assert!(raw_insert(&repository, "urine", None));
    }

    #[test]
    fn second_start_keeps_data_and_migration_reruns_safely() {
        let path = std::env::temp_dir().join(format!(
            "toilet-tracker-test-{}-restart.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);

        let first = SqliteStore::open(&path).unwrap();
        let inserted = first.insert(&sample(at(1)), at(2)).unwrap();
        drop(first);

        let second = SqliteStore::open(&path).unwrap();
        assert_eq!(second.find(inserted.id).unwrap(), Some(inserted));
        drop(second);
        let _ = std::fs::remove_file(&path);
    }
}
