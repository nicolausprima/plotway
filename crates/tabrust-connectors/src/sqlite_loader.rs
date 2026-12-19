use std::path::Path;

use polars::prelude::*;
use rusqlite::{types::ValueRef, Connection, OpenFlags};
use tabrust_core::{CoreError, DatasetEntry};
use uuid::Uuid;

#[derive(Clone, Copy)]
enum SqlColKind {
    Int,
    Float,
    String,
}

pub fn load_sqlite(db_path: &str, sql: &str) -> Result<DatasetEntry, CoreError> {
    let p = Path::new(db_path);
    if !p.exists() {
        return Err(CoreError::not_found(format!(
            "File SQLite tidak ditemukan: {db_path}"
        )));
    }

    let conn = Connection::open_with_flags(p, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| CoreError::connector("Gagal membuka database SQLite.", Some(e.to_string())))?;

    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| CoreError::connector("Query SQLite tidak valid.", Some(e.to_string())))?;

    let col_names: Vec<String> = stmt.column_names().iter().map(|s| (*s).to_string()).collect();
    let n_cols = col_names.len();
    if n_cols == 0 {
        return Err(CoreError::connector("Query tidak mengembalikan kolom.", None));
    }

    let mut kinds: Vec<Option<SqlColKind>> = vec![None; n_cols];
    let mut raw_rows: Vec<Vec<Option<rusqlite::types::Value>>> = Vec::new();

    let mut rows = stmt
        .query([])
        .map_err(|e| CoreError::connector("Gagal menjalankan query SQLite.", Some(e.to_string())))?;

    while let Some(row) = rows
        .next()
        .map_err(|e| CoreError::connector("Gagal membaca baris SQLite.", Some(e.to_string())))?
    {
        let mut r = Vec::with_capacity(n_cols);
        for (i, kind_slot) in kinds.iter_mut().enumerate() {
            let vref = row
                .get_ref(i)
                .map_err(|e| CoreError::connector("Gagal membaca nilai kolom.", Some(e.to_string())))?;
            let owned = match vref {
                ValueRef::Null => None,
                ValueRef::Integer(n) => {
                    if kind_slot.is_none() {
                        *kind_slot = Some(SqlColKind::Int);
                    }
                    Some(rusqlite::types::Value::Integer(n))
                }
                ValueRef::Real(f) => {
                    if !matches!(kind_slot, Some(SqlColKind::String)) {
                        *kind_slot = Some(SqlColKind::Float);
                    }
                    Some(rusqlite::types::Value::Real(f))
                }
                ValueRef::Text(bytes) => {
                    *kind_slot = Some(SqlColKind::String);
                    Some(rusqlite::types::Value::Text(
                        String::from_utf8_lossy(bytes).into_owned(),
                    ))
                }
                ValueRef::Blob(_) => {
                    *kind_slot = Some(SqlColKind::String);
                    Some(rusqlite::types::Value::Text("[blob]".to_string()))
                }
            };
            r.push(owned);
        }
        raw_rows.push(r);
    }

    let mut columns: Vec<Column> = Vec::with_capacity(n_cols);
    for (i, name) in col_names.iter().enumerate() {
        let col = match kinds[i].as_ref().unwrap_or(&SqlColKind::String) {
            SqlColKind::Int => {
                let vals: Vec<Option<i64>> = raw_rows
                    .iter()
                    .map(|r| match &r[i] {
                        Some(rusqlite::types::Value::Integer(n)) => Some(*n),
                        Some(rusqlite::types::Value::Real(f)) => Some(*f as i64),
                        _ => None,
                    })
                    .collect();
                Column::new(name.clone().into(), vals)
            }
            SqlColKind::Float => {
                let vals: Vec<Option<f64>> = raw_rows
                    .iter()
                    .map(|r| match &r[i] {
                        Some(rusqlite::types::Value::Real(f)) => Some(*f),
                        Some(rusqlite::types::Value::Integer(n)) => Some(*n as f64),
                        _ => None,
                    })
                    .collect();
                Column::new(name.clone().into(), vals)
            }
            SqlColKind::String => {
                let vals: Vec<Option<String>> = raw_rows
                    .iter()
                    .map(|r| match &r[i] {
                        Some(rusqlite::types::Value::Text(s)) => Some(s.clone()),
                        Some(rusqlite::types::Value::Integer(n)) => Some(n.to_string()),
                        Some(rusqlite::types::Value::Real(f)) => Some(f.to_string()),
                        _ => None,
                    })
                    .collect();
                Column::new(name.clone().into(), vals)
            }
        };
        columns.push(col);
    }

    let df = DataFrame::new(columns)
        .map_err(|e| CoreError::connector("Gagal menyusun DataFrame dari SQLite.", Some(e.to_string())))?;

    let display_name = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("sqlite_query")
        .to_string();

    Ok(DatasetEntry::from_dataframe(
        Uuid::new_v4().to_string(),
        display_name,
        db_path.to_owned(),
        "sqlite".to_string(),
        df,
    ))
}
