use chrono::Local;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const SERVER_TYPES: &[&str] = &["noderust", "nodelang", "nodejs", "vite", "custom"];

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy)]
pub struct ServerPreset {
    pub key: &'static str,
    pub label: &'static str,
    pub name: &'static str,
    pub host: &'static str,
    pub port: u16,
    pub start_command: &'static str,
}

pub const SERVER_PRESETS: &[ServerPreset] = &[
    ServerPreset {
        key: "noderust",
        label: "Node Rust",
        name: "Node Rust",
        host: "127.0.0.1",
        port: 7070,
        start_command: "",
    },
    ServerPreset {
        key: "nodelang",
        label: "NodeLang",
        name: "NodeLang",
        host: "127.0.0.1",
        port: 6969,
        start_command: "",
    },
    ServerPreset {
        key: "nodejs",
        label: "Node.js",
        name: "Node.js API",
        host: "127.0.0.1",
        port: 3000,
        start_command: "node server.js",
    },
    ServerPreset {
        key: "vite",
        label: "Vite.js",
        name: "Vite Frontend",
        host: "127.0.0.1",
        port: 5173,
        start_command: "npm run dev -- --port 5173",
    },
    ServerPreset {
        key: "custom",
        label: "Custom",
        name: "Custom HTTP",
        host: "127.0.0.1",
        port: 8000,
        start_command: "python -m http.server 8000",
    },
];

pub fn preset_by_key(key: &str) -> &'static ServerPreset {
    SERVER_PRESETS
        .iter()
        .find(|p| p.key == key)
        .unwrap_or(&SERVER_PRESETS[4])
}

pub fn normalize_server_type(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    if SERVER_TYPES.contains(&lower.as_str()) {
        lower
    } else {
        "custom".to_string()
    }
}

pub fn type_label_for(server_type: &str) -> &'static str {
    match server_type {
        "noderust" => "Node Rust",
        "nodelang" => "NodeLang",
        "nodejs" => "Node.js",
        "vite" => "Vite.js",
        _ => "Custom",
    }
}

fn default_host() -> String {
    "127.0.0.1".to_string()
}

fn default_port() -> u16 {
    7070
}

fn default_server_type() -> String {
    "noderust".to_string()
}

fn default_name() -> String {
    "Node Rust".to_string()
}

fn default_version() -> u32 {
    2
}

fn default_state() -> String {
    "stopped".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServerConfig {
    #[serde(default = "generate_id")]
    pub id: String,
    #[serde(default = "default_name")]
    pub name: String,
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub workspace: String,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default = "default_server_type")]
    pub server_type: String,
    #[serde(default)]
    pub start_command: String,
    #[serde(default)]
    pub logo_path: String,
}

impl ServerConfig {
    pub fn default_noderust() -> Self {
        Self {
            id: "default".to_string(),
            name: "Node Rust".to_string(),
            host: "127.0.0.1".to_string(),
            port: 7070,
            workspace: default_workspace().to_string_lossy().to_string(),
            is_default: true,
            server_type: "noderust".to_string(),
            start_command: String::new(),
            logo_path: String::new(),
        }
    }

    pub fn display_address(&self) -> String {
        if self.port == 0 {
            return String::new();
        }
        let host_disp = if self.host == "127.0.0.1" || self.host == "::1" {
            "localhost"
        } else {
            self.host.as_str()
        };
        format!("{}:{}", host_disp, self.port)
    }

    pub fn display_port(&self) -> String {
        if self.port == 0 {
            String::new()
        } else {
            self.port.to_string()
        }
    }

    pub fn url(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }

