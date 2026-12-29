pub mod analytics;
pub mod data;
pub mod export;
pub mod project;
pub mod query;

use serde::{Deserialize, Serialize};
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

#[derive(Debug, Clone, Serialize)]
pub struct McpSetupInfo {
    pub found: bool,
    pub command_path: String,
    pub default_allow_dir: String,
}

#[tauri::command]
pub fn get_mcp_setup_info(app: tauri::AppHandle) -> Result<McpSetupInfo, IpcError> {
    use tauri::Manager;

    let bin_name = if cfg!(target_os = "windows") {
        "plotway-mcp.exe"
    } else {
        "plotway-mcp"
    };

    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(bin_name));
            candidates.push(dir.join("bin").join(bin_name));
        }
    }
    if let Ok(res_dir) = app.path().resource_dir() {
        candidates.push(res_dir.join("bin").join(bin_name));
        candidates.push(res_dir.join(bin_name));
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("target").join("release").join(bin_name));
        candidates.push(cwd.join("target").join("debug").join(bin_name));
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.join("target").join("release").join(bin_name));
            candidates.push(parent.join("target").join("debug").join(bin_name));
        }
    }

    let found_path = candidates.into_iter().find(|p| p.is_file());
    let default_allow_dir = app
        .path()
        .document_dir()
        .or_else(|_| app.path().home_dir())
        .or_else(|_| std::env::current_dir())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    Ok(McpSetupInfo {
        found: found_path.is_some(),
        command_path: found_path
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| bin_name.to_string()),
        default_allow_dir,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentLiveEvent {
    pub status: String,
    pub activity: String,
    pub detail: Option<String>,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentLiveState {
    pub seq: u64,
    pub status: String,
    pub activity: String,
    pub updated_at_ms: u64,
    pub active_project_path: Option<String>,
    #[serde(default)]
    pub recent_events: Vec<AgentLiveEvent>,
}

fn live_state_path() -> std::path::PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return std::path::PathBuf::from(local)
                .join("Plotway")
                .join("live_state.json");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return std::path::PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Plotway")
                .join("live_state.json");
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            return std::path::PathBuf::from(xdg)
                .join("plotway")
                .join("live_state.json");
        }
        if let Ok(home) = std::env::var("HOME") {
            return std::path::PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("plotway")
                .join("live_state.json");
        }
    }
    std::env::temp_dir().join("plotway").join("live_state.json")
}

#[tauri::command]
pub fn poll_agent_live_state() -> Result<Option<AgentLiveState>, IpcError> {
    let target = live_state_path();
    if !target.is_file() {
        return Ok(None);
    }
    let raw = match std::fs::read_to_string(&target) {
        Ok(s) => s,
        Err(_) => return Ok(None),
    };
    let clean = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    match serde_json::from_str::<AgentLiveState>(clean) {
        Ok(state) => Ok(Some(state)),
        Err(_) => Ok(None),
    }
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
