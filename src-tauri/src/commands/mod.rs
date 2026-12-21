pub mod analytics;
pub mod data;
pub mod export;
pub mod project;
pub mod query;

use serde::Serialize;
use tabrust_core::{CoreError, IpcError};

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

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), IpcError> {
    if !url.starts_with("https://github.com/nicolausprima/plotway/") {
        return Err(IpcError::from(CoreError::validation(
            "Only official Plotway GitHub URLs can be opened.",
        )));
    }

    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("explorer").arg(&url).spawn();
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(target_os = "linux")]
    let status = std::process::Command::new("xdg-open").arg(&url).spawn();

    status.map(|_| ()).map_err(|e| {
        IpcError::from(CoreError::io(
            "Failed to open external browser.",
            Some(e.to_string()),
        ))
    })
}

#[tauri::command]
pub async fn download_and_install_update(
    url: String,
    app: tauri::AppHandle,
) -> Result<(), IpcError> {
    if !url.starts_with("https://github.com/nicolausprima/plotway/releases/download/")
        || !url.ends_with(".exe")
    {
        return Err(IpcError::from(CoreError::validation(
            "Invalid Plotway installer URL.",
        )));
    }

    #[cfg(target_os = "windows")]
    {
        let dest = std::env::temp_dir().join("plotway_update_setup.exe");
        let dest_str = dest.to_string_lossy().to_string();
        let url_clone = url.clone();

        tauri::async_runtime::spawn_blocking(move || -> Result<std::path::PathBuf, CoreError> {
            let status = std::process::Command::new("curl.exe")
                .args(["-fSL", "--retry", "2", "-o", &dest_str, &url_clone])
                .status()
                .map_err(|e| CoreError::io("Failed to run downloader (curl.exe).", Some(e.to_string())))?;

            if !status.success() {
                return Err(CoreError::io(
                    "Failed to download update installer.",
                    status.code().map(|c| format!("curl exited with {c}")),
                ));
            }

            let meta = std::fs::metadata(&dest)
                .map_err(|e| CoreError::io("Downloaded installer not found.", Some(e.to_string())))?;
            if meta.len() < 1_000_000 {
                return Err(CoreError::io(
                    "Downloaded file looks incomplete.",
                    Some(format!("size={} bytes", meta.len())),
                ));
            }
            Ok(dest)
        })
        .await
        .map_err(|e| IpcError::from(CoreError::io("Update task failed.", Some(e.to_string()))))?
        .and_then(|installer_path| {
            std::process::Command::new(&installer_path)
                .spawn()
                .map_err(|e| {
                    CoreError::io("Failed to launch installer.", Some(e.to_string()))
                })?;
            app.exit(0);
            Ok(())
        })
        .map_err(IpcError::from)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        Err(IpcError::from(CoreError::validation(
            "Direct installer update is currently supported on Windows only.",
        )))
    }
}