    pub fn type_label(&self) -> &'static str {
        type_label_for(&self.server_type)
    }

    pub fn monogram(&self) -> String {
        match self.server_type.as_str() {
            "noderust" => "NR".to_string(),
            "nodelang" => "ND".to_string(),
            "nodejs" => "JS".to_string(),
            "vite" => "VT".to_string(),
            _ => {
                let letters: String = self
                    .name
                    .to_ascii_uppercase()
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .take(2)
                    .collect();
                if letters.is_empty() {
                    "SV".to_string()
                } else {
                    letters
                }
            }
        }
    }

    pub fn is_builtin_noderust(&self) -> bool {
        self.server_type == "noderust" && self.start_command.trim().is_empty()
    }

    pub fn is_builtin_nodelang(&self) -> bool {
        self.server_type == "nodelang" && self.start_command.trim().is_empty()
    }

    pub fn is_builtin_managed(&self) -> bool {
        self.is_builtin_noderust() || self.is_builtin_nodelang()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServersFile {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub servers: Vec<ServerConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub state: String,
    pub managed: bool,
    pub last_error: String,
    pub version: String,
}

impl Default for ServerStatus {
    fn default() -> Self {
        Self {
            running: false,
            pid: None,
            state: default_state(),
            managed: false,
            last_error: String::new(),
            version: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Ok,
    Warn,
    Err,
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: LogLevel,
    pub message: String,
    pub source: String,
}

impl LogEntry {
    pub fn new(level: LogLevel, message: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            timestamp: format_timestamp(),
            level,
            message: message.into(),
            source: source.into(),
        }
    }
}

pub fn format_timestamp() -> String {
    let raw = Local::now().format("%I:%M:%S %p").to_string();
    raw.strip_prefix('0').unwrap_or(&raw).to_string()
}

pub fn generate_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mixed = nanos ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    format!("{:08x}", (mixed ^ (mixed >> 32)) as u32)
}

pub fn home_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(profile);
        }
        if let (Some(drive), Some(path)) = (std::env::var_os("HOMEDRIVE"), std::env::var_os("HOMEPATH")) {
            let mut p = PathBuf::from(drive);
            p.push(path);
            return p;
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home);
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn default_config_path() -> PathBuf {
    home_dir().join(".noderust").join("servers.json")
}

pub fn expand_user_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    if trimmed == "~" {
        return home_dir();
    }
    if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
        return home_dir().join(rest);
    }
    PathBuf::from(trimmed)
}

pub fn canonicalize_clean(path: &Path) -> String {
    match std::fs::canonicalize(path) {
        Ok(p) => {
            let s = p.to_string_lossy().to_string();
            #[cfg(windows)]
            if let Some(stripped) = s.strip_prefix(r"\\?\") {
                return stripped.to_string();
            }
            s
        }
        Err(_) => path.to_string_lossy().to_string(),
    }
}

pub fn detect_noderust_root() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd);
    }
    for start in candidates {
        let mut cur: Option<&Path> = Some(start.as_path());
        for _ in 0..8 {
            if let Some(dir) = cur {
                if dir.join("crates").join("node-rust-cli").is_dir() {
                    return Some(dir.to_path_buf());
                }
                cur = dir.parent();
            } else {
                break;
            }
        }
    }
    None
}

pub fn detect_nodelang_root() -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("NODELANG_PATH") {
        let p = PathBuf::from(env_dir);
        if p.join("nodelang").join("__init__.py").is_file() {
            return Some(p);
        }
    }
    let mut candidates = Vec::new();
    if let Some(root) = detect_noderust_root() {
        candidates.push(root);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd);
    }
    for start in candidates {
        let mut cur: Option<&Path> = Some(start.as_path());
        for _ in 0..8 {
            if let Some(dir) = cur {
                if dir.join("nodelang").join("__init__.py").is_file() {
                    return Some(dir.to_path_buf());
                }
                let sib = dir.join("node-lang");
                if sib.join("nodelang").join("__init__.py").is_file() {
                    return Some(sib);
                }
                cur = dir.parent();
            } else {
                break;
            }
        }
    }
    None
}

pub fn default_workspace() -> PathBuf {
    if let Some(root) = detect_noderust_root() {
        return root;
    }
    std::env::current_dir().unwrap_or_else(|_| home_dir())
}

#[derive(Debug, Clone)]
pub struct ValidatedServerInput {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub workspace: String,
    pub server_type: String,
    pub start_command: String,
    pub logo_path: String,
}

#[allow(clippy::too_many_arguments)]
pub fn validate_server_fields(
    name: &str,
    host: &str,
    port: u16,
    workspace: &str,
    server_type: &str,
    start_command: &str,
    logo_path: &str,
    existing: &[ServerConfig],
    exclude_id: Option<&str>,
) -> Result<ValidatedServerInput, String> {
    let clean_name = name.trim().to_string();
    let clean_host = {
        let h = host.trim();
        if h.is_empty() {
            "127.0.0.1".to_string()
        } else {
            h.to_string()
        }
    };
    let clean_type = normalize_server_type(server_type);
    let clean_cmd = start_command.trim().to_string();
    let clean_ws_raw = {
        let w = workspace.trim();
        if w.is_empty() {
            default_workspace().to_string_lossy().to_string()
        } else {
            w.to_string()
        }
    };

    if clean_name.is_empty() {
        return Err("Server name cannot be empty.".to_string());
    }
    let builtin_ok = clean_type == "noderust" || clean_type == "nodelang";
    if !builtin_ok && clean_cmd.is_empty() {
        return Err("Start command is required for Node.js, Vite.js, and custom servers.".to_string());
    }

    let ws_path = expand_user_path(&clean_ws_raw);
    if !ws_path.is_dir() {
        return Err(format!("Workspace directory does not exist: {}", clean_ws_raw));
    }

    let clean_logo = {
        let l = logo_path.trim();
        if l.is_empty() {
            String::new()
        } else {
            let p = expand_user_path(l);
            if !p.is_file() {
                return Err(format!("Logo file does not exist: {}", l));
            }
            canonicalize_clean(&p)
        }
    };

    if port > 0 {
        for other in existing {
            if Some(other.id.as_str()) == exclude_id {
                continue;
            }
            if other.host == clean_host && other.port == port {
                if exclude_id.is_some() {
                    return Err(format!(
                        "Another server is already using {}:{}.",
                        clean_host, port
                    ));
                }
                return Err(format!(
                    "A server is already configured on {}:{}.",
                    clean_host, port
                ));
            }
        }
    }

    Ok(ValidatedServerInput {
        name: clean_name,
        host: clean_host,
        port,
        workspace: canonicalize_clean(&ws_path),
        server_type: clean_type,
        start_command: clean_cmd,
        logo_path: clean_logo,
    })
}

