use std::fmt;

use reqwest::Url;
use serde::{Deserialize, Serialize};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use uuid::Uuid;

use crate::ai::provider::{ProviderConfig, ProviderType};

pub const MODEL_CONFIGS_FILE_NAME: &str = "model_configs.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelProviderType {
    OpenAiCompatible,
}

impl Default for ModelProviderType {
    fn default() -> Self {
        Self::OpenAiCompatible
    }
}

impl ModelProviderType {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::OpenAiCompatible => "OpenAI Compatible",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub id: String,
    pub name: String,
    pub provider_type: ModelProviderType,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl fmt::Debug for ModelConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ModelConfig")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("provider_type", &self.provider_type_name())
            .field("base_url", &self.base_url)
            .field("api_key", &"<redacted>")
            .field("model", &self.model)
            .field("enabled", &self.enabled)
            .field("created_at", &self.created_at)
            .field("updated_at", &self.updated_at)
            .finish()
    }
}

impl ModelConfig {
    pub fn provider_type_name(&self) -> &'static str {
        self.provider_type.display_name()
    }

    pub fn to_provider_config(&self, timeout_ms: u64, max_results: usize) -> ProviderConfig {
        ProviderConfig {
            provider: ProviderType::from_model_provider(self.provider_type),
            base_url: self.base_url.clone(),
            api_key: self.api_key.clone(),
            model: self.model.clone(),
            timeout_ms,
            max_results,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelConfigStoreFile {
    pub active_model_config_id: Option<String>,
    pub configs: Vec<ModelConfig>,
}

impl fmt::Debug for ModelConfigStoreFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ModelConfigStoreFile")
            .field("active_model_config_id", &self.active_model_config_id)
            .field("configs", &self.configs)
            .finish()
    }
}

impl ModelConfigStoreFile {
    pub fn sanitize(mut self) -> Self {
        let mut sanitized = Vec::with_capacity(self.configs.len());
        let mut used_ids = std::collections::HashSet::new();
        let mut used_names = std::collections::HashSet::new();

        for config in self.configs.drain(..) {
            let Some(next) = sanitize_stored_config(config) else {
                continue;
            };

            if !used_ids.insert(next.id.clone()) {
                continue;
            }

            let folded_name = next.name.to_ascii_lowercase();
            if !used_names.insert(folded_name) {
                continue;
            }

            sanitized.push(next);
        }

        sanitized.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
        self.configs = sanitized;

        if self
            .active_model_config_id
            .as_ref()
            .is_some_and(|active_id| !self.configs.iter().any(|config| config.id == *active_id && config.enabled))
        {
            self.active_model_config_id = None;
        }

        self
    }

    pub fn create(&mut self, input: ModelConfigInput) -> Result<ModelConfig, String> {
        let prepared = PreparedModelConfigInput::validate_for_save(&input, &self.configs, None)?;
        let timestamp = current_timestamp();
        let config = ModelConfig {
            id: Uuid::new_v4().to_string(),
            name: prepared.name,
            provider_type: prepared.provider_type,
            base_url: prepared.base_url,
            api_key: prepared.api_key,
            model: prepared.model,
            enabled: prepared.enabled,
            created_at: timestamp.clone(),
            updated_at: timestamp,
        };

        self.configs.insert(0, config.clone());
        Ok(config)
    }

    pub fn update(&mut self, input: ModelConfigUpdateInput) -> Result<ModelConfig, String> {
        let index = self
            .configs
            .iter()
            .position(|config| config.id == input.id)
            .ok_or_else(|| String::from("Model configuration was not found."))?;
        let existing = self.configs[index].clone();
        let prepared =
            PreparedModelConfigInput::validate_for_save(&input.config, &self.configs, Some(&input.id))?;

        let updated = ModelConfig {
            id: existing.id,
            name: prepared.name,
            provider_type: prepared.provider_type,
            base_url: prepared.base_url,
            api_key: prepared.api_key,
            model: prepared.model,
            enabled: prepared.enabled,
            created_at: existing.created_at,
            updated_at: current_timestamp(),
        };

        self.configs[index] = updated.clone();
        self.configs
            .sort_by(|left, right| right.updated_at.cmp(&left.updated_at));

        if !updated.enabled && self.active_model_config_id.as_deref() == Some(updated.id.as_str()) {
            self.active_model_config_id = None;
        }

        Ok(updated)
    }

    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let before = self.configs.len();
        self.configs.retain(|config| config.id != id);
        if self.configs.len() == before {
            return Err(String::from("Model configuration was not found."));
        }

