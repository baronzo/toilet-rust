//! PostgreSQL store (Supabase). Every query uses bound parameters.
//!
//! Timestamps stay Unix seconds (BIGINT) so the domain code is the same as for SQLite.
//! Uses the blocking `postgres` client over one connection, which is re-opened if it closes.
//! Connect through Supabase's direct connection or session pooler (port 5432): the
//! transaction pooler (port 6543) does not support the prepared statements this client uses.

use std::sync::{Mutex, MutexGuard};

use chrono::{DateTime, Utc};
use native_tls::{Certificate, TlsConnector};
use postgres::{Client, Row};
use postgres_native_tls::MakeTlsConnector;

use super::EntryStore;
use crate::domain::entry::{Entry, EntryData, EntryKind, Symptom};
use crate::error::AppError;

const MIGRATION: &str = include_str!("../../migrations/postgres/001_create_entries.sql");

const COLUMNS: &str = "id, occurred_at, kind, bristol, is_normal, has_pain, has_straining, \
                       has_blood, note, created_at, updated_at";

pub struct PostgresStore {
    url: String,
    ca_certificate_pem: Option<Vec<u8>>,
    /// Set only by tests: isolates a run in its own schema.
    schema: Option<String>,
    client: Mutex<Client>,
}

fn internal(message: impl std::fmt::Display) -> AppError {
    AppError::Internal(message.to_string())
}

fn connect(
    url: &str,
    ca_certificate_pem: Option<&[u8]>,
    schema: Option<&str>,
) -> Result<Client, AppError> {
    let mut builder = TlsConnector::builder();
    if let Some(pem) = ca_certificate_pem {
        let certificate = Certificate::from_pem(pem)
            .map_err(|error| internal(format!("invalid CA certificate: {error}")))?;
        builder.add_root_certificate(certificate);
    }
    let connector = builder
        .build()
        .map_err(|error| internal(format!("cannot set up TLS: {error}")))?;
    let mut client = Client::connect(url, MakeTlsConnector::new(connector))?;
    if let Some(schema) = schema {
        client.batch_execute(&format!("SET search_path TO {schema}"))?;
    }
    Ok(client)
}

impl PostgresStore {
    pub fn open(url: &str, ca_certificate_pem: Option<Vec<u8>>) -> Result<Self, AppError> {
        Self::open_with_schema(url, ca_certificate_pem, None)
    }

    #[cfg(test)]
    pub fn open_in_new_schema(
        url: &str,
        ca_certificate_pem: Option<Vec<u8>>,
    ) -> Result<(Self, String), AppError> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let schema = format!("test_{}_{nanos}", std::process::id());
        connect(url, ca_certificate_pem.as_deref(), None)?
            .batch_execute(&format!("CREATE SCHEMA {schema}"))?;
        let store = Self::open_with_schema(url, ca_certificate_pem, Some(schema.clone()))?;
        Ok((store, schema))
    }

    fn open_with_schema(
        url: &str,
        ca_certificate_pem: Option<Vec<u8>>,
        schema: Option<String>,
    ) -> Result<Self, AppError> {
        let mut client = connect(url, ca_certificate_pem.as_deref(), schema.as_deref())?;
        client.batch_execute(MIGRATION)?;
        Ok(PostgresStore {
            url: url.to_string(),
            ca_certificate_pem,
            schema,
            client: Mutex::new(client),
        })
    }

    /// The shared connection, re-opened first if the server closed it (idle timeout, restart).
    fn client(&self) -> Result<MutexGuard<'_, Client>, AppError> {
        let mut guard = self
            .client
            .lock()
            .map_err(|_| internal("database lock poisoned"))?;
        if guard.is_closed() {
            *guard = connect(
                &self.url,
                self.ca_certificate_pem.as_deref(),
                self.schema.as_deref(),
            )?;
        }
        Ok(guard)
    }
}

#[cfg(test)]
pub fn drop_schema(url: &str, schema: &str) {
    if let Ok(mut client) = connect(url, None, None) {
        let _ = client.batch_execute(&format!("DROP SCHEMA {schema} CASCADE"));
    }
}

fn timestamp(seconds: i64) -> Result<DateTime<Utc>, AppError> {
    DateTime::from_timestamp(seconds, 0).ok_or_else(|| internal("bad timestamp in database"))
}

