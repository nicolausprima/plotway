use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tabrust_core::{CoreError, DatasetMeta, IpcError, TablePage};

use crate::state::AppState;

const SAMPLE_RETAIL_CSV: &str = include_str!("../../data/sample_retail_sales.csv");

#[tauri::command]
pub async fn load_sample_dataset(state: State<'_, AppState>) -> Result<DatasetMeta, IpcError> {
    let registry = Arc::clone(&state.registry);
    tauri::async_runtime::spawn_blocking(move || -> Result<DatasetMeta, CoreError> {
        let path = std::env::temp_dir().join("plotway_sample_retail_sales.csv");
        std::fs::write(&path, SAMPLE_RETAIL_CSV)
            .map_err(|e| CoreError::io("Failed to write sample dataset.", Some(e.to_string())))?;
        let path_str = path.to_string_lossy().to_string();
        let entry = tabrust_connectors::load_file(&path_str, Some("csv"))?;
        let mut reg = registry
            .write()
            .map_err(|_| CoreError::io("Failed to lock dataset registry.", None))?;
        Ok(reg.insert(entry))
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("Sample dataset task failed.", Some(e.to_string()))))?
    .map_err(IpcError::from)
}

#[tauri::command]
pub async fn load_dataset(
    path: String,
    format: Option<String>,
    state: State<'_, AppState>,
) -> Result<DatasetMeta, IpcError> {
    let registry = Arc::clone(&state.registry);
    tauri::async_runtime::spawn_blocking(move || -> Result<DatasetMeta, CoreError> {
        let entry = tabrust_connectors::load_file(&path, format.as_deref())?;
        let mut reg = registry
            .write()
            .map_err(|_| CoreError::io("Failed to lock dataset registry.", None))?;
        Ok(reg.insert(entry))
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("Dataset load task failed.", Some(e.to_string()))))?
    .map_err(IpcError::from)
}

#[tauri::command]
pub fn list_datasets(state: State<'_, AppState>) -> Result<Vec<DatasetMeta>, IpcError> {
    let reg = state
        .registry
        .read()
        .map_err(|_| IpcError::from(CoreError::io("Failed to read dataset registry.", None)))?;
    Ok(reg.list())
}

#[tauri::command]
pub fn remove_dataset(dataset_id: String, state: State<'_, AppState>) -> Result<bool, IpcError> {
    let mut reg = state
        .registry
        .write()
        .map_err(|_| IpcError::from(CoreError::io("Failed to lock dataset registry.", None)))?;
    Ok(reg.remove(&dataset_id))
}

#[tauri::command]
pub async fn preview_dataset(
    dataset_id: String,
    offset: Option<usize>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<TablePage, IpcError> {
    let registry = Arc::clone(&state.registry);
    let off = offset.unwrap_or(0);
    let lim = limit.unwrap_or(100);
    tauri::async_runtime::spawn_blocking(move || -> Result<TablePage, CoreError> {
        let reg = registry
            .read()
            .map_err(|_| CoreError::io("Failed to read dataset registry.", None))?;
        let entry = reg.get(&dataset_id)?;
        tabrust_core::preview_dataset(entry, off, lim)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("Preview task failed.", Some(e.to_string()))))?
    .map_err(IpcError::from)
}

#[tauri::command]
pub async fn cache_dataset_parquet(
    dataset_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DatasetMeta, IpcError> {
    let cache_dir: PathBuf = app
        .path()
        .app_cache_dir()
        .map_err(|e| IpcError::from(CoreError::io("Failed to access app cache directory.", Some(e.to_string()))))?;
    std::fs::create_dir_all(&cache_dir)
        .map_err(|e| IpcError::from(CoreError::io("Failed to create cache directory.", Some(e.to_string()))))?;
    let cache_path = cache_dir.join(format!("{dataset_id}.parquet"));
    let cache_path_str = cache_path.to_string_lossy().into_owned();

    let registry = Arc::clone(&state.registry);
    tauri::async_runtime::spawn_blocking(move || -> Result<DatasetMeta, CoreError> {
        let cached = {
            let reg = registry
                .read()
                .map_err(|_| CoreError::io("Failed to read dataset registry.", None))?;
            let entry = reg.get(&dataset_id)?;
            tabrust_core::cache_dataset_to_parquet(entry, &cache_path_str)?
        };
        let mut reg = registry
            .write()
            .map_err(|_| CoreError::io("Failed to lock dataset registry.", None))?;
        Ok(reg.insert(cached))
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("Parquet cache task failed.", Some(e.to_string()))))?
    .map_err(IpcError::from)
}