pub fn parse_port(raw: &str) -> Result<u16, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }
    let parsed: i64 = trimmed
        .parse()
        .map_err(|_| "Port must be an integer between 0 and 65535 (0 = no port).".to_string())?;
    if !(0..=65535).contains(&parsed) {
        return Err("Port must be an integer between 0 and 65535 (0 = no port).".to_string());
    }
    Ok(parsed as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_v2_roundtrip_and_noderust_defaults() {
        let json_str = r#"{
  "version": 2,
  "servers": [
    {
      "id": "default",
      "name": "Node Rust",
      "host": "127.0.0.1",
      "port": 7070,
      "workspace": "/tmp/ws",
      "is_default": true,
      "server_type": "noderust",
      "start_command": "",
      "logo_path": ""
    }
  ]
}"#;
        let parsed: ServersFile = serde_json::from_str(json_str).expect("valid v2 json");
        assert_eq!(parsed.version, 2);
        let cfg = &parsed.servers[0];
        assert!(cfg.is_builtin_noderust());
        assert!(cfg.is_builtin_managed());
        assert_eq!(cfg.monogram(), "NR");
        assert_eq!(cfg.display_address(), "localhost:7070");

        let back = serde_json::to_string_pretty(&parsed).expect("serialize");
        let reparsed: ServersFile = serde_json::from_str(&back).expect("reparse");
        assert_eq!(reparsed.servers, parsed.servers);
    }

    #[test]
    fn monograms_and_normalization() {
        let mut cfg = ServerConfig::default_noderust();
        assert_eq!(cfg.monogram(), "NR");
        cfg.server_type = "nodelang".to_string();
        assert_eq!(cfg.monogram(), "ND");
        assert!(cfg.is_builtin_nodelang());
        cfg.server_type = "vite".to_string();
        assert_eq!(cfg.monogram(), "VT");
        cfg.server_type = "nodejs".to_string();
        assert_eq!(cfg.monogram(), "JS");
        cfg.server_type = normalize_server_type("unknown");
        assert_eq!(cfg.server_type, "custom");
        cfg.name = "Demo Server".to_string();
        assert_eq!(cfg.monogram(), "DE");
    }

    #[test]
    fn validation_allows_builtin_blank_command_and_rejects_bad_inputs() {
        let ws = std::env::temp_dir().to_string_lossy().to_string();
        let existing = vec![ServerConfig::default_noderust()];

        assert!(validate_server_fields("NR2", "127.0.0.1", 7071, &ws, "noderust", "", "", &existing, None).is_ok());
        assert!(validate_server_fields("NL", "127.0.0.1", 6969, &ws, "nodelang", "", "", &existing, None).is_ok());
        assert!(validate_server_fields("Vite", "127.0.0.1", 5173, &ws, "vite", "", "", &existing, None).is_err());
        assert!(validate_server_fields("", "127.0.0.1", 7072, &ws, "noderust", "", "", &existing, None).is_err());
        assert!(validate_server_fields("Dup", "127.0.0.1", 7070, &ws, "custom", "echo hi", "", &existing, None).is_err());
        assert!(validate_server_fields("BadWs", "127.0.0.1", 7073, "/no_such_dir_12345", "noderust", "", "", &existing, None).is_err());
        assert!(validate_server_fields("BadLogo", "127.0.0.1", 7074, &ws, "noderust", "", "/no_such_logo.png", &existing, None).is_err());
        assert_eq!(parse_port("").unwrap(), 0);
        assert_eq!(parse_port("7070").unwrap(), 7070);
        assert!(parse_port("70000").is_err());
    }

    #[test]
    fn unique_generated_ids() {
        assert_ne!(generate_id(), generate_id());
    }
}
