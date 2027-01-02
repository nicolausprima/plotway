use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tabrust_connectors::{
    enabled_db_drivers, load_csv_with_options, load_db_query, load_file, sanitize_connection_url,
    supported_formats, CsvImportOptions,
};
use tabrust_core::{
    execute_viz, preview_dataset, CoreError, DatasetRegistry, IpcError, VizSpec,
};

const PROTOCOL_VERSION: &str = "2024-11-05";
const MAX_TABLE_LIMIT: usize = 100;
const MAX_VIZ_ROWS: usize = 500;
const MAX_LIVE_EVENTS: usize = 8;

#[derive(Debug, Clone, Serialize)]
struct LiveEvent {
    status: String,
    activity: String,
    detail: Option<String>,
    timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
struct LiveState {
    #[serde(default)]
    session_id: String,
    seq: u64,
    status: String,
    activity: String,
    updated_at_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    active_project_path: Option<String>,
    recent_events: Vec<LiveEvent>,
}

pub struct McpServer {
    allowed_dirs: Vec<PathBuf>,
    allow_remote_db: bool,
    registry: DatasetRegistry,
    db_queries: HashMap<String, String>,
    csv_options: HashMap<String, Value>,
    live_path: Option<PathBuf>,
    live_state: LiveState,
}

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    #[serde(default)]
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Option<Value>,
}

impl McpServer {
    pub fn new(raw_allowed_dirs: Vec<PathBuf>) -> Result<Self, String> {
        let mut allowed_dirs = Vec::new();
        for dir in raw_allowed_dirs {
            let canon = fs::canonicalize(&dir)
                .map_err(|e| format!("Invalid --allow-dir '{}': {e}", dir.display()))?;
            if !canon.is_dir() {
                return Err(format!("--allow-dir '{}' is not a directory", dir.display()));
            }
            allowed_dirs.push(canon);
        }
        let started_at_ms = now_ms();
        let session_id = format!("{}-{started_at_ms}", std::process::id());
        Ok(Self {
            allowed_dirs,
            allow_remote_db: false,
            registry: DatasetRegistry::default(),
            db_queries: HashMap::new(),
            csv_options: HashMap::new(),
            live_path: if cfg!(test) {
                None
            } else {
                Some(live_state_path())
            },
            live_state: LiveState {
                session_id,
                seq: 0,
                status: "idle".to_string(),
                activity: "Ready".to_string(),
                updated_at_ms: started_at_ms,
                active_project_path: None,
                recent_events: Vec::new(),
            },
        })
    }

    pub fn with_remote_db(mut self, allow: bool) -> Self {
        self.allow_remote_db = allow;
        self
    }

