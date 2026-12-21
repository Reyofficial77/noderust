mod studio;

use node_script::{run_file, run_file_imports};
use nodest_format::{
    convert_asset, detect_nodelang_dir, export_document, find_python_bin, NodestDocument,
};
use std::path::{Path, PathBuf};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const WRAPPER_MARKER_START: &str = "# >>> nodelang smart wrapper >>>";
const WRAPPER_MARKER_END: &str = "# <<< nodelang smart wrapper <<<";

fn print_help() {
    println!(
        r#"Node Rust v{VERSION} — 3D Modeling, Rigging, Animation/Film & Game Engine
Powered by Node Script (.ns) and native .nodest asset format.

USAGE:
    node-rust run <script.ns>
    node-rust import <script.ns>                       (or: node import <script.ns>)
    node-rust import <file> from <format> to <output.nodest>
    node-rust inspect <file.nodest>
    node-rust export <input.nodest> <output.glb|gltf|obj|stl|ply|off>
    node-rust animate <input.nodest> --clip <name> --time <sec> --out <frame.obj>
    node-rust studio [--host 127.0.0.1] [--port 7070] [--dir <workspace>]
    node-rust src [--config <servers.json>]
    node-rust src-cli [--config <servers.json>] [--once]
    node-rust setup
    node-rust install-shell [--shell auto|bash|zsh|fish|powershell|pwsh]
    node-rust shell-hook <bash|zsh|fish|powershell|pwsh>
    node-rust doctor
    node-rust --version

SUPPORTED IMPORT FORMATS:
    node (NodeLang Python .node), obj, glb, gltf, stl, ply, off, nodest"#
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        print_help();
        return;
    }
    if args[0] == "-V" || args[0] == "--version" {
        println!("Node Rust v{VERSION}");
        return;
    }

    let result = match args[0].as_str() {
        "run" => cmd_run(&args[1..]),
        "import" => cmd_import(&args[1..]),
        "inspect" => cmd_inspect(&args[1..]),
        "export" => cmd_export(&args[1..]),
        "animate" => cmd_animate(&args[1..]),
        "studio" => cmd_studio(&args[1..]),
        "src" => cmd_src(&args[1..]),
        "src-cli" => cmd_src_cli(&args[1..]),
        "setup" => cmd_setup(),
        "shell-hook" => cmd_shell_hook(&args[1..]),
        "install-shell" => cmd_install_shell(&args[1..]),
        "doctor" => cmd_doctor(),
        other => {
            // Shorthand: `node-rust my_scene.ns`
            if other.ends_with(".ns") && Path::new(other).is_file() {
                cmd_run(&args)
            } else {
                Err(format!("Unknown command '{other}'. Run `node-rust --help`."))
            }
        }
    };

    if let Err(err) = result {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

fn cmd_run(args: &[String]) -> Result<(), String> {
    let script_path = args.first().ok_or("Usage: node-rust run <script.ns>")?;
    let out = run_file(Path::new(script_path), true)?;
    for line in &out.logs {
        println!("{line}");
    }
    println!(
        "Done: {} mesh(es), {} verts, {} faces, {} rig(s), {} clip(s), {} film(s)",
        out.document.meshes.len(),
        out.document.total_vertices(),
        out.document.total_faces(),
        out.document.rigs.len(),
        out.document.animations.len(),
        out.document.films.len()
    );
    Ok(())
}

fn cmd_import(args: &[String]) -> Result<(), String> {
    // Direct conversion: `node-rust import kotak.obj from obj to kotak.nodest`
    if args.len() >= 5 && args[1] == "from" && args[3] == "to" {
        let src = Path::new(&args[0]);
        let from_fmt = &args[2];
        let target = Path::new(&args[4]);
        let doc = convert_asset(src, from_fmt, target)?;
        println!(
            "Imported '{}' ({}) -> '{}' ({} parts, {} verts, {} faces)",
            src.display(),
            from_fmt,
            target.display(),
            doc.meshes.len(),
            doc.total_vertices(),
            doc.total_faces()
        );
        return Ok(());
    }

    // Script import runner: `node import scene.ns` / `node-rust import scene.ns`
    if args.len() == 1 {
        let script = Path::new(&args[0]);
        let reports = run_file_imports(script)?;
        if reports.is_empty() {
            println!("No import statements found in '{}'.", script.display());
            return Ok(());
        }
        for r in &reports {
            println!(
                "Imported '{}' ({}) -> '{}' ({} parts, {} verts, {} faces)",
                r.source,
                r.from_format,
                r.target.display(),
                r.parts,
                r.vertices,
                r.faces
            );
        }
        println!("Import complete: {} asset(s) ready.", reports.len());
        return Ok(());
    }

    Err(
        "Usage: node import <script.ns>  OR  node-rust import <file> from <format> to <output.nodest>"
            .to_string(),
    )
}

fn cmd_inspect(args: &[String]) -> Result<(), String> {
    let file = args.first().ok_or("Usage: node-rust inspect <file.nodest>")?;
    let doc = NodestDocument::load_nodest(Path::new(file))?;
    println!("Format:   {} v{}", doc.format, doc.version);
    if let (Some(src), Some(fmt)) = (&doc.metadata.source_file, &doc.metadata.source_format) {
        println!("Source:   {} ({})", src, fmt);
    }
    println!(
        "Meshes:   {} part(s), {} vertices, {} faces",
        doc.meshes.len(),
        doc.total_vertices(),
        doc.total_faces()
    );
    for p in &doc.meshes {
        println!(
            "  - {} ({} verts, {} faces, skinned={})",
            p.name,
            p.vertices.len(),
            p.faces.len(),
            p.skin.len() == p.vertices.len() && !p.skin.is_empty()
        );
    }
    println!("Rigs:     {}", doc.rigs.len());
    for r in &doc.rigs {
        println!("  - {} ({} bones)", r.name, r.bones.len());
    }
    println!("Clips:    {}", doc.animations.len());
    for c in &doc.animations {
        println!(
            "  - {} ({} fps, {:.2}s, {} tracks, loop={})",
            c.name,
            c.fps,
            c.duration,
            c.tracks.len(),
            c.looping
        );
    }
    println!("Films:    {}", doc.films.len());
    for f in &doc.films {
        println!(
            "  - {} ({} fps, {} shots, {:.2}s)",
            f.name,
            f.fps,
            f.shots.len(),
            f.total_duration()
        );
    }
    if let Some(ref w) = doc.world {
        println!(
            "World:    '{}' (gravity={:?}, {} entities, {} cameras, {} lights, t={:.2}s)",
            w.name,
            w.gravity,
            w.entities.len(),
            w.cameras.len(),
            w.lights.len(),
            w.time
        );
        for e in &w.entities {
            println!(
                "  - {} pos=({:.2}, {:.2}, {:.2}) grounded={}",
                e.name,
                e.position[0],
                e.position[1],
                e.position[2],
                e.body.as_ref().map(|b| b.grounded).unwrap_or(false)
            );
        }
    }
    Ok(())
}

fn cmd_export(args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("Usage: node-rust export <input.nodest> <output.glb|gltf|obj|stl|ply|off>".to_string());
    }
    let doc = NodestDocument::load_nodest(Path::new(&args[0]))?;
    let target = Path::new(&args[1]);
    let fmt = export_document(&doc, target)?;
    println!("Exported '{}' [{fmt}]", target.display());
    Ok(())
}

fn cmd_animate(args: &[String]) -> Result<(), String> {
    let input = args
        .first()
        .ok_or("Usage: node-rust animate <input.nodest> --clip <name> --time <sec> --out <frame.obj>")?;
    let mut clip_name = String::new();
    let mut time = 0.0f32;
    let mut out_path = PathBuf::from("frame.obj");
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--clip" if i + 1 < args.len() => {
                clip_name = args[i + 1].clone();
                i += 2;
            }
            "--time" if i + 1 < args.len() => {
                time = args[i + 1]
                    .parse()
                    .map_err(|_| format!("Invalid --time value '{}'", args[i + 1]))?;
                i += 2;
            }
            "--out" if i + 1 < args.len() => {
                out_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            other => return Err(format!("Unknown animate option '{other}'")),
        }
    }
    let doc = NodestDocument::load_nodest(Path::new(input))?;
    if clip_name.is_empty() {
        clip_name = doc
            .animations
            .first()
            .map(|c| c.name.clone())
            .ok_or("No animation clips found in .nodest file")?;
    }
    let deformed = doc.bake_posed_mesh(&clip_name, time)?;
    let frame_doc = NodestDocument::from_mesh(deformed);
    let fmt = export_document(&frame_doc, &out_path)?;
    println!(
        "Baked clip '{}' at t={:.3}s -> '{}' [{fmt}]",
        clip_name,
        time,
        out_path.display()
    );
    Ok(())
}

