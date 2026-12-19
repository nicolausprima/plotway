use std::sync::Arc;
use tauri::State;
use tabrust_core::{CoreError, DatasetMeta, IpcError, JoinKind};

use crate::state::AppState;

#[tauri::command]
pub fn validate_calc_field(
    dataset_id: String,
    name: String,
    expression: String,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    let reg = state
        .registry
        .read()
        .map_err(|_| IpcError::from(CoreError::io("Gagal membaca dataset registry.", None)))?;
    let entry = reg.get(&dataset_id).map_err(IpcError::from)?;
    tabrust_core::validate_calc_field(&name, &expression, &entry.meta).map_err(IpcError::from)
}

#[tauri::command]
pub async fn create_join_dataset(
    left_id: String,
    right_id: String,
    left_key: String,
    right_key: String,
    kind: JoinKind,
    name: String,
    state: State<'_, AppState>,
) -> Result<DatasetMeta, IpcError> {
    let registry = Arc::clone(&state.registry);
    tauri::async_runtime::spawn_blocking(move || -> Result<DatasetMeta, CoreError> {
        let joined = {
            let reg = registry
                .read()
                .map_err(|_| CoreError::io("Gagal membaca dataset registry.", None))?;
            let left = reg.get(&left_id)?;
            let right = reg.get(&right_id)?;
            tabrust_core::create_joined_entry(left, right, &left_key, &right_key, kind, &name)?
        };
        let mut reg = registry
            .write()
            .map_err(|_| CoreError::io("Gagal mengunci dataset registry.", None))?;
        Ok(reg.insert(joined))
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("Task join gagal.", Some(e.to_string()))))?
    .map_err(IpcError::from)
}

#[tauri::command]
pub fn get_enabled_db_drivers() -> Vec<String> {
    tabrust_connectors::enabled_db_drivers()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

#[tauri::command]
pub fn test_db_connection(driver: String, connection: String, sql: String) -> Result<String, IpcError> {
    let _safe = tabrust_connectors::validate_readonly_sql(&sql).map_err(IpcError::from)?;
    if connection.trim().is_empty() {
        return Err(IpcError::from(CoreError::validation(
            "Connection string / path DB wajib diisi.",
        )));
    }
    let enabled = tabrust_connectors::enabled_db_drivers();
    if enabled.contains(&driver.to_lowercase().as_str()) {
        Ok(format!("Driver '{driver}' siap digunakan."))
    } else {
        Err(IpcError::from(CoreError::connector(
            format!("Query read-only valid, tetapi driver '{driver}' belum aktif pada build ini."),
            Some(format!(
                "Aktifkan feature '{driver}' di crates/tabrust-connectors/Cargo.toml."
            )),
        )))
    }
}

#[tauri::command]
pub async fn load_db_query(
    driver: String,
    connection: String,
    sql: String,
    state: State<'_, AppState>,
) -> Result<DatasetMeta, IpcError> {
    let registry = Arc::clone(&state.registry);
    tauri::async_runtime::spawn_blocking(move || -> Result<DatasetMeta, CoreError> {
        let entry = tabrust_connectors::load_db_query(&driver, &connection, &sql)?;
        let mut reg = registry
            .write()
            .map_err(|_| CoreError::io("Gagal mengunci dataset registry.", None))?;
        Ok(reg.insert(entry))
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("Task DB gagal.", Some(e.to_string()))))?
    .map_err(IpcError::from)
}
