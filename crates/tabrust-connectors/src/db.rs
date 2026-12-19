use tabrust_core::{CoreError, DatasetEntry};

/// Ensures DB queries executed by `tabrust` remain strictly read-only.
pub fn validate_readonly_sql(sql: &str) -> Result<String, CoreError> {
    let trimmed = sql.trim();
    if trimmed.is_empty() {
        return Err(CoreError::validation("SQL query cannot be empty."));
    }
    let normalized = trimmed.to_uppercase();
    let starts_ok = normalized.starts_with("SELECT") || normalized.starts_with("WITH");
    if !starts_ok {
        return Err(CoreError::validation(
            "Only read-only queries (SELECT / WITH) are allowed.",
        ));
    }

    let forbidden = [
        "INSERT ", "UPDATE ", "DELETE ", "DROP ", "ALTER ", "TRUNCATE ", "CREATE ", "ATTACH ",
        "DETACH ", "PRAGMA ", "GRANT ", "REVOKE ",
    ];
    for kw in forbidden {
        if normalized.contains(kw) {
            return Err(CoreError::validation(format!(
                "Forbidden keyword detected in read-only query: {}",
                kw.trim()
            )));
        }
    }
    Ok(trimmed.to_string())
}

pub fn enabled_db_drivers() -> Vec<&'static str> {
    let mut out = Vec::new();
    if cfg!(feature = "sqlite") {
        out.push("sqlite");
    }
    if cfg!(feature = "duckdb") {
        out.push("duckdb");
    }
    if cfg!(feature = "postgres") {
        out.push("postgres");
    }
    if cfg!(feature = "mysql") {
        out.push("mysql");
    }
    out
}

pub fn load_db_query(driver: &str, connection: &str, sql: &str) -> Result<DatasetEntry, CoreError> {
    let safe_sql = validate_readonly_sql(sql)?;
    if connection.trim().is_empty() {
        return Err(CoreError::validation("Connection string / DB path is required."));
    }
    match driver.to_lowercase().as_str() {
        #[cfg(feature = "sqlite")]
        "sqlite" => crate::sqlite_loader::load_sqlite(connection.trim(), &safe_sql),
        #[cfg(not(feature = "sqlite"))]
        "sqlite" => Err(CoreError::connector(
            "Driver 'sqlite' is not enabled in this lightweight dev build.",
            Some("Aktifkan Cargo feature 'sqlite' di crates/tabrust-connectors/Cargo.toml.".to_string()),
        )),
        "duckdb" | "postgres" | "mysql" => Err(CoreError::connector(
            format!(
                "Driver '{driver}' is not enabled in this lightweight dev build."
            ),
            Some(format!(
                "Aktifkan Cargo feature '{driver}' di crates/tabrust-connectors/Cargo.toml untuk mengaktifkan koneksi langsung."
            )),
        )),
        other => Err(CoreError::unsupported(format!(
            "Unknown database driver '{other}'."
        ))),
    }
}
