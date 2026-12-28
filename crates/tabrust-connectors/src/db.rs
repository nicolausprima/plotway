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

/// Lightweight SQL tokenizer that skips whitespace, comments, string literals,
/// quoted identifiers, and PostgreSQL dollar-quoted strings.
fn tokenize_sql(sql: &str) -> Result<Vec<SqlToken<'_>>, CoreError> {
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

        // MySQL line comment: # ... \n
        if b == b'#' {
            i += 1;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // Block comment: /* ... */ (supports nesting)
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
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

        // Single-quoted string literal: '...' with '' and \' / \\ escapes
        if b == b'\'' {
            i += 1;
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
pub fn validate_readonly_sql(sql: &str) -> Result<String, CoreError> {
    let trimmed = sql.trim();
    if trimmed.is_empty() {
        return Err(CoreError::validation("SQL query cannot be empty."));
    }

    let tokens = tokenize_sql(trimmed)?;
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

    #[test]
    fn readonly_sql_accepts_valid_queries_and_leading_trivia() {
        assert!(validate_readonly_sql("SELECT * FROM orders").is_ok());
        assert!(validate_readonly_sql("WITH cte AS (SELECT 1 AS a) SELECT a FROM cte").is_ok());
        assert!(validate_readonly_sql("  -- leading comment\nSELECT 1").is_ok());
        assert!(validate_readonly_sql("/* block /* nested */ comment */ SELECT 1").is_ok());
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
        assert!(validate_readonly_sql(r"SELECT 'it\'s DROP TABLE x'").is_ok());
        assert!(validate_readonly_sql(r"SELECT 'ok \\' AS s").is_ok());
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
        assert!(validate_readonly_sql("SELECT /* outer /* inner */").is_err());
    }

    #[test]
    fn readonly_sql_allows_scalar_functions_and_mysql_hash_comments() {
        assert!(validate_readonly_sql("SELECT REPLACE(name,'a','b') FROM users").is_ok());
        assert!(validate_readonly_sql("SELECT TRUNCATE(amount,2)").is_ok());
        assert!(validate_readonly_sql("SELECT INSERT('abcdef',2,2,'XX')").is_ok());
        assert!(validate_readonly_sql("# leading comment\nSELECT 1").is_ok());
        assert!(validate_readonly_sql("SELECT # DELETE FROM t\n 1").is_ok());
        assert!(validate_readonly_sql("SELECT 1 # trailing comment without newline").is_ok());

        // Still rejected outside scalar function position or after semicolon
        assert!(validate_readonly_sql("REPLACE INTO t VALUES (1)").is_err());
        assert!(validate_readonly_sql("TRUNCATE TABLE t").is_err());
        assert!(validate_readonly_sql("INSERT INTO t VALUES (1)").is_err());
        assert!(validate_readonly_sql("REPLACE('a','b','c')").is_err());
        assert!(validate_readonly_sql("SELECT 1; TRUNCATE(1,0)").is_err());
        assert!(validate_readonly_sql("SELECT 1; REPLACE('a','b','c')").is_err());
        assert!(validate_readonly_sql("SELECT 1; DELETE FROM t").is_err());
        assert!(validate_readonly_sql("SELECT 'a#b'; DELETE FROM t").is_err());
        assert!(validate_readonly_sql("# comment only").is_err());
    }
}
