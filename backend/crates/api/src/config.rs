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
    /// URL pública del frontend; se usa para construir enlaces en los correos.
    pub app_public_url: String,
    /// Marca las cookies como `Secure`. Obligatorio en producción.
    pub cookie_secure: bool,
    /// Confía en `X-Forwarded-For` para obtener la IP del cliente (rate limiting).
    /// Activar solo detrás de un reverse proxy que sobrescriba esa cabecera.
    pub trust_proxy_headers: bool,
    pub smtp: SmtpConfig,
    /// Clave AES-256 con la que se cifran los secretos de la verificación en dos pasos.
    pub totp_key: SecretKey,
    pub billing: BillingConfig,
}

/// Planes de ReservaPro (F6.2). Sin pasarela: el pago se hace a mano y el operador
/// activa el plan con `api billing activate`.
#[derive(Clone, Debug)]
pub struct BillingConfig {
    /// Días de prueba de Pro al registrarse (0 = sin prueba).
    pub trial_days: u32,
    /// Precio mensual de Pro en la unidad mínima de `currency` (céntimos).
    pub pro_price_cents: i64,
    /// Moneda en que ReservaPro cobra a los negocios (ISO 4217).
    pub currency: String,
    /// Cómo pagar (Yape, transferencia…); se muestra en «Plan y facturación».
    pub payment_instructions: Option<String>,
}

/// Clave de 32 bytes. Su `Debug` no la muestra.
#[derive(Clone)]
pub struct SecretKey(pub [u8; 32]);

impl std::fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<redacted>")
    }
}

/// Clave solo para desarrollo y tests. En producción `TOTP_ENCRYPTION_KEY` es obligatoria.
const DEV_TOTP_KEY: [u8; 32] = *b"reservapro-dev-totp-key-32-bytes";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmtpTls {
    /// Sin cifrado: solo para Mailpit en local.
    None,
    StartTls,
    Tls,
}

#[derive(Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub tls: SmtpTls,
    pub from: String,
}

impl std::fmt::Debug for SmtpConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmtpConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("tls", &self.tls)
            .field("from", &self.from)
            .finish()
    }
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
            .field("app_public_url", &self.app_public_url)
            .field("cookie_secure", &self.cookie_secure)
            .field("trust_proxy_headers", &self.trust_proxy_headers)
            .field("smtp", &self.smtp)
            .field("totp_key", &self.totp_key)
            .field("billing", &self.billing)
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

        let app_public_url = get("APP_PUBLIC_URL")
            .unwrap_or_else(|| "http://localhost:5173".into())
            .trim_end_matches('/')
            .to_string();
        let cookie_secure = parse_or("COOKIE_SECURE", &get, true)?;
        let trust_proxy_headers = parse_or("TRUST_PROXY_HEADERS", &get, false)?;

        let smtp_tls = match get("SMTP_TLS").as_deref().unwrap_or("none") {
            "none" => SmtpTls::None,
            "starttls" => SmtpTls::StartTls,
            "tls" => SmtpTls::Tls,
            other => {
                return Err(ConfigError::Invalid {
                    name: "SMTP_TLS",
                    reason: format!("'{other}' no es none|starttls|tls"),
                });
            }
        };
        let smtp = SmtpConfig {
            host: get("SMTP_HOST").unwrap_or_else(|| "localhost".into()),
            port: parse_or("SMTP_PORT", &get, 1025)?,
            username: get("SMTP_USERNAME").filter(|s| !s.is_empty()),
            password: get("SMTP_PASSWORD").filter(|s| !s.is_empty()),
            tls: smtp_tls,
            from: get("MAIL_FROM").unwrap_or_else(|| "ReservaPro <no-reply@localhost>".into()),
        };

        if environment == Environment::Production {
            if !cookie_secure {
                return Err(ConfigError::Invalid {
                    name: "COOKIE_SECURE",
                    reason: "debe ser true en producción".into(),
                });
            }
            if smtp.tls == SmtpTls::None {
                return Err(ConfigError::Invalid {
                    name: "SMTP_TLS",
                    reason: "SMTP sin cifrar no está permitido en producción".into(),
                });
            }
        }

        let totp_key = match get("TOTP_ENCRYPTION_KEY").filter(|s| !s.is_empty()) {
            Some(raw) => SecretKey(parse_key(&raw).ok_or_else(|| ConfigError::Invalid {
                name: "TOTP_ENCRYPTION_KEY",
                reason: "debe ser 32 bytes en base64 (p. ej. `openssl rand -base64 32`)".into(),
            })?),
            None if environment == Environment::Production => {
                return Err(ConfigError::Missing("TOTP_ENCRYPTION_KEY"));
            }
            None => SecretKey(DEV_TOTP_KEY),
        };

        let billing = BillingConfig {
            trial_days: parse_or("TRIAL_DAYS", &get, 14)?,
            pro_price_cents: parse_or("PRO_PRICE_CENTS", &get, 4900)?,
            currency: get("BILLING_CURRENCY").unwrap_or_else(|| "PEN".into()),
            payment_instructions: get("BILLING_PAYMENT_INSTRUCTIONS")
                .map(|s| s.trim().replace("\\n", "\n"))
                .filter(|s| !s.is_empty()),
        };
        if billing.trial_days > 90 {
            return Err(ConfigError::Invalid {
                name: "TRIAL_DAYS",
                reason: "debe estar entre 0 y 90".into(),
            });
        }
        if billing.pro_price_cents < 0 {
            return Err(ConfigError::Invalid {
                name: "PRO_PRICE_CENTS",
                reason: "no puede ser negativo".into(),
            });
        }
        if billing.currency.len() != 3 || !billing.currency.bytes().all(|b| b.is_ascii_uppercase())
        {
            return Err(ConfigError::Invalid {
                name: "BILLING_CURRENCY",
                reason: "debe ser un código ISO 4217 en mayúsculas (p. ej. PEN)".into(),
            });
        }

        Ok(Self {
            environment,
            bind_addr,
            database_url,
            database_max_connections,
            cors_allowed_origins,
            request_timeout: Duration::from_secs(timeout_secs),
            log_format,
            app_public_url,
            cookie_secure,
            trust_proxy_headers,
            smtp,
            totp_key,
            billing,
        })
    }
}

