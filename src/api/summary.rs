//! Summary and alert handlers (T04-T07).

use axum::extract::{Query, State};
use axum::Json;
use chrono::Duration;
use serde::Serialize;

use super::entries::MonthQuery;
use super::{blocking, AppState};
use crate::domain::alerts::{self, Alert};
use crate::domain::calendar::{local_date, start_of_day, Month};
use crate::domain::summary::{self, Summary};
use crate::error::AppError;

pub async fn summary(
    State(state): State<AppState>,
    Query(query): Query<MonthQuery>,
) -> Result<Json<Summary>, AppError> {
    let now = state.now();
    let month = Month::resolve(query.month.as_deref(), now)?;
    if month > Month::containing(now) {
        return Err(AppError::BadRequest(
            "month must not be in the future".to_string(),
        ));
    }
    let (from, to) = month.bounds();
    let (previous_first, previous_last) = summary::previous_period_dates(month, now);
    let previous_from = start_of_day(previous_first);
    let previous_to = start_of_day(previous_last + Duration::days(1));

    let repository = state.repository.clone();
    let (entries, previous_entries) = blocking(move || {
        Ok((
            repository.list_between(from, to)?,
            repository.list_between(previous_from, previous_to)?,
        ))
    })
    .await?;
    Ok(Json(summary::summarize(
        month,
        now,
        &entries,
        &previous_entries,
    )))
}

#[derive(Debug, Serialize)]
pub struct AlertList {
    alerts: Vec<Alert>,
}

pub async fn alerts(State(state): State<AppState>) -> Result<Json<AlertList>, AppError> {
    let now = state.now();
    let window_start = alerts::recent_window_start(now);
    let window_end = start_of_day(local_date(now) + Duration::days(1));

    let repository = state.repository.clone();
    let (latest_stool_at, recent) = blocking(move || {
        Ok((
            repository.latest_stool_at()?,
            repository.list_between(window_start, window_end)?,
        ))
    })
    .await?;
    Ok(Json(AlertList {
        alerts: alerts::evaluate(now, latest_stool_at, &recent),
    }))
}
