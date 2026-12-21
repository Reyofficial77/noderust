mod studio;

use node_script::run_file;
use nodest_format::{
    convert_asset, detect_nodelang_dir, export_document, find_python_bin, NodestDocument,
};
use std::path::{Path, PathBuf};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    println!(
        r#"Node Rust v{VERSION} — 3D Modeling, Rigging, Animation/Film & Game Engine
Powered by Node Script (.ns) and native .nodest asset format.

USAGE:
    node-rust run <script.ns>
    node-rust import <file> from <format> to <output.nodest>
    node-rust inspect <file.nodest>
    node-rust export <input.nodest> <output.glb|gltf|obj|stl|ply|off>
    node-rust animate <input.nodest> --clip <name> --time <sec> --out <frame.obj>
    node-rust studio [--host 127.0.0.1] [--port 7070] [--dir <workspace>]
    node-rust src [--config <servers.json>]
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
    // Supports: `node-rust import kotak.obj from obj to kotak.nodest`
    if args.len() < 5 || args[1] != "from" || args[3] != "to" {
        return Err("Usage: node-rust import <file> from <format> to <output.nodest>".to_string());
    }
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
    Ok(())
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

fn cmd_studio(args: &[String]) -> Result<(), String> {
    let mut host = "127.0.0.1".to_string();
    let mut port: u16 = 7070;
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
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

fn cmd_src(args: &[String]) -> Result<(), String> {
    let bin_name = if cfg!(windows) {
        "node-rust-src.exe"
    } else {
        "node-rust-src"
    };
    let mut candidates: Vec<PathBuf> = Vec::new();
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
    let src_bin = candidates
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| {
            format!(
                "{bin_name} not found. Build it with: cargo build --release -p node-rust-src"
            )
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

fn cmd_doctor() -> Result<(), String> {
    println!("Node Rust v{VERSION} Doctor");
    println!("  OS / Arch:       {} / {}", std::env::consts::OS, std::env::consts::ARCH);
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