fn parse_key(raw: &str) -> Option<[u8; 32]> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    STANDARD.decode(raw.trim()).ok()?.try_into().ok()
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
    fn production_requires_secure_cookies_and_smtp_tls() {
        let base = [("DATABASE_URL", "postgres://x"), ("APP_ENV", "production")];
        let err = Config::from_lookup(lookup(&[base[0], base[1], ("COOKIE_SECURE", "false")]))
            .unwrap_err();
        assert!(matches!(err, ConfigError::Invalid { name: "COOKIE_SECURE", .. }));

        let err = Config::from_lookup(lookup(&base)).unwrap_err();
        assert!(matches!(err, ConfigError::Invalid { name: "SMTP_TLS", .. }));

        let key = ("TOTP_ENCRYPTION_KEY", "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=");
        assert!(Config::from_lookup(lookup(&[base[0], base[1], ("SMTP_TLS", "tls"), key])).is_ok());
    }

    #[test]
    fn production_requires_a_valid_totp_key() {
        let base =
            [("DATABASE_URL", "postgres://x"), ("APP_ENV", "production"), ("SMTP_TLS", "tls")];
        let err = Config::from_lookup(lookup(&base)).unwrap_err();
        assert!(matches!(err, ConfigError::Missing("TOTP_ENCRYPTION_KEY")));

        let short = ("TOTP_ENCRYPTION_KEY", "c2hvcnQ=");
        let err = Config::from_lookup(lookup(&[base[0], base[1], base[2], short])).unwrap_err();
        assert!(matches!(err, ConfigError::Invalid { name: "TOTP_ENCRYPTION_KEY", .. }));

        let key = "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=";
        let cfg =
            Config::from_lookup(lookup(&[base[0], base[1], base[2], ("TOTP_ENCRYPTION_KEY", key)]))
                .unwrap();
        assert_eq!(&cfg.totp_key.0, b"0123456789abcdef0123456789abcdef");
        assert!(!format!("{cfg:?}").contains(key));
    }

    #[test]
    fn billing_defaults_and_validation() {
        let cfg = Config::from_lookup(lookup(&[("DATABASE_URL", "postgres://x")])).unwrap();
        assert_eq!(cfg.billing.trial_days, 14);
        assert_eq!(cfg.billing.pro_price_cents, 4900);
        assert_eq!(cfg.billing.currency, "PEN");
        assert!(cfg.billing.payment_instructions.is_none());

        let cfg = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("BILLING_PAYMENT_INSTRUCTIONS", "Yape: 999 999 999\\nTitular: Ana"),
        ]))
        .unwrap();
        assert_eq!(
            cfg.billing.payment_instructions.as_deref(),
            Some("Yape: 999 999 999\nTitular: Ana")
        );

        for (name, value) in
            [("TRIAL_DAYS", "91"), ("PRO_PRICE_CENTS", "-1"), ("BILLING_CURRENCY", "soles")]
        {
            let err =
                Config::from_lookup(lookup(&[("DATABASE_URL", "postgres://x"), (name, value)]))
                    .unwrap_err();
            assert!(matches!(err, ConfigError::Invalid { name: n, .. } if n == name), "{name}");
        }
    }

    #[test]
    fn debug_redacts_smtp_password() {
        let cfg = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("SMTP_PASSWORD", "smtp-secret"),
        ]))
        .unwrap();
        assert!(!format!("{cfg:?}").contains("smtp-secret"));
    }

    #[test]
    fn debug_redacts_database_url() {
        let cfg =
            Config::from_lookup(lookup(&[("DATABASE_URL", "postgres://u:secret@h/db")])).unwrap();
        assert!(!format!("{cfg:?}").contains("secret"));
    }
}
