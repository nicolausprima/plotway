mod server;

use std::env;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use server::McpServer;

struct CliArgs {
    allow_dirs: Vec<PathBuf>,
    allow_remote_db: bool,
}

fn parse_cli_args() -> CliArgs {
    let mut dirs = Vec::new();
    let mut allow_remote_db = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--allow-dir" {
            if let Some(val) = args.next() {
                dirs.push(PathBuf::from(val));
            } else {
                eprintln!("plotway-mcp: --allow-dir requires a directory path");
                std::process::exit(2);
            }
        } else if let Some(val) = arg.strip_prefix("--allow-dir=") {
            dirs.push(PathBuf::from(val));
        } else if arg == "--allow-remote-db" {
            allow_remote_db = true;
        } else if arg == "--help" || arg == "-h" {
            eprintln!("Usage: plotway-mcp [--allow-dir <DIR>]... [--allow-remote-db]");
            eprintln!("Local stdio MCP server for Plotway (read-only analytics + .plotway export).");
            std::process::exit(0);
        } else if arg == "--version" || arg == "-V" {
            eprintln!("plotway-mcp {}", env!("CARGO_PKG_VERSION"));
            std::process::exit(0);
        } else {
            eprintln!("plotway-mcp: unknown argument '{arg}'");
            std::process::exit(2);
        }
    }

    if dirs.is_empty() {
        if let Ok(cwd) = env::current_dir() {
            eprintln!(
                "plotway-mcp: no --allow-dir specified; defaulting file access to {}",
                cwd.display()
            );
            dirs.push(cwd);
        }
    }

    CliArgs {
        allow_dirs: dirs,
        allow_remote_db,
    }
}

const MAX_LINE_BYTES: usize = 4 * 1024 * 1024;

enum LineRead {
    Eof,
    Line,
    TooLong,
}

fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    buf: &mut Vec<u8>,
    max_bytes: usize,
) -> io::Result<LineRead> {
    buf.clear();
    let mut too_long = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return if too_long {
                Ok(LineRead::TooLong)
            } else if buf.is_empty() {
                Ok(LineRead::Eof)
            } else {
                Ok(LineRead::Line)
            };
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            if !too_long {
                if buf.len() + take <= max_bytes {
                    buf.extend_from_slice(&available[..take]);
                } else {
                    buf.clear();
                    too_long = true;
                }
            }
            reader.consume(take);
            return if too_long {
                Ok(LineRead::TooLong)
            } else {
                Ok(LineRead::Line)
            };
        } else {
            let len = available.len();
            if !too_long {
                if buf.len() + len <= max_bytes {
                    buf.extend_from_slice(available);
                } else {
                    buf.clear();
                    too_long = true;
                }
            }
            reader.consume(len);
        }
    }
}

fn main() {
    let cli = parse_cli_args();
    let mut server = match McpServer::new(cli.allow_dirs) {
        Ok(s) => s.with_remote_db(cli.allow_remote_db),
        Err(e) => {
            eprintln!("plotway-mcp: failed to initialize server: {e}");
            std::process::exit(1);
        }
    };

    let stdin = io::stdin();
    let mut reader = io::BufReader::new(stdin.lock());
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut line_buf = Vec::new();

    loop {
        match read_bounded_line(&mut reader, &mut line_buf, MAX_LINE_BYTES) {
            Ok(LineRead::Eof) => break,
            Ok(LineRead::TooLong) => {
                let err_resp = serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": serde_json::Value::Null,
                    "error": {
                        "code": -32600,
                        "message": "Request line exceeds maximum allowed size (4 MiB)."
                    }
                });
                if let Ok(json_line) = serde_json::to_string(&err_resp) {
                    if writeln!(out, "{json_line}").is_err() || out.flush().is_err() {
                        break;
                    }
                }
            }
            Ok(LineRead::Line) => {
                let raw = match std::str::from_utf8(&line_buf) {
                    Ok(s) => s,
                    Err(e) => {
                        let err_resp = serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": serde_json::Value::Null,
                            "error": {
                                "code": -32700,
                                "message": format!("Invalid UTF-8 input: {e}")
                            }
                        });
                        if let Ok(json_line) = serde_json::to_string(&err_resp) {
                            if writeln!(out, "{json_line}").is_err() || out.flush().is_err() {
                                break;
                            }
                        }
                        continue;
                    }
                };
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Some(resp) = server.handle_line(trimmed) {
                    match serde_json::to_string(&resp) {
                        Ok(json_line) => {
                            if writeln!(out, "{json_line}").is_err() || out.flush().is_err() {
                                break;
                            }
                        }
                        Err(e) => {
                            eprintln!("plotway-mcp: failed to serialize response: {e}");
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("plotway-mcp: stdin read error: {e}");
                break;
            }
        }
    }
}
