use crate::config::{
    default_config_path, default_workspace, detect_nodelang_root, detect_noderust_root,
    generate_id, normalize_server_type, validate_server_fields, LogEntry, LogLevel, ServerConfig,
    ServerStatus, ServersFile,
};
use crate::net::{post_shutdown, probe_health, probe_tcp_port};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_LOGS: usize = 300;

struct ManagerState {
    config_path: PathBuf,
    servers: Vec<ServerConfig>,
    statuses: HashMap<String, ServerStatus>,
    procs: HashMap<String, Child>,
    logs: Vec<LogEntry>,
}

#[derive(Clone)]
pub struct ServerManager {
    inner: Arc<Mutex<ManagerState>>,
}

impl ServerManager {
    pub fn new(config_path: Option<PathBuf>) -> Self {
        let cfg_path = config_path.unwrap_or_else(default_config_path);
        let mgr = Self {
            inner: Arc::new(Mutex::new(ManagerState {
                config_path: cfg_path,
                servers: Vec::new(),
                statuses: HashMap::new(),
                procs: HashMap::new(),
                logs: Vec::new(),
            })),
        };
        mgr.load_configs();
        mgr.refresh_status(None);
        mgr
    }

    pub fn config_path(&self) -> PathBuf {
        self.inner.lock().unwrap().config_path.clone()
    }

    pub fn emit_log(
        &self,
        level: LogLevel,
        message: impl Into<String>,
        source: impl Into<String>,
    ) -> LogEntry {
        let entry = LogEntry::new(level, message, source);
        let mut st = self.inner.lock().unwrap();
        st.logs.push(entry.clone());
        if st.logs.len() > MAX_LOGS {
            let drain = st.logs.len() - MAX_LOGS;
            st.logs.drain(0..drain);
        }
        entry
    }

    pub fn logs_snapshot(&self) -> Vec<LogEntry> {
        self.inner.lock().unwrap().logs.clone()
    }

    pub fn clear_logs(&self) {
        self.inner.lock().unwrap().logs.clear();
    }

    pub fn seed_initial_logs(&self) {
        let (empty, count, cfg_path) = {
            let st = self.inner.lock().unwrap();
            (st.logs.is_empty(), st.servers.len(), st.config_path.clone())
        };
        if empty {
            self.emit_log(LogLevel::Info, "Control Panel Ready", "main");
            self.emit_log(
                LogLevel::Info,
                format!("Loaded {count} module(s) from {}", cfg_path.display()),
                "main",
            );
        }
    }

    pub fn load_configs(&self) {
        let cfg_path = self.config_path();
        let mut loaded: Vec<ServerConfig> = Vec::new();
        let mut read_err: Option<String> = None;

        if cfg_path.is_file() {
            match std::fs::read_to_string(&cfg_path) {
                Ok(text) => match serde_json::from_str::<ServersFile>(&text) {
                    Ok(file) => {
                        for mut s in file.servers {
                            s.server_type = normalize_server_type(&s.server_type);
                            if s.name.trim().is_empty() {
                                s.name = "Node Rust".to_string();
                            }
                            if s.host.trim().is_empty() {
                                s.host = "127.0.0.1".to_string();
                            }
                            if s.workspace.trim().is_empty() {
                                s.workspace = default_workspace().to_string_lossy().to_string();
                            }
                            loaded.push(s);
                        }
                    }
                    Err(e) => read_err = Some(e.to_string()),
                },
                Err(e) => read_err = Some(e.to_string()),
            }
        }

        if let Some(err) = read_err {
            let name = cfg_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "servers.json".to_string());
            self.emit_log(LogLevel::Warn, format!("Failed to read {name}: {err}"), "main");
        }

        let need_save = loaded.is_empty();
        if need_save {
            loaded.push(ServerConfig::default_noderust());
            if let Some(nl_root) = detect_nodelang_root() {
                loaded.push(ServerConfig {
                    id: "nodelang".to_string(),
                    name: "NodeLang Studio".to_string(),
                    host: "127.0.0.1".to_string(),
                    port: 6969,
                    workspace: nl_root.to_string_lossy().to_string(),
                    is_default: false,
                    server_type: "nodelang".to_string(),
                    start_command: String::new(),
                    logo_path: String::new(),
                });
            }
        }

        {
            let mut st = self.inner.lock().unwrap();
            st.servers = loaded;
            let ids: Vec<String> = st.servers.iter().map(|s| s.id.clone()).collect();
            for id in ids {
                st.statuses.entry(id).or_default();
            }
        }

