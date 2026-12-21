//! `node-script`: Backend scripting language (`.ns`) for Node Rust.

pub mod ast;
pub mod lexer;
pub mod parser;
pub mod runtime;
pub mod token;

pub use lexer::tokenize;
pub use parser::parse;
pub use runtime::{RunOutput, Runtime, Value};

use std::path::Path;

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
    run_source(&source, &base_dir, save_exports)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_from_to_syntax_works_standalone_and_as_expr() {
        let tmp = std::env::temp_dir().join("node_script_import_test");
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
"##;
        let out = run_source(src, &tmp, true).expect("run ok");
        assert!(tmp.join("kotak.nodest").is_file());
        assert!(tmp.join("kotak_copy.nodest").is_file());
        assert_eq!(out.document.meshes[0].name, "kotak_emas");
        assert!(out.logs.iter().any(|l| l.contains("Imported 'kotak.obj'")));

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
