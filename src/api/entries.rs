//! Entry handlers (T03).

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

use super::{blocking, AppJson, AppState};
use crate::domain::calendar::{offset, Month};
use crate::domain::entry::{Entry, EntryData, EntryKind, Symptom};
use crate::error::AppError;

/// Request body for POST and PUT. Only `kind` is required by the schema; PUT also needs
/// `occurred_at`, which `into_data` checks.
#[derive(Debug, Deserialize)]
pub struct EntryRequest {
    occurred_at: Option<DateTime<Utc>>,
    kind: EntryKind,
    bristol: Option<u8>,
    symptoms: Option<Vec<Symptom>>,
    note: Option<String>,
}

impl EntryRequest {
    /// `default_time` is used when `occurred_at` is omitted; `None` makes it required (PUT).
    fn into_data(self, default_time: Option<DateTime<Utc>>) -> Result<EntryData, AppError> {
        let occurred_at = self
            .occurred_at
            .or(default_time)
            .ok_or_else(|| AppError::ValidationFailed("occurred_at is required".to_string()))?;
        let mut symptoms = self.symptoms.unwrap_or_default();
        symptoms.sort();
        symptoms.dedup();
        Ok(EntryData {
            occurred_at,
            kind: self.kind,
            bristol: self.bristol,
            symptoms,
            note: self.note.unwrap_or_default(),
        })
    }
}

#[derive(Debug, Serialize)]
pub struct EntryResponse {
    id: i64,
    occurred_at: String,
    kind: EntryKind,
    bristol: Option<u8>,
    symptoms: Vec<Symptom>,
    note: String,
    created_at: String,
    updated_at: String,
}

/// RFC 3339 in +07:00, whole seconds.
fn format_time(instant: DateTime<Utc>) -> String {
    instant
        .with_timezone(&offset())
        .to_rfc3339_opts(SecondsFormat::Secs, false)
}

impl From<Entry> for EntryResponse {
    fn from(entry: Entry) -> Self {
        EntryResponse {
            id: entry.id,
            occurred_at: format_time(entry.data.occurred_at),
            kind: entry.data.kind,
            bristol: entry.data.bristol,
            symptoms: entry.data.symptoms,
            note: entry.data.note,
            created_at: format_time(entry.created_at),
            updated_at: format_time(entry.updated_at),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct EntryList {
    entries: Vec<EntryResponse>,
}

#[derive(Debug, Deserialize)]
pub struct MonthQuery {
    pub month: Option<String>,
}

fn parse_id(raw: &str) -> Result<i64, AppError> {
    raw.parse()
        .map_err(|_| AppError::BadRequest("id must be a whole number".to_string()))
}

fn not_found(id: i64) -> AppError {
    AppError::NotFound(format!("entry {id} not found"))
}

pub async fn create(
    State(state): State<AppState>,
    AppJson(request): AppJson<EntryRequest>,
) -> Result<(StatusCode, Json<EntryResponse>), AppError> {
    let now = state.now();
    let data = request.into_data(Some(now))?;
    data.validate(now)?;
    let repository = state.repository.clone();
    let entry = blocking(move || repository.insert(&data, now)).await?;
    Ok((StatusCode::CREATED, Json(entry.into())))
}

pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<MonthQuery>,
) -> Result<Json<EntryList>, AppError> {
    let month = Month::resolve(query.month.as_deref(), state.now())?;
    let (from, to) = month.bounds();
    let repository = state.repository.clone();
    let entries = blocking(move || repository.list_between(from, to)).await?;
    Ok(Json(EntryList {
        entries: entries.into_iter().map(EntryResponse::from).collect(),
    }))
}

pub async fn get_one(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<Json<EntryResponse>, AppError> {
    let id = parse_id(&raw_id)?;
    let repository = state.repository.clone();
    let entry = blocking(move || repository.find(id))
        .await?
        .ok_or_else(|| not_found(id))?;
    Ok(Json(entry.into()))
}

pub async fn update(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
    AppJson(request): AppJson<EntryRequest>,
) -> Result<Json<EntryResponse>, AppError> {
    let id = parse_id(&raw_id)?;
    let now = state.now();
    let data = request.into_data(None)?;
    data.validate(now)?;
    let repository = state.repository.clone();
    let entry = blocking(move || repository.update(id, &data, now))
        .await?
        .ok_or_else(|| not_found(id))?;
    Ok(Json(entry.into()))
}

pub async fn remove(
    State(state): State<AppState>,
    Path(raw_id): Path<String>,
) -> Result<StatusCode, AppError> {
    let id = parse_id(&raw_id)?;
    let repository = state.repository.clone();
    if blocking(move || repository.delete(id)).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(not_found(id))
    }
}
