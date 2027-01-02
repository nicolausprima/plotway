use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use polars::prelude::*;

use crate::compiler::{compile_viz, DEFAULT_CHART_ROW_CAP};
use crate::error::CoreError;
use crate::registry::DatasetEntry;
use crate::schema::{
    any_value_to_cell, infer_logical_type, CellValue, ColumnMeta, FieldRole, TablePage, VizResult,
};
use crate::viz_spec::{resolve_chart_type, TableCalc, VizSpec};

#[derive(Default, Clone)]
pub struct CancelRegistry {
    tokens: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

impl CancelRegistry {
    pub fn register(&self, request_id: &str) -> Arc<AtomicBool> {
        let token = Arc::new(AtomicBool::new(false));
        if let Ok(mut map) = self.tokens.lock() {
            if let Some(prev) = map.insert(request_id.to_owned(), token.clone()) {
                prev.store(true, Ordering::SeqCst);
            }
        }
        token
    }

    pub fn cancel(&self, request_id: &str) -> bool {
        if let Ok(map) = self.tokens.lock() {
            if let Some(tok) = map.get(request_id) {
                tok.store(true, Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    pub fn finish(&self, request_id: &str) {
        if let Ok(mut map) = self.tokens.lock() {
            map.remove(request_id);
        }
    }
}

fn df_to_columns_and_rows(
    df: &DataFrame,
    roles: Option<&[FieldRole]>,
) -> (Vec<ColumnMeta>, Vec<Vec<CellValue>>) {
    let cols = df.get_columns();
    let columns: Vec<ColumnMeta> = cols
        .iter()
        .enumerate()
        .map(|(idx, c)| {
            let logical_type = infer_logical_type(c.dtype());
            let role = roles
                .and_then(|r| r.get(idx).copied())
                .unwrap_or_else(|| logical_type.default_role());
            ColumnMeta {
                name: c.name().to_string(),
                logical_type,
                role,
            }
        })
        .collect();

    let n_rows = df.height();
    let mut rows = Vec::with_capacity(n_rows);
    for r in 0..n_rows {
        let mut row = Vec::with_capacity(cols.len());
        for c in cols {
            let val = c.get(r).unwrap_or(AnyValue::Null);
            row.push(any_value_to_cell(val));
        }
        rows.push(row);
    }

    (columns, rows)
}

fn cell_as_f64(cell: &CellValue) -> Option<f64> {
    match cell {
        CellValue::Int(n) => Some(*n as f64),
        CellValue::Float(f) => {
            if f.is_finite() {
                Some(*f)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn apply_table_calcs(columns: &[ColumnMeta], rows: &mut [Vec<CellValue>], spec: &VizSpec) {
    if rows.is_empty() {
        return;
    }
    let items = spec.all_shelf_items();
    for item in items {
        let Some(calc) = item.table_calc else { continue };
        if calc == TableCalc::None {
            continue;
        }
        let target_name = item.output_name(true);
        let Some(col_idx) = columns.iter().position(|c| c.name == target_name) else {
            continue;
        };
        match calc {
            TableCalc::None => {}
            TableCalc::PercentOfTotal => {
                let total: f64 = rows
                    .iter()
                    .filter_map(|r| r.get(col_idx).and_then(cell_as_f64))
                    .sum();
                if total != 0.0 {
                    for r in rows.iter_mut() {
                        if let Some(v) = r.get(col_idx).and_then(cell_as_f64) {
                            r[col_idx] = CellValue::Float(v / total);
                        }
                    }
                }
            }
            TableCalc::RunningTotal => {
                let mut acc = 0.0;
                for r in rows.iter_mut() {
                    if let Some(v) = r.get(col_idx).and_then(cell_as_f64) {
                        acc += v;
                        r[col_idx] = CellValue::Float(acc);
                    }
                }
            }
            TableCalc::DiffPrev => {
                let mut prev: Option<f64> = None;
                for r in rows.iter_mut() {
                    let cur = r.get(col_idx).and_then(cell_as_f64);
                    match (prev, cur) {
                        (Some(p), Some(c)) => r[col_idx] = CellValue::Float(c - p),
                        (None, Some(_)) => r[col_idx] = CellValue::Null,
                        _ => {}
                    }
                    prev = cur;
                }
            }
        }
    }
}

pub fn execute_viz(
    entry: &DatasetEntry,
    spec: &VizSpec,
    cancel_flag: &AtomicBool,
) -> Result<VizResult, CoreError> {
    let start = Instant::now();
    if cancel_flag.load(Ordering::SeqCst) {
        return Err(CoreError::cancelled());
    }

    let (lf, roles) = compile_viz(entry.lazy_frame(), &entry.meta, spec, true)?;
    let df = lf.collect()?;

    if cancel_flag.load(Ordering::SeqCst) {
        return Err(CoreError::cancelled());
    }

    let cap = spec
        .limit
        .unwrap_or(DEFAULT_CHART_ROW_CAP)
        .clamp(1, DEFAULT_CHART_ROW_CAP);
    let truncated = df.height() > cap;
    let df = if truncated { df.head(Some(cap)) } else { df };

    let (columns, mut rows) = df_to_columns_and_rows(&df, Some(&roles));
    apply_table_calcs(&columns, &mut rows, spec);
    let returned_rows = rows.len();
    let effective_chart = resolve_chart_type(spec, &entry.meta);

    Ok(VizResult {
        columns,
        rows,
        elapsed_ms: start.elapsed().as_millis() as u64,
        source_rows: entry.meta.row_count,
        returned_rows,
        truncated,
        effective_chart,
    })
}

pub fn preview_dataset(
    entry: &DatasetEntry,
    offset: usize,
    limit: usize,
) -> Result<TablePage, CoreError> {
    let start = Instant::now();
    let safe_limit = limit.clamp(1, 500);
    let df = entry
        .lazy_frame()
        .slice(offset as i64, safe_limit as u32)
        .collect()?;
    let (columns, rows) = df_to_columns_and_rows(&df, None);

    Ok(TablePage {
        columns,
        rows,
        offset,
        limit: safe_limit,
        total_rows: entry.meta.row_count,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

pub fn query_table_page(
    entry: &DatasetEntry,
    spec: &VizSpec,
    offset: usize,
    limit: usize,
    cancel_flag: &AtomicBool,
) -> Result<TablePage, CoreError> {
    let start = Instant::now();
    if cancel_flag.load(Ordering::SeqCst) {
        return Err(CoreError::cancelled());
    }

    let safe_limit = limit.clamp(1, 500);
    let (lf, roles) = compile_viz(entry.lazy_frame(), &entry.meta, spec, false)?;

    let total_df = lf
        .clone()
        .select([len().alias("total")])
        .collect()?;
    let total_rows = total_df
        .column("total")
        .ok()
        .and_then(|c| c.get(0).ok())
        .map(|v| match v {
            AnyValue::UInt32(n) => n as usize,
            AnyValue::UInt64(n) => n as usize,
            AnyValue::Int64(n) => n.max(0) as usize,
            _ => 0,
        })
        .unwrap_or(0);

    if cancel_flag.load(Ordering::SeqCst) {
        return Err(CoreError::cancelled());
    }

    let page_df = lf.slice(offset as i64, safe_limit as u32).collect()?;
    let (columns, rows) = df_to_columns_and_rows(&page_df, Some(&roles));

    Ok(TablePage {
        columns,
        rows,
        offset,
        limit: safe_limit,
        total_rows,
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

pub fn get_field_values(
    entry: &DatasetEntry,
    field: &str,
    search: Option<&str>,
    limit: usize,
) -> Result<Vec<String>, CoreError> {
    if !entry.meta.fields.iter().any(|f| f.name == field) {
        return Err(CoreError::validation(format!(
            "Column '{field}' not found."
        )));
    }
    let safe_limit = limit.clamp(1, 500);
    let df = entry
        .lazy_frame()
        .select([col(field).cast(DataType::String).alias("v")])
        .filter(col("v").is_not_null())
        .unique(None, UniqueKeepStrategy::First)
        .sort(["v"], SortMultipleOptions::default())
        .collect()?;

    let needle = search
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());

    let mut out = Vec::new();
    if let Ok(col) = df.column("v") {
        for i in 0..df.height() {
            if out.len() >= safe_limit {
                break;
            }
            if let Ok(v) = col.get(i) {
                let s = match v {
                    AnyValue::String(s) => s.to_owned(),
                    AnyValue::StringOwned(s) => s.to_string(),
                    AnyValue::Null => continue,
                    other => other.to_string(),
                };
                if let Some(ref q) = needle {
                    if !s.to_lowercase().contains(q) {
                        continue;
                    }
                }
                out.push(s);
            }
        }
    }
    Ok(out)
}

fn needs_csv_formula_prefix(s: &str) -> bool {
    if s.starts_with(['=', '+', '-', '@', '|', '\t', '\r', '\n']) {
        return true;
    }
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace() || c.is_ascii_control());
    trimmed.starts_with(['=', '+', '-', '@', '|'])
}

fn sanitize_csv_cell(s: &str) -> Cow<'_, str> {
    if needs_csv_formula_prefix(s) {
        Cow::Owned(format!("'{s}"))
    } else {
        Cow::Borrowed(s)
    }
}

fn sanitize_csv_formulas(df: &mut DataFrame) -> Result<(), CoreError> {
    let string_cols: Vec<String> = df
        .get_columns()
        .iter()
        .filter(|c| matches!(c.dtype(), DataType::String))
        .map(|c| c.name().to_string())
        .collect();
    for name in string_cols {
        let Some(idx) = df.get_column_index(&name) else {
            continue;
        };
        let ca = df.get_columns()[idx].str().map_err(|e| {
            CoreError::io(
                "Failed to access string column for CSV export.",
                Some(e.to_string()),
            )
        })?;
        let sanitized: StringChunked = ca
            .into_iter()
            .map(|opt| opt.map(sanitize_csv_cell))
            .collect();
        let mut new_series = sanitized.into_series();
        new_series.rename(name.into());
        df.replace_column(idx, new_series)
            .map_err(|e| CoreError::io("Failed to sanitize CSV column.", Some(e.to_string())))?;
    }
    let header_renames: Vec<(String, String)> = df
        .get_columns()
        .iter()
        .filter_map(|c| {
            let name = c.name().as_str();
            if needs_csv_formula_prefix(name) {
                Some((name.to_string(), format!("'{name}")))
            } else {
                None
            }
        })
        .collect();
    for (old, new) in header_renames {
        df.rename(&old, new.into()).map_err(|e| {
            CoreError::io("Failed to sanitize CSV column header.", Some(e.to_string()))
        })?;
    }
    Ok(())
}

pub fn export_viz_to_file(
    entry: &DatasetEntry,
    spec: &VizSpec,
    path: &str,
    format: &str,
) -> Result<(), CoreError> {
    let (lf, _) = compile_viz(entry.lazy_frame(), &entry.meta, spec, false)?;
    let mut df = lf.collect()?;

    let file = std::fs::File::create(path)
        .map_err(|e| CoreError::io("Failed to create export file.", Some(e.to_string())))?;

    match format.to_lowercase().as_str() {
        "csv" => {
            sanitize_csv_formulas(&mut df)?;
            CsvWriter::new(file)
                .include_header(true)
                .finish(&mut df)
                .map_err(|e| CoreError::io("Failed to write CSV file.", Some(e.to_string())))?;
        }
        "parquet" => {
            ParquetWriter::new(file)
                .finish(&mut df)
                .map_err(|e| CoreError::io("Failed to write Parquet file.", Some(e.to_string())))?;
        }
        other => {
            return Err(CoreError::unsupported(format!(
                "Export format '{other}' is not supported."
            )));
        }
    }
    Ok(())
}

/// Persist a dataset snapshot to Parquet cache for sub-second reopen on 1–10M rows.
pub fn cache_dataset_to_parquet(
    entry: &DatasetEntry,
    cache_path: &str,
) -> Result<DatasetEntry, CoreError> {
    let mut df = entry.lazy_frame().collect()?;
    let file = std::fs::File::create(cache_path)
        .map_err(|e| CoreError::io("Failed to create Parquet cache file.", Some(e.to_string())))?;
    ParquetWriter::new(file)
        .finish(&mut df)
        .map_err(|e| CoreError::io("Failed to write Parquet cache.", Some(e.to_string())))?;

    let lf = LazyFrame::scan_parquet(cache_path, ScanArgsParquet::default())
        .map_err(|e| CoreError::io("Failed to reopen Parquet cache.", Some(e.to_string())))?;

    DatasetEntry::from_lazy(
        entry.meta.id.clone(),
        format!("{} (cache)", entry.meta.name),
        cache_path.to_owned(),
        "parquet".to_string(),
        lf,
        entry.meta.row_count,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::LogicalType;
    use crate::viz_spec::{Aggregation, ChartType, MarksSpec, ShelfItem};

    #[test]
    fn percent_of_total_outputs_unit_fraction() {
        let columns = vec![
            ColumnMeta {
                name: "cat".into(),
                logical_type: LogicalType::String,
                role: FieldRole::Dimension,
            },
            ColumnMeta {
                name: "SUM(sales)".into(),
                logical_type: LogicalType::Float,
                role: FieldRole::Measure,
            },
        ];
        let mut rows = vec![
            vec![CellValue::String("A".into()), CellValue::Float(25.0)],
            vec![CellValue::String("B".into()), CellValue::Float(75.0)],
        ];
        let spec = VizSpec {
            version: 1,
            dataset_id: "d1".into(),
            chart_type: ChartType::Bar,
            columns: vec![ShelfItem {
                field: "cat".into(),
                role: FieldRole::Dimension,
                agg: None,
                date_part: None,
                table_calc: None,
                alias: None,
            }],
            rows: vec![ShelfItem {
                field: "sales".into(),
                role: FieldRole::Measure,
                agg: Some(Aggregation::Sum),
                date_part: None,
                table_calc: Some(TableCalc::PercentOfTotal),
                alias: None,
            }],
            marks: MarksSpec::default(),
            filters: vec![],
            sort: vec![],
            limit: None,
            calculated_fields: vec![],
            options: None,
        };
        apply_table_calcs(&columns, &mut rows, &spec);
        let a = cell_as_f64(&rows[0][1]).expect("float A");
        let b = cell_as_f64(&rows[1][1]).expect("float B");
        assert!((a - 0.25).abs() < 1e-12, "expected 0.25, got {a}");
        assert!((b - 0.75).abs() < 1e-12, "expected 0.75, got {b}");
        assert!(((a + b) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn sanitize_csv_formulas_prefixes_strings_only() {
        let mut df = df![
            "note" => ["=SUM(A1:A2)", "+1+1", "-2", "@cmd", "normal"],
            "amount" => [-42.5_f64, 10.0, 0.0, -0.1, 5.5]
        ]
        .expect("build df");
        sanitize_csv_formulas(&mut df).expect("sanitize");

        let notes: Vec<&str> = df
            .column("note")
            .unwrap()
            .str()
            .unwrap()
            .into_no_null_iter()
            .collect();
        assert_eq!(notes, vec!["'=SUM(A1:A2)", "'+1+1", "'-2", "'@cmd", "normal"]);

        let amounts: Vec<f64> = df
            .column("amount")
            .unwrap()
            .f64()
            .unwrap()
            .into_no_null_iter()
            .collect();
        assert_eq!(amounts, vec![-42.5, 10.0, 0.0, -0.1, 5.5]);
    }

    #[test]
    fn sanitize_csv_formulas_handles_headers_pipes_and_whitespace() {
        let mut df = df![
            "=hdr" => ["  =SUM(A1)", "\t+1", "|cmd", "\r-2", "ok"],
            "val" => [1_i64, 2, 3, 4, 5]
        ]
        .expect("build df");
        sanitize_csv_formulas(&mut df).expect("sanitize");

        assert!(df.column("'=hdr").is_ok());
        assert!(df.column("val").is_ok());
        let col_vals: Vec<&str> = df
            .column("'=hdr")
            .unwrap()
            .str()
            .unwrap()
            .into_no_null_iter()
            .collect();
        assert_eq!(col_vals, vec!["'  =SUM(A1)", "'\t+1", "'|cmd", "'\r-2", "ok"]);
    }
}
