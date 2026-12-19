use polars::prelude::{AnyValue, DataType};
use serde::{Deserialize, Serialize};

use crate::viz_spec::ChartType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogicalType {
    String,
    Integer,
    Float,
    Boolean,
    Date,
    DateTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldRole {
    Dimension,
    Measure,
}

impl LogicalType {
    pub fn default_role(self) -> FieldRole {
        match self {
            Self::Integer | Self::Float => FieldRole::Measure,
            Self::String | Self::Boolean | Self::Date | Self::DateTime => FieldRole::Dimension,
        }
    }
}

pub fn infer_logical_type(dt: &DataType) -> LogicalType {
    match dt {
        DataType::Int8
        | DataType::Int16
        | DataType::Int32
        | DataType::Int64
        | DataType::UInt8
        | DataType::UInt16
        | DataType::UInt32
        | DataType::UInt64 => LogicalType::Integer,
        DataType::Float32 | DataType::Float64 => LogicalType::Float,
        DataType::Boolean => LogicalType::Boolean,
        DataType::Date => LogicalType::Date,
        DataType::Datetime(_, _) | DataType::Time | DataType::Duration(_) => LogicalType::DateTime,
        _ => LogicalType::String,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldSchema {
    pub name: String,
    pub logical_type: LogicalType,
    pub role: FieldRole,
    pub nullable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetMeta {
    pub id: String,
    pub name: String,
    pub path: String,
    pub source_format: String,
    pub row_count: usize,
    pub fields: Vec<FieldSchema>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColumnMeta {
    pub name: String,
    pub logical_type: LogicalType,
    pub role: FieldRole,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CellValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
}

pub fn any_value_to_cell(val: AnyValue<'_>) -> CellValue {
    match val {
        AnyValue::Null => CellValue::Null,
        AnyValue::Boolean(b) => CellValue::Bool(b),
        AnyValue::Int8(n) => CellValue::Int(n as i64),
        AnyValue::Int16(n) => CellValue::Int(n as i64),
        AnyValue::Int32(n) => CellValue::Int(n as i64),
        AnyValue::Int64(n) => CellValue::Int(n),
        AnyValue::UInt8(n) => CellValue::Int(n as i64),
        AnyValue::UInt16(n) => CellValue::Int(n as i64),
        AnyValue::UInt32(n) => CellValue::Int(n as i64),
        AnyValue::UInt64(n) => CellValue::Int(n.min(i64::MAX as u64) as i64),
        AnyValue::Float32(f) => {
            if f.is_finite() {
                CellValue::Float(f as f64)
            } else {
                CellValue::Null
            }
        }
        AnyValue::Float64(f) => {
            if f.is_finite() {
                CellValue::Float(f)
            } else {
                CellValue::Null
            }
        }
        AnyValue::String(s) => CellValue::String(s.to_owned()),
        AnyValue::StringOwned(s) => CellValue::String(s.to_string()),
        other => CellValue::String(other.to_string()),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VizResult {
    pub columns: Vec<ColumnMeta>,
    pub rows: Vec<Vec<CellValue>>,
    pub elapsed_ms: u64,
    pub source_rows: usize,
    pub returned_rows: usize,
    pub truncated: bool,
    pub effective_chart: ChartType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TablePage {
    pub columns: Vec<ColumnMeta>,
    pub rows: Vec<Vec<CellValue>>,
    pub offset: usize,
    pub limit: usize,
    pub total_rows: usize,
    pub elapsed_ms: u64,
}
