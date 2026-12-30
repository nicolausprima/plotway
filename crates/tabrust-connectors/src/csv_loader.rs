use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::Path;
use polars::prelude::*;
use tabrust_core::{CoreError, DatasetEntry};
use uuid::Uuid;

const PREVIEW_SAMPLE_BYTES: usize = 256 * 1024;
const DEFAULT_PREVIEW_ROWS: usize = 8;

#[derive(Debug, Clone, Default)]
pub struct CsvImportOptions {
    pub delimiter: Option<String>,
    pub has_header: Option<bool>,
    pub encoding: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CsvPreview {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub detected_delimiter: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NormalizedEncoding {
    Utf8,
    Windows1252,
    Latin1,
}

fn normalize_encoding(enc: Option<&str>) -> Result<NormalizedEncoding, CoreError> {
    match enc.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("utf-8" | "utf8" | "utf_8") => Ok(NormalizedEncoding::Utf8),
        Some("windows-1252" | "cp1252" | "win1252") => Ok(NormalizedEncoding::Windows1252),
        Some("latin-1" | "latin1" | "iso-8859-1" | "iso8859-1") => Ok(NormalizedEncoding::Latin1),
        Some(other) => Err(CoreError::validation(format!(
            "Unsupported CSV encoding '{other}'. Supported encodings: utf-8, windows-1252, latin-1."
        ))),
    }
}

fn decode_cp1252_byte(b: u8) -> char {
    match b {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        0x81 | 0x8D | 0x8F | 0x90 | 0x9D => '\u{FFFD}',
        other => other as char,
    }
}

fn decode_bytes(bytes: &[u8], encoding: NormalizedEncoding) -> String {
    let raw = match encoding {
        NormalizedEncoding::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
        NormalizedEncoding::Windows1252 => bytes.iter().map(|&b| decode_cp1252_byte(b)).collect(),
        NormalizedEncoding::Latin1 => bytes.iter().map(|&b| b as char).collect(),
    };
    raw.strip_prefix('\u{FEFF}').unwrap_or(&raw).to_string()
}

fn parse_explicit_delimiter(delim: Option<&str>) -> Result<Option<u8>, CoreError> {
    let Some(d) = delim else {
        return Ok(None);
    };
    if d.is_empty() || d.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    match d.to_ascii_lowercase().as_str() {
        "\\t" | "\t" | "tab" => Ok(Some(b'\t')),
        "," | "comma" => Ok(Some(b',')),
        ";" | "semicolon" => Ok(Some(b';')),
        "|" | "pipe" => Ok(Some(b'|')),
        _ if d.len() == 1 && d.is_ascii() => {
            let b = d.as_bytes()[0];
            if matches!(b, b'\r' | b'\n' | b'"') {
                return Err(CoreError::validation(format!(
                    "Invalid CSV delimiter '{d}'. Newlines and quotes cannot be used as delimiters."
                )));
            }
            Ok(Some(b))
        }
        _ => Err(CoreError::validation(format!(
            "Invalid CSV delimiter '{d}'. Use auto, comma, semicolon, tab, pipe, or a single ASCII character."
        ))),
    }
}

fn detect_delimiter(sample: &str, path: &Path) -> u8 {
    let candidates = [b',', b';', b'\t', b'|'];
    let mut lines: Vec<&str> = Vec::new();
    for line in sample.lines() {
        if !line.trim().is_empty() {
            lines.push(line);
            if lines.len() >= 10 {
                break;
            }
        }
    }

    if lines.is_empty() {
        return if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("tsv"))
        {
            b'\t'
        } else {
            b','
        };
    }

    let mut best_delim = b',';
    let mut best_score: (usize, usize) = (0, 0);

    for delim in candidates {
        let mut counts = Vec::with_capacity(lines.len());
        for line in &lines {
            let mut in_quotes = false;
            let mut count = 0usize;
            let bytes = line.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'"' {
                    if in_quotes && bytes.get(i + 1) == Some(&b'"') {
                        i += 2;
                        continue;
                    }
                    in_quotes = !in_quotes;
                } else if !in_quotes && bytes[i] == delim {
                    count += 1;
                }
                i += 1;
            }
            counts.push(count);
        }

