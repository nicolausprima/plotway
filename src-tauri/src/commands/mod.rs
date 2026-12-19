pub mod analytics;
pub mod data;
pub mod export;
pub mod project;
pub mod query;

use serde::Serialize;
use tabrust_core::IpcError;

#[derive(Debug, Clone, Serialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub polars_version: String,
    pub os: String,
    pub supported_formats: Vec<String>,
}

#[tauri::command]
pub fn get_app_info() -> Result<AppInfo, IpcError> {
    Ok(AppInfo {
        name: "Plotway".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        polars_version: "0.46".to_string(),
        os: std::env::consts::OS.to_string(),
        supported_formats: tabrust_connectors::supported_formats()
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
    })
}
