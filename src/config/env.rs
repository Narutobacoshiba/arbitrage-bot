use serde::Deserialize;
use std::env;
use std::fmt;

use crate::config::enums::Environment;

#[derive(Deserialize, Debug)]
pub struct EnvConfig {
    pub environment: Environment,
    pub database_url: String,
}

#[derive(Debug)]
pub enum ConfigError {
    MissingEnv(String),
    InvalidEnv(envy::Error),
    ValidationError(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::MissingEnv(var) => {
                write!(f, "Missing required environment variable: {}", var)
            }
            ConfigError::InvalidEnv(err) => write!(f, "Invalid environment configuration: {}", err),
            ConfigError::ValidationError(msg) => {
                write!(f, "Configuration validation error: {}", msg)
            }
        }
    }
}

impl std::error::Error for ConfigError {}

pub fn load_config() -> Result<EnvConfig, ConfigError> {
    dotenvy::dotenv().ok();

    for var in ["DATABASE_URL", "ENVIRONMENT"] {
        if env::var(var).is_err() {
            return Err(ConfigError::MissingEnv(var.to_string()));
        }
    }

    let config = envy::from_env::<EnvConfig>().map_err(ConfigError::InvalidEnv)?;

    if !config.database_url.starts_with("postgres://") {
        return Err(ConfigError::ValidationError(
            "DATABASE_URL must start with 'postgres://'".into(),
        ));
    }

    Ok(config)
}