        let max_count = counts.iter().copied().max().unwrap_or(0);
        if max_count == 0 {
            continue;
        }
        let min_count = counts.iter().copied().min().unwrap_or(0);
        let total: usize = counts.iter().sum();
        let consistency = if min_count == max_count && min_count > 0 {
            2
        } else if counts.iter().all(|&c| c > 0) {
            1
        } else {
            0
        };
        let score = (consistency, total);
        if score > best_score {
            best_score = score;
            best_delim = delim;
        }
    }

    if best_score.1 == 0
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("tsv"))
    {
        return b'\t';
    }
    best_delim
}

fn read_sample_bytes(path: &Path, limit: usize) -> Result<(Vec<u8>, bool), CoreError> {
    let mut file = File::open(path)
        .map_err(|e| CoreError::io("Failed to open CSV file.", Some(e.to_string())))?;
    let mut buf = vec![0u8; limit];
    let mut read_total = 0usize;
    while read_total < limit {
        let n = file
            .read(&mut buf[read_total..])
            .map_err(|e| CoreError::io("Failed to read CSV file.", Some(e.to_string())))?;
        if n == 0 {
            buf.truncate(read_total);
            return Ok((buf, false));
        }
        read_total += n;
    }
    // Check whether file has remaining bytes beyond the sample window.
    let mut probe = [0u8; 1];
    let truncated = file
        .read(&mut probe)
        .map_err(|e| CoreError::io("Failed to read CSV file.", Some(e.to_string())))?
        > 0;
    Ok((buf, truncated))
}

fn resolve_delimiter(path: &Path, opts: &CsvImportOptions, encoding: NormalizedEncoding) -> Result<u8, CoreError> {
    if let Some(d) = parse_explicit_delimiter(opts.delimiter.as_deref())? {
        return Ok(d);
    }
    let (sample_bytes, _) = read_sample_bytes(path, 64 * 1024)?;
    let sample_text = decode_bytes(&sample_bytes, encoding);
    Ok(detect_delimiter(&sample_text, path))
}

fn parse_csv_records(input: &str, delim: char, max_records: usize, drop_last_incomplete: bool) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();
    let mut had_content = false;

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }

        if ch == '"' && field.is_empty() {
            in_quotes = true;
            had_content = true;
        } else if ch == delim {
            row.push(std::mem::take(&mut field));
            had_content = true;
        } else if ch == '\r' || ch == '\n' {
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            if had_content || !field.is_empty() || !row.is_empty() {
                row.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut row));
                had_content = false;
                if records.len() >= max_records {
                    return records;
                }
            }
        } else {
            field.push(ch);
            had_content = true;
        }
    }

    if !drop_last_incomplete && (had_content || !field.is_empty() || !row.is_empty()) {
        row.push(field);
        records.push(row);
    }

    records
}

fn format_delimiter_label(sep: u8) -> String {
    if sep == b'\t' {
        "\t".to_string()
    } else {
        (sep as char).to_string()
    }
}

