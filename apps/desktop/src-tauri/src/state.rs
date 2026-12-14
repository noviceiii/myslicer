use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use myslicer_bambu::{LanClient, MjpegProxy};
use myslicer_core::{new_id, Project};
use serde::{Deserialize, Serialize};

pub struct AppState {
    pub data: Mutex<Data>,
    pub printer: Mutex<Option<LanClient>>,
    pub camera: Mutex<Option<MjpegProxy>>,
}

pub struct Data {
    pub config_path: PathBuf,
    pub secrets_path: PathBuf,
    pub secrets: SecretStore,
    pub config: AppConfig,
    pub session: PathBuf,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub engine_path: Option<String>,
    pub printer_preset: Option<String>,
    pub printers: Vec<SavedPrinter>,
    pub spools: Vec<Spool>,
    pub ams: Vec<AmsLayout>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPrinter {
    pub id: String,
    pub name: String,
    pub host: String,
    pub serial: String,
    pub model: String,
    pub connection: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spool {
    pub id: String,
    pub name: String,
    pub material: String,
    pub color: String,
    pub remaining_grams: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AmsLayout {
    pub printer_serial: String,
    pub slots: Vec<Option<String>>,
}

pub enum SecretStore {
    Keyring,
    File,
}

impl AppState {
    pub fn open() -> Result<Self, String> {
        let dirs = directories::ProjectDirs::from("com", "MySlicer", "MySlicer")
            .ok_or_else(|| "Could not find a configuration directory for MySlicer.".to_string())?;
        let config_dir = dirs.config_dir();
        fs::create_dir_all(config_dir)
            .map_err(|error| format!("Could not create {}: {error}", config_dir.display()))?;
        let config_path = config_dir.join("config.json");
        let secrets_path = config_dir.join("secrets.json");
        let mut warnings = Vec::new();
        let config = load_config(&config_path, &mut warnings);
        let secrets = if keyring_works() {
            SecretStore::Keyring
        } else {
            warnings.push(
                "The system keychain is unavailable. Access codes are stored in a private file in MySlicer's config folder."
                    .into(),
            );
            SecretStore::File
        };
        let session = config_dir.join("session").join(new_id());
        fs::create_dir_all(session.join("models"))
            .map_err(|error| format!("Could not create a working folder: {error}"))?;
        Ok(Self {
            data: Mutex::new(Data {
                config_path,
                secrets_path,
                secrets,
                config,
                session,
                warnings,
            }),
            printer: Mutex::new(None),
            camera: Mutex::new(None),
        })
    }
}

fn load_config(path: &Path, warnings: &mut Vec<String>) -> AppConfig {
    if !path.exists() {
        return AppConfig::default();
    }
    match fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(config) => config,
            Err(error) => {
                warnings.push(format!(
                    "Could not read settings from {}. MySlicer is using defaults and will not overwrite that file until you save a setting. {error}",
                    path.display()
                ));
                AppConfig::default()
            }
        },
        Err(error) => {
            warnings.push(format!(
                "Could not read {}: {error}. MySlicer is using default settings.",
                path.display()
            ));
            AppConfig::default()
        }
    }
}

pub fn save_config(data: &Data) -> Result<(), String> {
    if data
        .warnings
        .iter()
        .any(|warning| warning.contains("will not overwrite"))
    {
        return Err(
            "Settings were not saved because the existing settings file could not be read.".into(),
        );
    }
    let text = serde_json::to_vec_pretty(&data.config)
        .map_err(|error| format!("Could not encode settings: {error}"))?;
    fs::write(&data.config_path, text)
        .map_err(|error| format!("Could not write {}: {error}", data.config_path.display()))
}

fn keyring_works() -> bool {
    match keyring::Entry::new("MySlicer", "availability") {
        Ok(entry) => matches!(entry.get_password(), Ok(_) | Err(keyring::Error::NoEntry)),
        Err(_) => false,
    }
}

pub fn secret_get(data: &Data, account: &str) -> Result<Option<String>, String> {
    match data.secrets {
        SecretStore::Keyring => match keyring::Entry::new("MySlicer", account) {
            Ok(entry) => match entry.get_password() {
                Ok(value) => Ok(Some(value)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(error) => Err(format!("Could not read the keychain: {error}")),
            },
            Err(error) => Err(format!("Could not open the keychain: {error}")),
        },
        SecretStore::File => {
            let map = read_secret_file(&data.secrets_path)?;
            Ok(map.get(account).cloned())
        }
    }
}

pub fn secret_set(data: &Data, account: &str, value: &str) -> Result<(), String> {
    match data.secrets {
        SecretStore::Keyring => {
            let entry = keyring::Entry::new("MySlicer", account)
                .map_err(|error| format!("Could not open the keychain: {error}"))?;
            entry
                .set_password(value)
                .map_err(|error| format!("Could not store a secret in the keychain: {error}"))
        }
        SecretStore::File => {
            let mut map = read_secret_file(&data.secrets_path)?;
            map.insert(account.to_string(), value.to_string());
            write_secret_file(&data.secrets_path, &map)
        }
    }
}

fn read_secret_file(path: &Path) -> Result<std::collections::BTreeMap<String, String>, String> {
    if !path.exists() {
        return Ok(std::collections::BTreeMap::new());
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read stored secrets: {error}"))?;
    serde_json::from_str(&text).map_err(|error| format!("Stored secrets are unreadable: {error}"))
}

fn write_secret_file(
    path: &Path,
    map: &std::collections::BTreeMap<String, String>,
) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(map)
        .map_err(|error| format!("Could not encode secrets: {error}"))?;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|error| format!("Could not write secrets: {error}"))?;
    file.write_all(&text)
        .map_err(|error| format!("Could not write secrets: {error}"))
}

pub fn fresh_project() -> Result<Project, String> {
    Project::default_x2d().map_err(|error| error.to_string())
}
