use std::{
    env, fmt,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
};

use thiserror::Error;

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 8080;
const DEFAULT_MAX_CONNECTIONS: u32 = 10;
const DEFAULT_MIGRATIONS_DIR: &str = "./migrations";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Environment {
    Development,
    Test,
    Production,
}

impl Environment {
    fn parse(value: &str) -> Result<Self, ConfigError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "development" | "dev" => Ok(Self::Development),
            "test" => Ok(Self::Test),
            "production" | "prod" => Ok(Self::Production),
            _ => Err(ConfigError::Invalid {
                key: "APP_ENV",
                message: "expected development, test or production".to_owned(),
            }),
        }
    }

    pub fn is_production(self) -> bool {
        self == Self::Production
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("invalid {key}: {message}")]
    Invalid { key: &'static str, message: String },
    #[error("DATABASE_URL is required when APP_ENV=production")]
    MissingProductionDatabaseUrl,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    pub environment: Environment,
    pub bind_addr: SocketAddr,
    /// Kept private in debug output so credentials do not reach logs.
    pub database_url: Option<String>,
    pub database_max_connections: u32,
    pub migrations_dir: PathBuf,
}

impl fmt::Debug for Config {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Config")
            .field("environment", &self.environment)
            .field("bind_addr", &self.bind_addr)
            .field(
                "database_url",
                &self.database_url.as_ref().map(|_| "[redacted]"),
            )
            .field("database_max_connections", &self.database_max_connections)
            .field("migrations_dir", &self.migrations_dir)
            .finish()
    }
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| env::var(key).ok())
    }

    fn from_lookup<F>(lookup: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let environment =
            Environment::parse(&lookup("APP_ENV").unwrap_or_else(|| "development".to_owned()))?;

        let host = lookup("APP_HOST").unwrap_or_else(|| DEFAULT_HOST.to_owned());
        let host: IpAddr = host.parse().map_err(|_| ConfigError::Invalid {
            key: "APP_HOST",
            message: "expected an IP address".to_owned(),
        })?;

        let port = parse_number(&lookup, "APP_PORT", DEFAULT_PORT)?;
        let database_max_connections =
            parse_number(&lookup, "DATABASE_MAX_CONNECTIONS", DEFAULT_MAX_CONNECTIONS)?;
        if !(1..=100).contains(&database_max_connections) {
            return Err(ConfigError::Invalid {
                key: "DATABASE_MAX_CONNECTIONS",
                message: "expected a value between 1 and 100".to_owned(),
            });
        }

        let database_url = lookup("DATABASE_URL")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        let migrations_dir = lookup("MIGRATIONS_DIR")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_MIGRATIONS_DIR));

        if environment.is_production() && database_url.is_none() {
            return Err(ConfigError::MissingProductionDatabaseUrl);
        }

        if let Some(url) = &database_url {
            if !(url.starts_with("postgres://") || url.starts_with("postgresql://")) {
                return Err(ConfigError::Invalid {
                    key: "DATABASE_URL",
                    message: "expected a postgres:// or postgresql:// URL".to_owned(),
                });
            }
        }

        Ok(Self {
            environment,
            bind_addr: SocketAddr::new(host, port),
            database_url,
            database_max_connections,
            migrations_dir,
        })
    }
}

fn parse_number<T, F>(lookup: &F, key: &'static str, default: T) -> Result<T, ConfigError>
where
    T: std::str::FromStr,
    F: Fn(&str) -> Option<String>,
{
    match lookup(key) {
        Some(value) => value.trim().parse().map_err(|_| ConfigError::Invalid {
            key,
            message: "expected a positive integer".to_owned(),
        }),
        None => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, ConfigError, Environment};
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};

    fn config_from(pairs: &[(&str, &str)]) -> Result<Config, ConfigError> {
        Config::from_lookup(|key| {
            pairs
                .iter()
                .find(|(candidate, _)| *candidate == key)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn development_defaults_are_safe_for_local_use() {
        let config = config_from(&[]).expect("defaults should parse");

        assert_eq!(config.environment, Environment::Development);
        assert_eq!(
            config.bind_addr,
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080)
        );
        assert_eq!(config.database_max_connections, 10);
        assert_eq!(config.database_url, None);
        assert_eq!(
            config.migrations_dir,
            std::path::PathBuf::from("./migrations")
        );
    }

    #[test]
    fn production_requires_a_database_url() {
        let error = config_from(&[("APP_ENV", "production")]).expect_err("must fail");

        assert_eq!(error, ConfigError::MissingProductionDatabaseUrl);
    }

    #[test]
    fn invalid_port_is_rejected() {
        let error = config_from(&[("APP_PORT", "not-a-port")]).expect_err("must fail");

        assert!(matches!(
            error,
            ConfigError::Invalid {
                key: "APP_PORT",
                ..
            }
        ));
    }

    #[test]
    fn database_url_must_be_postgres() {
        let error = config_from(&[("DATABASE_URL", "sqlite://quira.db")]).expect_err("must fail");

        assert!(matches!(
            error,
            ConfigError::Invalid {
                key: "DATABASE_URL",
                ..
            }
        ));
    }

    #[test]
    fn debug_output_redacts_credentials() {
        let config = config_from(&[("DATABASE_URL", "postgres://quira:secret@localhost/quira")])
            .expect("config should parse");

        let output = format!("{config:?}");
        assert!(output.contains("[redacted]"));
        assert!(!output.contains("secret"));
    }
}
