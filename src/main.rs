mod api;
mod domain;
mod error;
mod repository;

use std::path::PathBuf;
use std::process::ExitCode;

const DEFAULT_BIND_ADDR: &str = "0.0.0.0:3000";
const DEFAULT_DATABASE_PATH: &str = "toilet-tracker.db";

#[derive(Debug, PartialEq)]
struct Config {
    bind_addr: String,
    database_path: PathBuf,
}

impl Config {
    /// Reads settings through `lookup` so tests do not touch the real environment.
    /// An empty value counts as unset.
    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let read = |name: &str, default: &str| {
            lookup(name)
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| default.to_string())
        };
        Config {
            bind_addr: read("BIND_ADDR", DEFAULT_BIND_ADDR),
            database_path: PathBuf::from(read("DATABASE_PATH", DEFAULT_DATABASE_PATH)),
        }
    }
}

/// Fails early if the database file cannot be created or written.
fn check_database_writable(path: &PathBuf) -> Result<(), rusqlite::Error> {
    let connection = rusqlite::Connection::open(path)?;
    connection.execute_batch("BEGIN IMMEDIATE; COMMIT;")
}

#[tokio::main]
async fn main() -> ExitCode {
    let config = Config::from_lookup(|name| std::env::var(name).ok());

    if let Err(error) = check_database_writable(&config.database_path) {
        eprintln!(
            "error: cannot use database at '{}': {error}",
            config.database_path.display()
        );
        return ExitCode::FAILURE;
    }

    let repository = match repository::Repository::open(&config.database_path) {
        Ok(repository) => repository,
        Err(error) => {
            eprintln!(
                "error: cannot prepare database at '{}': {error}",
                config.database_path.display()
            );
            return ExitCode::FAILURE;
        }
    };

    let listener = match tokio::net::TcpListener::bind(&config.bind_addr).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("error: cannot listen on '{}': {error}", config.bind_addr);
            return ExitCode::FAILURE;
        }
    };

    println!(
        "listening on {} (database: {})",
        config.bind_addr,
        config.database_path.display()
    );

    let mut state = api::AppState::new(repository);
    if let Some(raw) = std::env::var("NOW_OVERRIDE")
        .ok()
        .filter(|value| !value.is_empty())
    {
        // Test-only: freezes "now" so date rules can be tested through the real binary.
        match chrono::DateTime::parse_from_rfc3339(&raw) {
            Ok(fixed) => {
                let fixed = fixed.with_timezone(&chrono::Utc);
                state.clock = std::sync::Arc::new(move || fixed);
                eprintln!("warning: NOW_OVERRIDE is set, clock frozen at {raw}");
            }
            Err(error) => {
                eprintln!("error: NOW_OVERRIDE '{raw}' is not RFC 3339: {error}");
                return ExitCode::FAILURE;
            }
        }
    }

    if let Err(error) = axum::serve(listener, api::router(state)).await {
        eprintln!("error: server stopped: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_apply_when_nothing_is_set() {
        let config = Config::from_lookup(|_| None);
        assert_eq!(config.bind_addr, "0.0.0.0:3000");
        assert_eq!(config.database_path, PathBuf::from("toilet-tracker.db"));
    }

    #[test]
    fn environment_values_override_defaults() {
        let config = Config::from_lookup(|name| match name {
            "BIND_ADDR" => Some("127.0.0.1:8080".to_string()),
            "DATABASE_PATH" => Some("data/test.db".to_string()),
            _ => None,
        });
        assert_eq!(config.bind_addr, "127.0.0.1:8080");
        assert_eq!(config.database_path, PathBuf::from("data/test.db"));
    }

    #[test]
    fn empty_values_fall_back_to_defaults() {
        let config = Config::from_lookup(|_| Some(String::new()));
        assert_eq!(config.bind_addr, "0.0.0.0:3000");
    }

    #[test]
    fn unwritable_database_path_is_an_error() {
        let path = PathBuf::from("this-directory-does-not-exist/test.db");
        assert!(check_database_writable(&path).is_err());
    }
}