        if self.active_model_config_id.as_deref() == Some(id) {
            self.active_model_config_id = None;
        }

        Ok(())
    }

    pub fn set_active(&mut self, id: &str) -> Result<ModelConfig, String> {
        let config = self
            .configs
            .iter()
            .find(|config| config.id == id)
            .cloned()
            .ok_or_else(|| String::from("Model configuration was not found."))?;

        if !config.enabled {
            return Err(String::from(
                "This model configuration is disabled and cannot be selected.",
            ));
        }

        self.active_model_config_id = Some(config.id.clone());
        Ok(config)
    }

    pub fn list(&self) -> Vec<ModelConfig> {
        self.configs.clone()
    }

    pub fn active(&self) -> Option<ModelConfig> {
        let active_id = self.active_model_config_id.as_deref()?;
        self.configs
            .iter()
            .find(|config| config.id == active_id && config.enabled)
            .cloned()
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ModelConfigInput {
    pub name: String,
    #[serde(default)]
    pub provider_type: ModelProviderType,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

impl fmt::Debug for ModelConfigInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ModelConfigInput")
            .field("name", &self.name)
            .field("provider_type", &self.provider_type)
            .field("base_url", &self.base_url)
            .field("api_key", &"<redacted>")
            .field("model", &self.model)
            .field("enabled", &self.enabled)
            .finish()
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ModelConfigUpdateInput {
    pub id: String,
    pub config: ModelConfigInput,
}

impl fmt::Debug for ModelConfigUpdateInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ModelConfigUpdateInput")
            .field("id", &self.id)
            .field("config", &self.config)
            .finish()
    }
}

#[derive(Debug, Clone)]
pub struct PreparedModelConfigInput {
    pub name: String,
    pub provider_type: ModelProviderType,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub enabled: bool,
}

impl PreparedModelConfigInput {
    pub fn validate_for_connection(input: &ModelConfigInput) -> Result<Self, String> {
        let name = input.name.trim().to_string();
        let api_key = trim_required(&input.api_key, "API key")?;
        let base_url = normalize_base_url(&input.base_url)?;
        let model = input.model.trim().to_string();

        Ok(Self {
            name,
            provider_type: input.provider_type,
            base_url,
            api_key,
            model,
            enabled: input.enabled,
        })
    }

    pub fn validate_for_save(
        input: &ModelConfigInput,
        existing: &[ModelConfig],
        current_id: Option<&str>,
    ) -> Result<Self, String> {
        let prepared = Self::validate_for_connection(input)?;

        if prepared.name.is_empty() {
            return Err(String::from("Config name is required."));
        }

        if prepared.model.is_empty() {
            return Err(String::from("Model is required."));
        }

        let normalized_name = prepared.name.to_ascii_lowercase();
        if existing.iter().any(|config| {
            config.id != current_id.unwrap_or_default()
                && config.name.trim().eq_ignore_ascii_case(normalized_name.as_str())
        }) {
            return Err(String::from(
                "A model configuration with that name already exists.",
            ));
        }

        Ok(prepared)
    }
}