#[derive(Debug, Clone)]
struct UserConfig {
    host: String,
    port: u16,
    default_export_format: String,
    workspace: String,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 7070,
            default_export_format: "nodest".to_string(),
            workspace: String::new(),
        }
    }
}

fn noderust_home() -> PathBuf {
    if let Some(custom) = std::env::var_os("NODERUST_HOME") {
        if !custom.is_empty() {
            return PathBuf::from(custom);
        }
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".noderust")
}

fn load_user_config() -> UserConfig {
    let mut cfg = UserConfig::default();
    let path = noderust_home().join("config.json");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return cfg;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return cfg;
    };
    if let Some(h) = v["host"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        cfg.host = h.to_string();
    }
    if let Some(p) = v["port"].as_u64() {
        if (1..=65535).contains(&p) {
            cfg.port = p as u16;
        }
    }
    if let Some(f) = v["default_export_format"]
        .as_str()
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
    {
        cfg.default_export_format = f;
    }
    if let Some(w) = v["workspace"].as_str() {
        cfg.workspace = w.trim().to_string();
    }
    cfg
}

fn save_user_config(cfg: &UserConfig) -> Result<(PathBuf, PathBuf), String> {
    let home = noderust_home();
    std::fs::create_dir_all(&home)
        .map_err(|e| format!("Failed to create '{}': {e}", home.display()))?;
    let cfg_path = home.join("config.json");
    let payload = serde_json::json!({
        "host": cfg.host,
        "port": cfg.port,
        "default_export_format": cfg.default_export_format,
        "workspace": cfg.workspace,
    });
    let text = serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    std::fs::write(&cfg_path, format!("{text}\n"))
        .map_err(|e| format!("Failed to write '{}': {e}", cfg_path.display()))?;

    let srv_path = home.join("servers.json");
    let mut srv_doc = if srv_path.is_file() {
        std::fs::read_to_string(&srv_path)
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .filter(|v| v["servers"].is_array())
            .unwrap_or_else(|| serde_json::json!({ "version": 2, "servers": [] }))
    } else {
        serde_json::json!({ "version": 2, "servers": [] })
    };
    let ws_fallback = if cfg.workspace.is_empty() {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .display()
            .to_string()
    } else {
        cfg.workspace.clone()
    };
    let mut updated = false;
    if let Some(arr) = srv_doc["servers"].as_array_mut() {
        for item in arr.iter_mut() {
            let is_def = item["is_default"].as_bool().unwrap_or(false);
            let is_nr = item["server_type"].as_str() == Some("noderust");
            if is_def || is_nr {
                item["host"] = serde_json::json!(cfg.host);
                item["port"] = serde_json::json!(cfg.port);
                if !cfg.workspace.is_empty() {
                    item["workspace"] = serde_json::json!(cfg.workspace);
                }
                item["is_default"] = serde_json::json!(true);
                updated = true;
                break;
            }
        }
        if !updated {
            arr.insert(
                0,
                serde_json::json!({
                    "id": "default",
                    "name": "Node Rust",
                    "host": cfg.host,
                    "port": cfg.port,
                    "workspace": ws_fallback,
                    "is_default": true,
                    "server_type": "noderust",
                    "start_command": "",
                    "logo_path": "",
                }),
            );
        }
    }
    srv_doc["version"] = serde_json::json!(2);
    let srv_text = serde_json::to_string_pretty(&srv_doc)
        .map_err(|e| format!("Failed to serialize servers.json: {e}"))?;
    std::fs::write(&srv_path, format!("{srv_text}\n"))
        .map_err(|e| format!("Failed to write '{}': {e}", srv_path.display()))?;

    Ok((cfg_path, srv_path))
}