        if need_save {
            let _ = self.save_configs();
        }
    }

    pub fn save_configs(&self) -> Result<(), String> {
        let (path, payload) = {
            let st = self.inner.lock().unwrap();
            let file = ServersFile {
                version: 2,
                servers: st.servers.clone(),
            };
            let json = serde_json::to_string_pretty(&file)
                .map_err(|e| format!("Failed to serialize servers config: {e}"))?;
            (st.config_path.clone(), format!("{json}\n"))
        };

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create config dir: {e}"))?;
            }
        }
        std::fs::write(&path, payload)
            .map_err(|e| format!("Failed to write {}: {e}", path.display()))
    }

    pub fn servers_snapshot(&self) -> Vec<ServerConfig> {
        self.inner.lock().unwrap().servers.clone()
    }

    pub fn statuses_snapshot(&self) -> HashMap<String, ServerStatus> {
        self.inner.lock().unwrap().statuses.clone()
    }

    pub fn get_server(&self, server_id: &str) -> Option<ServerConfig> {
        self.inner
            .lock()
            .unwrap()
            .servers
            .iter()
            .find(|s| s.id == server_id)
            .cloned()
    }

    pub fn next_available_port(&self, start: u16) -> u16 {
        let st = self.inner.lock().unwrap();
        let used: Vec<u16> = st.servers.iter().filter(|s| s.port > 0).map(|s| s.port).collect();
        let mut p = start;
        while used.contains(&p) && p < u16::MAX {
            p += 1;
        }
        p
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_server(
        &self,
        name: &str,
        host: &str,
        port: u16,
        workspace: &str,
        server_type: &str,
        start_command: &str,
        logo_path: &str,
    ) -> Result<ServerConfig, String> {
        let cfg = {
            let mut st = self.inner.lock().unwrap();
            let valid = validate_server_fields(
                name,
                host,
                port,
                workspace,
                server_type,
                start_command,
                logo_path,
                &st.servers,
                None,
            )?;
            let cfg = ServerConfig {
                id: generate_id(),
                name: valid.name,
                host: valid.host,
                port: valid.port,
                workspace: valid.workspace,
                is_default: false,
                server_type: valid.server_type,
                start_command: valid.start_command,
                logo_path: valid.logo_path,
            };
            st.servers.push(cfg.clone());
            st.statuses.insert(cfg.id.clone(), ServerStatus::default());
            cfg
        };
        self.save_configs()?;
        let addr = cfg.display_address();
        let label = if addr.is_empty() { "no port" } else { addr.as_str() };
        self.emit_log(LogLevel::Info, format!("Registered module ({label})"), &cfg.name);
        Ok(cfg)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_server(
        &self,
        server_id: &str,
        name: &str,
        host: &str,
        port: u16,
        workspace: &str,
        server_type: &str,
        start_command: &str,
        logo_path: &str,
    ) -> Result<ServerConfig, String> {
        let updated = {
            let mut st = self.inner.lock().unwrap();
            let idx = st
                .servers
                .iter()
                .position(|s| s.id == server_id)
                .ok_or_else(|| format!("Server not found: {server_id}"))?;
            let valid = validate_server_fields(
                name,
                host,
                port,
                workspace,
                server_type,
                start_command,
                logo_path,
                &st.servers,
                Some(server_id),
            )?;
            let cfg = &mut st.servers[idx];
            cfg.name = valid.name;
            cfg.host = valid.host;
            cfg.port = valid.port;
            cfg.workspace = valid.workspace;
            cfg.server_type = valid.server_type;
            cfg.start_command = valid.start_command;
            cfg.logo_path = valid.logo_path;
            cfg.clone()
        };
        self.save_configs()?;
        let addr = updated.display_address();
        let label = if addr.is_empty() { "no port" } else { addr.as_str() };
        self.emit_log(LogLevel::Info, format!("Configuration updated ({label})"), &updated.name);
        Ok(updated)
    }

    pub fn remove_server(&self, server_id: &str) -> bool {
        let Some(cfg) = self.get_server(server_id) else {
            return false;
        };
        let should_stop = {
            let st = self.inner.lock().unwrap();
            let running = st.statuses.get(server_id).map(|s| s.running).unwrap_or(false);
            running || st.procs.contains_key(server_id)
        };
        if should_stop {
            let _ = self.stop_server(server_id, Duration::from_secs(4));
        }
        {
            let mut st = self.inner.lock().unwrap();
            st.servers.retain(|s| s.id != server_id);
            st.statuses.remove(server_id);
            st.procs.remove(server_id);
        }
        let _ = self.save_configs();
        self.emit_log(LogLevel::Info, "Module removed", &cfg.name);
        true
    }

    fn cleanup_exited_locked(st: &mut ManagerState, server_id: &str) -> Option<u32> {
        let mut exited = false;
        let mut pid = None;
        if let Some(child) = st.procs.get_mut(server_id) {
            match child.try_wait() {
                Ok(Some(_)) => exited = true,
                Ok(None) => pid = Some(child.id()),
                Err(_) => exited = true,
            }
        }
        if exited {
            st.procs.remove(server_id);
            return None;
        }
        pid
    }

    pub fn refresh_status(&self, server_id: Option<&str>) -> HashMap<String, ServerStatus> {
        let targets: Vec<ServerConfig> = self
            .servers_snapshot()
            .into_iter()
            .filter(|c| server_id.map(|id| id == c.id).unwrap_or(true))
            .collect();

        for cfg in targets {
            if cfg.is_builtin_managed() {
                let health = probe_health(&cfg.host, cfg.port, Duration::from_millis(450));
                let mut st = self.inner.lock().unwrap();
                let proc_pid = Self::cleanup_exited_locked(&mut st, &cfg.id);
                let cur = st.statuses.entry(cfg.id.clone()).or_default();
                if let Some(h) = health {
                    cur.running = true;
                    cur.pid = h.pid.or(proc_pid);
                    cur.state = "running".to_string();
                    cur.managed = proc_pid.is_some();
                    cur.version = h.version;
                    cur.last_error.clear();
                } else if cur.state != "starting" && cur.state != "restarting" {
                    cur.running = false;
                    cur.pid = None;
                    cur.state = "stopped".to_string();
                    cur.managed = false;
                }
            } else {
                let port_open =
                    cfg.port > 0 && probe_tcp_port(&cfg.host, cfg.port, Duration::from_millis(250));
                let mut st = self.inner.lock().unwrap();
                let proc_pid = Self::cleanup_exited_locked(&mut st, &cfg.id);
                let cur = st.statuses.entry(cfg.id.clone()).or_default();
                if proc_pid.is_some() || port_open {
                    cur.running = true;
                    cur.pid = proc_pid.or(cur.pid);
                    if cur.state != "starting" && cur.state != "restarting" && cur.state != "stopping" {
                        cur.state = "running".to_string();
                    }
                    cur.managed = proc_pid.is_some();
                    cur.last_error.clear();
                } else if cur.state != "starting" && cur.state != "restarting" {
                    cur.running = false;
                    cur.pid = None;
                    cur.state = "stopped".to_string();
                    cur.managed = false;
                }
            }
        }
        self.statuses_snapshot()
    }

    pub fn start_server(&self, server_id: &str, timeout: Duration) -> Result<String, String> {
        let cfg = self
            .get_server(server_id)
            .ok_or_else(|| format!("Server not found: {server_id}"))?;
        self.emit_log(LogLevel::Info, format!("Attempting to start {} app...", cfg.name), &cfg.name);
        if cfg.is_builtin_noderust() {
            let (prog, args, cwd) = resolve_noderust_studio_command(&cfg);
            self.start_health_managed(&cfg, prog, args, cwd, timeout)
        } else if cfg.is_builtin_nodelang() {
            let (prog, args, cwd) = resolve_nodelang_command(&cfg);
            self.start_health_managed(&cfg, prog, args, cwd, timeout)
        } else {
            self.start_custom_command(&cfg, timeout)
        }
    }

    fn start_health_managed(
        &self,
        cfg: &ServerConfig,
        program: String,
        args: Vec<String>,
        cwd: PathBuf,
        timeout: Duration,
    ) -> Result<String, String> {
        if let Some(health) = probe_health(&cfg.host, cfg.port, Duration::from_millis(400)) {
            let mut st = self.inner.lock().unwrap();
            let cur = st.statuses.entry(cfg.id.clone()).or_default();
            cur.running = true;
            cur.pid = health.pid.or(cur.pid);
            cur.state = "running".to_string();
            cur.version = health.version;
            drop(st);
            let msg = format!("Status change detected: running (port {})", cfg.port);
            self.emit_log(LogLevel::Ok, msg.clone(), &cfg.name);
            return Ok(msg);
        }

        {
            let mut st = self.inner.lock().unwrap();
            let cur = st.statuses.entry(cfg.id.clone()).or_default();
            cur.state = "starting".to_string();
            cur.last_error.clear();
        }

        let mut cmd = Command::new(&program);
        cmd.args(&args)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        configure_background_spawn(&mut cmd);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let mut st = self.inner.lock().unwrap();
                let cur = st.statuses.entry(cfg.id.clone()).or_default();
                cur.running = false;
                cur.state = "error".to_string();
                cur.last_error = e.to_string();
                drop(st);
                let msg = format!("Error: failed to start ({e})");
                self.emit_log(LogLevel::Err, msg.clone(), &cfg.name);
                return Err(msg);
            }
        };

        let child_pid = child.id();
        let stderr_pipe = child.stderr.take();
        self.inner.lock().unwrap().procs.insert(cfg.id.clone(), child);

        let stderr_buf = Arc::new(Mutex::new(String::new()));
        if let Some(err_stream) = stderr_pipe {
            let buf_clone = Arc::clone(&stderr_buf);
            thread::spawn(move || {
                for line in BufReader::new(err_stream).lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        let mut b = buf_clone.lock().unwrap();
                        if !b.is_empty() {
                            b.push(' ');
                        }
                        b.push_str(trimmed);
                    }
                }
            });
        }

        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            let exit_code = {
                let mut st = self.inner.lock().unwrap();
                if let Some(c) = st.procs.get_mut(&cfg.id) {
                    match c.try_wait() {
                        Ok(Some(status)) => {
                            st.procs.remove(&cfg.id);
                            Some(status.code())
                        }
                        _ => None,
                    }
                } else {
                    Some(None)
                }
            };
            if let Some(code) = exit_code {
                thread::sleep(Duration::from_millis(40));
                let err_text = stderr_buf.lock().unwrap().trim().to_string();
                let detail = if !err_text.is_empty() {
                    err_text
                } else {
                    format!("Exited with code {}", code.unwrap_or(-1))
                };
                let mut st = self.inner.lock().unwrap();
                let cur = st.statuses.entry(cfg.id.clone()).or_default();
                cur.running = false;
                cur.pid = None;
                cur.state = "error".to_string();
                cur.last_error = detail.clone();
                drop(st);
                let msg = format!("Error: {detail}");
                self.emit_log(LogLevel::Err, msg.clone(), &cfg.name);
                return Err(msg);
            }

            if let Some(health) = probe_health(&cfg.host, cfg.port, Duration::from_millis(350)) {
                let pid = health.pid.unwrap_or(child_pid);
                let mut st = self.inner.lock().unwrap();
                let cur = st.statuses.entry(cfg.id.clone()).or_default();
                cur.running = true;
                cur.pid = Some(pid);
                cur.state = "running".to_string();
                cur.managed = true;
                cur.version = health.version;
                cur.last_error.clear();
                drop(st);
                let msg = format!("Status change detected: running (PID {pid}, port {})", cfg.port);
                self.emit_log(LogLevel::Ok, msg.clone(), &cfg.name);
                return Ok(msg);
            }
            thread::sleep(Duration::from_millis(150));
        }

        {
            let mut st = self.inner.lock().unwrap();
            let cur = st.statuses.entry(cfg.id.clone()).or_default();
            cur.running = false;
            cur.state = "error".to_string();
            cur.last_error = format!("Timed out waiting for {}", cfg.url());
        }
        let _ = self.stop_server(&cfg.id, Duration::from_millis(1500));
        let msg = format!("Error: start timed out on {}", cfg.url());
        self.emit_log(LogLevel::Err, msg.clone(), &cfg.name);
        Err(msg)
    }

    fn start_custom_command(&self, cfg: &ServerConfig, timeout: Duration) -> Result<String, String> {
        {
            let mut st = self.inner.lock().unwrap();
            if let Some(pid) = Self::cleanup_exited_locked(&mut st, &cfg.id) {
                drop(st);
                let msg = format!("Status change detected: running (PID {pid})");
                self.emit_log(LogLevel::Ok, msg.clone(), &cfg.name);
                return Ok(msg);
            }
            let cur = st.statuses.entry(cfg.id.clone()).or_default();
            cur.state = "starting".to_string();
            cur.last_error.clear();
        }

        let mut cmd = build_shell_command(&cfg.start_command);
        cmd.current_dir(&cfg.workspace)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        configure_background_spawn(&mut cmd);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let mut st = self.inner.lock().unwrap();
                let cur = st.statuses.entry(cfg.id.clone()).or_default();
                cur.running = false;
                cur.state = "error".to_string();
                cur.last_error = e.to_string();
                drop(st);
                let msg = format!("Error: failed to start ({e})");
                self.emit_log(LogLevel::Err, msg.clone(), &cfg.name);
                return Err(msg);
            }
        };

        let child_pid = child.id();
        if let Some(out) = child.stdout.take() {
            let mgr = self.clone();
            let src = cfg.name.clone();
            thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        mgr.emit_log(LogLevel::Info, truncate_chars(trimmed, 240), &src);
                    }
                }
            });
        }
        if let Some(err) = child.stderr.take() {
            let mgr = self.clone();
            let src = cfg.name.clone();
            thread::spawn(move || {
                for line in BufReader::new(err).lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        mgr.emit_log(LogLevel::Info, truncate_chars(trimmed, 240), &src);
                    }
                }
            });
        }

        self.inner.lock().unwrap().procs.insert(cfg.id.clone(), child);

        let started_at = Instant::now();
        let deadline = started_at + timeout;
        while Instant::now() < deadline {
            let exit_code = {
                let mut st = self.inner.lock().unwrap();
                if let Some(c) = st.procs.get_mut(&cfg.id) {
                    match c.try_wait() {
                        Ok(Some(status)) => {
                            st.procs.remove(&cfg.id);
                            Some(status.code())
                        }
                        _ => None,
                    }
                } else {
                    Some(None)
                }
            };
            if let Some(code) = exit_code {
                let mut st = self.inner.lock().unwrap();
                let cur = st.statuses.entry(cfg.id.clone()).or_default();
                cur.running = false;
                cur.pid = None;
                cur.state = "error".to_string();
                cur.last_error = format!("Command exited with code {}", code.unwrap_or(-1));
                drop(st);
                let msg = format!("Error: command exited immediately (code {})", code.unwrap_or(-1));
                self.emit_log(LogLevel::Err, msg.clone(), &cfg.name);
                return Err(msg);
            }

            if cfg.port > 0 && probe_tcp_port(&cfg.host, cfg.port, Duration::from_millis(250)) {
                let mut st = self.inner.lock().unwrap();
                let cur = st.statuses.entry(cfg.id.clone()).or_default();
                cur.running = true;
                cur.pid = Some(child_pid);
                cur.state = "running".to_string();
                cur.managed = true;
                cur.last_error.clear();
                drop(st);
                let msg = format!("Status change detected: running (PID {child_pid}, port {})", cfg.port);
                self.emit_log(LogLevel::Ok, msg.clone(), &cfg.name);
                return Ok(msg);
            }

            if cfg.port == 0 && started_at.elapsed() >= Duration::from_millis(1200) {
                break;
            }
            thread::sleep(Duration::from_millis(150));
        }

        let still_alive = {
            let mut st = self.inner.lock().unwrap();
            Self::cleanup_exited_locked(&mut st, &cfg.id).is_some()
        };
        if still_alive {
            let mut st = self.inner.lock().unwrap();
            let cur = st.statuses.entry(cfg.id.clone()).or_default();
            cur.running = true;
            cur.pid = Some(child_pid);
            cur.state = "running".to_string();
            cur.managed = true;
            cur.last_error.clear();
            drop(st);
            let msg = format!("Status change detected: running (PID {child_pid})");
            self.emit_log(LogLevel::Ok, msg.clone(), &cfg.name);
            return Ok(msg);
        }

        Err(format!("{} failed to start", cfg.name))
    }

    pub fn stop_server(&self, server_id: &str, timeout: Duration) -> Result<String, String> {
        let cfg = self
            .get_server(server_id)
            .ok_or_else(|| format!("Server not found: {server_id}"))?;

        {
            let mut st = self.inner.lock().unwrap();
            let has_proc = Self::cleanup_exited_locked(&mut st, &cfg.id).is_some();
            let cur = st.statuses.entry(cfg.id.clone()).or_default();
            if cur.running || has_proc {
                cur.state = "stopping".to_string();
            }
        }

        if cfg.is_builtin_managed() {
            let _ = post_shutdown(&cfg.host, cfg.port, Duration::from_millis(1500));
            let deadline = Instant::now() + timeout.min(Duration::from_millis(2500));
            while Instant::now() < deadline {
                let proc_alive = {
                    let mut st = self.inner.lock().unwrap();
                    Self::cleanup_exited_locked(&mut st, &cfg.id).is_some()
                };
                if !proc_alive && probe_health(&cfg.host, cfg.port, Duration::from_millis(250)).is_none() {
                    break;
                }
                thread::sleep(Duration::from_millis(120));
            }
        }

        let child_opt = self.inner.lock().unwrap().procs.remove(&cfg.id);
        if let Some(mut child) = child_opt {
            kill_process_tree(&mut child);
        }

        {
            let mut st = self.inner.lock().unwrap();
            let cur = st.statuses.entry(cfg.id.clone()).or_default();
            cur.running = false;
            cur.pid = None;
            cur.state = "stopped".to_string();
            cur.managed = false;
        }

        let msg = "Status change detected: stopped".to_string();
        self.emit_log(LogLevel::Info, msg.clone(), &cfg.name);
        Ok(msg)
    }

    pub fn restart_server(&self, server_id: &str, timeout: Duration) -> Result<String, String> {
        let cfg = self
            .get_server(server_id)
            .ok_or_else(|| format!("Server not found: {server_id}"))?;
        self.inner
            .lock()
            .unwrap()
            .statuses
            .entry(cfg.id.clone())
            .or_default()
            .state = "restarting".to_string();
        self.emit_log(LogLevel::Info, format!("Restarting {}...", cfg.name), &cfg.name);
        let _ = self.stop_server(server_id, Duration::from_secs(4));
        thread::sleep(Duration::from_millis(200));
        self.start_server(server_id, timeout)
    }

    pub fn start_all(&self) {
        let ids: Vec<String> = self.servers_snapshot().into_iter().map(|c| c.id).collect();
        let statuses = self.statuses_snapshot();
        for sid in ids {
            if !statuses.get(&sid).map(|s| s.running).unwrap_or(false) {
                let _ = self.start_server(&sid, Duration::from_secs(8));
            }
        }
    }

    pub fn stop_all(&self) {
        let ids: Vec<String> = self.servers_snapshot().into_iter().map(|c| c.id).collect();
        for sid in ids {
            let need_stop = {
                let mut st = self.inner.lock().unwrap();
                let running = st.statuses.get(&sid).map(|s| s.running).unwrap_or(false);
                let has_proc = Self::cleanup_exited_locked(&mut st, &sid).is_some();
                running || has_proc
            };
            if need_stop {
                let _ = self.stop_server(&sid, Duration::from_secs(4));
            }
        }
    }

    pub fn managed_running_count(&self) -> usize {
        let mut st = self.inner.lock().unwrap();
        let ids: Vec<String> = st.procs.keys().cloned().collect();
        let mut count = 0;
        for sid in ids {
            if Self::cleanup_exited_locked(&mut st, &sid).is_some() {
                count += 1;
            }
        }
        count
    }

    pub fn open_admin(&self, server_id: &str) -> Result<String, String> {
        let cfg = self
            .get_server(server_id)
            .ok_or_else(|| format!("Server not found: {server_id}"))?;
        if cfg.port == 0 {
            return Err(format!("{} has no port configured.", cfg.name));
        }
        let url = cfg.url();
        open_url(&url)?;
        self.emit_log(LogLevel::Info, format!("Opened {url}"), &cfg.name);
        Ok(url)
    }

    pub fn open_explorer(&self, workspace: Option<&str>) -> PathBuf {
        let target = resolve_existing_dir(workspace);
        #[cfg(windows)]
        {
            let _ = Command::new("explorer").arg(&target).spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("open").arg(&target).spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let _ = Command::new("xdg-open").arg(&target).spawn();
        }
        self.emit_log(LogLevel::Info, format!("Opened Explorer: {}", target.display()), "main");
        target
    }

    pub fn open_shell(&self, workspace: Option<&str>) -> PathBuf {
        let target = resolve_existing_dir(workspace);
        #[cfg(windows)]
        {
            let mut cmd = Command::new("cmd");
            cmd.args(["/K", &format!("cd /d \"{}\"", target.display())]);
            let _ = cmd.spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("open").arg("-a").arg("Terminal").arg(&target).spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let spawned = Command::new("x-terminal-emulator")
                .arg("--working-directory")
                .arg(&target)
                .spawn();
            if spawned.is_err() {
                let _ = Command::new("gnome-terminal")
                    .arg("--working-directory")
                    .arg(&target)
                    .spawn();
            }
        }
        self.emit_log(LogLevel::Info, format!("Opened Shell: {}", target.display()), "main");
        target
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        s.chars().take(max_chars).collect()
    }
}