    fn emit_live(
        &mut self,
        status: &str,
        activity: impl Into<String>,
        detail: Option<String>,
        project_path: Option<String>,
    ) {
        let Some(target) = self.live_path.clone() else {
            return;
        };
        let activity_str = activity.into();
        let ts = now_ms();
        self.live_state.seq += 1;
        self.live_state.status = status.to_string();
        self.live_state.activity = activity_str.clone();
        self.live_state.updated_at_ms = ts;
        if let Some(p) = project_path {
            self.live_state.active_project_path = Some(p);
        }
        self.live_state.recent_events.insert(
            0,
            LiveEvent {
                status: status.to_string(),
                activity: activity_str,
                detail,
                timestamp_ms: ts,
            },
        );
        if self.live_state.recent_events.len() > MAX_LIVE_EVENTS {
            self.live_state.recent_events.truncate(MAX_LIVE_EVENTS);
        }
        if let Some(parent) = target.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.live_state) {
            let _ = write_atomic_unique(&target, json.as_bytes());
        }
    }

    pub fn handle_line(&mut self, line: &str) -> Option<Value> {
        let req: JsonRpcRequest = match serde_json::from_str(line) {
            Ok(r) => r,
            Err(e) => {
                return Some(jsonrpc_error(
                    Value::Null,
                    -32700,
                    format!("Parse error: {e}"),
                ));
            }
        };

        // Notifications omit `id` and expect no response.
        let id = req.id.clone();
        match req.method.as_str() {
            "initialize" => Some(jsonrpc_ok(
                id.unwrap_or(Value::Null),
                json!({
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "plotway-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            )),
            "notifications/initialized" | "notifications/cancelled" => None,
            "ping" => Some(jsonrpc_ok(id.unwrap_or(Value::Null), json!({}))),
            "tools/list" => Some(jsonrpc_ok(
                id.unwrap_or(Value::Null),
                json!({ "tools": tool_definitions() }),
            )),
            "tools/call" => {
                let req_id = id.unwrap_or(Value::Null);
                let params = req.params.unwrap_or(Value::Null);
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));

                let result = self.call_tool(&name, args);
                match result {
                    Ok(payload) => {
                        let text = serde_json::to_string_pretty(&payload)
                            .unwrap_or_else(|_| payload.to_string());
                        Some(jsonrpc_ok(
                            req_id,
                            json!({
                                "content": [{ "type": "text", "text": text }],
                                "structuredContent": payload,
                                "isError": false
                            }),
                        ))
                    }
                    Err(err_msg) => Some(jsonrpc_ok(
                        req_id,
                        json!({
                            "content": [{ "type": "text", "text": err_msg }],
                            "isError": true
                        }),
                    )),
                }
            }
            other => id.map(|req_id| {
                jsonrpc_error(req_id, -32601, format!("Method not found: {other}"))
            }),
        }
    }

    fn ensure_read_allowed(&self, raw_path: &str) -> Result<PathBuf, String> {
        let p = Path::new(raw_path);
        let canon = fs::canonicalize(p)
            .map_err(|e| format!("Cannot access path '{raw_path}': {e}"))?;
        if self.allowed_dirs.iter().any(|dir| canon.starts_with(dir)) {
            Ok(canon)
        } else {
            Err(format!(
                "Access denied: '{raw_path}' is outside allowed directories."
            ))
        }
    }

    fn ensure_write_allowed(&self, raw_path: &str) -> Result<PathBuf, String> {
        let p = Path::new(raw_path);
        let parent = p
            .parent()
            .filter(|par| !par.as_os_str().is_empty())
            .ok_or_else(|| format!("Invalid output path '{raw_path}': missing parent directory."))?;
        let file_name = p
            .file_name()
            .ok_or_else(|| format!("Invalid output path '{raw_path}': missing file name."))?;
        let canon_parent = fs::canonicalize(parent)
            .map_err(|e| format!("Output directory '{}' does not exist: {e}", parent.display()))?;
        if !self.allowed_dirs.iter().any(|dir| canon_parent.starts_with(dir)) {
            return Err(format!(
                "Access denied: output path '{raw_path}' is outside allowed directories."
            ));
        }
        Ok(canon_parent.join(file_name))
    }

    fn call_tool(&mut self, name: &str, args: Value) -> Result<Value, String> {
        match name {
            "list_datasets" => {
                let items = self.registry.list();
                Ok(json!({
                    "datasets": items,
                    "supported_formats": supported_formats(),
                    "enabled_db_drivers": enabled_db_drivers()
                }))
            }
            "load_dataset" => self.tool_load_dataset(args),
            "inspect_schema" => self.tool_inspect_schema(args),
            "get_table_page" => self.tool_get_table_page(args),
            "run_viz_query" => self.tool_run_viz_query(args),
            "query_db_readonly" => self.tool_query_db_readonly(args),
            "create_project" => self.tool_create_project(args),
            other => Err(format!("Unknown tool: {other}")),
        }
    }

    fn tool_load_dataset(&mut self, args: Value) -> Result<Value, String> {
        let raw_path = req_str(&args, "path")?;
        let canon = self.ensure_read_allowed(raw_path)?;
        let path_str = strip_verbatim_prefix(&canon);
        let file_label = canon
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(raw_path)
            .to_string();
        self.emit_live(
            "working",
            format!("Loading {file_label}..."),
            Some(path_str.clone()),
            None,
        );
        let format = args.get("format").and_then(Value::as_str);

        let ext = format
            .map(|s| s.to_ascii_lowercase())
            .or_else(|| {
                canon
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase())
            })
            .unwrap_or_default();

        let has_csv_opts = args.get("delimiter").is_some()
            || args.get("has_header").is_some()
            || args.get("encoding").is_some();

        let mut saved_csv_opts: Option<Value> = None;
        let entry = if (ext == "csv" || ext == "tsv") && has_csv_opts {
            let delimiter = args
                .get("delimiter")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let has_header = args.get("has_header").and_then(Value::as_bool);
            let encoding = args
                .get("encoding")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let opts = CsvImportOptions {
                delimiter: delimiter.clone(),
                has_header,
                encoding: encoding.clone(),
            };
            let mut opts_map = serde_json::Map::new();
            if let Some(d) = delimiter {
                opts_map.insert("delimiter".to_string(), json!(d));
            }
            if let Some(h) = has_header {
                opts_map.insert("has_header".to_string(), json!(h));
            }
            if let Some(e) = encoding {
                opts_map.insert("encoding".to_string(), json!(e));
            }
            if !opts_map.is_empty() {
                saved_csv_opts = Some(Value::Object(opts_map));
            }
            load_csv_with_options(&canon, &opts).map_err(|e| {
                let msg = fmt_core_err(e);
                self.emit_live("error", format!("Failed loading {file_label}"), Some(msg.clone()), None);
                msg
            })?
        } else {
            load_file(&path_str, format).map_err(|e| {
                let msg = fmt_core_err(e);
                self.emit_live("error", format!("Failed loading {file_label}"), Some(msg.clone()), None);
                msg
            })?
        };

        let meta = self.registry.insert(entry);
        if let Some(opts_val) = saved_csv_opts {
            self.csv_options.insert(meta.id.clone(), opts_val);
        }
        self.emit_live(
            "done",
            format!("Loaded {file_label} ({} rows)", meta.row_count),
            Some(format!("{} fields", meta.fields.len())),
            None,
        );
        Ok(serde_json::to_value(meta).map_err(|e| e.to_string())?)
    }

    fn tool_inspect_schema(&self, args: Value) -> Result<Value, String> {
        let id = req_str(&args, "dataset_id")?;
        let entry = self.registry.get(id).map_err(fmt_core_err)?;
        serde_json::to_value(&entry.meta).map_err(|e| e.to_string())
    }

    fn tool_get_table_page(&self, args: Value) -> Result<Value, String> {
        let id = req_str(&args, "dataset_id")?;
        let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let requested_limit = args.get("limit").and_then(Value::as_u64).unwrap_or(50) as usize;
        let limit = requested_limit.clamp(1, MAX_TABLE_LIMIT);

        let entry = self.registry.get(id).map_err(fmt_core_err)?;
        let page = preview_dataset(entry, offset, limit).map_err(fmt_core_err)?;
        serde_json::to_value(page).map_err(|e| e.to_string())
    }

    fn tool_run_viz_query(&mut self, args: Value) -> Result<Value, String> {
        let mut spec_val = args
            .get("spec")
            .cloned()
            .ok_or_else(|| "Missing required argument 'spec'.".to_string())?;
        if let Some(obj) = spec_val.as_object_mut() {
            obj.entry("version".to_string()).or_insert_with(|| json!(1));
            obj.entry("chart_type".to_string())
                .or_insert_with(|| json!("auto"));
        }
        let mut spec: VizSpec =
            serde_json::from_value(spec_val).map_err(|e| format!("Invalid VizSpec: {e}"))?;

        let cap = spec.limit.unwrap_or(MAX_VIZ_ROWS).clamp(1, MAX_VIZ_ROWS);
        spec.limit = Some(cap);

        self.emit_live(
            "working",
            format!("Running {:?} query...", spec.chart_type),
            None,
            None,
        );
        let entry = self
            .registry
            .get(&spec.dataset_id)
            .map_err(fmt_core_err)?;
        let cancel_flag = AtomicBool::new(false);
        let mut res = execute_viz(entry, &spec, &cancel_flag).map_err(|e| {
            let msg = fmt_core_err(e);
            self.emit_live("error", "Query failed", Some(msg.clone()), None);
            msg
        })?;
        if res.rows.len() > MAX_VIZ_ROWS {
            res.rows.truncate(MAX_VIZ_ROWS);
            res.truncated = true;
        }
        self.emit_live(
            "done",
            format!("Analyzed {} rows", res.rows.len()),
            Some(format!("{:?} chart", spec.chart_type)),
            None,
        );
        serde_json::to_value(res).map_err(|e| e.to_string())
    }

    fn tool_query_db_readonly(&mut self, args: Value) -> Result<Value, String> {
        let driver = req_str(&args, "driver")?.to_ascii_lowercase();
        let connection = req_str(&args, "connection")?;
        let sql = req_str(&args, "sql")?;

        let effective_conn = if driver == "sqlite" {
            let canon = self.ensure_read_allowed(connection)?;
            strip_verbatim_prefix(&canon)
        } else if matches!(driver.as_str(), "postgres" | "mysql") {
            if !self.allow_remote_db {
                return Err(format!(
                    "Access denied: remote database driver '{driver}' is disabled. Restart plotway-mcp with --allow-remote-db to allow remote database queries."
                ));
            }
            connection.to_string()
        } else {
            connection.to_string()
        };

        self.emit_live(
            "working",
            format!("Querying {driver}..."),
            None,
            None,
        );
        let entry = load_db_query(&driver, &effective_conn, sql).map_err(|e| {
            let msg = fmt_core_err(e);
            self.emit_live("error", format!("{driver} query failed"), Some(msg.clone()), None);
            msg
        })?;
        let meta = self.registry.insert(entry);
        self.db_queries.insert(meta.id.clone(), sql.to_string());
        self.emit_live(
            "done",
            format!("Loaded {} rows from {driver}", meta.row_count),
            None,
            None,
        );

        serde_json::to_value(meta).map_err(|e| e.to_string())
    }

    fn tool_create_project(&mut self, args: Value) -> Result<Value, String> {
        let raw_output = req_str(&args, "output_path")?;
        let project_name = args
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Plotway AI Project");
        let sheets = args
            .get("sheets")
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(|| "Missing required array argument 'sheets'.".to_string())?;
        if sheets.is_empty() {
            return Err("At least one sheet is required.".to_string());
        }

        let mut target = self.ensure_write_allowed(raw_output)?;
        if target.extension().and_then(|e| e.to_str()) != Some("plotway") {
            let file_name = target
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("project");
            target.set_file_name(format!("{file_name}.plotway"));
        }
        let clean_target = strip_verbatim_prefix(&target);
        self.emit_live(
            "working",
            format!("Saving project {project_name}..."),
            Some(clean_target.clone()),
            None,
        );

        let mut datasets_json = Vec::new();
        for meta in self.registry.list() {
            if meta.source_format == "join" {
                continue;
            }
            let is_db = matches!(
                meta.source_format.as_str(),
                "sqlite" | "postgres" | "mysql" | "duckdb"
            );
            let safe_path = if is_db {
                sanitize_connection_url(&meta.path)
            } else {
                strip_verbatim_prefix(Path::new(&meta.path))
            };
            let mut obj = json!({
                "id": meta.id,
                "path": safe_path,
                "format": meta.source_format
            });
            if is_db {
                obj["driver"] = json!(meta.source_format);
                if let Some(q) = self.db_queries.get(&meta.id) {
                    obj["query"] = json!(q);
                }
            } else if let Some(opts) = self.csv_options.get(&meta.id) {
                obj["csv_options"] = opts.clone();
            }
            datasets_json.push(obj);
        }

        let active_sheet_id = args
            .get("active_sheet_id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| {
                sheets
                    .first()
                    .and_then(|s| s.get("id"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "sheet_1".to_string());

        let mut project = json!({
            "version": 1,
            "name": project_name,
            "datasets": datasets_json,
            "sheets": sheets,
            "active_sheet_id": active_sheet_id
        });
        if let Some(dash) = args.get("dashboard") {
            project["dashboard"] = dash.clone();
        }

        let content = serde_json::to_string_pretty(&project)
            .map_err(|e| format!("Failed to serialize project: {e}"))?;
        if let Ok(meta) = fs::symlink_metadata(&target) {
            if meta.file_type().is_symlink() {
                let msg = format!("Access denied: refusing to overwrite symlink '{clean_target}'.");
                self.emit_live("error", "Project save failed", Some(msg.clone()), None);
                return Err(msg);
            }
        }
        write_atomic_unique(&target, content.as_bytes()).map_err(|e| {
            let msg = format!("Failed to write '{}': {e}", clean_target);
            self.emit_live("error", "Project save failed", Some(msg.clone()), None);
            msg
        })?;

        self.emit_live(
            "done",
            format!("Saved project {project_name} ({} sheets)", sheets.len()),
            Some(clean_target.clone()),
            Some(clean_target.clone()),
        );

        Ok(json!({
            "path": clean_target,
            "datasets": datasets_json.len(),
            "sheets": sheets.len()
        }))
    }
}

fn strip_verbatim_prefix(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.into_owned()
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn write_atomic_unique(target: &Path, content: &[u8]) -> std::io::Result<()> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("tmp");
    let pid = std::process::id();
    let mut last_err = None;
    for _ in 0..8 {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let ts = now_ms();
        let tmp = parent.join(format!(".{file_name}.{pid}.{ts}.{seq}.tmp"));
        match fs::OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(mut file) => {
                let res = (|| {
                    file.write_all(content)?;
                    file.sync_all()?;
                    drop(file);
                    fs::rename(&tmp, target)
                })();
                if let Err(e) = res {
                    let _ = fs::remove_file(&tmp);
                    return Err(e);
                }
                return Ok(());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                last_err = Some(e);
            }
            Err(e) => return Err(e),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "Failed to create unique temp file",
        )
    }))
}