fn prompt_line(label: &str) -> Result<String, String> {
    use std::io::Write;
    print!("{label}");
    let _ = std::io::stdout().flush();
    let mut buf = String::new();
    std::io::stdin()
        .read_line(&mut buf)
        .map_err(|e| format!("Failed to read input: {e}"))?;
    Ok(buf.trim().to_string())
}

const SETUP_BANNER: &[&str] = &[
    "███╗   ██╗ ██████╗ ██████╗ ███████╗██████╗ ██╗   ██╗███████╗████████╗",
    "████╗  ██║██╔═══██╗██╔══██╗██╔════╝██╔══██╗██║   ██║██╔════╝╚══██╔══╝",
    "██╔██╗ ██║██║   ██║██║  ██║█████╗  ██████╔╝██║   ██║███████╗   ██║   ",
    "██║╚██╗██║██║   ██║██║  ██║██╔══╝  ██╔══██╗██║   ██║╚════██║   ██║   ",
    "██║ ╚████║╚██████╔╝██████╔╝███████╗██║  ██║╚██████╔╝███████║   ██║   ",
    "╚═╝  ╚═══╝ ╚═════╝ ╚═════╝ ╚══════╝╚═╝  ╚═╝ ╚═════╝ ╚══════╝   ╚═╝   ",
    "                     [ // SETUP // v0.1.1 // ]                       ",
];

fn orange_banner_line(idx: usize, line: &str) -> String {
    if idx < 3 {
        format!("\x1b[1;38;5;208m{line}\x1b[0m")
    } else if idx < 6 {
        format!("\x1b[38;5;202m{line}\x1b[0m")
    } else {
        format!("\x1b[38;5;214m{line}\x1b[0m")
    }
}

