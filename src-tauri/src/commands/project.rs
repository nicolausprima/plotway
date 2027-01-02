use std::fs;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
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

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectCsvOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delimiter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_header: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csv_options: Option<ProjectCsvOptions>,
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

fn sanitize_project_for_disk(project: &mut ProjectFile) {
    for ds in &mut project.datasets {
        let fmt = ds.format.to_ascii_lowercase();
        let is_db = ds.driver.is_some()
            || matches!(fmt.as_str(), "postgres" | "mysql" | "sqlite" | "duckdb");
        if is_db {
            ds.path = tabrust_connectors::sanitize_connection_url(&ds.path);
        }
    }
}

fn autosave_path(app: &AppHandle) -> Result<PathBuf, CoreError> {
    let dir = app
        .path()
        .app_local_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("plotway"));
    fs::create_dir_all(&dir)
        .map_err(|e| CoreError::io("Failed to create autosave directory.", Some(e.to_string())))?;
    Ok(dir.join("autosave.plotway"))
}

#[tauri::command]
pub fn save_project(path: String, mut project: ProjectFile) -> Result<(), IpcError> {
    sanitize_project_for_disk(&mut project);
    let target = PathBuf::from(&path);
    let tmp = PathBuf::from(format!("{path}.tmp"));
    let json = serde_json::to_string_pretty(&project)
        .map_err(|e| IpcError::from(CoreError::io("Failed to serialize project.", Some(e.to_string()))))?;
    fs::write(&tmp, json)
        .map_err(|e| IpcError::from(CoreError::io("Failed to write .plotway temp file.", Some(e.to_string()))))?;
    if let Err(e) = fs::rename(&tmp, &target) {
        let _ = fs::remove_file(&tmp);
        return Err(IpcError::from(CoreError::io(
            "Failed to finalize .plotway file.",
            Some(e.to_string()),
        )));
    }
    Ok(())
}

const MAX_PROJECT_BYTES: u64 = 32 * 1024 * 1024;

#[tauri::command]
pub fn load_project(path: String) -> Result<ProjectFile, IpcError> {
    let meta = fs::metadata(&path)
        .map_err(|e| IpcError::from(CoreError::io("Failed to inspect .plotway file.", Some(e.to_string()))))?;
    if meta.len() > MAX_PROJECT_BYTES {
        return Err(IpcError::from(CoreError::validation(
            "Project file exceeds maximum allowed size (32 MiB).",
        )));
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| IpcError::from(CoreError::io("Failed to read .plotway file.", Some(e.to_string()))))?;
    let clean = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    serde_json::from_str::<ProjectFile>(clean)
        .map_err(|e| IpcError::from(CoreError::validation(format!("Invalid .plotway format: {e}"))))
}

#[tauri::command]
pub fn save_autosave(app: AppHandle, mut project: ProjectFile) -> Result<(), IpcError> {
    sanitize_project_for_disk(&mut project);
    let target = autosave_path(&app).map_err(IpcError::from)?;
    let tmp = target.with_extension("plotway.tmp");
    let json = serde_json::to_string_pretty(&project)
        .map_err(|e| IpcError::from(CoreError::io("Failed to serialize autosave.", Some(e.to_string()))))?;
    fs::write(&tmp, json)
        .map_err(|e| IpcError::from(CoreError::io("Failed to write autosave temp file.", Some(e.to_string()))))?;
    fs::rename(&tmp, &target)
        .map_err(|e| IpcError::from(CoreError::io("Failed to finalize autosave file.", Some(e.to_string()))))
}

#[tauri::command]
pub fn load_autosave(app: AppHandle) -> Result<Option<ProjectFile>, IpcError> {
    let target = autosave_path(&app).map_err(IpcError::from)?;
    if !target.exists() {
        return Ok(None);
    }
    let meta = fs::metadata(&target)
        .map_err(|e| IpcError::from(CoreError::io("Failed to inspect autosave file.", Some(e.to_string()))))?;
    if meta.len() > MAX_PROJECT_BYTES {
        return Err(IpcError::from(CoreError::validation(
            "Autosave file exceeds maximum allowed size (32 MiB).",
        )));
    }
    let raw = fs::read_to_string(&target)
        .map_err(|e| IpcError::from(CoreError::io("Failed to read autosave file.", Some(e.to_string()))))?;
    let clean = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let proj = serde_json::from_str::<ProjectFile>(clean)
        .map_err(|e| IpcError::from(CoreError::validation(format!("Invalid autosave format: {e}"))))?;
    Ok(Some(proj))
}

#[tauri::command]
pub fn clear_autosave(app: AppHandle) -> Result<(), IpcError> {
    let target = autosave_path(&app).map_err(IpcError::from)?;
    if target.exists() {
        fs::remove_file(&target)
            .map_err(|e| IpcError::from(CoreError::io("Failed to clear autosave file.", Some(e.to_string()))))?;
    }
    Ok(())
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
                    csv_options: Some(ProjectCsvOptions {
                        delimiter: Some(";".to_string()),
                        has_header: Some(true),
                        encoding: Some("windows-1252".to_string()),
                    }),
                },
                ProjectDatasetRef {
                    id: "d2".to_string(),
                    path: "customers.csv".to_string(),
                    format: "csv".to_string(),
                    driver: None,
                    query: None,
                    csv_options: None,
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
