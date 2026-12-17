use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::model::{Config, SCHEMA_VERSION};

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("No pude leer o escribir la configuración: {0}")]
    Io(#[from] io::Error),
    #[error("La configuración no es un archivo válido: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("La configuración usa la versión {found} y esta app solo entiende la {expected}")]
    UnsupportedVersion { found: u32, expected: u32 },
}

pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Result<Option<Config>, StoreError> {
        let raw = match fs::read_to_string(&self.path) {
            Ok(raw) => raw,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        let config: Config = serde_json::from_str(&raw)?;
        if config.schema_version != SCHEMA_VERSION {
            return Err(StoreError::UnsupportedVersion {
                found: config.schema_version,
                expected: SCHEMA_VERSION,
            });
        }
        Ok(Some(config))
    }

    pub fn save(&self, config: &Config) -> Result<(), StoreError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(config)?;
        let temp = self.path.with_extension("json.tmp");
        fs::write(&temp, json)?;
        fs::rename(&temp, &self.path)?;
        Ok(())
    }

    pub fn quarantine(&self) -> Result<PathBuf, StoreError> {
        let backup = self.path.with_extension("damaged.json");
        fs::rename(&self.path, &backup)?;
        Ok(backup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Action, Automation, Trigger};

    fn temp_store(tag: &str) -> ConfigStore {
        let dir = std::env::temp_dir().join(format!("atajo-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        ConfigStore::new(dir.join("config.json"))
    }

    fn sample_config() -> Config {
        Config {
            settings: crate::model::Settings {
                launch_at_startup: true,
            },
            automations: vec![Automation {
                id: "a1".into(),
                name: "Saludo".into(),
                enabled: true,
                trigger: Trigger::Hotkey {
                    combo: "Ctrl+Alt+S".into(),
                },
                actions: vec![Action::TypeText {
                    text: "Hola".into(),
                }],
            }],
            ..Config::default()
        }
    }

    #[test]
    fn missing_file_loads_as_none() {
        let store = temp_store("missing");
        assert!(store.load().unwrap().is_none());
    }

    #[test]
    fn save_creates_folder_and_roundtrips() {
        let store = temp_store("roundtrip");
        let config = sample_config();
        store.save(&config).unwrap();
        assert_eq!(store.load().unwrap(), Some(config));
        assert!(!store.path().with_extension("json.tmp").exists());
    }

    #[test]
    fn saving_twice_replaces_previous_file() {
        let store = temp_store("replace");
        store.save(&sample_config()).unwrap();
        let empty = Config::default();
        store.save(&empty).unwrap();
        assert_eq!(store.load().unwrap(), Some(empty));
    }

    #[test]
    fn malformed_file_is_an_error_and_can_be_quarantined() {
        let store = temp_store("malformed");
        fs::create_dir_all(store.path().parent().unwrap()).unwrap();
        fs::write(store.path(), "{ esto no es json").unwrap();
        assert!(matches!(store.load(), Err(StoreError::Parse(_))));
        let backup = store.quarantine().unwrap();
        assert!(backup.exists());
        assert!(store.load().unwrap().is_none());
    }

    #[test]
    fn newer_schema_version_is_rejected() {
        let store = temp_store("version");
        fs::create_dir_all(store.path().parent().unwrap()).unwrap();
        fs::write(store.path(), r#"{"schemaVersion": 99, "automations": []}"#).unwrap();
        assert!(matches!(
            store.load(),
            Err(StoreError::UnsupportedVersion { found: 99, .. })
        ));
    }
}
