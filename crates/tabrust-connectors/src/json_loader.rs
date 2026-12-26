use std::fs::File;
use std::num::NonZeroUsize;
use std::path::Path;
use polars::prelude::*;
use tabrust_core::{CoreError, DatasetEntry};
use uuid::Uuid;

pub fn load_ndjson(path: &Path) -> Result<DatasetEntry, CoreError> {
    let lf = LazyJsonLineReader::new(path.to_path_buf())
        .with_infer_schema_length(NonZeroUsize::new(10_000))
        .finish()
        .map_err(|e| CoreError::connector("Failed to open NDJSON file.", Some(e.to_string())))?;

    let count_df = lf
        .clone()
        .select([len().alias("n")])
        .collect()
        .map_err(|e| CoreError::connector("Failed to count NDJSON rows.", Some(e.to_string())))?;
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
        .unwrap_or("dataset.ndjson")
        .to_string();

    DatasetEntry::from_lazy(
        Uuid::new_v4().to_string(),
        name,
        path.to_string_lossy().into_owned(),
        "ndjson".to_string(),
        lf,
        row_count,
    )
}

pub fn load_json(path: &Path) -> Result<DatasetEntry, CoreError> {
    let file = File::open(path)
        .map_err(|e| CoreError::io("Failed to open JSON file.", Some(e.to_string())))?;
    let df = JsonReader::new(file)
        .finish()
        .map_err(|e| CoreError::connector("Failed to parse JSON file.", Some(e.to_string())))?;

    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("dataset.json")
        .to_string();

    Ok(DatasetEntry::from_dataframe(
        Uuid::new_v4().to_string(),
        name,
        path.to_string_lossy().into_owned(),
        "json".to_string(),
        df,
    ))
}
