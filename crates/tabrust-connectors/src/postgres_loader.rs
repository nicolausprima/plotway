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

/// Decodes PostgreSQL binary `NUMERIC` wire format into an exact decimal string
/// without requiring an external decimal crate dependency.
struct PgNumeric(String);

impl PgNumeric {
    fn from_wire_bytes(raw: &[u8]) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        if raw.len() < 8 {
            return Err("Invalid PostgreSQL NUMERIC payload: fewer than 8 bytes".into());
        }
        let ndigits = i16::from_be_bytes([raw[0], raw[1]]) as isize;
        let weight = i16::from_be_bytes([raw[2], raw[3]]) as isize;
        let sign = u16::from_be_bytes([raw[4], raw[5]]);
        let dscale = u16::from_be_bytes([raw[6], raw[7]]) as usize;

        if ndigits < 0 {
            return Err("Invalid PostgreSQL NUMERIC payload: negative ndigits".into());
        }
        let ndigits_u = ndigits as usize;
        if raw.len() < 8 + ndigits_u * 2 {
            return Err("Invalid PostgreSQL NUMERIC payload: truncated digits".into());
        }

        match sign {
            0xC000 => return Ok(Self("NaN".to_string())),
            0xD000 => return Ok(Self("Infinity".to_string())),
            0xF000 => return Ok(Self("-Infinity".to_string())),
            0x0000 | 0x4000 => {}
            other => return Err(format!("Unsupported PostgreSQL NUMERIC sign flag: {other:#x}").into()),
        }

        let mut digits = Vec::with_capacity(ndigits_u);
        for i in 0..ndigits_u {
            let off = 8 + i * 2;
            let d = i16::from_be_bytes([raw[off], raw[off + 1]]);
            if !(0..=9999).contains(&d) {
                return Err(format!("Invalid PostgreSQL NUMERIC base-10000 digit: {d}").into());
            }
            digits.push(d as u16);
        }

        let mut out = String::new();
        if sign == 0x4000 && ndigits_u > 0 {
            out.push('-');
        }

        // Integer part.
        if weight < 0 || ndigits_u == 0 {
            out.push('0');
        } else {
            let int_groups = (weight as usize) + 1;
            for g in 0..int_groups {
                let d = if g < ndigits_u { digits[g] } else { 0 };
                if g == 0 {
                    out.push_str(&d.to_string());
                } else {
                    out.push_str(&format!("{d:04}"));
                }
            }
        }

        // Fractional part.
        if dscale > 0 {
            out.push('.');
            let mut frac = String::with_capacity(dscale);
            let mut group_idx: isize = 0;
            while frac.len() < dscale {
                // First fractional base-10000 group corresponds to weight = -1.
                let target_weight = -1 - group_idx;
                let digit_pos = weight - target_weight;
                let d = if digit_pos >= 0 && (digit_pos as usize) < ndigits_u {
                    digits[digit_pos as usize]
                } else {
                    0
                };
                frac.push_str(&format!("{d:04}"));
                group_idx += 1;
            }
            frac.truncate(dscale);
            out.push_str(&frac);
        }

        Ok(Self(out))
    }

    fn into_cell(self) -> PgCell {
        let s = self.0;
        match s.as_str() {
            "NaN" => PgCell::Float(f64::NAN),
            "Infinity" => PgCell::Float(f64::INFINITY),
            "-Infinity" => PgCell::Float(f64::NEG_INFINITY),
            _ => {
                // Count significant digits (between first and last non-zero digit)
                // so normal numbers become plottable f64 while huge decimals stay exact text.
                let bytes = s.as_bytes();
                let first_nz = bytes.iter().position(|b| b.is_ascii_digit() && *b != b'0');
                let last_nz = bytes.iter().rposition(|b| b.is_ascii_digit() && *b != b'0');
                let sig_digits = match (first_nz, last_nz) {
                    (Some(a), Some(b)) if b >= a => bytes[a..=b]
                        .iter()
                        .filter(|c| c.is_ascii_digit())
                        .count(),
                    _ => 0,
                };
                if sig_digits <= 15 {
                    if let Ok(f) = s.parse::<f64>() {
                        if f.is_finite() {
                            return PgCell::Float(f);
                        }
                    }
                }
                PgCell::Text(s)
            }
        }
    }
}