pub fn normalize_base_url(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(String::from("Base URL is required."));
    }

    let mut url = Url::parse(trimmed)
        .map_err(|_| String::from("Base URL must be a valid absolute URL."))?;

    url.set_query(None);
    url.set_fragment(None);

    let mut segments: Vec<String> = url
        .path_segments()
        .map(|parts| {
            parts
                .filter(|part| !part.is_empty())
                .map(String::from)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    if segments.ends_with(&[String::from("chat"), String::from("completions")]) {
        segments.truncate(segments.len().saturating_sub(2));
    } else if segments.last().is_some_and(|segment| segment == "models") {
        segments.pop();
    }

    let normalized_path = if segments.is_empty() {
        String::from("/")
    } else {
        format!("/{}", segments.join("/"))
    };
    url.set_path(&normalized_path);

    let normalized = url.to_string();
    Ok(normalized.trim_end_matches('/').to_string())
}

fn sanitize_stored_config(config: ModelConfig) -> Option<ModelConfig> {
    let id = config.id.trim().to_string();
    let name = config.name.trim().to_string();
    let api_key = config.api_key.trim().to_string();
    let model = config.model.trim().to_string();
    let base_url = normalize_base_url(&config.base_url).ok()?;

    if id.is_empty() || name.is_empty() || api_key.is_empty() || model.is_empty() {
        return None;
    }

    let created_at = if config.created_at.trim().is_empty() {
        current_timestamp()
    } else {
        config.created_at.trim().to_string()
    };
    let updated_at = if config.updated_at.trim().is_empty() {
        created_at.clone()
    } else {
        config.updated_at.trim().to_string()
    };

    Some(ModelConfig {
        id,
        name,
        provider_type: config.provider_type,
        base_url,
        api_key,
        model,
        enabled: config.enabled,
        created_at,
        updated_at,
    })
}

fn trim_required(value: &str, field_name: &str) -> Result<String, String> {
    let trimmed = value.trim().to_string();
    if trimmed.is_empty() {
        Err(format!("{field_name} is required."))
    } else {
        Ok(trimmed)
    }
}

fn current_timestamp() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| String::from("1970-01-01T00:00:00Z"))
}

const fn default_enabled() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::{
        normalize_base_url, ModelConfig, ModelConfigInput, ModelConfigStoreFile,
        ModelConfigUpdateInput, ModelProviderType, PreparedModelConfigInput,
    };

    fn sample_store() -> ModelConfigStoreFile {
        ModelConfigStoreFile {
            active_model_config_id: None,
            configs: vec![ModelConfig {
                id: String::from("cfg-1"),
                name: String::from("Primary"),
                provider_type: ModelProviderType::OpenAiCompatible,
                base_url: String::from("https://example.com/v1"),
                api_key: String::from("sk-test"),
                model: String::from("gpt-4o-mini"),
                enabled: true,
                created_at: String::from("2026-03-18T00:00:00Z"),
                updated_at: String::from("2026-03-18T00:00:00Z"),
            }],
        }
    }

    #[test]
    fn normalize_base_url_strips_chat_completion_suffix() {
        let url = normalize_base_url("https://api.openai.com/v1/chat/completions")
            .expect("url should normalize");

        assert_eq!(url, "https://api.openai.com/v1");
    }

    #[test]
    fn validate_for_save_rejects_duplicate_names() {
        let store = sample_store();
        let input = ModelConfigInput {
            name: String::from(" primary "),
            provider_type: ModelProviderType::OpenAiCompatible,
            base_url: String::from("https://example.com/v1"),
            api_key: String::from("another-key"),
            model: String::from("gpt-4.1"),
            enabled: true,
        };

        let error = PreparedModelConfigInput::validate_for_save(&input, &store.configs, None)
            .expect_err("duplicate names should fail");

        assert!(error.contains("already exists"));
    }

    #[test]
    fn deleting_active_config_clears_selection() {
        let mut store = sample_store();
        store.active_model_config_id = Some(String::from("cfg-1"));

        store.delete("cfg-1").expect("config should delete");

        assert!(store.active_model_config_id.is_none());
        assert!(store.configs.is_empty());
    }

    #[test]
    fn update_preserves_created_at() {
        let mut store = sample_store();

        let updated = store
            .update(ModelConfigUpdateInput {
                id: String::from("cfg-1"),
                config: ModelConfigInput {
                    name: String::from("Updated"),
                    provider_type: ModelProviderType::OpenAiCompatible,
                    base_url: String::from("https://example.com/v1/chat/completions"),
                    api_key: String::from("sk-updated"),
                    model: String::from("gpt-4.1-mini"),
                    enabled: true,
                },
            })
            .expect("config should update");

        assert_eq!(updated.created_at, "2026-03-18T00:00:00Z");
        assert_eq!(updated.base_url, "https://example.com/v1");
    }
}
