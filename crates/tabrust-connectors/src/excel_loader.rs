use std::path::Path;

use calamine::{open_workbook_auto, Data, Reader};
use polars::prelude::*;
use tabrust_core::{CoreError, DatasetEntry};
use uuid::Uuid;

enum ColKind {
    Int,
    Float,
    Bool,
    String,
}

fn infer_col_kind(rows: &[&[Data]], col_idx: usize) -> ColKind {
    let mut has_int = false;
    let mut has_float = false;
    let mut has_bool = false;
    let mut has_str = false;

    for row in rows {
        match row.get(col_idx) {
            None | Some(Data::Empty) => {}
            Some(Data::Int(_)) => has_int = true,
            Some(Data::Float(_)) => has_float = true,
            Some(Data::Bool(_)) => has_bool = true,
            Some(Data::String(_)) | Some(Data::DateTime(_)) | Some(Data::DateTimeIso(_)) | Some(Data::DurationIso(_)) | Some(Data::Error(_)) => {
                has_str = true;
            }
        }
        if has_str {
            return ColKind::String;
        }
    }

    if has_float || (has_int && has_bool) {
        ColKind::Float
    } else if has_int {
        ColKind::Int
    } else if has_bool {
        ColKind::Bool
    } else {
        ColKind::String
    }
}

pub fn load_excel(path: &Path) -> Result<DatasetEntry, CoreError> {
    let mut workbook = open_workbook_auto(path)
        .map_err(|e| CoreError::connector("Failed to open Excel file.", Some(e.to_string())))?;

    let sheet_name = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| CoreError::connector("Excel workbook contains no sheets.", None))?;

    let range = workbook
        .worksheet_range(&sheet_name)
        .map_err(|e| CoreError::connector("Failed to read Excel sheet.", Some(e.to_string())))?;

    let mut rows_iter = range.rows();
    let header_row = rows_iter
        .next()
        .ok_or_else(|| CoreError::connector("Excel sheet is empty.", None))?;

    let headers: Vec<String> = header_row
        .iter()
        .enumerate()
        .map(|(i, cell)| {
            let s = cell.to_string().trim().to_string();
            if s.is_empty() {
                format!("col_{}", i + 1)
            } else {
                s
            }
        })
        .collect();

    let data_rows: Vec<&[Data]> = rows_iter.collect();
    let mut columns: Vec<Column> = Vec::with_capacity(headers.len());

    for (col_idx, header) in headers.iter().enumerate() {
        let kind = infer_col_kind(&data_rows, col_idx);
        let col = match kind {
            ColKind::Int => {
                let vals: Vec<Option<i64>> = data_rows
                    .iter()
                    .map(|r| match r.get(col_idx) {
                        Some(Data::Int(v)) => Some(*v),
                        Some(Data::Float(v)) => Some(*v as i64),
                        _ => None,
                    })
                    .collect();
                Column::new(header.clone().into(), vals)
            }
            ColKind::Float => {
                let vals: Vec<Option<f64>> = data_rows
                    .iter()
                    .map(|r| match r.get(col_idx) {
                        Some(Data::Float(v)) => Some(*v),
                        Some(Data::Int(v)) => Some(*v as f64),
                        _ => None,
                    })
                    .collect();
                Column::new(header.clone().into(), vals)
            }
            ColKind::Bool => {
                let vals: Vec<Option<bool>> = data_rows
                    .iter()
                    .map(|r| match r.get(col_idx) {
                        Some(Data::Bool(b)) => Some(*b),
                        _ => None,
                    })
                    .collect();
                Column::new(header.clone().into(), vals)
            }
            ColKind::String => {
                let vals: Vec<Option<String>> = data_rows
                    .iter()
                    .map(|r| match r.get(col_idx) {
                        None | Some(Data::Empty) => None,
                        Some(other) => Some(other.to_string()),
                    })
                    .collect();
                Column::new(header.clone().into(), vals)
            }
        };
        columns.push(col);
    }

    let df = DataFrame::new(columns)
        .map_err(|e| CoreError::connector("Failed to build DataFrame from Excel file.", Some(e.to_string())))?;

    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("dataset.xlsx")
        .to_string();

    Ok(DatasetEntry::from_dataframe(
        Uuid::new_v4().to_string(),
        name,
        path.to_string_lossy().into_owned(),
        "xlsx".to_string(),
        df,
    ))
}