impl<'a> FromSql<'a> for PgNumeric {
    fn from_sql(
        _ty: &Type,
        raw: &'a [u8],
    ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Self::from_wire_bytes(raw)
    }

    fn accepts(ty: &Type) -> bool {
        *ty == Type::NUMERIC
    }
}

fn is_enforced_sslmode_value(val: &str) -> bool {
    let v = val.trim();
    v.eq_ignore_ascii_case("require")
        || v.eq_ignore_ascii_case("verify-ca")
        || v.eq_ignore_ascii_case("verify-full")
}

fn has_enforced_sslmode(conn_str: &str) -> bool {
    let trimmed = conn_str.trim();

    // URI form: scheme://authority/path?k=v&...#fragment
    if let Some(scheme_idx) = trimmed.find("://") {
        let rest = &trimmed[scheme_idx + 3..];
        let before_hash = rest.split('#').next().unwrap_or(rest);
        if let Some(q_idx) = before_hash.find('?') {
            let query = &before_hash[q_idx + 1..];
            for part in query.split('&') {
                if let Some((k, v)) = part.split_once('=') {
                    if k.trim().eq_ignore_ascii_case("sslmode") && is_enforced_sslmode_value(v) {
                        return true;
                    }
                }
            }
        }
        return false;
    }

    // libpq key=value DSN form (handles whitespace around '=', quotes, and backslash escapes).
    let bytes = trimmed.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len {
            break;
        }

        let key_start = i;
        while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let key = &trimmed[key_start..i];

        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len || bytes[i] != b'=' {
            continue;
        }
        i += 1; // skip '='

        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }

        let mut val = String::new();
        if i < len && (bytes[i] == b'\'' || bytes[i] == b'"') {
            let quote = bytes[i];
            i += 1;
            while i < len {
                let c = bytes[i];
                if c == b'\\' && i + 1 < len {
                    val.push(bytes[i + 1] as char);
                    i += 2;
                } else if c == quote {
                    i += 1;
                    break;
                } else {
                    val.push(c as char);
                    i += 1;
                }
            }
        } else {
            while i < len && !bytes[i].is_ascii_whitespace() {
                if bytes[i] == b'\\' && i + 1 < len {
                    val.push(bytes[i + 1] as char);
                    i += 2;
                } else {
                    val.push(bytes[i] as char);
                    i += 1;
                }
            }
        }

        if key.eq_ignore_ascii_case("sslmode") && is_enforced_sslmode_value(&val) {
            return true;
        }
    }

    false
}

fn tls_unavailable_hint(detail: &str) -> String {
    format!(
        "{detail} This build connects with NoTls (TLS is not compiled in). \
         For a local server use ?sslmode=disable, or connect to a remote server \
         through an SSH tunnel or local TLS-terminating proxy."
    )
}