pub fn preview_csv(
    path: &Path,
    opts: &CsvImportOptions,
    max_rows: usize,
) -> Result<CsvPreview, CoreError> {
    if !path.exists() {
        return Err(CoreError::not_found(format!(
            "File not found: {}",
            path.display()
        )));
    }
    let encoding = normalize_encoding(opts.encoding.as_deref())?;
    let (sample_bytes, truncated) = read_sample_bytes(path, PREVIEW_SAMPLE_BYTES)?;
    let decoded = decode_bytes(&sample_bytes, encoding);
    let sep = match parse_explicit_delimiter(opts.delimiter.as_deref())? {
        Some(d) => d,
        None => detect_delimiter(&decoded, path),
    };
    let has_header = opts.has_header.unwrap_or(true);
    let rows_needed = if max_rows == 0 {
        DEFAULT_PREVIEW_ROWS
    } else {
        max_rows
    };
    let max_records = rows_needed + usize::from(has_header);

    let mut records = parse_csv_records(&decoded, sep as char, max_records, truncated);
    if records.is_empty() {
        return Ok(CsvPreview {
            columns: Vec::new(),
            rows: Vec::new(),
            detected_delimiter: format_delimiter_label(sep),
        });
    }

    let columns: Vec<String> = if has_header {
        let header = records.remove(0);
        header
            .into_iter()
            .enumerate()
            .map(|(i, h)| {
                let t = h.trim();
                if t.is_empty() {
                    format!("column_{}", i + 1)
                } else {
                    t.to_string()
                }
            })
            .collect()
    } else {
        let width = records.iter().map(Vec::len).max().unwrap_or(0);
        (1..=width).map(|i| format!("column_{i}")).collect()
    };

    let width = columns.len();
    let rows = records
        .into_iter()
        .take(rows_needed)
        .map(|mut r| {
            r.resize(width, String::new());
            r
        })
        .collect();

    Ok(CsvPreview {
        columns,
        rows,
        detected_delimiter: format_delimiter_label(sep),
    })
}

pub fn load_csv(path: &Path) -> Result<DatasetEntry, CoreError> {
    load_csv_with_options(path, &CsvImportOptions::default())
}

