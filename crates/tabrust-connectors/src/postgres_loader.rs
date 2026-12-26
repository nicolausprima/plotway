use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, SecondsFormat, Utc};
use polars::prelude::*;
use postgres::{
    types::{FromSql, Type},
    Client, NoTls,
};
use tabrust_core::{CoreError, DatasetEntry};
use uuid::Uuid;

/// Probes whether a PostgreSQL cell of any type is SQL NULL without failing
/// `FromSql::accepts` on unsupported types such as NUMERIC.
struct PgNullProbe(bool);

impl<'a> FromSql<'a> for PgNullProbe {
    fn from_sql(
        _ty: &Type,
        _raw: &'a [u8],
    ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Ok(Self(false))
    }

    fn from_sql_null(_ty: &Type) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Ok(Self(true))
    }

    fn accepts(_ty: &Type) -> bool {
        true
    }
}

use crate::db::{extract_db_display_name, sanitize_connection_url};

#[derive(Clone, Copy)]
enum SqlColKind {
    Int,
    Float,
    String,
}

enum PgCell {
    Int(i64),
    Float(f64),
    Text(String),
}

pub fn load_postgres(conn_str: &str, sql: &str) -> Result<DatasetEntry, CoreError> {
    let mut client = Client::connect(conn_str, NoTls).map_err(|e| {
        let msg = e.to_string();
        let hint = if msg.to_lowercase().contains("ssl") || msg.to_lowercase().contains("tls") {
            format!("{msg} (this build uses NoTls; for local servers try ?sslmode=disable)")
        } else {
            msg
        };
        CoreError::connector("Failed to connect to PostgreSQL.", Some(hint))
    })?;

    let mut tx = client
        .build_transaction()
        .read_only(true)
        .start()
        .map_err(|e| {
            CoreError::connector(
                "Failed to start read-only PostgreSQL transaction.",
                Some(e.to_string()),
            )
        })?;

    let stmt = tx.prepare(sql).map_err(|e| {
        CoreError::connector("Invalid PostgreSQL query.", Some(e.to_string()))
    })?;

    let col_names: Vec<String> = stmt.columns().iter().map(|c| c.name().to_string()).collect();
    let col_types: Vec<Type> = stmt.columns().iter().map(|c| c.type_().clone()).collect();
    let n_cols = col_names.len();
    if n_cols == 0 {
        return Err(CoreError::connector("Query returned no columns.", None));
    }

    let rows = tx.query(&stmt, &[]).map_err(|e| {
        CoreError::connector("Failed to execute PostgreSQL query.", Some(e.to_string()))
    })?;

    let mut kinds: Vec<Option<SqlColKind>> = vec![None; n_cols];
    let mut raw_rows: Vec<Vec<Option<PgCell>>> = Vec::with_capacity(rows.len());

    for row in &rows {
        let mut r = Vec::with_capacity(n_cols);
        for (i, ty) in col_types.iter().enumerate() {
            let cell = read_pg_cell(row, i, ty)?;
            if let Some(ref c) = cell {
                match c {
                    PgCell::Int(_) => {
                        if kinds[i].is_none() {
                            kinds[i] = Some(SqlColKind::Int);
                        }
                    }
                    PgCell::Float(_) => {
                        if !matches!(kinds[i], Some(SqlColKind::String)) {
                            kinds[i] = Some(SqlColKind::Float);
                        }
                    }
                    PgCell::Text(_) => {
                        kinds[i] = Some(SqlColKind::String);
                    }
                }
            }
            r.push(cell);
        }
        raw_rows.push(r);
    }

    let _ = tx.rollback();

    let mut columns: Vec<Column> = Vec::with_capacity(n_cols);
    for (i, name) in col_names.iter().enumerate() {
        let col = match kinds[i].unwrap_or(SqlColKind::String) {
            SqlColKind::Int => {
                let vals: Vec<Option<i64>> = raw_rows
                    .iter()
                    .map(|r| match &r[i] {
                        Some(PgCell::Int(n)) => Some(*n),
                        Some(PgCell::Float(f)) => Some(*f as i64),
                        _ => None,
                    })
                    .collect();
                Column::new(name.clone().into(), vals)
            }
            SqlColKind::Float => {
                let vals: Vec<Option<f64>> = raw_rows
                    .iter()
                    .map(|r| match &r[i] {
                        Some(PgCell::Float(f)) => Some(*f),
                        Some(PgCell::Int(n)) => Some(*n as f64),
                        _ => None,
                    })
                    .collect();
                Column::new(name.clone().into(), vals)
            }
            SqlColKind::String => {
                let vals: Vec<Option<String>> = raw_rows
                    .iter()
                    .map(|r| match &r[i] {
                        Some(PgCell::Text(s)) => Some(s.clone()),
                        Some(PgCell::Int(n)) => Some(n.to_string()),
                        Some(PgCell::Float(f)) => Some(f.to_string()),
                        _ => None,
                    })
                    .collect();
                Column::new(name.clone().into(), vals)
            }
        };
        columns.push(col);
    }

    let df = DataFrame::new(columns).map_err(|e| {
        CoreError::connector(
            "Failed to build DataFrame from PostgreSQL result.",
            Some(e.to_string()),
        )
    })?;

    let display_name = extract_db_display_name(conn_str, "postgres_query");
    let safe_source = sanitize_connection_url(conn_str);

    Ok(DatasetEntry::from_dataframe(
        Uuid::new_v4().to_string(),
        display_name,
        safe_source,
        "postgres".to_string(),
        df,
    ))
}

