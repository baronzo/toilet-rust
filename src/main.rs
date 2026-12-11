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
    /// PostgreSQL connection string (Supabase). When set, it is used instead of SQLite.
    database_url: Option<String>,
    /// Optional PEM file with the CA that signed the PostgreSQL server certificate.
    database_ca_cert: Option<PathBuf>,
    /// Shared secret for `/api/v1`. When unset, the API is open (local development only).
    api_key: Option<String>,
    /// Comma-separated browser origins allowed by CORS. Unset means CORS is off.
    cors_allowed_origins: String,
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
            // Hosting platforms such as Render give the port in `PORT`.
            bind_addr: match (lookup("BIND_ADDR"), lookup("PORT")) {
                (Some(addr), _) if !addr.is_empty() => addr,
                (_, Some(port)) if !port.is_empty() => format!("0.0.0.0:{port}"),
                _ => DEFAULT_BIND_ADDR.to_string(),
            },
            cors_allowed_origins: read("CORS_ALLOWED_ORIGINS", ""),
            api_key: Some(read("API_KEY", "")).filter(|value| !value.is_empty()),
            database_path: PathBuf::from(read("DATABASE_PATH", DEFAULT_DATABASE_PATH)),
            database_url: Some(read("DATABASE_URL", "")).filter(|value| !value.is_empty()),
            database_ca_cert: Some(read("DATABASE_CA_CERT", ""))
                .filter(|value| !value.is_empty())
                .map(PathBuf::from),
        }
    }
}

impl Config {
    /// Never includes the connection string: it contains the password.
    fn describe_database(&self) -> String {
        match &self.database_url {
            Some(_) => "PostgreSQL".to_string(),
            None => self.database_path.display().to_string(),
        }
    }
}

/// Opens the configured database. The blocking PostgreSQL client must not be created on
/// the async runtime, so that path runs in `spawn_blocking`.
async fn open_repository(config: &Config) -> Result<repository::Repository, String> {
    if let Some(url) = config.database_url.clone() {
        let ca_certificate = config.database_ca_cert.clone();
        return tokio::task::spawn_blocking(move || {
            repository::Repository::open_postgres(&url, ca_certificate.as_deref())
        })
        .await
        .map_err(|error| format!("database setup failed: {error}"))?
        .map_err(|error| format!("cannot connect to PostgreSQL: {error}"));
    }
    check_database_writable(&config.database_path).map_err(|error| {
        format!(
            "cannot use database at '{}': {error}",
            config.database_path.display()
        )
    })?;
    repository::Repository::open_sqlite(&config.database_path).map_err(|error| {
        format!(
            "cannot prepare database at '{}': {error}",
            config.database_path.display()
        )
    })
}

/// Fails early if the database file cannot be created or written.
fn check_database_writable(path: &PathBuf) -> Result<(), rusqlite::Error> {
    let connection = rusqlite::Connection::open(path)?;
    connection.execute_batch("BEGIN IMMEDIATE; COMMIT;")
}

#[tokio::main]
async fn main() -> ExitCode {
    let config = Config::from_lookup(|name| std::env::var(name).ok());

    let repository = match open_repository(&config).await {
        Ok(repository) => repository,
        Err(message) => {
            eprintln!("error: {message}");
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
        config.describe_database()
    );

    let mut state = api::AppState::new(repository);
    match api::parse_allowed_origins(&config.cors_allowed_origins) {
        Ok(origins) => state.allowed_origins = origins,
        Err(message) => {
            eprintln!("error: CORS_ALLOWED_ORIGINS: {message}");
            return ExitCode::FAILURE;
        }
    }
    match &config.api_key {
        Some(key) => state.api_key = Some(std::sync::Arc::from(key.as_str())),
        None => {
            eprintln!("warning: API_KEY is not set, the API is open to anyone who can reach it")
        }
    }

    // Test-only: freezes "now" so date rules can be tested through the real binary.
    // Compiled out of release builds, so a deployed server cannot be given a fake clock.
    #[cfg(debug_assertions)]
    if let Some(raw) = std::env::var("NOW_OVERRIDE")
        .ok()
        .filter(|value| !value.is_empty())
    {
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
    fn database_url_is_optional_and_never_described() {
        assert_eq!(Config::from_lookup(|_| None).database_url, None);
        let config = Config::from_lookup(|name| match name {
            "DATABASE_URL" => Some("postgresql://user:secret@host/db".to_string()),
            "DATABASE_CA_CERT" => Some("ca.pem".to_string()),
            _ => None,
        });
        assert!(config.database_url.is_some());
        assert_eq!(config.database_ca_cert, Some(PathBuf::from("ca.pem")));
        assert!(!config.describe_database().contains("secret"));
    }

    #[test]
    fn port_is_used_when_bind_addr_is_unset() {
        let config = Config::from_lookup(|name| (name == "PORT").then(|| "10000".to_string()));
        assert_eq!(config.bind_addr, "0.0.0.0:10000");
        let both = Config::from_lookup(|name| match name {
            "BIND_ADDR" => Some("127.0.0.1:1".to_string()),
            "PORT" => Some("10000".to_string()),
            _ => None,
        });
        assert_eq!(both.bind_addr, "127.0.0.1:1");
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