#[cfg(windows)]
fn read_setup_key() -> String {
    extern "C" {
        fn _getwch() -> u16;
    }
    let ch = unsafe { _getwch() };
    if ch == 0 || ch == 0xe0 {
        return match unsafe { _getwch() } {
            0x48 => "UP",
            0x50 => "DOWN",
            0x4b => "LEFT",
            0x4d => "RIGHT",
            _ => "",
        }
        .to_string();
    }
    match ch {
        13 | 10 => "ENTER".to_string(),
        27 => "ESC".to_string(),
        3 => "CTRL_C".to_string(),
        9 => "DOWN".to_string(),
        c => char::from_u32(c as u32)
            .map(|x| x.to_ascii_lowercase().to_string())
            .unwrap_or_default(),
    }
}

#[cfg(not(windows))]
fn read_setup_key() -> String {
    use std::io::Read;
    let _ = std::process::Command::new("stty")
        .args(["raw", "-echo"])
        .status();
    let mut stdin = std::io::stdin();
    let mut buf = [0u8; 1];
    let key = if stdin.read(&mut buf).unwrap_or(0) == 1 {
        match buf[0] {
            0x1b => {
                let mut seq = [0u8; 2];
                if stdin.read(&mut seq).unwrap_or(0) == 2 && seq[0] == b'[' {
                    match seq[1] {
                        b'A' => "UP".to_string(),
                        b'B' => "DOWN".to_string(),
                        b'C' => "RIGHT".to_string(),
                        b'D' => "LEFT".to_string(),
                        _ => "ESC".to_string(),
                    }
                } else {
                    "ESC".to_string()
                }
            }
            b'\r' | b'\n' => "ENTER".to_string(),
            3 => "CTRL_C".to_string(),
            b'\t' => "DOWN".to_string(),
            b => (b as char).to_ascii_lowercase().to_string(),
        }
    } else {
        "ESC".to_string()
    };
    let _ = std::process::Command::new("stty").arg("sane").status();
    key
}

