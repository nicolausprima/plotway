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

const MAX_LIVE_STATE_BYTES: u64 = 256 * 1024;
const MAX_UPDATE_BYTES: u64 = 100 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentLiveState {
    #[serde(default)]
    pub session_id: String,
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
    let meta = match std::fs::metadata(&target) {
        Ok(m) => m,
        Err(_) => return Ok(None),
    };
    if meta.len() > MAX_LIVE_STATE_BYTES {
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

fn validate_github_url(
    url: &str,
    required_prefix: &str,
    allow_query_or_fragment: bool,
) -> Result<(), CoreError> {
    if !url.starts_with(required_prefix) {
        return Err(CoreError::validation(
            "URL does not match the official Plotway GitHub origin.",
        ));
    }
    if url.contains('\\') || url.chars().any(|c| c.is_ascii_control() || c.is_whitespace()) {
        return Err(CoreError::validation("URL contains disallowed characters."));
    }
    let lower = url.to_ascii_lowercase();
    if lower.contains("%2e") || lower.contains("%2f") || lower.contains("%5c") {
        return Err(CoreError::validation(
            "URL contains disallowed percent-encoded path characters.",
        ));
    }
    let after_scheme = url
        .strip_prefix("https://")
        .ok_or_else(|| CoreError::validation("URL must use https://."))?;
    let authority_end = after_scheme
        .find(|c| matches!(c, '/' | '?' | '#'))
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..authority_end];
    if authority.contains('@') || authority != "github.com" {
        return Err(CoreError::validation(
            "URL authority must be github.com with no userinfo.",
        ));
    }
    let rest = &after_scheme[authority_end..];
    if !allow_query_or_fragment && (rest.contains('?') || rest.contains('#')) {
        return Err(CoreError::validation(
            "URL must not contain query parameters or fragments.",
        ));
    }
    let path_only = rest.split(['?', '#']).next().unwrap_or("");
    if path_only.contains("..") {
        return Err(CoreError::validation(
            "URL path must not contain '..' traversal.",
        ));
    }
    for seg in path_only.split('/') {
        if seg == "." || seg == ".." {
            return Err(CoreError::validation(
                "URL path must not contain dot segments.",
            ));
        }
    }
    Ok(())
}

fn validate_open_external_url(url: &str) -> Result<(), CoreError> {
    validate_github_url(url, "https://github.com/nicolausprima/plotway/", true)
}

fn validate_download_url(url: &str) -> Result<(), CoreError> {
    const PREFIX: &str = "https://github.com/nicolausprima/plotway/releases/download/";
    validate_github_url(url, PREFIX, false)?;
    let tail = url.strip_prefix(PREFIX).unwrap_or("");
    let mut parts = tail.split('/');
    let tag = parts.next().unwrap_or("");
    let file = parts.next().unwrap_or("");
    if tag.is_empty() || file.is_empty() || parts.next().is_some() {
        return Err(CoreError::validation(
            "Installer URL must match /nicolausprima/plotway/releases/download/<tag>/<file>.exe.",
        ));
    }
    if !file.ends_with(".exe") || file == ".exe" {
        return Err(CoreError::validation(
            "Installer URL must end with a valid .exe filename.",
        ));
    }
    Ok(())
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), IpcError> {
    validate_open_external_url(&url).map_err(IpcError::from)?;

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

#[derive(Clone)]
struct Sha256 {
    state: [u32; 8],
    bit_len: u64,
    buf: [u8; 64],
    buf_len: usize,
}

impl Sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c,
                0x1f83d9ab, 0x5be0cd19,
            ],
            bit_len: 0,
            buf: [0u8; 64],
            buf_len: 0,
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(Self::K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.bit_len = self.bit_len.wrapping_add((data.len() as u64).wrapping_mul(8));
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let block: [u8; 64] = data[..64].try_into().unwrap();
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            for b in &mut self.buf[self.buf_len..64] {
                *b = 0;
            }
            let block = self.buf;
            self.compress(&block);
            self.buf_len = 0;
        }
        for b in &mut self.buf[self.buf_len..56] {
            *b = 0;
        }
        self.buf[56..64].copy_from_slice(&self.bit_len.to_be_bytes());
        let block = self.buf;
        self.compress(&block);

        let mut out = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write;
            let _ = write!(out, "{word:08x}");
        }
        out
    }
}

