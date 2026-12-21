//! `node-script`: Backend scripting language (`.ns`) for Node Rust.

pub mod ast;
pub mod lexer;
pub mod parser;
pub mod runtime;
pub mod token;

pub use lexer::tokenize;
pub use parser::parse;
pub use runtime::{RunOutput, Runtime, Value};

use crate::ast::{Expr, Program, Stmt};
use nodest_format::convert_asset;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDirective {
    pub source: String,
    pub from_format: String,
    pub target: String,
}

#[derive(Debug, Clone)]
pub struct ImportReport {
    pub source: String,
    pub from_format: String,
    pub target: PathBuf,
    pub parts: usize,
    pub vertices: usize,
    pub faces: usize,
}

fn collect_expr_imports(expr: &Expr, seen: &mut HashSet<(String, String, String)>, out: &mut Vec<ImportDirective>) {
    match expr {
        Expr::Import {
            source,
            from_format,
            target,
            ..
        } => {
            let key = (source.clone(), from_format.clone(), target.clone());
            if seen.insert(key) {
                out.push(ImportDirective {
                    source: source.clone(),
                    from_format: from_format.clone(),
                    target: target.clone(),
                });
            }
        }
        Expr::List(items) => {
            for item in items {
                collect_expr_imports(item, seen, out);
            }
        }
        Expr::Unary { expr, .. } => collect_expr_imports(expr, seen, out),
        Expr::Binary { lhs, rhs, .. } => {
            collect_expr_imports(lhs, seen, out);
            collect_expr_imports(rhs, seen, out);
        }
        Expr::Call {
            pos_args,
            named_args,
            ..
        } => {
            for arg in pos_args {
                collect_expr_imports(arg, seen, out);
            }
            for (_, arg) in named_args {
                collect_expr_imports(arg, seen, out);
            }
        }
        Expr::Pipe {
            input,
            pos_args,
            named_args,
            ..
        } => {
            collect_expr_imports(input, seen, out);
            for arg in pos_args {
                collect_expr_imports(arg, seen, out);
            }
            for (_, arg) in named_args {
                collect_expr_imports(arg, seen, out);
            }
        }
        Expr::Index { target, index, .. } => {
            collect_expr_imports(target, seen, out);
            collect_expr_imports(index, seen, out);
        }
        Expr::Int(_) | Expr::Float(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Null | Expr::Ident(_, _) => {}
    }
}

fn collect_stmt_imports(stmt: &Stmt, seen: &mut HashSet<(String, String, String)>, out: &mut Vec<ImportDirective>) {
    match stmt {
        Stmt::Import {
            source,
            from_format,
            target,
            ..
        } => {
            let key = (source.clone(), from_format.clone(), target.clone());
            if seen.insert(key) {
                out.push(ImportDirective {
                    source: source.clone(),
                    from_format: from_format.clone(),
                    target: target.clone(),
                });
            }
        }
        Stmt::Let { value, .. } | Stmt::Assign { value, .. } => {
            collect_expr_imports(value, seen, out);
        }
        Stmt::Fn { params, body, .. } => {
            for (_, default) in params {
                if let Some(expr) = default {
                    collect_expr_imports(expr, seen, out);
                }
            }
            for s in body {
                collect_stmt_imports(s, seen, out);
            }
        }
        Stmt::OnStart { body, .. } | Stmt::OnUpdate { body, .. } => {
            for s in body {
                collect_stmt_imports(s, seen, out);
            }
        }
        Stmt::If {
            branches,
            else_body,
            ..
        } => {
            for (cond, body) in branches {
                collect_expr_imports(cond, seen, out);
                for s in body {
                    collect_stmt_imports(s, seen, out);
                }
            }
            if let Some(eb) = else_body {
                for s in eb {
                    collect_stmt_imports(s, seen, out);
                }
            }
        }
        Stmt::ForRange {
            start, end, body, ..
        } => {
            collect_expr_imports(start, seen, out);
            collect_expr_imports(end, seen, out);
            for s in body {
                collect_stmt_imports(s, seen, out);
            }
        }
        Stmt::ForEach { iterable, body, .. } => {
            collect_expr_imports(iterable, seen, out);
            for s in body {
                collect_stmt_imports(s, seen, out);
            }
        }
        Stmt::Return { value, .. } => {
            if let Some(expr) = value {
                collect_expr_imports(expr, seen, out);
            }
        }
        Stmt::Expr { expr, .. } => collect_expr_imports(expr, seen, out),
    }
}

pub fn collect_imports(program: &Program) -> Vec<ImportDirective> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for stmt in &program.stmts {
        collect_stmt_imports(stmt, &mut seen, &mut out);
    }
    out
}

