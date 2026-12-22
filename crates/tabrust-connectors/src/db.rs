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

/// Removes credentials from URLs and key-value DSNs before storing metadata or showing errors.
pub fn sanitize_connection_url(conn_str: &str) -> String {
    let trimmed = conn_str.trim();
    if let Some(scheme_idx) = trimmed.find("://") {
        let rest_start = scheme_idx + 3;
        let rest = &trimmed[rest_start..];
        let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..auth_end];
        if let Some(at_idx) = authority.rfind('@') {
            let userinfo = &authority[..at_idx];
            let host = &authority[at_idx + 1..];
            let sanitized_user = match userinfo.split_once(':') {
                Some((user, _)) => format!("{user}:***"),
                None => userinfo.to_string(),
            };
            return format!(
                "{}{}@{}{}",
                &trimmed[..rest_start],
                sanitized_user,
                host,
                &rest[auth_end..]
            );
        }
        return trimmed.to_string();
    }

    // Handle libpq-style key=value connection strings (e.g. "host=... user=... password=secret").
    if trimmed.to_lowercase().contains("password=") {
        let parts: Vec<String> = trimmed
            .split_whitespace()
            .map(|part| {
                if let Some((k, _)) = part.split_once('=') {
                    if k.eq_ignore_ascii_case("password") {
                        return format!("{k}=***");
                    }
                }
                part.to_string()
            })
            .collect();
        return parts.join(" ");
    }

    trimmed.to_string()
}

/// Extracts a short database display name from a connection URL or DSN.
pub(crate) fn extract_db_display_name(conn_str: &str, fallback: &str) -> String {
    let trimmed = conn_str.trim();
    if let Some(scheme_idx) = trimmed.find("://") {
        let rest = &trimmed[scheme_idx + 3..];
        if let Some(path_idx) = rest.find('/') {
            let db_part = rest[path_idx + 1..]
                .split(['?', '#'])
                .next()
                .unwrap_or("")
                .trim();
            if !db_part.is_empty() {
                return db_part.to_string();
            }
        }
    } else {
        for part in trimmed.split_whitespace() {
            if let Some((k, v)) = part.split_once('=') {
                if k.eq_ignore_ascii_case("dbname") && !v.trim().is_empty() {
                    return v.trim().to_string();
                }
            }
        }
    }
    fallback.to_string()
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
            Some("Enable Cargo feature 'sqlite' in crates/tabrust-connectors/Cargo.toml.".to_string()),
        )),
        #[cfg(feature = "postgres")]
        "postgres" => crate::postgres_loader::load_postgres(connection.trim(), &safe_sql),
        #[cfg(not(feature = "postgres"))]
        "postgres" => Err(CoreError::connector(
            "Driver 'postgres' is not enabled in this build.",
            Some("Enable Cargo feature 'postgres' in crates/tabrust-connectors/Cargo.toml.".to_string()),
        )),
        #[cfg(feature = "mysql")]
        "mysql" => crate::mysql_loader::load_mysql(connection.trim(), &safe_sql),
        #[cfg(not(feature = "mysql"))]
        "mysql" => Err(CoreError::connector(
            "Driver 'mysql' is not enabled in this build.",
            Some("Enable Cargo feature 'mysql' in crates/tabrust-connectors/Cargo.toml.".to_string()),
        )),
        "duckdb" => Err(CoreError::connector(
            "Driver 'duckdb' is planned and not enabled in this build.",
            Some("DuckDB support will be added in a future release.".to_string()),
        )),
        other => Err(CoreError::unsupported(format!(
            "Unknown database driver '{other}'."
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_redacts_url_password() {
        let out = sanitize_connection_url("postgres://alice:s3cr3t@localhost:5432/analytics?sslmode=disable");
        assert_eq!(out, "postgres://alice:***@localhost:5432/analytics?sslmode=disable");
    }

    #[test]
    fn sanitize_redacts_kv_password() {
        let out = sanitize_connection_url("host=localhost user=alice password=secret dbname=analytics");
        assert_eq!(out, "host=localhost user=alice password=*** dbname=analytics");
    }

    #[test]
    fn sanitize_keeps_sqlite_path() {
        let path = r"C:\data\analytics.db";
        assert_eq!(sanitize_connection_url(path), path);
    }

    #[test]
    fn extract_display_name_from_url_and_dsn() {
        assert_eq!(
            extract_db_display_name("mysql://u:p@localhost:3306/sales_db?useSSL=false", "mysql_query"),
            "sales_db"
        );
        assert_eq!(
            extract_db_display_name("host=localhost dbname=prod user=ro", "postgres_query"),
            "prod"
        );
    }
}
