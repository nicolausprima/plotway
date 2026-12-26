use std::sync::Arc;
use tauri::State;
use tabrust_core::{
    CalcFieldSpec, CoreError, DatasetMeta, FieldRole, FieldSchema, IpcError, JoinKind, LogicalType,
};

use crate::state::AppState;

#[tauri::command]
pub fn validate_calc_field(
    dataset_id: String,
    name: String,
    expression: String,
    existing_calcs: Option<Vec<CalcFieldSpec>>,
    state: State<'_, AppState>,
) -> Result<(), IpcError> {
    let reg = state
        .registry
        .read()
        .map_err(|_| IpcError::from(CoreError::io("Failed to read dataset registry.", None)))?;
    let entry = reg.get(&dataset_id).map_err(IpcError::from)?;
    let mut effective_meta = entry.meta.clone();
    if let Some(calcs) = existing_calcs {
        let trimmed_name = name.trim();
        for cf in &calcs {
            if cf.name.trim().is_empty()
                || cf.name == trimmed_name
                || effective_meta.fields.iter().any(|f| f.name == cf.name)
            {
                continue;
            }
            if tabrust_core::validate_calc_field(&cf.name, &cf.expression, &effective_meta).is_ok()
            {
                effective_meta.fields.push(FieldSchema {
                    name: cf.name.clone(),
                    logical_type: if cf.role == FieldRole::Measure {
                        LogicalType::Float
                    } else {
                        LogicalType::String
                    },
                    role: cf.role,
                    nullable: true,
                });
            }
        }
    }
    tabrust_core::validate_calc_field(&name, &expression, &effective_meta).map_err(IpcError::from)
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
                .map_err(|_| CoreError::io("Failed to read dataset registry.", None))?;
            let left = reg.get(&left_id)?;
            let right = reg.get(&right_id)?;
            tabrust_core::create_joined_entry(left, right, &left_key, &right_key, kind, &name)?
        };
        let mut reg = registry
            .write()
            .map_err(|_| CoreError::io("Failed to lock dataset registry.", None))?;
        Ok(reg.insert(joined))
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("Join task failed.", Some(e.to_string()))))?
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
pub async fn test_db_connection(
    driver: String,
    connection: String,
    sql: String,
) -> Result<String, IpcError> {
    let driver_label = driver.trim().to_string();
    tauri::async_runtime::spawn_blocking(move || -> Result<String, CoreError> {
        let entry = tabrust_connectors::load_db_query(&driver, &connection, &sql)?;
        let rows = entry.meta.row_count;
        let cols = entry.meta.fields.len();
        Ok(format!("Connected ({driver_label}): {rows} rows, {cols} cols."))
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("DB test task failed.", Some(e.to_string()))))?
    .map_err(IpcError::from)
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
            .map_err(|_| CoreError::io("Failed to lock dataset registry.", None))?;
        Ok(reg.insert(entry))
    })
    .await
    .map_err(|e| IpcError::from(CoreError::io("DB query task failed.", Some(e.to_string()))))?
    .map_err(IpcError::from)
}
