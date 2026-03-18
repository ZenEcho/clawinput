use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tauri::{Manager, Runtime};

use crate::ai::types::AiResult;
use crate::model_config::{ModelConfigStoreFile, MODEL_CONFIGS_FILE_NAME};

const SETTINGS_FILE_NAME: &str = "settings.json";
const HISTORY_FILE_NAME: &str = "history.json";
const ASSISTANT_STATE_FILE_NAME: &str = "assistant-state.json";
const DEFAULT_PROVIDER: &str = "mock";
const DEFAULT_MODEL: &str = "gpt-4o-mini";
const DEFAULT_TIMEOUT_MS: u64 = 15_000;
const DEFAULT_MAX_RESULTS: usize = 3;
const DEFAULT_SUGGESTION_AUTO_TRIGGER: bool = false;
const DEFAULT_SUGGESTION_PAUSE_MS: u64 = 1_600;
const MAX_HISTORY_ITEMS: usize = 30;
const MIN_TIMEOUT_MS: u64 = 1_000;
const MAX_TIMEOUT_MS: u64 = 120_000;
const MIN_MAX_RESULTS: usize = 1;
const MAX_MAX_RESULTS: usize = 10;
const MIN_SUGGESTION_PAUSE_MS: u64 = 900;
const MAX_SUGGESTION_PAUSE_MS: u64 = 8_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub provider: String,
    pub model: String,
    pub timeout_ms: u64,
    pub max_results: usize,
    pub restore_clipboard: bool,
    pub remember_last_action: bool,
    pub suggestion_auto_trigger: bool,
    pub suggestion_pause_ms: u64,
}

impl AppSettings {
    pub fn defaults_from_env() -> Self {
        Self {
            provider: normalize_provider(nonempty_env("CLAWINPUT_PROVIDER").as_deref()),
            model: nonempty_env("OPENAI_MODEL").unwrap_or_else(|| String::from(DEFAULT_MODEL)),
            timeout_ms: parse_env_u64("CLAWINPUT_TIMEOUT_MS")
                .or_else(|| parse_env_u64("OPENAI_TIMEOUT_MS"))
                .unwrap_or(DEFAULT_TIMEOUT_MS),
            max_results: parse_env_usize("CLAWINPUT_MAX_RESULTS")
                .or_else(|| parse_env_usize("OPENAI_MAX_RESULTS"))
                .unwrap_or(DEFAULT_MAX_RESULTS),
            restore_clipboard: parse_env_bool("CLAWINPUT_RESTORE_CLIPBOARD").unwrap_or(true),
            remember_last_action: parse_env_bool("CLAWINPUT_REMEMBER_LAST_ACTION").unwrap_or(true),
            suggestion_auto_trigger: parse_env_bool("CLAWINPUT_SUGGESTION_AUTO_TRIGGER")
                .unwrap_or(DEFAULT_SUGGESTION_AUTO_TRIGGER),
            suggestion_pause_ms: parse_env_u64("CLAWINPUT_SUGGESTION_PAUSE_MS")
                .unwrap_or(DEFAULT_SUGGESTION_PAUSE_MS),
        }
        .sanitize()
    }

