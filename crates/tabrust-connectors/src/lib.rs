mod csv_loader;
pub mod db;
#[cfg(feature = "excel")]
mod excel_loader;
mod json_loader;
#[cfg(feature = "sqlite")]
mod sqlite_loader;
#[cfg(feature = "postgres")]
mod postgres_loader;
#[cfg(feature = "mysql")]
mod mysql_loader;

use std::path::Path;
use tabrust_core::{CoreError, DatasetEntry};

pub use csv_loader::{load_csv_with_options, preview_csv, CsvImportOptions, CsvPreview};
pub use db::{enabled_db_drivers, load_db_query, sanitize_connection_url, validate_readonly_sql};

pub fn supported_formats() -> &'static [&'static str] {
    #[cfg(feature = "excel")]
    {
        &["csv", "tsv", "json", "ndjson", "parquet", "xlsx", "xls", "xlsm"]
    }
    #[cfg(not(feature = "excel"))]
    {
        &["csv", "tsv", "json", "ndjson", "parquet"]
    }
}

pub fn load_file(path: &str, format_override: Option<&str>) -> Result<DatasetEntry, CoreError> {
    let p = Path::new(path);
    if !p.exists() {
        return Err(CoreError::not_found(format!("File not found: {path}")));
    }

    let ext = format_override
        .map(|s| s.to_lowercase())
        .or_else(|| p.extension().and_then(|e| e.to_str()).map(|s| s.to_lowercase()))
        .unwrap_or_default();

    match ext.as_str() {
        "csv" | "tsv" => csv_loader::load_csv(p),
        "parquet" | "pq" => {
            use polars::prelude::*;
            let lf = LazyFrame::scan_parquet(p, ScanArgsParquet::default())
                .map_err(|e| CoreError::connector("Failed to open Parquet file.", Some(e.to_string())))?;
            let count_df = lf
                .clone()
                .select([len().alias("n")])
                .collect()
                .map_err(|e| CoreError::connector("Failed to count Parquet rows.", Some(e.to_string())))?;
            let row_count = count_df
                .column("n")
                .ok()
                .and_then(|c| c.get(0).ok())
                .map(|v| match v {
                    AnyValue::UInt32(n) => n as usize,
                    AnyValue::UInt64(n) => n as usize,
                    _ => 0,
                })
                .unwrap_or(0);
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("dataset.parquet")
                .to_string();
            DatasetEntry::from_lazy(
                uuid::Uuid::new_v4().to_string(),
                name,
                p.to_string_lossy().into_owned(),
                "parquet".to_string(),
                lf,
                row_count,
            )
        }
        "ndjson" | "jsonl" => json_loader::load_ndjson(p),
        "json" => json_loader::load_json(p),
        #[cfg(feature = "excel")]
        "xlsx" | "xls" | "xlsm" => excel_loader::load_excel(p),
        other => Err(CoreError::unsupported(format!(
            "File format '{other}' is not supported."
        ))),
    }
}