fn cmd_setup() -> Result<(), String> {
    use std::io::{IsTerminal, Write};
    let mut cfg = load_user_config();
    let hosts = ["127.0.0.1", "0.0.0.0"];
    let formats = ["nodest", "glb", "gltf", "obj", "stl", "ply", "off"];

    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        let mut install_hook = true;
        let mut cursor: usize = 0;
        let mut notice = String::new();
        let mut saved = false;

        print!("\x1b[?25l");
        let _ = std::io::stdout().flush();

        loop {
            print!("\x1b[2J\x1b[H");
            for (idx, line) in SETUP_BANNER.iter().enumerate() {
                println!("{}", orange_banner_line(idx, line));
            }
            let border = format!("\x1b[38;5;202m+{}+\x1b[0m", "-".repeat(69));
            println!("{border}");
            let ws_disp = if cfg.workspace.is_empty() {
                "(active directory)"
            } else {
                &cfg.workspace
            };
            let rows: Vec<(&str, String)> = vec![
                ("Studio Port", cfg.port.to_string()),
                ("Bind Host", cfg.host.clone()),
                ("Default Export Format", cfg.default_export_format.to_ascii_uppercase()),
                ("Default Workspace", ws_disp.to_string()),
                ("Install 'node' Wrapper", if install_hook { "YES" } else { "NO" }.to_string()),
                ("[ Save & Apply ]", String::new()),
                ("[ Reset Defaults ]", String::new()),
                ("[ Cancel / Exit ]", String::new()),
            ];
            for (idx, (label, val)) in rows.iter().enumerate() {
                let is_sel = idx == cursor;
                let pointer = if is_sel { ">> " } else { "   " };
                let body = if val.is_empty() {
                    format!("{pointer}{label}")
                } else {
                    format!("{pointer}{label:<28} : {val}")
                };
                let padded = format!("{body:<67}");
                let styled = if is_sel {
                    format!("\x1b[1;38;5;16;48;5;208m{padded}\x1b[0m")
                } else if idx == 5 {
                    format!("\x1b[38;5;214m{padded}\x1b[0m")
                } else {
                    padded
                };
                println!("\x1b[38;5;202m| \x1b[0m{styled}\x1b[38;5;202m |\x1b[0m");
                if idx == 4 {
                    println!("{border}");
                }
            }
            println!("{border}");
            if !notice.is_empty() {
                println!("\x1b[38;5;214m  > {notice}\x1b[0m");
            }
            println!("\x1b[38;5;245m  Up/Down: Move  |  Left/Right: Change  |  Enter: Select/Edit  |  Q: Exit\x1b[0m");
            let _ = std::io::stdout().flush();

            match read_setup_key().as_str() {
                "q" | "ESC" | "CTRL_C" => break,
                "UP" => cursor = (cursor + 7) % 8,
                "DOWN" => cursor = (cursor + 1) % 8,
                k @ ("LEFT" | "RIGHT") => {
                    let forward = k == "RIGHT";
                    match cursor {
                        0 => {
                            cfg.port = if forward {
                                cfg.port.saturating_add(1).clamp(1, 65535)
                            } else {
                                cfg.port.saturating_sub(1).max(1)
                            };
                        }
                        1 => {
                            let i = hosts.iter().position(|&h| h == cfg.host).unwrap_or(0);
                            let next = if forward { i + 1 } else { i + hosts.len() - 1 };
                            cfg.host = hosts[next % hosts.len()].to_string();
                        }
                        2 => {
                            let i = formats
                                .iter()
                                .position(|&f| f == cfg.default_export_format)
                                .unwrap_or(0);
                            let next = if forward { i + 1 } else { i + formats.len() - 1 };
                            cfg.default_export_format = formats[next % formats.len()].to_string();
                        }
                        4 => install_hook = !install_hook,
                        _ => {}
                    }
                }
                "ENTER" => match cursor {
                    0 => {
                        println!("\x1b[?25h");
                        let raw = prompt_line(&format!("Studio Port [{}]: ", cfg.port))?;
                        print!("\x1b[?25l");
                        if !raw.is_empty() {
                            match raw.parse::<u16>() {
                                Ok(p) if p >= 1 => {
                                    cfg.port = p;
                                    notice = format!("Port updated to {p}");
                                }
                                _ => notice = "Invalid port (must be 1-65535)".to_string(),
                            }
                        }
                    }
                    1 => {
                        println!("\x1b[?25h");
                        let raw = prompt_line(&format!("Bind Host [{}]: ", cfg.host))?;
                        print!("\x1b[?25l");
                        if !raw.is_empty() {
                            cfg.host = raw;
                        }
                    }
                    2 => {
                        let i = formats
                            .iter()
                            .position(|&f| f == cfg.default_export_format)
                            .unwrap_or(0);
                        cfg.default_export_format = formats[(i + 1) % formats.len()].to_string();
                    }
                    3 => {
                        println!("\x1b[?25h");
                        let raw = prompt_line(&format!("Default Workspace [{ws_disp}]: "))?;
                        print!("\x1b[?25l");
                        cfg.workspace = raw;
                    }
                    4 => install_hook = !install_hook,
                    5 => {
                        saved = true;
                        break;
                    }
                    6 => {
                        cfg = UserConfig::default();
                        install_hook = true;
                        notice = "Reset to defaults (port 7070).".to_string();
                    }
                    7 => break,
                    _ => {}
                },
                _ => {}
            }
        }

        println!("\x1b[?25h");
        let _ = std::io::stdout().flush();

        if !saved {
            println!("Setup cancelled. No changes were saved.");
            return Ok(());
        }
        let (cfg_path, srv_path) = save_user_config(&cfg)?;
        if install_hook {
            let _ = cmd_install_shell(&[]);
        }
        println!("\x1b[38;5;214mSaved config : {}\x1b[0m", cfg_path.display());
        println!(
            "\x1b[38;5;214mSRC default  : {} (http://{}:{})\x1b[0m",
            srv_path.display(),
            cfg.host,
            cfg.port
        );
        return Ok(());
    }

    // Non-TTY fallback (piped input)
    for line in SETUP_BANNER {
        println!("{line}");
    }
    println!("Press Enter to keep default values.\n");

    loop {
        let raw = prompt_line(&format!("Studio Port [{}]: ", cfg.port))?;
        if raw.is_empty() {
            break;
        }
        if let Ok(p) = raw.parse::<u16>() {
            if p >= 1 {
                cfg.port = p;
                break;
            }
        }
        println!("  Invalid port. Enter a number between 1 and 65535.");
    }

    let raw_host = prompt_line(&format!("Bind Host [{}]: ", cfg.host))?;
    if !raw_host.is_empty() {
        cfg.host = raw_host;
    }

    let raw_fmt = prompt_line(&format!(
        "Default export format [{}]: ",
        cfg.default_export_format
    ))?;
    if !raw_fmt.is_empty() {
        cfg.default_export_format = raw_fmt.trim_start_matches('.').to_ascii_lowercase();
    }

    let ws_label = if cfg.workspace.is_empty() {
        "active directory"
    } else {
        &cfg.workspace
    };
    let raw_ws = prompt_line(&format!("Default workspace directory [{ws_label}]: "))?;
    if !raw_ws.is_empty() {
        cfg.workspace = raw_ws;
    }

    let (cfg_path, srv_path) = save_user_config(&cfg)?;
    let hook_ans = prompt_line("Install smart `node` shell wrapper now? [Y/n]: ")?;
    let install_hook = hook_ans.is_empty()
        || matches!(
            hook_ans.to_ascii_lowercase().as_str(),
            "y" | "yes" | "ya" | "1" | "true"
        );
    if install_hook {
        let _ = cmd_install_shell(&[]);
    }
    println!("\nConfiguration saved: {}", cfg_path.display());
    println!(
        "Default SRC server : {} (http://{}:{})",
        srv_path.display(),
        cfg.host,
        cfg.port
    );
    Ok(())
}