fn live_state_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("Plotway").join("live_state.json");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Plotway")
                .join("live_state.json");
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            return PathBuf::from(xdg).join("plotway").join("live_state.json");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("plotway")
                .join("live_state.json");
        }
    }
    std::env::temp_dir().join("plotway").join("live_state.json")
}

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Missing or empty string argument '{key}'."))
}

fn fmt_core_err(err: CoreError) -> String {
    let ipc = IpcError::from(err);
    match ipc.detail {
        Some(detail) if !detail.is_empty() => format!("{} ({detail})", ipc.message),
        _ => ipc.message,
    }
}

fn jsonrpc_ok(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn jsonrpc_error(id: Value, code: i32, message: String) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "list_datasets",
            "description": "List datasets loaded in the current Plotway MCP session, plus supported file formats and enabled DB drivers.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "load_dataset",
            "description": "Load a local data file (CSV, TSV, JSON, NDJSON, Excel, Parquet) inside allowed directories. Supports CSV delimiter, header, and encoding options.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path to the local data file." },
                    "format": { "type": "string", "description": "Optional format override (csv, tsv, json, ndjson, parquet, xlsx, xls, xlsm)." },
                    "delimiter": { "type": "string", "description": "Optional CSV delimiter (auto, comma, semicolon, tab, pipe)." },
                    "has_header": { "type": "boolean", "description": "Whether CSV has a header row (default true)." },
                    "encoding": { "type": "string", "description": "Optional CSV encoding (utf-8, windows-1252, latin-1)." }
                },
                "required": ["path"]
            }
        },
        {
            "name": "inspect_schema",
            "description": "Return column names, logical types, dimension/measure roles, and row count for a loaded dataset.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dataset_id": { "type": "string" }
                },
                "required": ["dataset_id"]
            }
        },
        {
            "name": "get_table_page",
            "description": "Return a paginated slice of raw rows from a loaded dataset (max 100 rows per call).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dataset_id": { "type": "string" },
                    "offset": { "type": "integer", "minimum": 0, "default": 0 },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 50 }
                },
                "required": ["dataset_id"]
            }
        },
        {
            "name": "run_viz_query",
            "description": "Execute a Plotway VizSpec aggregation query (filters, columns, rows, marks, aggregations, sort, limit) returning compact results (max 500 rows). Each ShelfItem requires { field, role: 'dimension'|'measure', agg?, date_part?, table_calc?, alias? }.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "spec": { "type": "object", "description": "Plotway VizSpec JSON object." }
                },
                "required": ["spec"]
            }
        },
        {
            "name": "query_db_readonly",
            "description": "Run a read-only SELECT or WITH query against sqlite, postgres, or mysql. SQLite paths must be inside allowed directories. Remote postgres/mysql queries require --allow-remote-db. Passwords are redacted from stored metadata.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "driver": { "type": "string", "enum": ["sqlite", "postgres", "mysql"] },
                    "connection": { "type": "string", "description": "SQLite file path or Postgres/MySQL connection URL." },
                    "sql": { "type": "string", "description": "Read-only SELECT or WITH query." }
                },
                "required": ["driver", "connection", "sql"]
            }
        },
        {
            "name": "create_project",
            "description": "Save loaded datasets (with DB passwords redacted) and sheets into a .plotway v1 file that can be opened directly in Plotway Desktop.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "output_path": { "type": "string", "description": "Destination .plotway file path inside allowed directories." },
                    "name": { "type": "string", "description": "Project display name." },
                    "sheets": { "type": "array", "description": "Array of { id, name, spec } sheet objects." },
                    "active_sheet_id": { "type": "string" },
                    "dashboard": { "type": "object" }
                },
                "required": ["output_path", "sheets"]
            }
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!("plotway_mcp_{label}_{stamp}"));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn initialize_and_list_tools() {
        let tmp = TempDirGuard::new("init");
        let mut srv = McpServer::new(vec![tmp.0.clone()]).unwrap();

        let init = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#)
            .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "plotway-mcp");
        assert_eq!(init["result"]["protocolVersion"], PROTOCOL_VERSION);

        let notif = srv.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        assert!(notif.is_none());

        let tools = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#)
            .unwrap();
        let list = tools["result"]["tools"].as_array().unwrap();
        assert_eq!(list.len(), 7);
    }

    #[test]
    fn blocks_paths_outside_allow_dir() {
        let allowed = TempDirGuard::new("allowed");
        let outside = TempDirGuard::new("outside");
        let csv_path = outside.0.join("secret.csv");
        fs::write(&csv_path, "a,b\n1,2\n").unwrap();

        let mut srv = McpServer::new(vec![allowed.0.clone()]).unwrap();
        let req = json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "load_dataset",
                "arguments": { "path": csv_path.to_string_lossy() }
            }
        });
        let resp = srv.handle_line(&req.to_string()).unwrap();
        assert_eq!(resp["result"]["isError"], true);
        let msg = resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(msg.contains("Access denied"));
    }

    #[test]
    fn loads_csv_runs_viz_and_creates_project() {
        let tmp = TempDirGuard::new("flow");
        let csv_path = tmp.0.join("sales.csv");
        fs::write(&csv_path, "region,sales\nNorth,100\nSouth,50\nNorth,25\n").unwrap();

        let mut srv = McpServer::new(vec![tmp.0.clone()]).unwrap();
        let load_req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "load_dataset",
                "arguments": { "path": csv_path.to_string_lossy() }
            }
        });
        let load_resp = srv.handle_line(&load_req.to_string()).unwrap();
        assert_eq!(load_resp["result"]["isError"], false);
        let ds_id = load_resp["result"]["structuredContent"]["id"]
            .as_str()
            .unwrap()
            .to_string();

        let viz_req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "run_viz_query",
                "arguments": {
                    "spec": {
                        "dataset_id": ds_id,
                        "columns": [{ "field": "region", "role": "dimension" }],
                        "rows": [{ "field": "sales", "role": "measure", "agg": "sum" }],
                        "filters": [],
                        "marks": {},
                        "sort": [],
                        "chart_type": "auto"
                    }
                }
            }
        });
        let viz_resp = srv.handle_line(&viz_req.to_string()).unwrap();
        assert_eq!(viz_resp["result"]["isError"], false);
        assert_eq!(viz_resp["result"]["structuredContent"]["rows"].as_array().unwrap().len(), 2);

        let proj_path = tmp.0.join("ai_report.plotway");
        let proj_req = json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "create_project",
                "arguments": {
                    "output_path": proj_path.to_string_lossy(),
                    "name": "AI Sales Report",
                    "sheets": [{
                        "id": "sheet_1",
                        "name": "Sales by Region",
                        "spec": {
                            "version": 1,
                            "dataset_id": ds_id,
                            "columns": [{ "field": "region", "role": "dimension" }],
                            "rows": [{ "field": "sales", "role": "measure", "agg": "sum" }],
                            "filters": [],
                            "marks": {},
                            "sort": [],
                            "chart_type": "column"
                        }
                    }]
                }
            }
        });
        let proj_resp = srv.handle_line(&proj_req.to_string()).unwrap();
        assert_eq!(proj_resp["result"]["isError"], false);
        assert!(proj_path.exists());
        let saved: Value = serde_json::from_str(&fs::read_to_string(&proj_path).unwrap()).unwrap();
        assert_eq!(saved["version"], 1);
        assert_eq!(saved["name"], "AI Sales Report");
    }

    #[test]
    fn strips_windows_verbatim_prefix() {
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\C:\data\sales.csv")),
            r"C:\data\sales.csv"
        );
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\UNC\server\share\sales.csv")),
            r"\\server\share\sales.csv"
        );
        assert_eq!(
            strip_verbatim_prefix(Path::new("/tmp/sales.csv")),
            "/tmp/sales.csv"
        );
    }

    #[test]
    fn blocks_remote_db_without_flag() {
        let tmp = TempDirGuard::new("remotedb");
        let mut srv = McpServer::new(vec![tmp.0.clone()]).unwrap();
        for driver in ["postgres", "mysql"] {
            let req = json!({
                "jsonrpc": "2.0",
                "id": 10,
                "method": "tools/call",
                "params": {
                    "name": "query_db_readonly",
                    "arguments": {
                        "driver": driver,
                        "connection": "postgres://user:pass@localhost:5432/db",
                        "sql": "SELECT 1"
                    }
                }
            });
            let resp = srv.handle_line(&req.to_string()).unwrap();
            assert_eq!(resp["result"]["isError"], true);
            let msg = resp["result"]["content"][0]["text"].as_str().unwrap();
            assert!(msg.contains("--allow-remote-db"));
        }
    }

    #[test]
    fn create_project_preserves_csv_options() {
        let tmp = TempDirGuard::new("csvopts");
        let csv_path = tmp.0.join("semi.csv");
        fs::write(&csv_path, "region;sales\nNorth;10\n").unwrap();

        let mut srv = McpServer::new(vec![tmp.0.clone()]).unwrap();
        let load_req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "load_dataset",
                "arguments": {
                    "path": csv_path.to_string_lossy(),
                    "delimiter": ";",
                    "has_header": true,
                    "encoding": "utf-8"
                }
            }
        });
        let load_resp = srv.handle_line(&load_req.to_string()).unwrap();
        assert_eq!(load_resp["result"]["isError"], false);
        let ds_id = load_resp["result"]["structuredContent"]["id"]
            .as_str()
            .unwrap()
            .to_string();

        let proj_path = tmp.0.join("out.plotway");
        let proj_req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "create_project",
                "arguments": {
                    "output_path": proj_path.to_string_lossy(),
                    "name": "Semi Project",
                    "sheets": [{
                        "id": "s1",
                        "name": "Sheet 1",
                        "spec": {
                            "version": 1,
                            "dataset_id": ds_id,
                            "columns": [{ "field": "region", "role": "dimension" }],
                            "rows": [{ "field": "sales", "role": "measure", "agg": "sum" }],
                            "filters": [],
                            "marks": {},
                            "sort": [],
                            "chart_type": "auto"
                        }
                    }]
                }
            }
        });
        let proj_resp = srv.handle_line(&proj_req.to_string()).unwrap();
        assert_eq!(proj_resp["result"]["isError"], false);
        let saved: Value = serde_json::from_str(&fs::read_to_string(&proj_path).unwrap()).unwrap();
        assert_eq!(saved["datasets"][0]["csv_options"]["delimiter"], ";");
        assert_eq!(saved["datasets"][0]["csv_options"]["has_header"], true);
        assert_eq!(saved["datasets"][0]["csv_options"]["encoding"], "utf-8");
    }
}