fn resolve_existing_dir(workspace: Option<&str>) -> PathBuf {
    if let Some(ws) = workspace {
        let p = Path::new(ws);
        if p.is_dir() {
            return p.to_path_buf();
        }
    }
    let fallback = default_workspace();
    if fallback.is_dir() {
        fallback
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }
}

fn open_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", url]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to open browser: {e}"))
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to open browser: {e}"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to open browser: {e}"))
    }
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(unix)]
use std::os::unix::process::CommandExt;

fn configure_background_spawn(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        cmd.process_group(0);
    }
}

fn build_shell_command(command: &str) -> Command {
    #[cfg(windows)]
    {
        let mut c = Command::new("cmd");
        c.raw_arg("/S /C").raw_arg(format!("\"{command}\""));
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = Command::new("sh");
        c.args(["-c", command]);
        c
    }
}

pub fn find_python_executable() -> Option<String> {
    let candidates = if cfg!(windows) {
        &["python", "python3"][..]
    } else {
        &["python3", "python"][..]
    };
    for bin in candidates {
        let mut cmd = Command::new(bin);
        cmd.arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        if cmd.status().map(|s| s.success()).unwrap_or(false) {
            return Some((*bin).to_string());
        }
    }
    None
}

fn resolve_noderust_studio_command(cfg: &ServerConfig) -> (String, Vec<String>, PathBuf) {
    let bin_name = if cfg!(windows) {
        "node-rust.exe"
    } else {
        "node-rust"
    };
    let cwd = PathBuf::from(&cfg.workspace);
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(bin_name));
            candidates.push(dir.join("release").join(bin_name));
            candidates.push(dir.join("debug").join(bin_name));
        }
    }
    if let Some(root) = detect_noderust_root() {
        candidates.push(root.join("target").join("release").join(bin_name));
        candidates.push(root.join("target").join("debug").join(bin_name));
    }
    if let Some(bin) = candidates.into_iter().find(|p| p.is_file()) {
        return (
            bin.to_string_lossy().to_string(),
            vec![
                "studio".to_string(),
                "--host".to_string(),
                cfg.host.clone(),
                "--port".to_string(),
                cfg.port.to_string(),
                "--dir".to_string(),
                cfg.workspace.clone(),
            ],
            cwd,
        );
    }
    let cargo_cwd = detect_noderust_root().unwrap_or(cwd);
    (
        "cargo".to_string(),
        vec![
            "run".to_string(),
            "--bin".to_string(),
            "node-rust".to_string(),
            "--".to_string(),
            "studio".to_string(),
            "--host".to_string(),
            cfg.host.clone(),
            "--port".to_string(),
            cfg.port.to_string(),
            "--dir".to_string(),
            cfg.workspace.clone(),
        ],
        cargo_cwd,
    )
}

