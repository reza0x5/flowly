use chrono::{NaiveDate, Utc};
use chrono_tz::Tz;
use std::{fmt, net::IpAddr, path::PathBuf};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Production,
}

impl fmt::Display for AppEnv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Development => f.write_str("development"),
            Self::Production => f.write_str("production"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub app_env: AppEnv,
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub session_cookie_name: String,
    pub session_ttl_hours: i64,
    pub session_cookie_secure: bool,
    /// When false, only the first user of an empty database can register.
    pub allow_registration: bool,
    pub frontend_dist_path: PathBuf,
    pub app_timezone: Tz,
    pub trusted_origins: Vec<String>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("{0} is required")]
    Missing(&'static str),
    #[error("{key} is invalid: {reason}")]
    Invalid { key: &'static str, reason: String },
}

impl ConfigError {
    fn invalid(key: &'static str, reason: impl Into<String>) -> Self {
        Self::Invalid {
            key,
            reason: reason.into(),
        }
    }
}

impl Config {
    /// Loads and validates configuration from process environment variables.
    /// Error messages never include configured values.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_source(|key| std::env::var(key).ok())
    }

    /// Today's calendar date in `APP_TIMEZONE`.
    pub fn today(&self) -> NaiveDate {
        Utc::now().with_timezone(&self.app_timezone).date_naive()
    }

    fn from_source(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let required = |key: &'static str| -> Result<String, ConfigError> {
            get(key)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .ok_or(ConfigError::Missing(key))
        };
        let optional = |key: &'static str, default: &str| -> Result<String, ConfigError> {
            match get(key) {
                None => Ok(default.to_string()),
                Some(value) => {
                    let value = value.trim().to_string();
                    if value.is_empty() {
                        Err(ConfigError::invalid(key, "must not be empty"))
                    } else {
                        Ok(value)
                    }
                }
            }
        };

        let app_env = match optional("APP_ENV", "development")?.as_str() {
            "development" => AppEnv::Development,
            "production" => AppEnv::Production,
            _ => {
                return Err(ConfigError::invalid(
                    "APP_ENV",
                    "must be development or production",
                ));
            }
        };

        let host = optional("APP_HOST", "127.0.0.1")?;
        host.parse::<IpAddr>()
            .map_err(|_| ConfigError::invalid("APP_HOST", "must be an IP address"))?;

        let port = optional("APP_PORT", "8080")?
            .parse::<u16>()
            .ok()
            .filter(|port| *port != 0)
            .ok_or_else(|| ConfigError::invalid("APP_PORT", "must be a valid TCP port"))?;

        let database_url = required("DATABASE_URL")?;
        if !database_url.starts_with("postgres://") && !database_url.starts_with("postgresql://") {
            return Err(ConfigError::invalid(
                "DATABASE_URL",
                "must be a postgres:// or postgresql:// URL",
            ));
        }

        let session_cookie_name = optional("SESSION_COOKIE_NAME", "flowly_session")?;
        if !session_cookie_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(ConfigError::invalid(
                "SESSION_COOKIE_NAME",
                "must contain only letters, digits, '_' or '-'",
            ));
        }

        let session_ttl_hours = optional("SESSION_TTL_HOURS", "168")?
            .parse::<i64>()
            .ok()
            .filter(|hours| *hours > 0)
            .ok_or_else(|| {
                ConfigError::invalid("SESSION_TTL_HOURS", "must be a positive integer")
            })?;

        let flag = |key: &'static str, default: bool| -> Result<bool, ConfigError> {
            match optional(key, if default { "true" } else { "false" })?.as_str() {
                "true" => Ok(true),
                "false" => Ok(false),
                _ => Err(ConfigError::invalid(key, "must be true or false")),
            }
        };

        // Lets a private network run without TLS, but only as an explicit choice.
        let require_https = app_env == AppEnv::Production && !flag("ALLOW_INSECURE_HTTP", false)?;
        let allow_registration = flag("ALLOW_REGISTRATION", false)?;

        let session_cookie_secure = flag("SESSION_COOKIE_SECURE", require_https)?;
        if require_https && !session_cookie_secure {
            return Err(ConfigError::invalid(
                "SESSION_COOKIE_SECURE",
                "must be true when APP_ENV=production",
            ));
        }

        let frontend_dist_path = PathBuf::from(optional("FRONTEND_DIST_PATH", "../frontend/dist")?);

        let app_timezone = optional("APP_TIMEZONE", "Asia/Jakarta")?
            .parse::<Tz>()
            .map_err(|_| ConfigError::invalid("APP_TIMEZONE", "must be a valid IANA timezone"))?;

        let trusted_origins_str = required("TRUSTED_ORIGINS")?;
        // Validate: comma-separated, each origin normalized lowercase scheme/host,
        // optional valid port, no path/query/fragment/wildcard/userinfo/trailing slash.
        let mut validated = Vec::new();
        for origin in trusted_origins_str.split(',') {
            let origin = origin.trim();
            if origin.is_empty() {
                return Err(ConfigError::invalid(
                    "TRUSTED_ORIGINS",
                    "must contain at least one non-empty origin",
                ));
            }
            let lowered = origin.to_lowercase();
            // Reject wildcards, userinfo, paths (beyond authority), queries, fragments
            // Allow: scheme://host[:port] or bare host[:port]
            // Check for disallowed characters in the full string
            if lowered.contains('*')
                || lowered.contains('{')
                || lowered.contains('}')
                || lowered.contains('@')
            {
                return Err(ConfigError::invalid(
                    "TRUSTED_ORIGINS",
                    "must not contain wildcards or userinfo",
                ));
            }
            // After stripping scheme, the remainder must not contain / ? #
            let remainder = lowered
                .strip_prefix("http://")
                .or_else(|| lowered.strip_prefix("https://"))
                .unwrap_or(&lowered);
            if remainder.contains('/') || remainder.contains('?') || remainder.contains('#') {
                return Err(ConfigError::invalid(
                    "TRUSTED_ORIGINS",
                    "must not contain paths, queries, or fragments",
                ));
            }
            validated.push(lowered);
        }
        // Require at least one origin
        if validated.is_empty() {
            return Err(ConfigError::invalid(
                "TRUSTED_ORIGINS",
                "must contain at least one non-empty origin",
            ));
        }

        let config = Self {
            app_env,
            host,
            port,
            database_url,
            session_cookie_name,
            session_ttl_hours,
            session_cookie_secure,
            allow_registration,
            frontend_dist_path,
            app_timezone,
            trusted_origins: validated.into_iter().collect(),
        };

        // Production requires https:// origins
        if require_https {
            for origin in &config.trusted_origins {
                if !origin.starts_with("https://") {
                    return Err(ConfigError::invalid(
                        "TRUSTED_ORIGINS",
                        "production requires https:// origins, or ALLOW_INSECURE_HTTP=true on a private network",
                    ));
                }
            }
        }

        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_from(pairs: &[(&str, &str)]) -> Result<Config, ConfigError> {
        Config::from_source(|key| {
            pairs
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn applies_documented_defaults_when_only_database_url_is_set() {
        let config = config_from(&[
            (
                "DATABASE_URL",
                "postgres://flowly:change-me@localhost/flowly",
            ),
            (
                "TRUSTED_ORIGINS",
                "http://localhost:4321,http://127.0.0.1:4321",
            ),
        ])
        .expect("valid config");

        assert_eq!(config.app_env, AppEnv::Development);
        assert_eq!(config.host, "127.0.0.1");
        assert_eq!(config.port, 8080);
        assert_eq!(config.session_cookie_name, "flowly_session");
        assert_eq!(config.session_ttl_hours, 168);
        assert!(!config.session_cookie_secure);
        assert_eq!(config.frontend_dist_path, PathBuf::from("../frontend/dist"));
        assert_eq!(config.app_timezone, chrono_tz::Asia::Jakarta);
        assert_eq!(config.trusted_origins.len(), 2);
    }

    #[test]
    fn rejects_invalid_timezone() {
        let error = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("APP_TIMEZONE", "Mars/Olympus"),
        ])
        .expect_err("invalid timezone");
        assert_eq!(
            error.to_string(),
            "APP_TIMEZONE is invalid: must be a valid IANA timezone"
        );
    }

    #[test]
    fn rejects_missing_database_url_without_echoing_values() {
        let error = config_from(&[]).expect_err("missing database url");
        assert_eq!(error, ConfigError::Missing("DATABASE_URL"));
    }

    #[test]
    fn rejects_non_postgres_database_url() {
        let error = config_from(&[("DATABASE_URL", "mysql://user:secret@localhost/db")])
            .expect_err("invalid scheme");
        assert_eq!(
            error,
            ConfigError::Invalid {
                key: "DATABASE_URL",
                reason: "must be a postgres:// or postgresql:// URL".to_string(),
            }
        );
        assert!(!error.to_string().contains("secret"));
    }

    #[test]
    fn rejects_invalid_port_and_ttl() {
        for value in ["0", "70000", "abc"] {
            let error = config_from(&[
                ("DATABASE_URL", "postgres://localhost/flowly"),
                ("APP_PORT", value),
            ])
            .expect_err("invalid port");
            assert_eq!(
                error.to_string(),
                "APP_PORT is invalid: must be a valid TCP port"
            );
        }

        for value in ["0", "-1", "forever"] {
            let error = config_from(&[
                ("DATABASE_URL", "postgres://localhost/flowly"),
                ("SESSION_TTL_HOURS", value),
            ])
            .expect_err("invalid ttl");
            assert_eq!(
                error.to_string(),
                "SESSION_TTL_HOURS is invalid: must be a positive integer"
            );
        }
    }

    #[test]
    fn rejects_unknown_environment_and_non_boolean_cookie_flag() {
        let error = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("APP_ENV", "staging"),
        ])
        .expect_err("invalid env");
        assert_eq!(
            error.to_string(),
            "APP_ENV is invalid: must be development or production"
        );

        let error = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("SESSION_COOKIE_SECURE", "yes"),
        ])
        .expect_err("invalid bool");
        assert_eq!(
            error.to_string(),
            "SESSION_COOKIE_SECURE is invalid: must be true or false"
        );
    }

    #[test]
    fn plain_http_in_production_is_an_explicit_choice() {
        let base = [
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("TRUSTED_ORIGINS", "http://192.168.1.10:8080"),
        ];
        assert!(config_from(&base).is_err());
        let config = config_from(&[&base[..], &[("ALLOW_INSECURE_HTTP", "true")]].concat())
            .expect("explicitly allowed");
        assert!(!config.session_cookie_secure);

        let https = [
            base[0],
            base[1],
            ("TRUSTED_ORIGINS", "https://flowly.example.com"),
        ];
        assert!(config_from(&https).expect("https").session_cookie_secure);
    }

    #[test]
    fn production_requires_secure_cookie() {
        let insecure = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("APP_ENV", "production"),
            ("SESSION_COOKIE_SECURE", "false"),
            ("TRUSTED_ORIGINS", "https://example.com"),
        ])
        .expect_err("insecure production cookie");
        assert_eq!(
            insecure.to_string(),
            "SESSION_COOKIE_SECURE is invalid: must be true when APP_ENV=production"
        );

        let secure = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("APP_ENV", "production"),
            ("SESSION_COOKIE_SECURE", "true"),
            ("TRUSTED_ORIGINS", "https://example.com"),
        ])
        .expect("valid production config");
        assert_eq!(secure.app_env, AppEnv::Production);
        assert!(secure.session_cookie_secure);
    }

    #[test]
    fn rejects_empty_optional_values_instead_of_silently_defaulting() {
        let error = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("SESSION_COOKIE_NAME", ""),
        ])
        .expect_err("empty cookie name");
        assert_eq!(
            error.to_string(),
            "SESSION_COOKIE_NAME is invalid: must not be empty"
        );
    }

    #[test]
    fn validates_trusted_origins_nonempty() {
        let error = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("TRUSTED_ORIGINS", ""),
        ])
        .expect_err("empty trusted origins");
        assert_eq!(error.to_string(), "TRUSTED_ORIGINS is required");
    }

    #[test]
    fn validates_trusted_origins_production_requires_https() {
        let error = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("APP_ENV", "production"),
            ("SESSION_COOKIE_SECURE", "true"),
            ("TRUSTED_ORIGINS", "http://localhost:4321"),
        ])
        .expect_err("prod must require https");
        assert_eq!(
            error.to_string(),
            "TRUSTED_ORIGINS is invalid: production requires https:// origins, or ALLOW_INSECURE_HTTP=true on a private network"
        );
    }

    #[test]
    fn validates_trusted_origins_dev_allows_http() {
        let config = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("APP_ENV", "development"),
            (
                "TRUSTED_ORIGINS",
                "http://localhost:4321,http://127.0.0.1:4321",
            ),
        ])
        .expect("dev trusted origins valid");
        assert_eq!(config.trusted_origins.len(), 2);
        assert!(
            config
                .trusted_origins
                .contains(&"http://localhost:4321".to_string())
        );
        assert!(
            config
                .trusted_origins
                .contains(&"http://127.0.0.1:4321".to_string())
        );
    }

    #[test]
    fn validates_trusted_origins_rejects_wildcards() {
        let error = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("TRUSTED_ORIGINS", "http://localhost:4321,*"),
        ])
        .expect_err("wildcards rejected");
        assert_eq!(
            error.to_string(),
            "TRUSTED_ORIGINS is invalid: must not contain wildcards or userinfo"
        );
    }

    #[test]
    fn validates_trusted_origins_rejects_paths() {
        let error = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("TRUSTED_ORIGINS", "http://localhost:4321/path"),
        ])
        .expect_err("paths rejected");
        assert_eq!(
            error.to_string(),
            "TRUSTED_ORIGINS is invalid: must not contain paths, queries, or fragments"
        );
    }

    #[test]
    fn validates_trusted_origins_rejects_userinfo() {
        let error = config_from(&[
            ("DATABASE_URL", "postgres://localhost/flowly"),
            ("TRUSTED_ORIGINS", "http://user@localhost:4321"),
        ])
        .expect_err("userinfo rejected");
        assert_eq!(
            error.to_string(),
            "TRUSTED_ORIGINS is invalid: must not contain wildcards or userinfo"
        );
    }
}
