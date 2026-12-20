use std::fs;
use std::sync::Arc;

use tauri::State;
use tabrust_core::{CoreError, IpcError, VizSpec};

use crate::state::AppState;

#[tauri::command]
pub async fn export_data(
    path: String,
    format: String,
    spec: VizSpec,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    let registry = Arc::clone(&state.registry);
    tauri::async_runtime::spawn_blocking(move || -> Result<(), CoreError> {
        let reg = registry
            .read()
            .map_err(|_| CoreError::io("Gagal membaca dataset registry.", None))?;
        let entry = reg.get(&spec.dataset_id)?;
        tabrust_core::export_viz_to_file(entry, &spec, &path, &format)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("Task export gagal.", Some(e.to_string()))))?
    .map_err(IpcError::from)
}

#[tauri::command]
pub fn save_text_file(path: String, content: String) -> Result<(), IpcError> {
    fs::write(&path, content.as_bytes())
        .map_err(|e| IpcError::from(CoreError::io("Failed to save text file.", Some(e.to_string()))))
}

#[tauri::command]
pub fn read_text_file(path: String) -> Result<String, IpcError> {
    fs::read_to_string(&path)
        .map_err(|e| IpcError::from(CoreError::io("Failed to read text file.", Some(e.to_string()))))
}

#[tauri::command]
pub fn save_binary_base64(path: String, data_url: String) -> Result<(), IpcError> {
    let payload = data_url
        .split_once(',')
        .map(|(_, b64)| b64)
        .unwrap_or(data_url.as_str());
    let bytes = decode_base64(payload)
        .map_err(|msg| IpcError::from(CoreError::validation(msg)))?;
    fs::write(&path, bytes)
        .map_err(|e| IpcError::from(CoreError::io("Gagal menyimpan file gambar.", Some(e.to_string()))))
}

fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.len() % 4 != 0 {
        return Err("Data base64 tidak valid (panjang bukan kelipatan 4).".to_string());
    }

    fn val(b: u8) -> Result<u8, String> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err("Karakter base64 tidak valid.".to_string()),
        }
    }

    let mut out = Vec::with_capacity(cleaned.len() / 4 * 3);
    for chunk in cleaned.chunks_exact(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}