#[tauri::command]
pub async fn download_and_install_update(
    url: String,
    expected_sha256: Option<String>,
    app: tauri::AppHandle,
) -> Result<(), IpcError> {
    validate_download_url(&url).map_err(IpcError::from)?;

    let normalized_expected = match expected_sha256.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(hex) => {
            let lower = hex.to_ascii_lowercase();
            if lower.len() != 64 || !lower.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(IpcError::from(CoreError::validation(
                    "Invalid expected_sha256: must be 64 hex characters.",
                )));
            }
            lower
        }
        None => {
            return Err(IpcError::from(CoreError::validation(
                "Missing expected_sha256: update verification requires a 64-character hex SHA-256 digest.",
            )));
        }
    };

    #[cfg(target_os = "windows")]
    {
        use std::io::{Read, Write};
        use tauri::Emitter;

        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let dest = std::env::temp_dir().join(format!(
            "plotway_update_{}_{}.exe",
            std::process::id(),
            ts
        ));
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

            if total > MAX_UPDATE_BYTES {
                return Err(CoreError::validation(format!(
                    "Update installer exceeds maximum allowed size ({MAX_UPDATE_BYTES} bytes)."
                )));
            }

            let mut reader = response.into_reader();
            let mut file = std::fs::File::create(&dest).map_err(|e| {
                CoreError::io("Failed to create temporary installer file.", Some(e.to_string()))
            })?;

            let mut buf = [0u8; 32 * 1024];
            let mut downloaded: u64 = 0;
            let mut last_pct: u64 = 0;
            let mut hasher = Sha256::new();

            let write_res: Result<(), CoreError> = (|| {
                loop {
                    let n = reader.read(&mut buf).map_err(|e| {
                        CoreError::io("Download interrupted.", Some(e.to_string()))
                    })?;
                    if n == 0 {
                        break;
                    }
                    downloaded += n as u64;
                    if downloaded > MAX_UPDATE_BYTES {
                        return Err(CoreError::validation(format!(
                            "Update installer exceeds maximum allowed size ({MAX_UPDATE_BYTES} bytes)."
                        )));
                    }
                    hasher.update(&buf[..n]);
                    file.write_all(&buf[..n]).map_err(|e| {
                        CoreError::io("Failed to write installer chunk.", Some(e.to_string()))
                    })?;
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

                let actual = hasher.finalize_hex();
                if actual != normalized_expected {
                    return Err(CoreError::validation(format!(
                        "Installer SHA-256 mismatch (expected {normalized_expected}, got {actual})."
                    )));
                }
                Ok(())
            })();

            if let Err(err) = write_res {
                drop(file);
                let _ = std::fs::remove_file(&dest);
                return Err(err);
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
        let _ = (app, normalized_expected);
        Err(IpcError::from(CoreError::validation(
            "Direct installer update is currently supported on Windows only.",
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_fips_vectors() {
        assert_eq!(
            Sha256::new().finalize_hex(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let mut h = Sha256::new();
        h.update(b"abc");
        assert_eq!(
            h.finalize_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn agent_live_state_defaults_missing_session_id() {
        let raw = r#"{
            "seq": 1,
            "status": "idle",
            "activity": "Ready",
            "updated_at_ms": 123,
            "active_project_path": null
        }"#;
        let parsed: AgentLiveState = serde_json::from_str(raw).expect("deserialize");
        assert_eq!(parsed.session_id, "");
    }

    #[test]
    fn url_validators_reject_traversal_encoding_userinfo_and_query() {
        assert!(validate_open_external_url("https://github.com/nicolausprima/plotway/releases/tag/v0.4.1").is_ok());
        assert!(validate_open_external_url("https://github.com/nicolausprima/plotway/../other").is_err());
        assert!(validate_open_external_url("https://github.com/nicolausprima/plotway/%2e%2e/other").is_err());
        assert!(validate_open_external_url("https://github.com/nicolausprima/plotway/./foo").is_err());
        assert!(validate_open_external_url("https://github.com/nicolausprima/plotway/a%2fb").is_err());
        assert!(validate_open_external_url("https://github.com/nicolausprima/plotway/a\\b").is_err());
        assert!(validate_open_external_url("https://user@github.com/nicolausprima/plotway/releases").is_err());

        assert!(validate_download_url(
            "https://github.com/nicolausprima/plotway/releases/download/v0.4.1/Plotway_0.4.1_x64-setup.exe"
        )
        .is_ok());
        assert!(validate_download_url(
            "https://github.com/nicolausprima/plotway/releases/download/v0.4.1/Plotway.exe?foo=1"
        )
        .is_err());
        assert!(validate_download_url(
            "https://github.com/nicolausprima/plotway/releases/download/v0.4.1/Plotway.exe#frag"
        )
        .is_err());
        assert!(validate_download_url(
            "https://github.com/nicolausprima/plotway/releases/download/v0.4.1/sub/Plotway.exe"
        )
        .is_err());
        assert!(validate_download_url(
            "https://github.com/nicolausprima/plotway/releases/download/v0.4.1/../evil.exe"
        )
        .is_err());
        assert!(validate_download_url(
            "https://github.com/nicolausprima/plotway/releases/download/v0.4.1/.exe"
        )
        .is_err());
    }
}