fn cmd_src_cli(args: &[String]) -> Result<(), String> {
    let mut cfg_path = noderust_home().join("servers.json");
    let mut once = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--config" if i + 1 < args.len() => {
                cfg_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--once" => {
                once = true;
                i += 1;
            }
            other => return Err(format!("Unknown src-cli option '{other}'")),
        }
    }

    if !cfg_path.is_file() {
        let cfg = load_user_config();
        let _ = save_user_config(&cfg);
    }

    let mut pass_args = vec!["src-cli".to_string(), "--config".to_string(), cfg_path.display().to_string()];
    if once {
        pass_args.push("--once".to_string());
    }

    // Prefer sibling NodeLang Python src-cli TUI when available
    if let (Some(py), Some(nl_dir)) = (find_python_bin(), detect_nodelang_dir(None)) {
        let mut cmd = std::process::Command::new(&py);
        cmd.arg("-m").arg("nodelang").args(&pass_args).env("PYTHONPATH", &nl_dir);
        let status = cmd
            .status()
            .map_err(|e| format!("Failed to launch src-cli via Python: {e}"))?;
        if !status.success() {
            return Err(format!("src-cli exited with status {status}"));
        }
        return Ok(());
    }

    // Fallback to global `nodelang` binary on PATH
    if let Ok(status) = std::process::Command::new("nodelang").args(&pass_args).status() {
        if status.success() {
            return Ok(());
        }
    }

    // Pure-Rust minimal status fallback when NodeLang Python is not installed
    let cfg = load_user_config();
    println!("Node Rust SRC-CLI (config: {})", cfg_path.display());
    println!("  Default Node Rust Studio : http://{}:{}", cfg.host, cfg.port);
    println!("  Install @nodelang/cli for the full arrow-key TUI (`npm install -g @nodelang/cli`).");
    Ok(())
}

fn cmd_studio(args: &[String]) -> Result<(), String> {
    let user_cfg = load_user_config();
    let mut host = user_cfg.host;
    let mut port: u16 = user_cfg.port;
    let mut dir = if !user_cfg.workspace.is_empty() && Path::new(&user_cfg.workspace).is_dir() {
        PathBuf::from(user_cfg.workspace)
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    };
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--host" if i + 1 < args.len() => {
                host = args[i + 1].clone();
                i += 2;
            }
            "--port" if i + 1 < args.len() => {
                port = args[i + 1]
                    .parse()
                    .map_err(|_| format!("Invalid port '{}'", args[i + 1]))?;
                i += 2;
            }
            "--dir" if i + 1 < args.len() => {
                dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            other => return Err(format!("Unknown studio option '{other}'")),
        }
    }
    studio::serve(&host, port, dir)
}

fn is_termux() -> bool {
    cfg!(target_os = "android")
        || std::env::var_os("TERMUX_VERSION").is_some_and(|v| !v.is_empty())
        || std::env::var("PREFIX").is_ok_and(|p| p.contains("com.termux"))
}

fn cmd_src(args: &[String]) -> Result<(), String> {
    if is_termux() {
        return Err(
            "Desktop GUI SRC is not supported in Termux (Android). Use `node src-cli` (or `node-rust src-cli`) for the interactive terminal SRC."
                .to_string(),
        );
    }
    let bin_names: &[&str] = if cfg!(windows) {
        &["node-rust-src.exe", "NodeRust-SRC.exe"]
    } else if cfg!(target_os = "macos") {
        &["node-rust-src", "NodeRust-SRC.app/Contents/MacOS/node-rust-src"]
    } else {
        &["node-rust-src"]
    };
    let mut candidates: Vec<PathBuf> = Vec::new();
    for bin_name in bin_names {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join(bin_name));
                candidates.push(dir.join("release").join(bin_name));
                candidates.push(dir.join("debug").join(bin_name));
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("target").join("release").join(bin_name));
            candidates.push(cwd.join("target").join("debug").join(bin_name));
            candidates.push(cwd.join(bin_name));
        }
    }
    let src_bin = candidates
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| {
            "node-rust-src binary not found. Build it with: cargo build --release -p node-rust-src"
                .to_string()
        })?;
    let mut cmd = std::process::Command::new(&src_bin);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    cmd.spawn()
        .map_err(|e| format!("Failed to launch '{}': {e}", src_bin.display()))?;
    println!("Launched Node Rust SRC: {}", src_bin.display());
    Ok(())
}