fn entry_from_row(row: &Row) -> Result<Entry, AppError> {
    let kind_text: String = row.try_get(2)?;
    let kind = EntryKind::from_str_value(&kind_text)
        .ok_or_else(|| internal("unknown kind in database"))?;
    let bristol = row
        .try_get::<_, Option<i16>>(3)?
        .map(u8::try_from)
        .transpose()
        .map_err(|_| internal("bristol out of range in database"))?;
    let mut symptoms = Vec::new();
    for (index, symptom) in [
        (4, Symptom::Normal),
        (5, Symptom::Pain),
        (6, Symptom::Straining),
        (7, Symptom::Blood),
    ] {
        if row.try_get::<_, bool>(index)? {
            symptoms.push(symptom);
        }
    }
    Ok(Entry {
        id: row.try_get(0)?,
        data: EntryData {
            occurred_at: timestamp(row.try_get(1)?)?,
            kind,
            bristol,
            symptoms,
            note: row.try_get(8)?,
        },
        created_at: timestamp(row.try_get(9)?)?,
        updated_at: timestamp(row.try_get(10)?)?,
    })
}

impl EntryStore for PostgresStore {
    fn insert(&self, data: &EntryData, now: DateTime<Utc>) -> Result<Entry, AppError> {
        let row = self.client()?.query_one(
            &format!(
                "INSERT INTO entries (occurred_at, kind, bristol, is_normal, has_pain, \
                 has_straining, has_blood, note, created_at, updated_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9) RETURNING {COLUMNS}"
            ),
            &[
                &data.occurred_at.timestamp(),
                &data.kind.as_str(),
                &data.bristol.map(i16::from),
                &data.symptoms.contains(&Symptom::Normal),
                &data.symptoms.contains(&Symptom::Pain),
                &data.symptoms.contains(&Symptom::Straining),
                &data.symptoms.contains(&Symptom::Blood),
                &data.note,
                &now.timestamp(),
            ],
        )?;
        entry_from_row(&row)
    }

    fn find(&self, id: i64) -> Result<Option<Entry>, AppError> {
        let row = self.client()?.query_opt(
            &format!("SELECT {COLUMNS} FROM entries WHERE id = $1"),
            &[&id],
        )?;
        row.as_ref().map(entry_from_row).transpose()
    }

    fn list_between(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<Vec<Entry>, AppError> {
        let rows = self.client()?.query(
            &format!(
                "SELECT {COLUMNS} FROM entries WHERE occurred_at >= $1 AND occurred_at < $2 \
                 ORDER BY occurred_at DESC, id DESC"
            ),
            &[&from.timestamp(), &to.timestamp()],
        )?;
        rows.iter().map(entry_from_row).collect()
    }

    fn latest_stool_at(&self) -> Result<Option<DateTime<Utc>>, AppError> {
        let row = self.client()?.query_one(
            "SELECT MAX(occurred_at) FROM entries WHERE kind = 'stool'",
            &[],
        )?;
        row.try_get::<_, Option<i64>>(0)?.map(timestamp).transpose()
    }

    fn update(
        &self,
        id: i64,
        data: &EntryData,
        now: DateTime<Utc>,
    ) -> Result<Option<Entry>, AppError> {
        let row = self.client()?.query_opt(
            &format!(
                "UPDATE entries SET occurred_at = $1, kind = $2, bristol = $3, is_normal = $4, \
                 has_pain = $5, has_straining = $6, has_blood = $7, note = $8, updated_at = $9 \
                 WHERE id = $10 RETURNING {COLUMNS}"
            ),
            &[
                &data.occurred_at.timestamp(),
                &data.kind.as_str(),
                &data.bristol.map(i16::from),
                &data.symptoms.contains(&Symptom::Normal),
                &data.symptoms.contains(&Symptom::Pain),
                &data.symptoms.contains(&Symptom::Straining),
                &data.symptoms.contains(&Symptom::Blood),
                &data.note,
                &now.timestamp(),
                &id,
            ],
        )?;
        row.as_ref().map(entry_from_row).transpose()
    }

    fn delete(&self, id: i64) -> Result<bool, AppError> {
        let changed = self
            .client()?
            .execute("DELETE FROM entries WHERE id = $1", &[&id])?;
        Ok(changed > 0)
    }
}
