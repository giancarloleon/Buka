//! Configuración de la aplicación leída desde variables de entorno.
//!
//! En desarrollo se cargan desde `.env` (ver `.env.example`); en producción
//! las inyecta el orquestador. Nunca se registran valores secretos en logs.

use std::{env, net::SocketAddr, time::Duration};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("falta la variable de entorno obligatoria {0}")]
    Missing(&'static str),
    #[error("valor inválido para {name}: {reason}")]
    Invalid { name: &'static str, reason: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Development,
    Test,
    Production,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogFormat {
    Pretty,
    Json,
}

#[derive(Clone)]
pub struct Config {
    pub environment: Environment,
    pub bind_addr: SocketAddr,
    pub database_url: String,
    pub database_max_connections: u32,
    pub cors_allowed_origins: Vec<String>,
    pub request_timeout: Duration,
    pub log_format: LogFormat,
}

// `Debug` manual: `database_url` contiene credenciales y no debe imprimirse.
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("environment", &self.environment)
            .field("bind_addr", &self.bind_addr)
            .field("database_url", &"<redacted>")
            .field("database_max_connections", &self.database_max_connections)
            .field("cors_allowed_origins", &self.cors_allowed_origins)
            .field("request_timeout", &self.request_timeout)
            .field("log_format", &self.log_format)
            .finish()
    }
}

impl Config {
    /// Lee la configuración del entorno del proceso.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| env::var(key).ok())
    }

    /// Variante testeable: recibe una función de búsqueda en lugar de leer `std::env`.
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let environment = match get("APP_ENV").as_deref().unwrap_or("development") {
            "development" => Environment::Development,
            "test" => Environment::Test,
            "production" => Environment::Production,
            other => {
                return Err(ConfigError::Invalid {
                    name: "APP_ENV",
                    reason: format!("'{other}' no es development|test|production"),
                });
            }
        };

        let host = get("APP_HOST").unwrap_or_else(|| "127.0.0.1".into());
        let port = get("APP_PORT").unwrap_or_else(|| "8080".into());
        let bind_addr =
            format!("{host}:{port}").parse().map_err(|e: std::net::AddrParseError| {
                ConfigError::Invalid { name: "APP_HOST/APP_PORT", reason: e.to_string() }
            })?;

        let database_url = get("DATABASE_URL").ok_or(ConfigError::Missing("DATABASE_URL"))?;

        let database_max_connections = parse_or("DATABASE_MAX_CONNECTIONS", &get, 10)?;
        let timeout_secs: u64 = parse_or("REQUEST_TIMEOUT_SECS", &get, 15)?;

        let cors_allowed_origins: Vec<String> = get("CORS_ALLOWED_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();

        if environment == Environment::Production && cors_allowed_origins.iter().any(|o| o == "*") {
            return Err(ConfigError::Invalid {
                name: "CORS_ALLOWED_ORIGINS",
                reason: "'*' no está permitido en producción (se usan cookies con credenciales)"
                    .into(),
            });
        }

        let log_format = match get("LOG_FORMAT").as_deref() {
            Some("json") => LogFormat::Json,
            Some("pretty") => LogFormat::Pretty,
            None if environment == Environment::Production => LogFormat::Json,
            None => LogFormat::Pretty,
            Some(other) => {
                return Err(ConfigError::Invalid {
                    name: "LOG_FORMAT",
                    reason: format!("'{other}' no es json|pretty"),
                });
            }
        };

        Ok(Self {
            environment,
            bind_addr,
            database_url,
            database_max_connections,
            cors_allowed_origins,
            request_timeout: Duration::from_secs(timeout_secs),
            log_format,
        })
    }
}

fn parse_or<T: std::str::FromStr>(
    name: &'static str,
    get: &impl Fn(&str) -> Option<String>,
    default: T,
) -> Result<T, ConfigError>
where
    T::Err: std::fmt::Display,
{
    match get(name) {
        None => Ok(default),
        Some(raw) => {
            raw.parse().map_err(|e: T::Err| ConfigError::Invalid { name, reason: e.to_string() })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> =
            pairs.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect();
        move |k| map.get(k).cloned()
    }

    #[test]
    fn requires_database_url() {
        let err = Config::from_lookup(lookup(&[])).unwrap_err();
        assert!(matches!(err, ConfigError::Missing("DATABASE_URL")));
    }

    #[test]
    fn applies_defaults() {
        let cfg = Config::from_lookup(lookup(&[("DATABASE_URL", "postgres://x")])).unwrap();
        assert_eq!(cfg.environment, Environment::Development);
        assert_eq!(cfg.bind_addr.to_string(), "127.0.0.1:8080");
        assert_eq!(cfg.log_format, LogFormat::Pretty);
        assert!(cfg.cors_allowed_origins.is_empty());
    }

    #[test]
    fn parses_cors_list() {
        let cfg = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("CORS_ALLOWED_ORIGINS", "http://a.test, http://b.test ,"),
        ]))
        .unwrap();
        assert_eq!(cfg.cors_allowed_origins, vec!["http://a.test", "http://b.test"]);
    }

    #[test]
    fn rejects_wildcard_cors_in_production() {
        let err = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("APP_ENV", "production"),
            ("CORS_ALLOWED_ORIGINS", "*"),
        ]))
        .unwrap_err();
        assert!(matches!(err, ConfigError::Invalid { name: "CORS_ALLOWED_ORIGINS", .. }));
    }

    #[test]
    fn debug_redacts_database_url() {
        let cfg =
            Config::from_lookup(lookup(&[("DATABASE_URL", "postgres://u:secret@h/db")])).unwrap();
        assert!(!format!("{cfg:?}").contains("secret"));
    }
}
