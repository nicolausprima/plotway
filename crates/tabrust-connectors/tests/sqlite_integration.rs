#![cfg(feature = "sqlite")]

use std::fs;
use std::path::PathBuf;

use rusqlite::Connection;
use tabrust_connectors::load_db_query;
use tabrust_core::{preview_dataset, CellValue, LogicalType};
use uuid::Uuid;

struct TempDb {
    path: PathBuf,
}

impl TempDb {
    fn new_seeded() -> Self {
        let path = std::env::temp_dir().join(format!("tabrust_sqlite_test_{}.db", Uuid::new_v4()));
        let conn = Connection::open(&path).expect("failed to create temp sqlite db");
        conn.execute_batch(
            "
            CREATE TABLE items (
                id INTEGER,
                price REAL,
                name TEXT,
                note TEXT
            );
            INSERT INTO items (id, price, name, note) VALUES
                (1, 10.5, 'alpha', 'first'),
                (2, 20.25, 'beta', NULL),
                (3, NULL, 'gamma', 'third');
            ",
        )
        .expect("failed to seed temp sqlite db");
        Self { path }
    }

    fn path_str(&self) -> &str {
        self.path.to_str().expect("temp db path must be valid utf-8")
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[test]
fn sqlite_loads_typed_rows_and_nulls() {
    let db = TempDb::new_seeded();
    let entry = load_db_query(
        "sqlite",
        db.path_str(),
        "SELECT id, price, name, note FROM items ORDER BY id",
    )
    .expect("sqlite select should succeed");

    assert_eq!(entry.meta.source_format, "sqlite");
    assert_eq!(entry.meta.row_count, 3);
    assert_eq!(entry.meta.fields.len(), 4);

    assert_eq!(entry.meta.fields[0].name, "id");
    assert_eq!(entry.meta.fields[0].logical_type, LogicalType::Integer);
    assert!(!entry.meta.fields[0].nullable);

    assert_eq!(entry.meta.fields[1].name, "price");
    assert_eq!(entry.meta.fields[1].logical_type, LogicalType::Float);
    assert!(entry.meta.fields[1].nullable);

    assert_eq!(entry.meta.fields[2].name, "name");
    assert_eq!(entry.meta.fields[2].logical_type, LogicalType::String);
    assert!(!entry.meta.fields[2].nullable);

    assert_eq!(entry.meta.fields[3].name, "note");
    assert_eq!(entry.meta.fields[3].logical_type, LogicalType::String);
    assert!(entry.meta.fields[3].nullable);

    let page = preview_dataset(&entry, 0, 10).expect("preview should succeed");
    assert_eq!(page.rows.len(), 3);
    assert!(matches!(page.rows[0][0], CellValue::Int(1)));
    assert!(matches!(page.rows[0][1], CellValue::Float(p) if (p - 10.5).abs() < 1e-9));
    assert!(matches!(&page.rows[0][2], CellValue::String(s) if s == "alpha"));
    assert!(matches!(&page.rows[0][3], CellValue::String(s) if s == "first"));

    assert!(matches!(page.rows[1][3], CellValue::Null));
    assert!(matches!(page.rows[2][1], CellValue::Null));
}

#[test]
fn sqlite_allows_scalar_replace_function() {
    let db = TempDb::new_seeded();
    let entry = load_db_query(
        "sqlite",
        db.path_str(),
        "SELECT REPLACE(name, 'a', 'X') AS name2 FROM items ORDER BY id",
    )
    .expect("scalar REPLACE should be allowed");

    let page = preview_dataset(&entry, 0, 10).expect("preview should succeed");
    let values: Vec<String> = page
        .rows
        .iter()
        .map(|row| match &row[0] {
            CellValue::String(s) => s.clone(),
            other => panic!("expected string cell, got {other:?}"),
        })
        .collect();
    assert_eq!(values, vec!["XlphX", "betX", "gXmmX"]);
}

#[test]
fn sqlite_rejects_write_and_multi_statement_queries() {
    let db = TempDb::new_seeded();
    let rejected = [
        "INSERT INTO items VALUES (4, 1.0, 'delta', NULL)",
        "DELETE FROM items WHERE id = 1",
        "DROP TABLE items",
        "PRAGMA table_info(items)",
        "SELECT 1; SELECT 2",
    ];
    for sql in rejected {
        assert!(
            load_db_query("sqlite", db.path_str(), sql).is_err(),
            "expected query to be rejected: {sql}"
        );
    }
}

#[test]
fn sqlite_missing_file_returns_error() {
    let missing = std::env::temp_dir().join(format!("tabrust_missing_{}.db", Uuid::new_v4()));
    let path_str = missing.to_str().expect("missing path must be valid utf-8");
    assert!(load_db_query("sqlite", path_str, "SELECT 1").is_err());
}