pub fn load_postgres(conn_str: &str, sql: &str) -> Result<DatasetEntry, CoreError> {
    if has_enforced_sslmode(conn_str) {
        return Err(CoreError::connector(
            "PostgreSQL TLS connection requested, but TLS is not enabled in this build.",
            Some(tls_unavailable_hint("Requested sslmode requires TLS.")),
        ));
    }

    let mut client = Client::connect(conn_str, NoTls).map_err(|e| {
        let msg = e.to_string();
        let lower = msg.to_ascii_lowercase();
        let hint = if lower.contains("ssl")
            || lower.contains("tls")
            || lower.contains("encrypt")
            || lower.contains("handshake")
        {
            tls_unavailable_hint(&msg)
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
        Type::NUMERIC => row
            .try_get::<_, Option<PgNumeric>>(idx)
            .map(|o| o.map(PgNumeric::into_cell))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_pg_numeric(ndigits: i16, weight: i16, sign: u16, dscale: u16, digits: &[i16]) -> Vec<u8> {
        let mut buf = Vec::with_capacity(8 + digits.len() * 2);
        buf.extend_from_slice(&ndigits.to_be_bytes());
        buf.extend_from_slice(&weight.to_be_bytes());
        buf.extend_from_slice(&sign.to_be_bytes());
        buf.extend_from_slice(&dscale.to_be_bytes());
        for d in digits {
            buf.extend_from_slice(&d.to_be_bytes());
        }
        buf
    }

    #[test]
    fn numeric_wire_decodes_positive_negative_and_fractional() {
        // 12345.67 -> digits [1, 2345, 6700], weight 1, pos, dscale 2
        let raw = encode_pg_numeric(3, 1, 0x0000, 2, &[1, 2345, 6700]);
        let n = PgNumeric::from_wire_bytes(&raw).unwrap();
        assert_eq!(n.0, "12345.67");
        assert!(matches!(n.into_cell(), PgCell::Float(f) if (f - 12345.67).abs() < 1e-9));

        // -0.0005 -> digits [5], weight -1, neg, dscale 4
        let raw_neg = encode_pg_numeric(1, -1, 0x4000, 4, &[5]);
        let n_neg = PgNumeric::from_wire_bytes(&raw_neg).unwrap();
        assert_eq!(n_neg.0, "-0.0005");
        assert!(matches!(n_neg.into_cell(), PgCell::Float(f) if (f - (-0.0005)).abs() < 1e-9));

        // 0.00 -> ndigits 0, weight 0, pos, dscale 2
        let raw_zero = encode_pg_numeric(0, 0, 0x0000, 2, &[]);
        let n_zero = PgNumeric::from_wire_bytes(&raw_zero).unwrap();
        assert_eq!(n_zero.0, "0.00");
        assert!(matches!(n_zero.into_cell(), PgCell::Float(f) if f == 0.0));
    }

    #[test]
    fn numeric_wire_decodes_special_and_high_precision() {
        let nan = PgNumeric::from_wire_bytes(&encode_pg_numeric(0, 0, 0xC000, 0, &[])).unwrap();
        assert_eq!(nan.0, "NaN");

        let pinf = PgNumeric::from_wire_bytes(&encode_pg_numeric(0, 0, 0xD000, 0, &[])).unwrap();
        assert_eq!(pinf.0, "Infinity");

        let ninf = PgNumeric::from_wire_bytes(&encode_pg_numeric(0, 0, 0xF000, 0, &[])).unwrap();
        assert_eq!(ninf.0, "-Infinity");

        // 20-digit exact numeric preserves text instead of losing precision in f64.
        let big = encode_pg_numeric(5, 4, 0x0000, 0, &[1234, 5678, 9012, 3456, 7891]);
        let n_big = PgNumeric::from_wire_bytes(&big).unwrap();
        assert_eq!(n_big.0, "12345678901234567891");
        assert!(matches!(n_big.into_cell(), PgCell::Text(s) if s == "12345678901234567891"));
    }

    #[test]
    fn sslmode_detection_catches_enforced_tls() {
        assert!(has_enforced_sslmode("postgres://u:p@host/db?sslmode=require"));
        assert!(has_enforced_sslmode("postgres://u:p@host/db?sslmode=verify-ca#frag"));
        assert!(has_enforced_sslmode("postgres://u:p@host/db?connect_timeout=5&SSLMODE=verify-full"));
        assert!(has_enforced_sslmode("host=db sslmode=verify-full"));
        assert!(has_enforced_sslmode("host=db SSLMODE=VERIFY-CA"));
        assert!(has_enforced_sslmode("host=db sslmode = require"));
        assert!(has_enforced_sslmode("host=db sslmode='require'"));
        assert!(has_enforced_sslmode(r#"host=db sslmode = "VERIFY-FULL""#));
        assert!(has_enforced_sslmode("host=db sslmode='verify-ca'"));
        assert!(!has_enforced_sslmode("postgres://u:p@localhost/db?sslmode=disable"));
        assert!(!has_enforced_sslmode("host=db sslmode = prefer"));
        assert!(!has_enforced_sslmode("host=localhost dbname=require"));
        assert!(!has_enforced_sslmode("host=localhost mysslmode=require"));
        assert!(!has_enforced_sslmode("host=localhost dbname=test"));
    }
}