pub fn run_source_imports(source: &str, base_dir: &Path) -> Result<Vec<ImportReport>, String> {
    let tokens = tokenize(source)?;
    let program = parse(&tokens)?;
    let directives = collect_imports(&program);
    let mut reports = Vec::with_capacity(directives.len());
    for dir in directives {
        let src_path = {
            let p = Path::new(&dir.source);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                base_dir.join(p)
            }
        };
        let target_path = {
            let p = Path::new(&dir.target);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                base_dir.join(p)
            }
        };
        let doc = convert_asset(&src_path, &dir.from_format, &target_path)?;
        reports.push(ImportReport {
            source: dir.source,
            from_format: dir.from_format,
            target: target_path,
            parts: doc.meshes.len(),
            vertices: doc.total_vertices(),
            faces: doc.total_faces(),
        });
    }
    Ok(reports)
}

pub fn run_file_imports(path: &Path) -> Result<Vec<ImportReport>, String> {
    let source = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
    let base_dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    run_source_imports(&source, &base_dir)
}

pub fn run_source(source: &str, base_dir: &Path, save_exports: bool) -> Result<RunOutput, String> {
    let tokens = tokenize(source)?;
    let program = parse(&tokens)?;
    let mut rt = Runtime::new(base_dir.to_path_buf(), save_exports);
    rt.execute(&program)
}

pub fn run_file(path: &Path, save_exports: bool) -> Result<RunOutput, String> {
    let source = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
    let base_dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let tokens = tokenize(&source)?;
    let program = parse(&tokens)?;
    let mut rt = Runtime::new(base_dir, save_exports).with_script_hint(path.display().to_string());
    rt.execute(&program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_from_to_requires_node_import_step_first() {
        let tmp = std::env::temp_dir().join("node_script_import_test");
        let _ = std::fs::remove_dir_all(&tmp);
        let _ = std::fs::create_dir_all(&tmp);
        let obj_path = tmp.join("kotak.obj");
        let doc = nodest_format::NodestDocument::from_mesh(nodest_format::make_cube(2.0, 2.0, 2.0));
        nodest_format::export_document(&doc, &obj_path).unwrap();

        let src = r##"
import kotak.obj from obj to kotak.nodest
create k2 = import kotak.obj from obj to kotak_copy.nodest
create hasil = k2:
    move(0, 1, 0)
    color("#F5CD30")
    name("kotak_emas")
print("ok", hasil)
println("Hello world")
"##;
        // Must fail before `node import` materializes the .nodest files
        let err = run_source(src, &tmp, true).expect_err("should require node import first");
        assert!(err.contains("node import"), "unexpected error: {err}");

        // Materialize imports via `run_source_imports`
        let reports = run_source_imports(src, &tmp).expect("import step ok");
        assert_eq!(reports.len(), 2);
        assert!(tmp.join("kotak.nodest").is_file());
        assert!(tmp.join("kotak_copy.nodest").is_file());

        // Now running the script succeeds by loading the pre-imported .nodest files
        let out = run_source(src, &tmp, true).expect("run ok");
        assert_eq!(out.document.meshes[0].name, "kotak_emas");
        assert!(out.logs.iter().any(|l| l.contains("Loaded imported asset")));
        assert!(out.logs.iter().any(|l| l == "Hello world"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn full_rig_animation_film_and_game_script() {
        let tmp = std::env::temp_dir().join("node_script_full_test");
        let _ = std::fs::create_dir_all(&tmp);

        let src = r##"
create body = cube(1, 2, 1):
    move(0, 1, 0)
    color("#0D69AC")
    name("hero_body")

create skel = rig("hero_rig"):
    add_bone("hips", null, 0, 0, 0, 1.0)
    add_bone("spine", "hips", 0, 1, 0, 1.0)

create hero = bind_rig(body, skel)

create wave = clip("wave", fps: 30, duration: 1.0):
    keyframe("spine", "rotation", 0.0, 0, 0, 0)
    keyframe("spine", "rotation", 1.0, 0, 0, 45)

create intro = film("intro", fps: 24):
    add_shot("Wide", "main_cam", 0.0, 2.0)

create w = world("arena", gravity: -9.81):
    spawn("floor", plane(10, 10), 0, 0, 0, "static")
    spawn("crate", cube(1), 0, 3, 0, "dynamic")
    add_camera("main_cam", 4, 3, 6, 0, 1, 0)

on_start {
    print("game started")
}
on_update(dt) {
    // hook registered and called every step
}
w = simulate(w, 1.5, fps: 60)

create doc = document(hero, skel, wave, intro, w):
    export("scene.nodest")
    export("scene.glb")
"##;
        let out = run_source(src, &tmp, true).expect("full script ok");
        assert!(tmp.join("scene.nodest").is_file());
        assert!(tmp.join("scene.glb").is_file());
        assert_eq!(out.document.rigs[0].bones.len(), 2);
        assert_eq!(out.document.animations[0].name, "wave");
        assert_eq!(out.document.films[0].shots.len(), 1);
        let crate_ent = out.document.world.unwrap().entity("crate").unwrap().clone();
        assert!(crate_ent.body.unwrap().grounded);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
