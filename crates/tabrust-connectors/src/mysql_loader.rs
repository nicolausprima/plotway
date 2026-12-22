use mysql::{prelude::Queryable, Opts, Pool, Value};
use polars::prelude::*;
use tabrust_core::{CoreError, DatasetEntry};
use uuid::Uuid;

use crate::db::{extract_db_display_name, sanitize_connection_url};

#[derive(Clone, Copy)]
enum SqlColKind {
    Int,
    Float,
    String,
}

enum MyCell {
    Int(i64),
    Float(f64),
    Text(String),
}

pub fn load_mysql(conn_str: &str, sql: &str) -> Result<DatasetEntry, CoreError> {
    let opts = Opts::from_url(conn_str).map_err(|e| {
        CoreError::validation(format!("Invalid MySQL connection URL: {e}"))
    })?;

    let pool = Pool::new(opts).map_err(|e| {
        CoreError::connector("Failed to initialize MySQL connection pool.", Some(e.to_string()))
    })?;

    let mut conn = pool.get_conn().map_err(|e| {
        CoreError::connector("Failed to connect to MySQL.", Some(e.to_string()))
    })?;

    conn.query_drop("START TRANSACTION READ ONLY").map_err(|e| {
        CoreError::connector(
            "Failed to start read-only MySQL transaction.",
            Some(e.to_string()),
        )
    })?;

    let mut result = conn.query_iter(sql).map_err(|e| {
        CoreError::connector("Failed to execute MySQL query.", Some(e.to_string()))
    })?;

    let col_names: Vec<String> = result
        .columns()
        .as_ref()
        .iter()
        .map(|c| c.name_str().into_owned())
        .collect();
    let n_cols = col_names.len();
    if n_cols == 0 {
        drop(result);
        let _ = conn.query_drop("ROLLBACK");
        return Err(CoreError::connector("Query returned no columns.", None));
    }

    let mut kinds: Vec<Option<SqlColKind>> = vec![None; n_cols];
    let mut raw_rows: Vec<Vec<Option<MyCell>>> = Vec::new();

    for row_res in result.by_ref() {
        let row = row_res.map_err(|e| {
            CoreError::connector("Failed to read MySQL row.", Some(e.to_string()))
        })?;
        let mut r = Vec::with_capacity(n_cols);
        for i in 0..n_cols {
            let val: Value = row.get(i).unwrap_or(Value::NULL);
            let cell = convert_mysql_value(val);
            if let Some(ref c) = cell {
                match c {
                    MyCell::Int(_) => {
                        if kinds[i].is_none() {
                            kinds[i] = Some(SqlColKind::Int);
                        }
                    }
                    MyCell::Float(_) => {
                        if !matches!(kinds[i], Some(SqlColKind::String)) {
                            kinds[i] = Some(SqlColKind::Float);
                        }
                    }
                    MyCell::Text(_) => {
                        kinds[i] = Some(SqlColKind::String);
                    }
                }
            }
            r.push(cell);
        }
        raw_rows.push(r);
    }

    drop(result);
    let _ = conn.query_drop("ROLLBACK");

    let mut columns: Vec<Column> = Vec::with_capacity(n_cols);
    for (i, name) in col_names.iter().enumerate() {
        let col = match kinds[i].unwrap_or(SqlColKind::String) {
            SqlColKind::Int => {
                let vals: Vec<Option<i64>> = raw_rows
                    .iter()
                    .map(|r| match &r[i] {
                        Some(MyCell::Int(n)) => Some(*n),
                        Some(MyCell::Float(f)) => Some(*f as i64),
                        _ => None,
                    })
                    .collect();
                Column::new(name.clone().into(), vals)
            }
            SqlColKind::Float => {
                let vals: Vec<Option<f64>> = raw_rows
                    .iter()
                    .map(|r| match &r[i] {
                        Some(MyCell::Float(f)) => Some(*f),
                        Some(MyCell::Int(n)) => Some(*n as f64),
                        _ => None,
                    })
                    .collect();
                Column::new(name.clone().into(), vals)
            }
            SqlColKind::String => {
                let vals: Vec<Option<String>> = raw_rows
                    .iter()
                    .map(|r| match &r[i] {
                        Some(MyCell::Text(s)) => Some(s.clone()),
                        Some(MyCell::Int(n)) => Some(n.to_string()),
                        Some(MyCell::Float(f)) => Some(f.to_string()),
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
            "Failed to build DataFrame from MySQL result.",
            Some(e.to_string()),
        )
    })?;

    let display_name = extract_db_display_name(conn_str, "mysql_query");
    let safe_source = sanitize_connection_url(conn_str);

    Ok(DatasetEntry::from_dataframe(
        Uuid::new_v4().to_string(),
        display_name,
        safe_source,
        "mysql".to_string(),
        df,
    ))
}

fn convert_mysql_value(val: Value) -> Option<MyCell> {
    match val {
        Value::NULL => None,
        Value::Int(n) => Some(MyCell::Int(n)),
        Value::UInt(u) => {
            if u <= i64::MAX as u64 {
                Some(MyCell::Int(u as i64))
            } else {
                Some(MyCell::Float(u as f64))
            }
        }
        Value::Float(f) => Some(MyCell::Float(f as f64)),
        Value::Double(d) => Some(MyCell::Float(d)),
        Value::Bytes(b) => Some(MyCell::Text(String::from_utf8_lossy(&b).into_owned())),
        Value::Date(y, m, d, h, min, s, _us) => {
            if h == 0 && min == 0 && s == 0 {
                Some(MyCell::Text(format!("{y:04}-{m:02}-{d:02}")))
            } else {
                Some(MyCell::Text(format!(
                    "{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{s:02}"
                )))
            }
        }
        Value::Time(neg, days, h, min, s, _us) => {
            let sign = if neg { "-" } else { "" };
            let total_h = (days as u64) * 24 + (h as u64);
            Some(MyCell::Text(format!("{sign}{total_h:02}:{min:02}:{s:02}")))
        }
    }
}