pub fn load_csv_with_options(
    path: &Path,
    opts: &CsvImportOptions,
) -> Result<DatasetEntry, CoreError> {
    if !path.exists() {
        return Err(CoreError::not_found(format!(
            "File not found: {}",
            path.display()
        )));
    }

    let encoding = normalize_encoding(opts.encoding.as_deref())?;
    let sep = resolve_delimiter(path, opts, encoding)?;
    let has_header = opts.has_header.unwrap_or(true);
    let source_format = if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("tsv"))
    {
        "tsv".to_string()
    } else {
        "csv".to_string()
    };
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("dataset.csv")
        .to_string();

    if encoding == NormalizedEncoding::Utf8 {
        let lf = LazyCsvReader::new(path)
            .with_separator(sep)
            .with_has_header(has_header)
            .with_encoding(CsvEncoding::LossyUtf8)
            .with_infer_schema_length(Some(10_000))
            .with_try_parse_dates(true)
            .finish()
            .map_err(|e| CoreError::connector("Failed to open CSV file.", Some(e.to_string())))?;

        let count_df = lf
            .clone()
            .select([len().alias("n")])
            .collect()
            .map_err(|e| CoreError::connector("Failed to count CSV rows.", Some(e.to_string())))?;
        let row_count = count_df
            .column("n")
            .ok()
            .and_then(|c| c.get(0).ok())
            .map(|v| match v {
                AnyValue::UInt32(n) => n as usize,
                AnyValue::UInt64(n) => n as usize,
                _ => 0,
            })
            .unwrap_or(0);

        DatasetEntry::from_lazy(
            Uuid::new_v4().to_string(),
            name,
            path.to_string_lossy().into_owned(),
            source_format,
            lf,
            row_count,
        )
    } else {
        let raw_bytes = fs::read(path)
            .map_err(|e| CoreError::io("Failed to read CSV file.", Some(e.to_string())))?;
        let utf8 = decode_bytes(&raw_bytes, encoding);
        let parse_opts = CsvParseOptions::default()
            .with_separator(sep)
            .with_encoding(CsvEncoding::LossyUtf8)
            .with_try_parse_dates(true);
        let df = CsvReadOptions::default()
            .with_has_header(has_header)
            .with_infer_schema_length(Some(10_000))
            .with_parse_options(parse_opts)
            .into_reader_with_file_handle(Cursor::new(utf8.into_bytes()))
            .finish()
            .map_err(|e| CoreError::connector("Failed to parse CSV file.", Some(e.to_string())))?;

        Ok(DatasetEntry::from_dataframe(
            Uuid::new_v4().to_string(),
            name,
            path.to_string_lossy().into_owned(),
            source_format,
            df,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tabrust_core::{preview_dataset, CellValue};

    struct TempCsv(PathBuf);

    impl TempCsv {
        fn new(bytes: &[u8]) -> Self {
            let path = std::env::temp_dir().join(format!("tabrust_csv_test_{}.csv", Uuid::new_v4()));
            fs::write(&path, bytes).expect("write temp csv");
            Self(path)
        }
    }

    impl Drop for TempCsv {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn csv_semicolon_windows1252_no_header_loads_and_previews() {
        let bytes: &[u8] = b"Caf\xe9;12.5;\x80uro\nTh\xe9;8.0;ok\n";
        let file = TempCsv::new(bytes);
        let opts = CsvImportOptions {
            delimiter: None,
            has_header: Some(false),
            encoding: Some("windows-1252".to_string()),
        };

        let preview = preview_csv(&file.0, &opts, 5).expect("preview should succeed");
        assert_eq!(preview.detected_delimiter, ";");
        assert_eq!(preview.columns, vec!["column_1", "column_2", "column_3"]);
        assert_eq!(preview.rows.len(), 2);
        assert_eq!(preview.rows[0], vec!["Caf\u{00E9}", "12.5", "\u{20AC}uro"]);
        assert_eq!(preview.rows[1], vec!["Th\u{00E9}", "8.0", "ok"]);

        let entry = load_csv_with_options(&file.0, &opts).expect("load should succeed");
        assert_eq!(entry.meta.row_count, 2);
        assert_eq!(entry.meta.fields.len(), 3);
        let page = preview_dataset(&entry, 0, 10).expect("preview dataset");
        assert!(matches!(&page.rows[0][0], CellValue::String(s) if s == "Caf\u{00E9}"));
        assert!(matches!(&page.rows[0][2], CellValue::String(s) if s == "\u{20AC}uro"));
    }

    #[test]
    fn csv_latin1_and_quoted_delimiters_preview() {
        let bytes: &[u8] = b"item,note\n\"cr\xe8me, brulee\",10\n";
        let file = TempCsv::new(bytes);
        let opts = CsvImportOptions {
            delimiter: Some(",".to_string()),
            has_header: Some(true),
            encoding: Some("latin-1".to_string()),
        };

        let preview = preview_csv(&file.0, &opts, 5).expect("preview should succeed");
        assert_eq!(preview.detected_delimiter, ",");
        assert_eq!(preview.columns, vec!["item", "note"]);
        assert_eq!(preview.rows, vec![vec!["cr\u{00E8}me, brulee", "10"]]);
    }

    #[test]
    fn tsv_preserves_source_format() {
        let path = std::env::temp_dir().join(format!("tabrust_tsv_test_{}.tsv", Uuid::new_v4()));
        fs::write(&path, "a\tb\n1\t2\n").expect("write temp tsv");
        let entry = load_csv_with_options(&path, &CsvImportOptions::default()).expect("load tsv");
        let _ = fs::remove_file(&path);
        assert_eq!(entry.meta.source_format, "tsv");
    }

    #[test]
    fn invalid_encoding_and_delimiter_return_errors() {
        let file = TempCsv::new(b"a,b\n1,2\n");
        let bad_enc = CsvImportOptions {
            delimiter: None,
            has_header: Some(true),
            encoding: Some("shift_jis".to_string()),
        };
        assert!(preview_csv(&file.0, &bad_enc, 5).is_err());
        assert!(load_csv_with_options(&file.0, &bad_enc).is_err());

        let bad_delim = CsvImportOptions {
            delimiter: Some("::".to_string()),
            has_header: Some(true),
            encoding: None,
        };
        assert!(preview_csv(&file.0, &bad_delim, 5).is_err());
        assert!(load_csv_with_options(&file.0, &bad_delim).is_err());
    }
}
