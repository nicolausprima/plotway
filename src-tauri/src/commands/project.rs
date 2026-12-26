use std::fs;
use serde::{Deserialize, Serialize};
use tabrust_core::{CoreError, IpcError, VizSpec};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDatasetRef {
    pub id: String,
    pub path: String,
    pub format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub driver: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectSheet {
    pub id: String,
    pub name: String,
    pub spec: VizSpec,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDashWidget {
    pub id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_style: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_border: Option<bool>,
    pub col_span: u8,
    pub height_px: u32,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectDashboard {
    #[serde(default)]
    pub layout_mode: String,
    #[serde(default)]
    pub size_mode: String,
    #[serde(default)]
    pub show_title: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_style: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg_color: Option<String>,
    #[serde(default)]
    pub widgets: Vec<ProjectDashWidget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectFile {
    pub version: u32,
    pub name: String,
    pub datasets: Vec<ProjectDatasetRef>,
    pub sheets: Vec<ProjectSheet>,
    pub active_sheet_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dashboard: Option<ProjectDashboard>,
}

#[tauri::command]
pub fn save_project(path: String, mut project: ProjectFile) -> Result<(), IpcError> {
    for ds in &mut project.datasets {
        let fmt = ds.format.to_ascii_lowercase();
        let is_db = ds.driver.is_some()
            || matches!(fmt.as_str(), "postgres" | "mysql" | "sqlite" | "duckdb");
        if is_db {
            ds.path = tabrust_connectors::sanitize_connection_url(&ds.path);
        }
    }
    let json = serde_json::to_string_pretty(&project)
        .map_err(|e| IpcError::from(CoreError::io("Failed to serialize project.", Some(e.to_string()))))?;
    fs::write(&path, json)
        .map_err(|e| IpcError::from(CoreError::io("Failed to write .plotway file.", Some(e.to_string()))))
}

#[tauri::command]
pub fn load_project(path: String) -> Result<ProjectFile, IpcError> {
    let raw = fs::read_to_string(&path)
        .map_err(|e| IpcError::from(CoreError::io("Failed to read .plotway file.", Some(e.to_string()))))?;
    serde_json::from_str::<ProjectFile>(&raw)
        .map_err(|e| IpcError::from(CoreError::validation(format!("Invalid .plotway format: {e}"))))
}
