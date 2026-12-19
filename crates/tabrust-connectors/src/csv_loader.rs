use std::path::Path;
use polars::prelude::*;
use tabrust_core::{CoreError, DatasetEntry};
use uuid::Uuid;

pub fn load_csv(path: &Path) -> Result<DatasetEntry, CoreError> {
    let lf = LazyCsvReader::new(path)
        .with_has_header(true)
        .with_infer_schema_length(Some(10_000))
        .with_try_parse_dates(true)
        .finish()
        .map_err(|e| CoreError::connector("Gagal membuka file CSV.", Some(e.to_string())))?;

    let count_df = lf
        .clone()
        .select([len().alias("n")])
        .collect()
        .map_err(|e| CoreError::connector("Gagal menghitung baris CSV.", Some(e.to_string())))?;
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

    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("dataset.csv")
        .to_string();

    DatasetEntry::from_lazy(
        Uuid::new_v4().to_string(),
        name,
        path.to_string_lossy().into_owned(),
        "csv".to_string(),
        lf,
        row_count,
    )
}