fn read_pg_cell(row: &postgres::Row, idx: usize, ty: &Type) -> Result<Option<PgCell>, CoreError> {
    match *ty {
        Type::INT2 => row
            .try_get::<_, Option<i16>>(idx)
            .map(|o| o.map(|v| PgCell::Int(v as i64)))
            .map_err(|e| cell_err(idx, e)),
        Type::INT4 => row
            .try_get::<_, Option<i32>>(idx)
            .map(|o| o.map(|v| PgCell::Int(v as i64)))
            .map_err(|e| cell_err(idx, e)),
        Type::INT8 => row
            .try_get::<_, Option<i64>>(idx)
            .map(|o| o.map(PgCell::Int))
            .map_err(|e| cell_err(idx, e)),
        Type::FLOAT4 => row
            .try_get::<_, Option<f32>>(idx)
            .map(|o| o.map(|v| PgCell::Float(v as f64)))
            .map_err(|e| cell_err(idx, e)),
        Type::FLOAT8 => row
            .try_get::<_, Option<f64>>(idx)
            .map(|o| o.map(PgCell::Float))
            .map_err(|e| cell_err(idx, e)),
        Type::BOOL => row
            .try_get::<_, Option<bool>>(idx)
            .map(|o| o.map(|v| PgCell::Text(if v { "true" } else { "false" }.to_string())))
            .map_err(|e| cell_err(idx, e)),
        Type::DATE => row
            .try_get::<_, Option<NaiveDate>>(idx)
            .map(|o| o.map(|v| PgCell::Text(v.format("%Y-%m-%d").to_string())))
            .map_err(|e| cell_err(idx, e)),
        Type::TIMESTAMP => row
            .try_get::<_, Option<NaiveDateTime>>(idx)
            .map(|o| o.map(|v| PgCell::Text(v.format("%Y-%m-%d %H:%M:%S%.f").to_string())))
            .map_err(|e| cell_err(idx, e)),
        Type::TIMESTAMPTZ => row
            .try_get::<_, Option<DateTime<Utc>>>(idx)
            .map(|o| o.map(|v| PgCell::Text(v.to_rfc3339_opts(SecondsFormat::AutoSi, true))))
            .map_err(|e| cell_err(idx, e)),
        Type::TIME => row
            .try_get::<_, Option<NaiveTime>>(idx)
            .map(|o| o.map(|v| PgCell::Text(v.format("%H:%M:%S%.f").to_string())))
            .map_err(|e| cell_err(idx, e)),
        Type::UUID => row
            .try_get::<_, Option<Uuid>>(idx)
            .map(|o| o.map(|v| PgCell::Text(v.to_string())))
            .map_err(|e| cell_err(idx, e)),
        Type::JSON | Type::JSONB => row
            .try_get::<_, Option<serde_json::Value>>(idx)
            .map(|o| o.map(|v| PgCell::Text(v.to_string())))
            .map_err(|e| cell_err(idx, e)),
        Type::BYTEA => row
            .try_get::<_, Option<Vec<u8>>>(idx)
            .map(|o| o.map(|_| PgCell::Text("[blob]".to_string())))
            .map_err(|e| cell_err(idx, e)),
        Type::TEXT | Type::VARCHAR | Type::BPCHAR | Type::NAME | Type::CHAR | Type::UNKNOWN => row
            .try_get::<_, Option<String>>(idx)
            .map(|o| o.map(PgCell::Text))
            .map_err(|e| cell_err(idx, e)),
        _ => {
            // Check SQL NULL before typed decoding so NULL never renders as "[type]".
            if matches!(row.try_get::<_, PgNullProbe>(idx), Ok(PgNullProbe(true))) {
                return Ok(None);
            }
            if let Ok(opt) = row.try_get::<_, Option<String>>(idx) {
                return Ok(opt.map(PgCell::Text));
            }
            if let Ok(opt) = row.try_get::<_, Option<f64>>(idx) {
                return Ok(opt.map(PgCell::Float));
            }
            if let Ok(opt) = row.try_get::<_, Option<i64>>(idx) {
                return Ok(opt.map(PgCell::Int));
            }
            // Note: NUMERIC is not decoded yet without adding `rust_decimal`.
            Ok(Some(PgCell::Text(format!("[{}]", ty.name()))))
        }
    }
}

fn cell_err(idx: usize, err: postgres::Error) -> CoreError {
    CoreError::connector(
        format!("Failed to read PostgreSQL column index {idx}."),
        Some(err.to_string()),
    )
}
