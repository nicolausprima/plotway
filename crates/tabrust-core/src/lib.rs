pub mod compiler;
pub mod error;
pub mod executor;
pub mod expr;
pub mod join;
pub mod registry;
pub mod schema;
pub mod viz_spec;

pub use error::{CoreError, ErrorCode, IpcError};
pub use executor::{
    cache_dataset_to_parquet, execute_viz, export_viz_to_file, get_field_values, preview_dataset,
    query_table_page, CancelRegistry,
};
pub use expr::{compile_calc_expr, validate_calc_field};
pub use join::{create_joined_entry, JoinKind};
pub use registry::{DatasetEntry, DatasetRegistry};
pub use schema::{CellValue, ColumnMeta, DatasetMeta, FieldRole, FieldSchema, LogicalType, TablePage, VizResult};
pub use viz_spec::{
    resolve_chart_type, Aggregation, CalcFieldSpec, ChartType, DateGranularity, FilterSpec,
    MarksSpec, ShelfItem, SortDirection, SortSpec, TableCalc, VizOptions, VizSpec,
};
