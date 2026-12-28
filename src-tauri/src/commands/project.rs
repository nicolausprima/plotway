use std::fs;
use serde::{Deserialize, Serialize};
use tabrust_core::{CoreError, IpcError, JoinKind, VizSpec};

fn default_project_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectJoinDef {
    pub id: String,
    pub name: String,
    pub left_id: String,
    pub right_id: String,
    pub left_key: String,
    pub right_key: String,
    pub kind: JoinKind,
}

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
    #[serde(default = "default_project_version")]
    pub version: u32,
    pub name: String,
    pub datasets: Vec<ProjectDatasetRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joins: Vec<ProjectJoinDef>,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_file_defaults_missing_version_and_joins() {
        let legacy = r#"{
            "name": "Legacy",
            "datasets": [{ "id": "d1", "path": "a.csv", "format": "csv" }],
            "sheets": [],
            "active_sheet_id": ""
        }"#;
        let parsed: ProjectFile = serde_json::from_str(legacy).expect("legacy project should deserialize");
        assert_eq!(parsed.version, 1);
        assert!(parsed.joins.is_empty());

        let serialized = serde_json::to_string(&parsed).expect("project should serialize");
        assert!(!serialized.contains("\"joins\""));
    }

    #[test]
    fn project_file_round_trips_joins() {
        let proj = ProjectFile {
            version: 1,
            name: "Joined".to_string(),
            datasets: vec![
                ProjectDatasetRef {
                    id: "d1".to_string(),
                    path: "orders.csv".to_string(),
                    format: "csv".to_string(),
                    driver: None,
                    query: None,
                },
                ProjectDatasetRef {
                    id: "d2".to_string(),
                    path: "customers.csv".to_string(),
                    format: "csv".to_string(),
                    driver: None,
                    query: None,
                },
            ],
            joins: vec![ProjectJoinDef {
                id: "j1".to_string(),
                name: "orders_customers".to_string(),
                left_id: "d1".to_string(),
                right_id: "d2".to_string(),
                left_key: "customer_id".to_string(),
                right_key: "id".to_string(),
                kind: JoinKind::Left,
            }],
            sheets: vec![],
            active_sheet_id: String::new(),
            dashboard: None,
        };

        let json = serde_json::to_string(&proj).expect("serialize with joins");
        assert!(json.contains("\"kind\":\"left\""));
        let decoded: ProjectFile = serde_json::from_str(&json).expect("deserialize with joins");
        assert_eq!(decoded.version, 1);
        assert_eq!(decoded.joins.len(), 1);
        assert_eq!(decoded.joins[0].id, "j1");
        assert_eq!(decoded.joins[0].kind, JoinKind::Left);
        assert_eq!(decoded.joins[0].left_key, "customer_id");
        assert_eq!(decoded.joins[0].right_key, "id");
    }
}