fn resolve_nodelang_command(cfg: &ServerConfig) -> (String, Vec<String>, PathBuf) {
    let port_s = cfg.port.to_string();
    let cwd = detect_nodelang_root().unwrap_or_else(|| PathBuf::from(&cfg.workspace));
    if let Some(py) = find_python_executable() {
        return (
            py,
            vec![
                "-m".to_string(),
                "nodelang".to_string(),
                "server".to_string(),
                "start".to_string(),
                "--host".to_string(),
                cfg.host.clone(),
                "--port".to_string(),
                port_s,
                "--dir".to_string(),
                cfg.workspace.clone(),
                "--no-open".to_string(),
            ],
            cwd,
        );
    }
    (
        "nodelang".to_string(),
        vec![
            "server".to_string(),
            "start".to_string(),
            "--host".to_string(),
            cfg.host.clone(),
            "--port".to_string(),
            port_s,
            "--dir".to_string(),
            cfg.workspace.clone(),
            "--no-open".to_string(),
        ],
        cwd,
    )
}

fn kill_process_tree(child: &mut Child) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }
    let pid = child.id();
    #[cfg(windows)]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/F", "/T", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.status();
        let _ = child.kill();
    }
    #[cfg(unix)]
    {
        unsafe {
            libc::kill(-(pid as i32), libc::SIGTERM);
        }
        let deadline = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < deadline {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        unsafe {
            libc::kill(-(pid as i32), libc::SIGKILL);
        }
        let _ = child.kill();
    }
    let deadline = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < deadline {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    struct CleanupGuard(ServerManager);
    impl Drop for CleanupGuard {
        fn drop(&mut self) {
            self.0.stop_all();
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("noderust_src_test_{tag}_{}", generate_id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn free_port() -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral");
        l.local_addr().unwrap().port()
    }

    fn wait_port(port: u16, want_open: bool, within: Duration) -> bool {
        let deadline = Instant::now() + within;
        loop {
            let open = probe_tcp_port("127.0.0.1", port, Duration::from_millis(300));
            if open == want_open {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }

    #[test]
    fn manager_persistence_and_crud() {
        let tmp = temp_dir("crud");
        let cfg_path = tmp.join("servers.json");
        let ws_dir = tmp.join("ws");
        std::fs::create_dir_all(&ws_dir).unwrap();
        let ws_str = ws_dir.to_string_lossy().to_string();

        let mgr = ServerManager::new(Some(cfg_path.clone()));
        assert!(!mgr.servers_snapshot().is_empty());
        assert_eq!(mgr.servers_snapshot()[0].server_type, "noderust");
        assert_eq!(mgr.servers_snapshot()[0].port, 7070);

        let added = mgr
            .add_server(
                "Vite App",
                "127.0.0.1",
                5173,
                &ws_str,
                "vite",
                "npm run dev -- --port 5173",
                "",
            )
            .expect("add vite");
        assert_eq!(added.monogram(), "VT");

        let updated = mgr
            .update_server(&added.id, "Node API", "127.0.0.1", 3001, &ws_str, "nodejs", "node api.js", "")
            .expect("update");
        assert_eq!(updated.name, "Node API");
        assert_eq!(updated.port, 3001);

        let mgr2 = ServerManager::new(Some(cfg_path.clone()));
        assert!(mgr2.get_server(&added.id).is_some());
        assert!(mgr2.remove_server(&added.id));
        assert!(ServerManager::new(Some(cfg_path)).get_server(&added.id).is_none());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn custom_command_server_lifecycle() {
        let Some(python) = find_python_executable() else {
            return;
        };
        let _port_lock = crate::TEST_PORT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = temp_dir("lifecycle");
        let cfg_path = tmp.join("servers.json");
        let ws_dir = tmp.join("ws");
        std::fs::create_dir_all(&ws_dir).unwrap();
        let port = free_port();
        std::fs::write(
            ws_dir.join("srv.py"),
            "import socket, sys\ns = socket.socket()\ns.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)\ns.bind((\"127.0.0.1\", int(sys.argv[1])))\ns.listen(16)\nwhile True:\n    c, _ = s.accept()\n    c.close()\n",
        )
        .unwrap();
        let cmd = format!("{python} srv.py {port}");

        let mgr = ServerManager::new(Some(cfg_path));
        let _guard = CleanupGuard(mgr.clone());
        let srv = mgr
            .add_server("Custom TCP", "127.0.0.1", port, &ws_dir.to_string_lossy(), "custom", &cmd, "")
            .expect("add custom");

        let dump = |m: &ServerManager| {
            m.logs_snapshot()
                .iter()
                .map(|e| format!("[{}] {}", e.source, e.message))
                .collect::<Vec<_>>()
                .join(" | ")
        };

        let start_msg = mgr
            .start_server(&srv.id, Duration::from_secs(10))
            .unwrap_or_else(|e| panic!("start failed: {e} logs: {}", dump(&mgr)));
        assert!(start_msg.contains("running"));
        assert!(wait_port(port, true, Duration::from_secs(5)));
        let pid1 = mgr.statuses_snapshot()[&srv.id].pid.expect("pid1");

        let restart_msg = mgr
            .restart_server(&srv.id, Duration::from_secs(10))
            .unwrap_or_else(|e| panic!("restart failed: {e} logs: {}", dump(&mgr)));
        assert!(restart_msg.contains("running"));
        assert!(wait_port(port, true, Duration::from_secs(5)));
        let pid2 = mgr.statuses_snapshot()[&srv.id].pid.expect("pid2");
        assert_ne!(pid1, pid2);

        mgr.stop_server(&srv.id, Duration::from_secs(5)).expect("stop ok");
        assert!(wait_port(port, false, Duration::from_secs(5)));
        assert!(!mgr.statuses_snapshot()[&srv.id].running);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
