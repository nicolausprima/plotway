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
        use std::io::{Read, Write};
        use tauri::Emitter;

        let dest = std::env::temp_dir().join("plotway_update_setup.exe");
        let url_clone = url.clone();
        let app_clone = app.clone();

        tauri::async_runtime::spawn_blocking(move || -> Result<std::path::PathBuf, CoreError> {
            let response = ureq::get(&url_clone)
                .set("User-Agent", "Plotway-Updater")
                .call()
                .map_err(|e| {
                    CoreError::io("Failed to connect to GitHub Releases.", Some(e.to_string()))
                })?;

            let total: u64 = response
                .header("Content-Length")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);

            let mut reader = response.into_reader();
            let mut file = std::fs::File::create(&dest).map_err(|e| {
                CoreError::io("Failed to create temporary installer file.", Some(e.to_string()))
            })?;

            let mut buf = [0u8; 32 * 1024];
            let mut downloaded: u64 = 0;
            let mut last_pct: u64 = 0;

            loop {
                let n = reader.read(&mut buf).map_err(|e| {
                    CoreError::io("Download interrupted.", Some(e.to_string()))
                })?;
                if n == 0 {
                    break;
                }
                file.write_all(&buf[..n]).map_err(|e| {
                    CoreError::io("Failed to write installer chunk.", Some(e.to_string()))
                })?;
                downloaded += n as u64;
                if total > 0 {
                    let pct = (downloaded * 100 / total).min(100);
                    if pct > last_pct {
                        last_pct = pct;
                        let _ = app_clone.emit(
                            "update-progress",
                            serde_json::json!({
                                "percent": pct,
                                "downloaded": downloaded,
                                "total": total
                            }),
                        );
                    }
                }
            }
            file.flush().map_err(|e| {
                CoreError::io("Failed to finalize installer file.", Some(e.to_string()))
            })?;

            if downloaded < 1_000_000 {
                return Err(CoreError::io(
                    "Downloaded file looks incomplete.",
                    Some(format!("size={downloaded} bytes")),
                ));
            }
            Ok(dest)
        })
        .await
        .map_err(|e| IpcError::from(CoreError::io("Update task failed.", Some(e.to_string()))))?
        .and_then(|installer_path| {
            std::process::Command::new(&installer_path)
                .args(["/P", "/UPDATE", "/R"])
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
