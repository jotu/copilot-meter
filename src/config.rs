use std::path::Path;

use serde::{Deserialize, Serialize};

/// User settings, stored as `config.json` next to the database.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    /// Included AI credits per month on your Copilot plan.
    pub monthly_allowance_credits: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            monthly_allowance_credits: 7000.0,
        }
    }
}

impl Config {
    /// Read `config.json` from `dir`, writing the defaults there first if it doesn't exist.
    pub fn load_or_create(dir: &Path) -> std::io::Result<Self> {
        let path = dir.join("config.json");
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|e| std::io::Error::other(format!("{}: {e}", path.display()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let config = Self::default();
                std::fs::write(&path, serde_json::to_string_pretty(&config).unwrap())?;
                Ok(config)
            }
            Err(e) => Err(e),
        }
    }
}