fn render_shell_hook(shell: &str) -> Result<String, String> {
    match shell.to_ascii_lowercase().as_str() {
        "bash" | "zsh" => Ok(format!(
            r#"{WRAPPER_MARKER_START}
node() {{
  case "${{1:-}}" in
    *.node|*.NODE)
      command nodelang "$@"
      return $?
      ;;
    *.ns|*.NS)
      command node-rust run "$@"
      return $?
      ;;
    migrate)
      command nodelang "$@"
      return $?
      ;;
    import)
      command node-rust "$@"
      return $?
      ;;
    server)
      case "${{2:-}}" in
        start|stop|restart|status)
          command nodelang "$@"
          return $?
          ;;
      esac
      ;;
    src|src-cli|setup)
      command nodelang "$@"
      return $?
      ;;
    run|tokens|ast)
      case "${{2:-}}" in
        *.node|*.NODE)
          command nodelang "$@"
          return $?
          ;;
        *.ns|*.NS)
          command node-rust "$@"
          return $?
          ;;
      esac
      ;;
  esac
  command node "$@"
}}
{WRAPPER_MARKER_END}"#
        )),
        "fish" => Ok(format!(
            r#"{WRAPPER_MARKER_START}
function node --wraps=node
    if test (count $argv) -ge 1; and string match -qi '*.node' -- $argv[1]
        command nodelang $argv
        return $status
    else if test (count $argv) -ge 1; and string match -qi '*.ns' -- $argv[1]
        command node-rust run $argv
        return $status
    else if test (count $argv) -ge 1; and test "$argv[1]" = "migrate"
        command nodelang $argv
        return $status
    else if test (count $argv) -ge 1; and test "$argv[1]" = "import"
        command node-rust $argv
        return $status
    else if test (count $argv) -ge 2; and test "$argv[1]" = "server"; and contains -- $argv[2] start stop restart status
        command nodelang $argv
        return $status
    else if test (count $argv) -ge 1; and contains -- $argv[1] src src-cli setup
        command nodelang $argv
        return $status
    else if test (count $argv) -ge 2; and contains -- $argv[1] run tokens ast; and string match -qi '*.node' -- $argv[2]
        command nodelang $argv
        return $status
    else if test (count $argv) -ge 2; and test "$argv[1]" = "run"; and string match -qi '*.ns' -- $argv[2]
        command node-rust $argv
        return $status
    end
    command node $argv
end
{WRAPPER_MARKER_END}"#
        )),
        "powershell" | "pwsh" => Ok(format!(
            r#"{WRAPPER_MARKER_START}
function node {{
    if ($args.Count -ge 1 -and ($args[0] -is [string])) {{
        $first = $args[0].ToLower()
        if ($first.EndsWith('.node')) {{
            & nodelang @args
            return
        }}
        if ($first.EndsWith('.ns')) {{
            & node-rust run @args
            return
        }}
        if ($first -in @('migrate', 'src', 'src-cli', 'setup')) {{
            & nodelang @args
            return
        }}
        if ($first -eq 'import') {{
            & node-rust @args
            return
        }}
        if ($args.Count -ge 2 -and $first -eq 'server' -and ($args[1] -in @('start', 'stop', 'restart', 'status'))) {{
            & nodelang @args
            return
        }}
        if ($args.Count -ge 2 -and ($first -in @('run', 'tokens', 'ast')) -and ($args[1] -is [string]) -and $args[1].ToLower().EndsWith('.node')) {{
            & nodelang @args
            return
        }}
        if ($args.Count -ge 2 -and $first -eq 'run' -and ($args[1] -is [string]) -and $args[1].ToLower().EndsWith('.ns')) {{
            & node-rust @args
            return
        }}
    }}

    $realNode = Get-Command -Name node -CommandType Application -ErrorAction SilentlyContinue |
        Where-Object {{ $_.Source -notmatch '\.(cmd|bat|ps1)$' }} |
        Select-Object -First 1 -ExpandProperty Source
    if ($realNode) {{
        & $realNode @args
    }} else {{
        Write-Error "Node.js executable not found in PATH."
    }}
}}
{WRAPPER_MARKER_END}"#
        )),
        other => Err(format!(
            "Unsupported shell '{other}'. Choose one of: bash, zsh, fish, powershell, pwsh"
        )),
    }
}

fn cmd_shell_hook(args: &[String]) -> Result<(), String> {
    let shell = args
        .first()
        .ok_or("Usage: node-rust shell-hook <bash|zsh|fish|powershell|pwsh>")?;
    println!("{}", render_shell_hook(shell)?);
    Ok(())
}

fn profile_path_for_shell(shell: &str) -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .ok_or("Unable to determine home directory")?;
    match shell.to_ascii_lowercase().as_str() {
        "bash" => {
            if cfg!(target_os = "macos") {
                let bp = home.join(".bash_profile");
                let br = home.join(".bashrc");
                if bp.exists() && !br.exists() {
                    return Ok(bp);
                }
            }
            Ok(home.join(".bashrc"))
        }
        "zsh" => Ok(home.join(".zshrc")),
        "fish" => Ok(home.join(".config").join("fish").join("conf.d").join("nodelang.fish")),
        "powershell" => {
            if cfg!(windows) {
                Ok(home
                    .join("Documents")
                    .join("WindowsPowerShell")
                    .join("Microsoft.PowerShell_profile.ps1"))
            } else {
                Ok(home
                    .join(".config")
                    .join("powershell")
                    .join("Microsoft.PowerShell_profile.ps1"))
            }
        }
        "pwsh" => {
            if cfg!(windows) {
                Ok(home
                    .join("Documents")
                    .join("PowerShell")
                    .join("Microsoft.PowerShell_profile.ps1"))
            } else {
                Ok(home
                    .join(".config")
                    .join("powershell")
                    .join("Microsoft.PowerShell_profile.ps1"))
            }
        }
        other => Err(format!("Unsupported shell '{other}'")),
    }
}

