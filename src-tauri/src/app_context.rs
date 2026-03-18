use std::path::Path;

use serde::{Deserialize, Serialize};
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::{CloseHandle, HWND},
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
            GetWindowThreadProcessId,
        },
    },
};

use crate::ai::ActionConfig;

pub struct AppContextRuntime {
    rules: Vec<AppRule>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundAppInfo {
    pub window_title: String,
    pub executable_name: Option<String>,
    pub executable_path: Option<String>,
    pub heuristic_category: Option<String>,
    pub matched_rule_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct AppRule {
    id: String,
    label: String,
    default_action_id: String,
    #[serde(default)]
    executables: Vec<String>,
    #[serde(default)]
    title_keywords: Vec<String>,
}

impl AppContextRuntime {
    pub fn load() -> Result<Self, String> {
        let rules = serde_json::from_str(include_str!("app_rules.json"))
            .map_err(|error| format!("Unable to load app_rules.json: {error}"))?;

        Ok(Self { rules })
    }

    pub fn describe_foreground_app(&self) -> Result<ForegroundAppInfo, String> {
        self.describe_window(unsafe { GetForegroundWindow() })
    }

    pub fn resolve_suggestion_action(
        &self,
        app_info: Option<&ForegroundAppInfo>,
        actions: &[ActionConfig],
        remembered_action: Option<&str>,
    ) -> String {
        if let Some(rule) = app_info.and_then(|info| self.matching_rule(info)) {
            if actions
                .iter()
                .any(|candidate| candidate.id == rule.default_action_id)
            {
                return rule.default_action_id.clone();
            }
        }

        if let Some(remembered_action) = remembered_action {
            if actions.iter().any(|candidate| candidate.id == remembered_action) {
                return remembered_action.to_string();
            }
        }

        actions
            .first()
            .map(|action| action.id.clone())
            .unwrap_or_default()
    }

    pub fn decorate(&self, mut info: ForegroundAppInfo) -> ForegroundAppInfo {
        if let Some(rule) = self.matching_rule(&info) {
            info.heuristic_category = Some(rule.label.clone());
            info.matched_rule_id = Some(rule.id.clone());
        }

        info
    }

    fn describe_window(&self, hwnd: HWND) -> Result<ForegroundAppInfo, String> {
        if hwnd.0.is_null() {
            return Err(String::from("No foreground window is active."));
        }

        let window_title = read_window_title(hwnd).unwrap_or_default();
        let executable_path = process_path_for_window(hwnd).ok();
        let executable_name = executable_path
            .as_deref()
            .and_then(|path| Path::new(path).file_name())
            .and_then(|name| name.to_str())
            .map(|name| name.to_ascii_lowercase());

        Ok(self.decorate(ForegroundAppInfo {
            window_title,
            executable_name,
            executable_path,
            heuristic_category: None,
            matched_rule_id: None,
        }))
    }

    fn matching_rule(&self, info: &ForegroundAppInfo) -> Option<&AppRule> {
        let executable_name = info
            .executable_name
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let window_title = info.window_title.to_ascii_lowercase();

        self.rules.iter().find(|rule| {
            rule.executables
                .iter()
                .any(|candidate| executable_name == candidate.to_ascii_lowercase())
                || rule
                    .title_keywords
                    .iter()
                    .any(|candidate| window_title.contains(&candidate.to_ascii_lowercase()))
        })
    }
}

fn read_window_title(hwnd: HWND) -> Result<String, String> {
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    if length <= 0 {
        return Ok(String::new());
    }

    let mut buffer = vec![0u16; length as usize + 1];
    let copied = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    if copied <= 0 {
        return Err(String::from("Unable to read the foreground window title."));
    }

    Ok(String::from_utf16_lossy(&buffer[..copied as usize]))
}

fn process_path_for_window(hwnd: HWND) -> Result<String, String> {
    let mut process_id = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut process_id));
    }

    if process_id == 0 {
        return Err(String::from(
            "Unable to resolve the foreground process identifier.",
        ));
    }

    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) }
        .map_err(|error| format!("Unable to open the foreground process: {error}"))?;

    let mut buffer = vec![0u16; 1024];
    let mut size = buffer.len() as u32;
    let query_result = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        )
    };
    let _ = unsafe { CloseHandle(process) };

    query_result
        .map_err(|error| format!("Unable to query the foreground process path: {error}"))?;

    Ok(String::from_utf16_lossy(&buffer[..size as usize]))
}
