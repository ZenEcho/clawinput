use serde::{Deserialize, Serialize};

use self::{
    provider::{build_provider, ProviderConfig},
    types::{AiRequest, AiResult},
};

pub mod provider;
pub mod types;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionConfig {
    pub id: String,
    pub label: String,
    pub prompt: String,
}

pub struct AssistantRuntime {
    actions: Vec<ActionConfig>,
    suggestion_actions: Vec<ActionConfig>,
}

impl AssistantRuntime {
    pub fn load() -> Result<Self, String> {
        let actions: Vec<ActionConfig> = serde_json::from_str(include_str!("../actions.json"))
            .map_err(|error| format!("Unable to load actions.json: {error}"))?;
        let suggestion_actions: Vec<ActionConfig> =
            serde_json::from_str(include_str!("../suggestion_actions.json"))
                .map_err(|error| format!("Unable to load suggestion_actions.json: {error}"))?;

        if actions.is_empty() {
            return Err(String::from(
                "actions.json must contain at least one action.",
            ));
        }

        if suggestion_actions.is_empty() {
            return Err(String::from(
                "suggestion_actions.json must contain at least one action.",
            ));
        }

        Ok(Self {
            actions,
            suggestion_actions,
        })
    }

    pub fn actions(&self) -> &[ActionConfig] {
        &self.actions
    }

    pub fn suggestion_actions(&self) -> &[ActionConfig] {
        &self.suggestion_actions
    }

    pub fn default_action_id(&self) -> String {
        self.actions
            .first()
            .map(|action| action.id.clone())
            .unwrap_or_default()
    }

    pub fn default_suggestion_action_id(&self) -> String {
        self.suggestion_actions
            .first()
            .map(|action| action.id.clone())
            .unwrap_or_default()
    }

    pub fn resolve_action_id(&self, candidate: Option<&str>) -> String {
        resolve_action_id(candidate, &self.actions)
    }

    pub fn resolve_suggestion_action_id(&self, candidate: Option<&str>) -> String {
        resolve_action_id(candidate, &self.suggestion_actions)
    }

    pub async fn run_action(
        &self,
        provider_config: ProviderConfig,
        input: String,
        action_id: &str,
    ) -> Result<Vec<AiResult>, String> {
        self.run_action_from_set(&self.actions, provider_config, input, action_id)
            .await
    }

    pub async fn run_suggestion_action(
        &self,
        provider_config: ProviderConfig,
        input: String,
        action_id: &str,
    ) -> Result<Vec<AiResult>, String> {
        self.run_action_from_set(&self.suggestion_actions, provider_config, input, action_id)
            .await
    }

    async fn run_action_from_set(
        &self,
        actions: &[ActionConfig],
        mut provider_config: ProviderConfig,
        input: String,
        action_id: &str,
    ) -> Result<Vec<AiResult>, String> {
        let action = actions
            .iter()
            .find(|candidate| candidate.id == action_id)
            .ok_or_else(|| format!("Unknown action: {action_id}"))?;
        let max_results = if std::ptr::eq(actions, self.suggestion_actions.as_slice()) {
            provider_config.max_results.min(3).max(1)
        } else {
            provider_config.max_results.max(1)
        };
        provider_config.max_results = max_results;
        let provider = build_provider(provider_config)?;

        let mut results = provider
            .process(AiRequest {
                input,
                action: action.prompt.clone(),
                context: Some(action.id.clone()),
            })
            .await?;

        if results.len() > max_results {
            results.truncate(max_results);
        }

        Ok(results)
    }
}

fn resolve_action_id(candidate: Option<&str>, actions: &[ActionConfig]) -> String {
    let Some(candidate) = candidate else {
        return actions
            .first()
            .map(|action| action.id.clone())
            .unwrap_or_default();
    };

    if actions.iter().any(|action| action.id == candidate) {
        candidate.to_string()
    } else {
        actions
            .first()
            .map(|action| action.id.clone())
            .unwrap_or_default()
    }
}
