use tabrust_core::{CoreError, DatasetEntry};

const FORBIDDEN_KEYWORDS: &[&str] = &[
    "INSERT",
    "UPDATE",
    "DELETE",
    "DROP",
    "ALTER",
    "TRUNCATE",
    "CREATE",
    "ATTACH",
    "DETACH",
    "PRAGMA",
    "GRANT",
    "REVOKE",
    "INTO",
    "OUTFILE",
    "DUMPFILE",
    "CALL",
    "EXEC",
    "EXECUTE",
    "MERGE",
    "REPLACE",
    "COPY",
    "VACUUM",
    "ANALYZE",
    "REINDEX",
    "CLUSTER",
    "LOCK",
    "SET",
    "RESET",
    "LISTEN",
    "NOTIFY",
    "DO",
    "LOAD",
    "HANDLER",
    "PREPARE",
    "DEALLOCATE",
];

const SCALAR_FN_ALLOWED_KEYWORDS: &[&str] = &["REPLACE", "TRUNCATE", "INSERT"];

#[derive(Debug, PartialEq, Eq)]
enum SqlToken<'a> {
    Word(&'a str),
    LParen,
    RParen,
    Semicolon,
    Other,
}

/// Checks if a `$tag$` dollar-quote opener starts at `idx` and returns the tag slice (`$...$`).
fn match_dollar_quote_tag(bytes: &[u8], idx: usize) -> Option<&[u8]> {
    if bytes.get(idx) != Some(&b'$') {
        return None;
    }
    let next = *bytes.get(idx + 1)?;
    if next == b'$' {
        return Some(&bytes[idx..idx + 2]);
    }
    if !(next.is_ascii_alphabetic() || next == b'_') {
        return None;
    }
    let mut j = idx + 2;
    while j < bytes.len() {
        let b = bytes[j];
        if b == b'$' {
            return Some(&bytes[idx..=j]);
        }
        if b.is_ascii_alphanumeric() || b == b'_' {
            j += 1;
        } else {
            return None;
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SqlDialect {
    Sqlite,
    Postgres,
    Mysql,
    Generic,
}

impl SqlDialect {
    pub fn from_driver(driver: &str) -> Self {
        match driver.trim().to_ascii_lowercase().as_str() {
            "sqlite" => Self::Sqlite,
            "postgres" | "postgresql" | "pg" => Self::Postgres,
            "mysql" | "mariadb" => Self::Mysql,
            _ => Self::Generic,
        }
    }

    fn allows_backslash_escape(self) -> bool {
        matches!(self, Self::Mysql)
    }

    fn allows_hash_comment(self) -> bool {
        matches!(self, Self::Mysql)
    }

    fn allows_nested_block_comments(self) -> bool {
        matches!(self, Self::Postgres)
    }

    fn allows_escape_string_literal(self) -> bool {
        matches!(self, Self::Postgres | Self::Generic)
    }
}

/// Lightweight SQL tokenizer that skips whitespace, comments, string literals,
/// quoted identifiers, and PostgreSQL dollar-quoted strings.
fn tokenize_sql(sql: &str, dialect: SqlDialect) -> Result<Vec<SqlToken<'_>>, CoreError> {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < len {
        let b = bytes[i];

        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        // Line comment: -- ... \n
        if b == b'-' && bytes.get(i + 1) == Some(&b'-') {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // MySQL line comment: # ... \n (only allowed for MySQL dialect)
        if b == b'#' && dialect.allows_hash_comment() {
            i += 1;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // Block comment: /* ... */ (nesting only for PostgreSQL dialect).
        // Reject MySQL executable comments /*! ... */ in all dialects.
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            if bytes.get(i + 2) == Some(&b'!') {
                return Err(CoreError::validation(
                    "Executable SQL comments (/*! ... */) are forbidden in read-only queries.",
                ));
            }
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if dialect.allows_nested_block_comments()
                    && bytes[i] == b'/'
                    && bytes.get(i + 1) == Some(&b'*')
                {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if depth > 0 {
                return Err(CoreError::validation(
                    "Unterminated block comment in SQL query.",
                ));
            }
            continue;
        }

        // PostgreSQL escape string literal: E'...' or e'...' with backslash and '' escapes.
        if (b == b'E' || b == b'e')
            && bytes.get(i + 1) == Some(&b'\'')
            && dialect.allows_escape_string_literal()
        {
            i += 2;
            let mut closed = false;
            while i < len {
                let c = bytes[i];
                if c == b'\\' {
                    if i + 1 < len {
                        i += 2;
                    } else {
                        i += 1;
                    }
                } else if c == b'\'' {
                    if bytes.get(i + 1) == Some(&b'\'') {
                        i += 2;
                    } else {
                        i += 1;
                        closed = true;
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            if !closed {
                return Err(CoreError::validation(
                    "Unterminated string literal in SQL query.",
                ));
            }
            tokens.push(SqlToken::Other);
            continue;
        }

        // Single-quoted string literal: '...' with '' escape; \' and \\ only for MySQL.
        if b == b'\'' {
            i += 1;
            let mut closed = false;
            while i < len {
                let c = bytes[i];
                if c == b'\\' && dialect.allows_backslash_escape() {
                    if i + 1 < len {
                        i += 2;
                    } else {
                        i += 1;
                    }
                } else if c == b'\'' {
                    if bytes.get(i + 1) == Some(&b'\'') {
                        i += 2;
                    } else {
                        i += 1;
                        closed = true;
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            if !closed {
                return Err(CoreError::validation(
                    "Unterminated string literal in SQL query.",
                ));
            }
            tokens.push(SqlToken::Other);
            continue;
        }

        // Double-quoted or backtick identifier: "..." (with "") or `...` (with ``)
        if b == b'"' || b == b'`' {
            let quote = b;
            i += 1;
            let mut closed = false;
            while i < len {
                if bytes[i] == quote {
                    if bytes.get(i + 1) == Some(&quote) {
                        i += 2;
                    } else {
                        i += 1;
                        closed = true;
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            if !closed {
                return Err(CoreError::validation(
                    "Unterminated quoted identifier in SQL query.",
                ));
            }
            tokens.push(SqlToken::Other);
            continue;
        }

        // PostgreSQL dollar-quoted string: $tag$...$tag$
        if b == b'$' {
            if let Some(tag) = match_dollar_quote_tag(bytes, i) {
                let tag_len = tag.len();
                i += tag_len;
                let mut closed = false;
                while i + tag_len <= len {
                    if &bytes[i..i + tag_len] == tag {
                        i += tag_len;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                if !closed {
                    return Err(CoreError::validation(
                        "Unterminated dollar-quoted string in SQL query.",
                    ));
                }
                tokens.push(SqlToken::Other);
                continue;
            }
            i += 1;
            tokens.push(SqlToken::Other);
            continue;
        }

        if b == b'(' {
            i += 1;
            tokens.push(SqlToken::LParen);
            continue;
        }
        if b == b')' {
            i += 1;
            tokens.push(SqlToken::RParen);
            continue;
        }
        if b == b';' {
            i += 1;
            tokens.push(SqlToken::Semicolon);
            continue;
        }

        // Unquoted identifier / keyword word
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            tokens.push(SqlToken::Word(&sql[start..i]));
            continue;
        }

        // Numeric literal or other punctuation/operator byte (UTF-8 continuation safe)
        if b.is_ascii() {
            i += 1;
        } else {
            let ch_len = sql[i..].chars().next().map_or(1, char::len_utf8);
            i += ch_len;
        }
        tokens.push(SqlToken::Other);
    }

    Ok(tokens)
}

/// Ensures DB queries executed by `tabrust` remain strictly read-only.
/// Uses strict generic lexer rules (no MySQL `#` comments or `\'` escapes).
pub fn validate_readonly_sql(sql: &str) -> Result<String, CoreError> {
    validate_readonly_sql_for_dialect(sql, SqlDialect::Generic)
}

/// Ensures DB queries executed by `tabrust` remain strictly read-only using
/// dialect-aware comment and string escaping rules.
pub fn validate_readonly_sql_for_dialect(
    sql: &str,
    dialect: SqlDialect,
) -> Result<String, CoreError> {
    let trimmed = sql.trim();
    if trimmed.is_empty() {
        return Err(CoreError::validation("SQL query cannot be empty."));
    }

    let tokens = tokenize_sql(trimmed, dialect)?;
    if tokens.is_empty() {
        return Err(CoreError::validation("SQL query cannot be empty."));
    }

    // Allow optional leading parentheses (e.g. `(SELECT 1) UNION (SELECT 2)`).
    let first_substantive = tokens
        .iter()
        .find(|t| !matches!(t, SqlToken::LParen));
    let starts_ok = match first_substantive {
        Some(SqlToken::Word(w)) => {
            w.eq_ignore_ascii_case("SELECT") || w.eq_ignore_ascii_case("WITH")
        }
        _ => false,
    };
    if !starts_ok {
        return Err(CoreError::validation(
            "Only read-only queries (SELECT / WITH) are allowed.",
        ));
    }

    // Check forbidden keywords as whole words outside strings, comments, and quoted identifiers.
    // Allow REPLACE, TRUNCATE, and INSERT when invoked as scalar functions (followed by `(`)
    // and not at statement start.
    for (idx, tok) in tokens.iter().enumerate() {
        if let SqlToken::Word(w) = tok {
            let upper = w.to_ascii_uppercase();
            if let Some(kw) = FORBIDDEN_KEYWORDS.iter().find(|k| **k == upper.as_str()) {
                let is_scalar_fn = idx > 0
                    && SCALAR_FN_ALLOWED_KEYWORDS.contains(kw)
                    && matches!(tokens.get(idx + 1), Some(SqlToken::LParen))
                    && !matches!(tokens.get(idx - 1), Some(SqlToken::Semicolon));
                if is_scalar_fn {
                    continue;
                }
                return Err(CoreError::validation(format!(
                    "Forbidden keyword detected in read-only query: {kw}"
                )));
            }
        }
    }

    // Enforce exactly one statement (optional single trailing semicolon only).
    let mut seen_semicolon = false;
    for tok in &tokens {
        if seen_semicolon {
            return Err(CoreError::validation(
                "Only a single SQL statement is allowed.",
            ));
        }
        if matches!(tok, SqlToken::Semicolon) {
            seen_semicolon = true;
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

fn is_secret_param(key: &str) -> bool {
    key.eq_ignore_ascii_case("password") || key.eq_ignore_ascii_case("sslpassword")
}

fn sanitize_url_query(query: &str) -> String {
    query
        .split('&')
        .map(|part| {
            if let Some((k, _)) = part.split_once('=') {
                if is_secret_param(k) {
                    return format!("{k}=***");
                }
            }
            part.to_string()
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// Redacts `password` values in libpq-style key=value DSNs, supporting
/// whitespace around `=`, single/double-quoted values, and backslash escapes.
fn sanitize_kv_dsn(input: &str) -> String {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0;

    while i < len {
        // Preserve leading whitespace verbatim.
        let ws_start = i;
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i > ws_start {
            out.push_str(&input[ws_start..i]);
        }
        if i >= len {
            break;
        }

        // Read key up to whitespace or '='.
        let key_start = i;
        while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let key_end = i;
        let key = &input[key_start..key_end];

        // Peek past optional whitespace for '='.
        let mut after_ws = i;
        while after_ws < len && bytes[after_ws].is_ascii_whitespace() {
            after_ws += 1;
        }
        if after_ws >= len || bytes[after_ws] != b'=' {
            out.push_str(&input[key_start..key_end]);
            continue;
        }

        // Advance past '=' and any whitespace before value.
        let mut val_start = after_ws + 1;
        while val_start < len && bytes[val_start].is_ascii_whitespace() {
            val_start += 1;
        }
        out.push_str(&input[key_start..val_start]);

        // Parse quoted or unquoted value.
        let mut val_end = val_start;
        if val_start < len && (bytes[val_start] == b'\'' || bytes[val_start] == b'"') {
            let quote = bytes[val_start];
            val_end += 1;
            while val_end < len {
                let c = bytes[val_end];
                if c == b'\\' && val_end + 1 < len {
                    val_end += 2;
                } else if c == quote {
                    val_end += 1;
                    break;
                } else {
                    val_end += 1;
                }
            }
        } else {
            while val_end < len && !bytes[val_end].is_ascii_whitespace() {
                if bytes[val_end] == b'\\' && val_end + 1 < len {
                    val_end += 2;
                } else {
                    val_end += 1;
                }
            }
        }

        if is_secret_param(key) {
            out.push_str("***");
        } else {
            out.push_str(&input[val_start..val_end]);
        }
        i = val_end;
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
        let sanitized_authority = if let Some(at_idx) = authority.rfind('@') {
            let userinfo = &authority[..at_idx];
            let host = &authority[at_idx + 1..];
            let sanitized_user = match userinfo.split_once(':') {
                Some((user, _)) => format!("{user}:***"),
                None => userinfo.to_string(),
            };
            format!("{sanitized_user}@{host}")
        } else {
            authority.to_string()
        };

        let suffix = &rest[auth_end..];
        let sanitized_suffix = if let Some(hash_idx) = suffix.find('#') {
            let before_hash = &suffix[..hash_idx];
            let fragment = &suffix[hash_idx..];
            if let Some(q_idx) = before_hash.find('?') {
                format!(
                    "{}?{}{}",
                    &before_hash[..q_idx],
                    sanitize_url_query(&before_hash[q_idx + 1..]),
                    fragment
                )
            } else {
                suffix.to_string()
            }
        } else if let Some(q_idx) = suffix.find('?') {
            format!(
                "{}?{}",
                &suffix[..q_idx],
                sanitize_url_query(&suffix[q_idx + 1..])
            )
        } else {
            suffix.to_string()
        };

        return format!(
            "{}{}{}",
            &trimmed[..rest_start],
            sanitized_authority,
            sanitized_suffix
        );
    }

    // Handle libpq-style key=value connection strings (e.g. "host=... user=... password=secret").
    if trimmed.to_ascii_lowercase().contains("password") {
        return sanitize_kv_dsn(trimmed);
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
    let dialect = SqlDialect::from_driver(driver);
    let safe_sql = validate_readonly_sql_for_dialect(sql, dialect)?;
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
    fn sanitize_redacts_url_query_password() {
        let out = sanitize_connection_url("postgres://localhost:5432/analytics?password=s3cr3t&sslmode=disable");
        assert_eq!(out, "postgres://localhost:5432/analytics?password=***&sslmode=disable");

        let out_both = sanitize_connection_url(
            "postgres://alice:p1@localhost:5432/analytics?sslmode=disable&Password=p2#section",
        );
        assert_eq!(
            out_both,
            "postgres://alice:***@localhost:5432/analytics?sslmode=disable&Password=***#section"
        );
    }

    #[test]
    fn sanitize_redacts_kv_password_spaces_and_quotes() {
        let out_spaces = sanitize_connection_url("host=localhost user=alice password = secret dbname=analytics");
        assert_eq!(out_spaces, "host=localhost user=alice password = *** dbname=analytics");

        let out_single = sanitize_connection_url("host=localhost user=alice password='a b' dbname=analytics");
        assert_eq!(out_single, "host=localhost user=alice password=*** dbname=analytics");

        let out_double = sanitize_connection_url(r#"host=localhost user=alice password="a b" dbname=analytics"#);
        assert_eq!(out_double, "host=localhost user=alice password=*** dbname=analytics");

        let out_escaped = sanitize_connection_url(r"host=localhost password='a \'b\' c' dbname=analytics");
        assert_eq!(out_escaped, "host=localhost password=*** dbname=analytics");

        let out_prefix_unchanged = sanitize_connection_url("host=localhost mypassword=keep dbname=analytics");
        assert_eq!(out_prefix_unchanged, "host=localhost mypassword=keep dbname=analytics");
    }

    #[test]
    fn sanitize_redacts_sslpassword() {
        let url = sanitize_connection_url(
            "postgres://alice@localhost:5432/analytics?sslmode=disable&sslpassword=keypass#frag",
        );
        assert_eq!(
            url,
            "postgres://alice@localhost:5432/analytics?sslmode=disable&sslpassword=***#frag"
        );

        let url_mixed = sanitize_connection_url(
            "postgres://localhost:5432/analytics?SSLPassword=secret",
        );
        assert_eq!(
            url_mixed,
            "postgres://localhost:5432/analytics?SSLPassword=***"
        );

        let dsn = sanitize_connection_url(
            "host=localhost user=alice sslpassword = 'key pass' dbname=analytics",
        );
        assert_eq!(
            dsn,
            "host=localhost user=alice sslpassword = *** dbname=analytics"
        );

        let dsn_double = sanitize_connection_url(
            r#"host=localhost SSLPASSWORD="secret value" dbname=analytics"#,
        );
        assert_eq!(
            dsn_double,
            "host=localhost SSLPASSWORD=*** dbname=analytics"
        );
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

    #[test]
    fn readonly_sql_accepts_valid_queries_and_leading_trivia() {
        assert!(validate_readonly_sql("SELECT * FROM orders").is_ok());
        assert!(validate_readonly_sql("WITH cte AS (SELECT 1 AS a) SELECT a FROM cte").is_ok());
        assert!(validate_readonly_sql("  -- leading comment\nSELECT 1").is_ok());
        assert!(validate_readonly_sql_for_dialect("/* block /* nested */ comment */ SELECT 1", SqlDialect::Postgres).is_ok());
        assert!(validate_readonly_sql("(SELECT 1)").is_ok());
        assert!(validate_readonly_sql("/* c */ ((SELECT 1) UNION (SELECT 2))").is_ok());
        assert!(validate_readonly_sql("SELECT 1;").is_ok());
        assert!(validate_readonly_sql("SELECT 1;   -- trailing\n/* ok */").is_ok());
        assert!(validate_readonly_sql("SELECT $1 FROM users").is_ok());
        assert!(validate_readonly_sql("SELECT foo$bar FROM users").is_ok());
        assert!(validate_readonly_sql("SELECT id, deleted_at, updated_by, created_at, setting, reset_token FROM users").is_ok());
    }

    #[test]
    fn readonly_sql_ignores_keywords_in_strings_comments_and_identifiers() {
        assert!(validate_readonly_sql("SELECT 'DELETE FROM users; DROP TABLE x'").is_ok());
        assert!(validate_readonly_sql("SELECT 'it''s DELETE'").is_ok());
        assert!(validate_readonly_sql_for_dialect(r"SELECT 'it\'s DROP TABLE x'", SqlDialect::Mysql).is_ok());
        assert!(validate_readonly_sql_for_dialect(r"SELECT 'ok \\' AS s", SqlDialect::Mysql).is_ok());
        assert!(validate_readonly_sql("SELECT 'a' /* DELETE */ -- DROP\n FROM t").is_ok());
        assert!(validate_readonly_sql(r#"SELECT "delete", "update", "set" FROM "drop""#).is_ok());
        assert!(validate_readonly_sql("SELECT `delete`, `insert` FROM `create`").is_ok());
        assert!(validate_readonly_sql("SELECT $$DELETE FROM users; SELECT 2;$$ AS s").is_ok());
        assert!(validate_readonly_sql("SELECT $tag$DROP TABLE x; $$ INTO y$tag$ AS s").is_ok());
    }

    #[test]
    fn readonly_sql_rejects_empty_and_non_select_queries() {
        assert!(validate_readonly_sql("").is_err());
        assert!(validate_readonly_sql("   \n\t  ").is_err());
        assert!(validate_readonly_sql("-- comment only").is_err());
        assert!(validate_readonly_sql("/* comment only */").is_err());
        assert!(validate_readonly_sql("()").is_err());
        assert!(validate_readonly_sql("SHOW TABLES").is_err());
        assert!(validate_readonly_sql("EXPLAIN SELECT 1").is_err());
        assert!(validate_readonly_sql("; SELECT 1").is_err());
    }

    #[test]
    fn readonly_sql_rejects_eof_and_added_forbidden_keywords() {
        let bad_queries = [
            "DELETE",
            "SELECT 1; DELETE",
            "SELECT 1\nDELETE",
            "SELECT 1\tDROP",
            r"SELECT 'ok\\'; DROP TABLE users",
            "SELECT * INTO new_table FROM orders",
            "SELECT * FROM orders INTO OUTFILE '/tmp/x'",
            "SELECT * FROM orders INTO DUMPFILE '/tmp/x'",
            "WITH x AS (INSERT INTO t VALUES (1) RETURNING *) SELECT * FROM x",
            "WITH x AS (UPDATE t SET a = 1) SELECT * FROM x",
            "SELECT 1; CALL proc()",
            "SELECT 1; EXEC sp_x",
            "SELECT 1; EXECUTE stmt",
            "SELECT 1; MERGE INTO t USING s ON t.id = s.id",
            "SELECT 1; REPLACE INTO t VALUES (1)",
            "SELECT 1; COPY t TO '/tmp/a'",
            "SELECT 1; VACUUM",
            "SELECT 1; ANALYZE",
            "SELECT 1; REINDEX",
            "SELECT 1; CLUSTER",
            "SELECT 1; LOCK TABLE t",
            "SELECT 1; SET search_path = public",
            "SELECT 1; RESET ALL",
            "SELECT 1; LISTEN ch",
            "SELECT 1; NOTIFY ch",
            "SELECT 1; DO $$ BEGIN END $$",
            "SELECT 1; LOAD DATA INFILE '/tmp/a'",
            "SELECT 1; HANDLER t OPEN",
            "SELECT 1; PREPARE s AS SELECT 1",
            "SELECT 1; DEALLOCATE s",
            "SELECT 1; CREATE TABLE t(a INT)",
            "SELECT 1; ALTER TABLE t ADD b INT",
            "SELECT 1; TRUNCATE t",
            "SELECT 1; ATTACH DATABASE 'x' AS x",
            "SELECT 1; DETACH DATABASE x",
            "SELECT 1; PRAGMA table_info(t)",
            "SELECT 1; GRANT ALL ON t TO u",
            "SELECT 1; REVOKE ALL ON t FROM u",
        ];
        for q in bad_queries {
            assert!(validate_readonly_sql(q).is_err(), "expected error for: {q}");
        }
    }

    #[test]
    fn readonly_sql_rejects_multi_statement_and_unterminated_tokens() {
        assert!(validate_readonly_sql("SELECT 1; SELECT 2").is_err());
        assert!(validate_readonly_sql("SELECT 1; ;").is_err());
        assert!(validate_readonly_sql("SELECT 1; WITH c AS (SELECT 2) SELECT * FROM c").is_err());
        assert!(validate_readonly_sql("SELECT 'unterminated").is_err());
        assert!(validate_readonly_sql("SELECT \"unterminated").is_err());
        assert!(validate_readonly_sql("SELECT `unterminated").is_err());
        assert!(validate_readonly_sql("SELECT $$unterminated").is_err());
        assert!(validate_readonly_sql("SELECT $tag$unterminated").is_err());
        assert!(validate_readonly_sql("SELECT /* unterminated").is_err());
        assert!(validate_readonly_sql_for_dialect("SELECT /* outer /* inner */", SqlDialect::Postgres).is_err());
    }

    #[test]
    fn readonly_sql_allows_scalar_functions_and_mysql_hash_comments() {
        assert!(validate_readonly_sql("SELECT REPLACE(name,'a','b') FROM users").is_ok());
        assert!(validate_readonly_sql("SELECT TRUNCATE(amount,2)").is_ok());
        assert!(validate_readonly_sql("SELECT INSERT('abcdef',2,2,'XX')").is_ok());
        assert!(validate_readonly_sql_for_dialect("# leading comment\nSELECT 1", SqlDialect::Mysql).is_ok());
        assert!(validate_readonly_sql_for_dialect("SELECT # DELETE FROM t\n 1", SqlDialect::Mysql).is_ok());
        assert!(validate_readonly_sql_for_dialect("SELECT 1 # trailing comment without newline", SqlDialect::Mysql).is_ok());

        // Still rejected outside scalar function position or after semicolon
        assert!(validate_readonly_sql("REPLACE INTO t VALUES (1)").is_err());
        assert!(validate_readonly_sql("TRUNCATE TABLE t").is_err());
        assert!(validate_readonly_sql("INSERT INTO t VALUES (1)").is_err());
        assert!(validate_readonly_sql("REPLACE('a','b','c')").is_err());
        assert!(validate_readonly_sql("SELECT 1; TRUNCATE(1,0)").is_err());
        assert!(validate_readonly_sql("SELECT 1; REPLACE('a','b','c')").is_err());
        assert!(validate_readonly_sql("SELECT 1; DELETE FROM t").is_err());
        assert!(validate_readonly_sql("SELECT 'a#b'; DELETE FROM t").is_err());
        assert!(validate_readonly_sql_for_dialect("# comment only", SqlDialect::Mysql).is_err());
    }

    #[test]
    fn readonly_sql_dialect_bypass_checks() {
        // Backslash escape is only recognized in MySQL.
        assert!(validate_readonly_sql_for_dialect(r"SELECT 'a\' AS x; DELETE FROM users", SqlDialect::Sqlite).is_err());
        assert!(validate_readonly_sql_for_dialect(r"SELECT 'a\' AS x; DELETE FROM users", SqlDialect::Postgres).is_err());
        assert!(validate_readonly_sql_for_dialect(r"SELECT 'a\' AS x; DELETE FROM users", SqlDialect::Mysql).is_err());

        // In SQLite/Postgres, backslash is literal so string closes normally.
        assert!(validate_readonly_sql_for_dialect(r"SELECT 'a\' AS x", SqlDialect::Sqlite).is_ok());
        assert!(validate_readonly_sql_for_dialect(r"SELECT 'a\' AS x", SqlDialect::Postgres).is_ok());
        assert!(validate_readonly_sql_for_dialect(r"SELECT 'a\' AS x", SqlDialect::Mysql).is_err());

        // Hash line comments are only recognized in MySQL.
        assert!(validate_readonly_sql_for_dialect("SELECT 1 # DELETE FROM users", SqlDialect::Sqlite).is_err());
        assert!(validate_readonly_sql_for_dialect("SELECT 1 # DELETE FROM users", SqlDialect::Postgres).is_err());
        assert!(validate_readonly_sql_for_dialect("SELECT 1 # DELETE FROM users", SqlDialect::Generic).is_err());
        assert!(validate_readonly_sql_for_dialect("SELECT 1 # DELETE FROM users", SqlDialect::Mysql).is_ok());

        // MySQL executable comments are forbidden in every dialect.
        for dialect in [
            SqlDialect::Sqlite,
            SqlDialect::Postgres,
            SqlDialect::Mysql,
            SqlDialect::Generic,
        ] {
            assert!(
                validate_readonly_sql_for_dialect("SELECT /*!50000 1 */", dialect).is_err(),
                "expected executable comment rejection for {dialect:?}"
            );
            assert!(
                validate_readonly_sql_for_dialect("/*!40101 SET NAMES utf8 */ SELECT 1", dialect).is_err(),
                "expected leading executable comment rejection for {dialect:?}"
            );
        }

        // Nested block comments are only supported in PostgreSQL.
        assert!(validate_readonly_sql_for_dialect("SELECT /* /* */ DELETE FROM users */ 1", SqlDialect::Postgres).is_ok());
        assert!(validate_readonly_sql_for_dialect("SELECT /* /* */ DELETE FROM users */ 1", SqlDialect::Sqlite).is_err());
        assert!(validate_readonly_sql_for_dialect("SELECT /* /* */ DELETE FROM users */ 1", SqlDialect::Mysql).is_err());
        assert!(validate_readonly_sql_for_dialect("SELECT /* /* */ DELETE FROM users */ 1", SqlDialect::Generic).is_err());

        // Without nesting, first */ closes the comment in SQLite/MySQL/Generic.
        assert!(validate_readonly_sql_for_dialect("SELECT /* outer /* inner */ 1", SqlDialect::Sqlite).is_ok());
        assert!(validate_readonly_sql_for_dialect("SELECT /* outer /* inner */ 1", SqlDialect::Mysql).is_ok());
        assert!(validate_readonly_sql_for_dialect("SELECT /* outer /* inner */ 1", SqlDialect::Generic).is_ok());

        // PostgreSQL E'...' / e'...' escape string literals.
        assert!(validate_readonly_sql_for_dialect(r"SELECT E'it\'s ok' AS s", SqlDialect::Postgres).is_ok());
        assert!(validate_readonly_sql_for_dialect(r"SELECT e'ok \\' AS s", SqlDialect::Postgres).is_ok());
        assert!(validate_readonly_sql_for_dialect(r"SELECT E'it\'s ok' AS s", SqlDialect::Generic).is_ok());
        assert!(validate_readonly_sql_for_dialect(r"SELECT E'a\' AS s; DELETE FROM users", SqlDialect::Postgres).is_err());
        assert!(validate_readonly_sql_for_dialect(r"SELECT E'a\\'; DELETE FROM users", SqlDialect::Postgres).is_err());
        assert!(validate_readonly_sql_for_dialect(r"SELECT E'a\' AS s", SqlDialect::Postgres).is_err());
        assert!(validate_readonly_sql_for_dialect(r"SELECT E'a\' AS s", SqlDialect::Generic).is_err());
    }
}
