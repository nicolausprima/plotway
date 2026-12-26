use std::sync::Arc;
use tauri::State;
use tabrust_core::{CoreError, IpcError, TablePage, VizResult, VizSpec};

use crate::state::AppState;

#[tauri::command]
pub async fn execute_viz(
    request_id: String,
    spec: VizSpec,
    state: State<'_, AppState>,
) -> Result<VizResult, IpcError> {
    let registry = Arc::clone(&state.registry);
    let cancels = state.cancels.clone();
    let token = cancels.register(&request_id);
    let req_id_done = request_id.clone();

    let res = tauri::async_runtime::spawn_blocking(move || -> Result<VizResult, CoreError> {
        let reg = registry
            .read()
            .map_err(|_| CoreError::io("Failed to read dataset registry.", None))?;
        let entry = reg.get(&spec.dataset_id)?;
        tabrust_core::execute_viz(entry, &spec, &token)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("Query task failed.", Some(e.to_string()))))?;

    cancels.finish(&req_id_done);
    res.map_err(IpcError::from)
}

#[tauri::command]
pub async fn query_table_page(
    request_id: String,
    spec: VizSpec,
    offset: usize,
    limit: usize,
    state: State<'_, AppState>,
) -> Result<TablePage, IpcError> {
    let registry = Arc::clone(&state.registry);
    let cancels = state.cancels.clone();
    let token = cancels.register(&request_id);
    let req_id_done = request_id.clone();

    let res = tauri::async_runtime::spawn_blocking(move || -> Result<TablePage, CoreError> {
        let reg = registry
            .read()
            .map_err(|_| CoreError::io("Failed to read dataset registry.", None))?;
        let entry = reg.get(&spec.dataset_id)?;
        tabrust_core::query_table_page(entry, &spec, offset, limit, &token)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("Table query task failed.", Some(e.to_string()))))?;

    cancels.finish(&req_id_done);
    res.map_err(IpcError::from)
}

#[tauri::command]
pub async fn get_field_values(
    dataset_id: String,
    field: String,
    search: Option<String>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<String>, IpcError> {
    let registry = Arc::clone(&state.registry);
    let lim = limit.unwrap_or(200);
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<String>, CoreError> {
        let reg = registry
            .read()
            .map_err(|_| CoreError::io("Failed to read dataset registry.", None))?;
        let entry = reg.get(&dataset_id)?;
        tabrust_core::get_field_values(entry, &field, search.as_deref(), lim)
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("Field values task failed.", Some(e.to_string()))))?
    .map_err(IpcError::from)
}

#[tauri::command]
pub fn cancel_query(request_id: String, state: State<'_, AppState>) -> bool {
    state.cancels.cancel(&request_id)
}
