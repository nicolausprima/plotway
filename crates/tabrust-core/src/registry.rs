use std::collections::HashMap;
use polars::prelude::{DataFrame, IntoLazy, LazyFrame};

use crate::error::CoreError;
use crate::schema::{infer_logical_type, DatasetMeta, FieldSchema};

pub enum DatasetSource {
    Lazy(LazyFrame),
    Eager(DataFrame),
}

pub struct DatasetEntry {
    pub meta: DatasetMeta,
    source: DatasetSource,
}

impl DatasetEntry {
    pub fn from_lazy(
        id: String,
        name: String,
        path: String,
        source_format: String,
        mut lf: LazyFrame,
        row_count: usize,
    ) -> Result<Self, CoreError> {
        let schema = lf.collect_schema()?;
        let fields = schema
            .iter()
            .map(|(col_name, dt)| {
                let logical_type = infer_logical_type(dt);
                FieldSchema {
                    name: col_name.to_string(),
                    role: logical_type.default_role(),
                    logical_type,
                    nullable: true,
                }
            })
            .collect();

        Ok(Self {
            meta: DatasetMeta {
                id,
                name,
                path,
                source_format,
                row_count,
                fields,
            },
            source: DatasetSource::Lazy(lf),
        })
    }

    pub fn from_dataframe(
        id: String,
        name: String,
        path: String,
        source_format: String,
        df: DataFrame,
    ) -> Self {
        let row_count = df.height();
        let fields = df
            .get_columns()
            .iter()
            .map(|col| {
                let logical_type = infer_logical_type(col.dtype());
                FieldSchema {
                    name: col.name().to_string(),
                    role: logical_type.default_role(),
                    logical_type,
                    nullable: col.null_count() > 0,
                }
            })
            .collect();

        Self {
            meta: DatasetMeta {
                id,
                name,
                path,
                source_format,
                row_count,
                fields,
            },
            source: DatasetSource::Eager(df),
        }
    }

    pub fn lazy_frame(&self) -> LazyFrame {
        match &self.source {
            DatasetSource::Lazy(lf) => lf.clone(),
            DatasetSource::Eager(df) => df.clone().lazy(),
        }
    }
}

#[derive(Default)]
pub struct DatasetRegistry {
    datasets: HashMap<String, DatasetEntry>,
}

impl DatasetRegistry {
    pub fn insert(&mut self, entry: DatasetEntry) -> DatasetMeta {
        let meta = entry.meta.clone();
        self.datasets.insert(meta.id.clone(), entry);
        meta
    }

    pub fn get(&self, id: &str) -> Result<&DatasetEntry, CoreError> {
        self.datasets
            .get(id)
            .ok_or_else(|| CoreError::not_found(format!("Dataset '{id}' not found.")))
    }

    pub fn remove(&mut self, id: &str) -> bool {
        self.datasets.remove(id).is_some()
    }

    pub fn list(&self) -> Vec<DatasetMeta> {
        let mut items: Vec<DatasetMeta> = self.datasets.values().map(|e| e.meta.clone()).collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        items
    }
}
