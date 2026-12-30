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
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line in stdin.lock().lines() {
        let raw = match line {
            Ok(l) => l,
            Err(e) => {
                eprintln!("plotway-mcp: stdin read error: {e}");
                break;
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
}