fn detect_shells() -> Vec<&'static str> {
    if cfg!(windows) {
        let mut shells = vec!["powershell"];
        let has_pwsh = std::env::var_os("PATH")
            .map(|paths| {
                std::env::split_paths(&paths)
                    .any(|p| p.join("pwsh.exe").is_file() || p.join("pwsh").is_file())
            })
            .unwrap_or(false);
        if has_pwsh {
            shells.push("pwsh");
        }
        return shells;
    }
    if let Ok(sh) = std::env::var("SHELL") {
        let lower = sh.to_ascii_lowercase();
        if lower.ends_with("zsh") {
            return vec!["zsh"];
        }
        if lower.ends_with("fish") {
            return vec!["fish"];
        }
        if lower.ends_with("bash") {
            return vec!["bash"];
        }
    }
    if cfg!(target_os = "macos") {
        vec!["zsh"]
    } else {
        vec!["bash"]
    }
}

fn upsert_hook_file(profile: &Path, block: &str) -> Result<&'static str, String> {
    if let Some(parent) = profile.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
    }
    if !profile.exists() {
        std::fs::write(profile, format!("{block}\n"))
            .map_err(|e| format!("Failed to write '{}': {e}", profile.display()))?;
        return Ok("created");
    }
    let existing = std::fs::read_to_string(profile)
        .map_err(|e| format!("Failed to read '{}': {e}", profile.display()))?;
    if let (Some(start), Some(end_rel)) = (existing.find(WRAPPER_MARKER_START), existing.find(WRAPPER_MARKER_END)) {
        let end = end_rel + WRAPPER_MARKER_END.len();
        if start <= end_rel {
            let mut updated = String::new();
            updated.push_str(&existing[..start]);
            updated.push_str(block);
            updated.push_str(&existing[end..]);
            if updated == existing {
                return Ok("unchanged");
            }
            std::fs::write(profile, updated)
                .map_err(|e| format!("Failed to write '{}': {e}", profile.display()))?;
            return Ok("updated");
        }
    }
    let sep = if existing.is_empty() || existing.ends_with("\n\n") {
        ""
    } else if existing.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let updated = format!("{existing}{sep}{block}\n");
    std::fs::write(profile, updated)
        .map_err(|e| format!("Failed to write '{}': {e}", profile.display()))?;
    Ok("updated")
}

fn cmd_install_shell(args: &[String]) -> Result<(), String> {
    let mut shell_opt = "auto".to_string();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--shell" if i + 1 < args.len() => {
                shell_opt = args[i + 1].clone();
                i += 2;
            }
            other => return Err(format!("Unknown install-shell option '{other}'")),
        }
    }
    let targets: Vec<String> = if shell_opt == "auto" {
        detect_shells().into_iter().map(str::to_string).collect()
    } else {
        vec![shell_opt]
    };
    for sh in targets {
        let profile = profile_path_for_shell(&sh)?;
        let hook = render_shell_hook(&sh)?;
        let status = upsert_hook_file(&profile, &hook)?;
        println!("[{sh}] {status}: {}", profile.display());
    }
    Ok(())
}

fn cmd_doctor() -> Result<(), String> {
    println!("Node Rust v{VERSION} Doctor");
    println!("  OS / Arch:       {} / {}", std::env::consts::OS, std::env::consts::ARCH);
    if is_termux() {
        println!("  Termux (Android): detected (CLI + WebGL Studio ready; use 'node src-cli' for SRC)");
    }
    println!("  Visual Studio:   NOT required (pure-Rust GNU/stdlib build)");
    let py = find_python_bin();
    println!(
        "  Python bridge:   {}",
        py.as_deref().unwrap_or("NOT found (install Python 3.10+ for .node imports)")
    );
    let nl = detect_nodelang_dir(None);
    println!(
        "  NodeLang dir:    {}",
        nl.map(|p| p.display().to_string())
            .unwrap_or_else(|| "NOT found (set NODELANG_PATH if moved)".to_string())
    );
    #[cfg(windows)]
    {
        let scoop_mingw = std::env::var_os("USERPROFILE")
            .map(|h| PathBuf::from(h).join(r"scoop\apps\mingw\current\mingw64\bin\gcc.exe"));
        println!(
            "  Scoop MinGW-w64: {}",
            match scoop_mingw {
                Some(p) if p.is_file() => format!("OK ({})", p.display()),
                _ => "not detected in default scoop path".to_string(),
            }
        );
    }
    Ok(())
}