    pub fn sanitize(self) -> Self {
        let model = self.model.trim().to_string();

        Self {
            provider: normalize_provider(Some(&self.provider)),
            model: if model.is_empty() {
                String::from(DEFAULT_MODEL)
            } else {
                model
            },
            timeout_ms: self.timeout_ms.clamp(MIN_TIMEOUT_MS, MAX_TIMEOUT_MS),
            max_results: self.max_results.clamp(MIN_MAX_RESULTS, MAX_MAX_RESULTS),
            restore_clipboard: self.restore_clipboard,
            remember_last_action: self.remember_last_action,
            suggestion_auto_trigger: self.suggestion_auto_trigger,
            suggestion_pause_ms: self
                .suggestion_pause_ms
                .clamp(MIN_SUGGESTION_PAUSE_MS, MAX_SUGGESTION_PAUSE_MS),
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self::defaults_from_env()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AssistantStateFile {
    pub last_action: Option<String>,
    pub last_suggestion_action: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub timestamp: u64,
    pub input_text: String,
    pub action_id: String,
    pub results: Vec<AiResult>,
}

impl HistoryEntry {
    pub fn new(input_text: String, action_id: String, results: Vec<AiResult>) -> Self {
        Self {
            timestamp: current_timestamp_ms(),
            input_text,
            action_id,
            results,
        }
    }
}

pub struct LoadedPersistence {
    pub storage: AppPersistence,
    pub settings: AppSettings,
    pub assistant_state: AssistantStateFile,
    pub history: Vec<HistoryEntry>,
    pub model_config_store: ModelConfigStoreFile,
}

pub struct AppPersistence {
    settings_path: PathBuf,
    history_path: PathBuf,
    assistant_state_path: PathBuf,
    model_configs_path: PathBuf,
}

impl AppPersistence {
    pub fn initialize<R: Runtime>(app: &tauri::AppHandle<R>) -> Result<LoadedPersistence, String> {
        let settings_dir = app.path().app_config_dir().map_err(|error| {
            format!("Unable to resolve the ClawInput config directory: {error}")
        })?;
        let data_dir = app
            .path()
            .app_local_data_dir()
            .map_err(|error| format!("Unable to resolve the ClawInput data directory: {error}"))?;

        fs::create_dir_all(&settings_dir)
            .map_err(|error| format!("Unable to create the config directory: {error}"))?;
        fs::create_dir_all(&data_dir)
            .map_err(|error| format!("Unable to create the data directory: {error}"))?;

        let storage = Self {
            settings_path: settings_dir.join(SETTINGS_FILE_NAME),
            history_path: data_dir.join(HISTORY_FILE_NAME),
            assistant_state_path: data_dir.join(ASSISTANT_STATE_FILE_NAME),
            model_configs_path: settings_dir.join(MODEL_CONFIGS_FILE_NAME),
        };

        let settings = storage
            .load_or_create_json(&storage.settings_path, AppSettings::defaults_from_env())?
            .sanitize();
        storage.write_json(&storage.settings_path, &settings)?;

        let assistant_state = storage
            .load_or_create_json(&storage.assistant_state_path, AssistantStateFile::default())?;

        let mut history =
            storage.load_or_create_json(&storage.history_path, Vec::<HistoryEntry>::new())?;
        history.sort_by(|left, right| right.timestamp.cmp(&left.timestamp));
        trim_history(&mut history);
        storage.write_json(&storage.history_path, &history)?;

        let model_config_store = storage
            .load_or_create_json(&storage.model_configs_path, ModelConfigStoreFile::default())?
            .sanitize();
        storage.write_json(&storage.model_configs_path, &model_config_store)?;

        Ok(LoadedPersistence {
            storage,
            settings,
            assistant_state,
            history,
            model_config_store,
        })
    }

    pub fn save_history(&self, history: &[HistoryEntry]) -> Result<(), String> {
        self.write_json(&self.history_path, history)
    }

    pub fn clear_history(&self) -> Result<(), String> {
        self.write_json(&self.history_path, &Vec::<HistoryEntry>::new())
    }

    pub fn save_assistant_state(&self, assistant_state: &AssistantStateFile) -> Result<(), String> {
        self.write_json(&self.assistant_state_path, assistant_state)
    }

    pub fn save_model_config_store(
        &self,
        model_config_store: &ModelConfigStoreFile,
    ) -> Result<(), String> {
        self.write_json(&self.model_configs_path, model_config_store)
    }

    fn load_or_create_json<T>(&self, path: &Path, default_value: T) -> Result<T, String>
    where
        T: Clone + DeserializeOwned + Serialize,
    {
        if !path.exists() {
            self.write_json(path, &default_value)?;
            return Ok(default_value);
        }

        let raw = fs::read_to_string(path)
            .map_err(|error| format!("Unable to read {}: {error}", path.display()))?;

        if raw.trim().is_empty() {
            self.write_json(path, &default_value)?;
            return Ok(default_value);
        }

        match serde_json::from_str::<T>(&raw) {
            Ok(value) => Ok(value),
            Err(_) => {
                self.write_json(path, &default_value)?;
                Ok(default_value)
            }
        }
    }

    fn write_json<T>(&self, path: &Path, value: &T) -> Result<(), String>
    where
        T: ?Sized + Serialize,
    {
        let serialized = serde_json::to_string_pretty(value)
            .map_err(|error| format!("Unable to serialize {}: {error}", path.display()))?;
        fs::write(path, serialized)
            .map_err(|error| format!("Unable to write {}: {error}", path.display()))
    }
}

pub fn trim_history(history: &mut Vec<HistoryEntry>) {
    if history.len() > MAX_HISTORY_ITEMS {
        history.truncate(MAX_HISTORY_ITEMS);
    }
}

fn current_timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn normalize_provider(value: Option<&str>) -> String {
    match value
        .unwrap_or(DEFAULT_PROVIDER)
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "openai" => String::from("openai"),
        _ => String::from(DEFAULT_PROVIDER),
    }
}

fn nonempty_env(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn parse_env_u64(key: &str) -> Option<u64> {
    nonempty_env(key).and_then(|value| value.parse::<u64>().ok())
}

fn parse_env_usize(key: &str) -> Option<usize> {
    nonempty_env(key).and_then(|value| value.parse::<usize>().ok())
}

fn parse_env_bool(key: &str) -> Option<bool> {
    nonempty_env(key).and_then(|value| match value.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        trim_history, AppSettings, HistoryEntry, DEFAULT_MAX_RESULTS, DEFAULT_MODEL,
        DEFAULT_PROVIDER, MAX_HISTORY_ITEMS, MAX_MAX_RESULTS, MAX_TIMEOUT_MS,
        MAX_SUGGESTION_PAUSE_MS, MIN_SUGGESTION_PAUSE_MS, MIN_TIMEOUT_MS,
    };
    use crate::ai::types::AiResult;

    #[test]
    fn sanitize_replaces_invalid_or_empty_settings() {
        let settings = AppSettings {
            provider: String::from("unsupported"),
            model: String::from("   "),
            timeout_ms: 10,
            max_results: 0,
            restore_clipboard: false,
            remember_last_action: false,
            suggestion_auto_trigger: true,
            suggestion_pause_ms: 10,
        }
        .sanitize();

        assert_eq!(settings.provider, DEFAULT_PROVIDER);
        assert_eq!(settings.model, DEFAULT_MODEL);
        assert_eq!(settings.timeout_ms, MIN_TIMEOUT_MS);
        assert_eq!(settings.max_results, 1);
        assert!(!settings.restore_clipboard);
        assert!(!settings.remember_last_action);
        assert!(settings.suggestion_auto_trigger);
        assert_eq!(settings.suggestion_pause_ms, MIN_SUGGESTION_PAUSE_MS);
    }

    #[test]
    fn sanitize_accepts_known_provider_and_clamps_upper_bounds() {
        let settings = AppSettings {
            provider: String::from("OPENAI"),
            model: String::from("gpt-4.1"),
            timeout_ms: MAX_TIMEOUT_MS * 2,
            max_results: MAX_MAX_RESULTS * 2,
            restore_clipboard: true,
            remember_last_action: true,
            suggestion_auto_trigger: false,
            suggestion_pause_ms: MAX_SUGGESTION_PAUSE_MS * 2,
        }
        .sanitize();

        assert_eq!(settings.provider, "openai");
        assert_eq!(settings.model, "gpt-4.1");
        assert_eq!(settings.timeout_ms, MAX_TIMEOUT_MS);
        assert_eq!(settings.max_results, MAX_MAX_RESULTS);
        assert!(settings.restore_clipboard);
        assert!(settings.remember_last_action);
        assert_eq!(settings.suggestion_pause_ms, MAX_SUGGESTION_PAUSE_MS);
    }

    #[test]
    fn trim_history_keeps_only_latest_items() {
        let mut history: Vec<HistoryEntry> = (0..(MAX_HISTORY_ITEMS + 5))
            .map(|index| HistoryEntry {
                timestamp: index as u64,
                input_text: format!("input-{index}"),
                action_id: String::from("rewrite_formal"),
                results: vec![AiResult {
                    text: format!("result-{index}"),
                    label: None,
                }],
            })
            .collect();

        trim_history(&mut history);

        assert_eq!(history.len(), MAX_HISTORY_ITEMS);
        assert_eq!(history.first().map(|entry| entry.timestamp), Some(0));
        assert_eq!(
            history.last().map(|entry| entry.timestamp),
            Some((MAX_HISTORY_ITEMS - 1) as u64)
        );
    }

    #[test]
    fn default_settings_are_sanitized() {
        let settings = AppSettings::default();

        assert!(!settings.provider.trim().is_empty());
        assert!(!settings.model.trim().is_empty());
        assert!(settings.timeout_ms >= MIN_TIMEOUT_MS);
        assert!(settings.timeout_ms <= MAX_TIMEOUT_MS);
        assert!(settings.max_results >= 1);
        assert!(settings.max_results <= DEFAULT_MAX_RESULTS.max(MAX_MAX_RESULTS));
        assert!(settings.suggestion_pause_ms >= MIN_SUGGESTION_PAUSE_MS);
        assert!(settings.suggestion_pause_ms <= MAX_SUGGESTION_PAUSE_MS);
    }
}
