//! Tree-walking runtime for Node Script (`.ns`) with built-ins for
//! 3D modeling, rigging, animation/film, 3D games, and `.nodest` asset pipelines.

use crate::ast::{BinOp, Expr, Program, Stmt, UnaryOp};
use nodest_format::{
    auto_skin_mesh, color_mesh, deform_mesh, export_document, import_asset, make_capsule,
    make_cone, make_cube, make_cylinder, make_plane, make_pyramid, make_sphere, make_torus,
    material_mesh, merge_meshes, move_mesh, parse_color_str, rename_mesh, rotate_mesh,
    sample_clip_pose, scale_mesh, AnimationClip, BodyType, BonePose, CameraNode, ColliderAabb,
    FilmSequence, GameEntity, GameWorld, Interpolation, LightNode, Mesh, NodestDocument, Rig,
    RigidBody, TrackProperty,
};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct UserFn {
    pub name: String,
    pub params: Vec<(String, Option<Expr>)>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub enum Value {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,
    List(Vec<Value>),
    Mesh(Mesh),
    Rig(Rig),
    Clip(AnimationClip),
    Film(FilmSequence),
    World(GameWorld),
    Document(NodestDocument),
    Function(UserFn),
}

impl Value {
    pub fn as_f32(&self, label: &str) -> Result<f32, String> {
        match self {
            Value::Int(n) => Ok(*n as f32),
            Value::Float(f) => Ok(*f as f32),
            other => Err(format!("{label} must be a number, got {}", other.type_name())),
        }
    }

    pub fn as_f64(&self, label: &str) -> Result<f64, String> {
        match self {
            Value::Int(n) => Ok(*n as f64),
            Value::Float(f) => Ok(*f),
            other => Err(format!("{label} must be a number, got {}", other.type_name())),
        }
    }

    pub fn as_i64(&self, label: &str) -> Result<i64, String> {
        match self {
            Value::Int(n) => Ok(*n),
            Value::Float(f) => Ok(*f as i64),
            other => Err(format!("{label} must be an integer, got {}", other.type_name())),
        }
    }

    pub fn as_str(&self, label: &str) -> Result<&str, String> {
        match self {
            Value::Str(s) => Ok(s.as_str()),
            other => Err(format!("{label} must be a string, got {}", other.type_name())),
        }
    }

    pub fn as_bool(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Int(n) => *n != 0,
            Value::Float(f) => *f != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::List(l) => !l.is_empty(),
            _ => true,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Str(_) => "string",
            Value::Bool(_) => "bool",
            Value::Null => "null",
            Value::List(_) => "list",
            Value::Mesh(_) => "Mesh",
            Value::Rig(_) => "Rig",
            Value::Clip(_) => "Clip",
            Value::Film(_) => "Film",
            Value::World(_) => "World",
            Value::Document(_) => "Document",
            Value::Function(_) => "fn",
        }
    }

    pub fn display(&self) -> String {
        match self {
            Value::Int(n) => n.to_string(),
            Value::Float(f) => format!("{f}"),
            Value::Str(s) => s.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Null => "null".to_string(),
            Value::List(items) => {
                let inner: Vec<String> = items.iter().map(Value::display).collect();
                format!("[{}]", inner.join(", "))
            }
            Value::Mesh(m) => format!(
                "<Mesh parts={} vertices={} faces={}>",
                m.part_count(),
                m.vertex_count(),
                m.face_count()
            ),
            Value::Rig(r) => format!("<Rig '{}' bones={}>", r.name, r.bones.len()),
            Value::Clip(c) => format!(
                "<Clip '{}' fps={} duration={}s tracks={}>",
                c.name,
                c.fps,
                c.duration,
                c.tracks.len()
            ),
            Value::Film(f) => format!(
                "<Film '{}' fps={} shots={} duration={}s>",
                f.name,
                f.fps,
                f.shots.len(),
                f.total_duration()
            ),
            Value::World(w) => format!(
                "<World '{}' entities={} cameras={} lights={} t={:.2}s>",
                w.name,
                w.entities.len(),
                w.cameras.len(),
                w.lights.len(),
                w.time
            ),
            Value::Document(d) => format!(
                "<Document meshes={} rigs={} clips={} films={}>",
                d.meshes.len(),
                d.rigs.len(),
                d.animations.len(),
                d.films.len()
            ),
            Value::Function(f) => format!("<fn {}>", f.name),
        }
    }
}

enum Flow {
    None,
    Return(Box<Value>),
}

#[derive(Debug, Clone)]
pub struct RunOutput {
    pub document: NodestDocument,
    pub logs: Vec<String>,
    pub exported_files: Vec<PathBuf>,
}

pub struct Runtime {
    pub base_dir: PathBuf,
    pub save_exports: bool,
    pub script_hint: Option<String>,
    pub logs: Vec<String>,
    pub exported_files: Vec<PathBuf>,
    scopes: Vec<HashMap<String, Value>>,
    on_start_hooks: Vec<Vec<Stmt>>,
    on_update_hooks: Vec<(String, Vec<Stmt>)>,
    last_mesh: Option<Mesh>,
    last_rig: Option<Rig>,
    last_clip: Option<AnimationClip>,
    last_film: Option<FilmSequence>,
    last_world: Option<GameWorld>,
    last_doc: Option<NodestDocument>,
}

impl Runtime {
    pub fn new(base_dir: PathBuf, save_exports: bool) -> Self {
        let mut globals = HashMap::new();
        globals.insert("PI".to_string(), Value::Float(PI as f64));
        globals.insert("pi".to_string(), Value::Float(PI as f64));
        globals.insert("TAU".to_string(), Value::Float(TAU as f64));

        Self {
            base_dir,
            save_exports,
            script_hint: None,
            logs: Vec::new(),
            exported_files: Vec::new(),
            scopes: vec![globals],
            on_start_hooks: Vec::new(),
            on_update_hooks: Vec::new(),
            last_mesh: None,
            last_rig: None,
            last_clip: None,
            last_film: None,
            last_world: None,
            last_doc: None,
        }
    }

    pub fn with_script_hint(mut self, hint: impl Into<String>) -> Self {
        self.script_hint = Some(hint.into());
        self
    }

    fn resolve_path(&self, raw: &str) -> PathBuf {
        let p = Path::new(raw);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.base_dir.join(p)
        }
    }

    fn get_var(&self, name: &str) -> Option<Value> {
        for scope in self.scopes.iter().rev() {
            if let Some(v) = scope.get(name) {
                return Some(v.clone());
            }
        }
        None
    }

    fn define_var(&mut self, name: String, value: Value) {
        self.track_latest(&value);
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, value);
        }
    }

    fn assign_var(&mut self, name: &str, value: Value) -> Result<(), String> {
        self.track_latest(&value);
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_string(), value);
                return Ok(());
            }
        }
        Err(format!("Undefined variable '{name}'"))
    }

    fn track_latest(&mut self, val: &Value) {
        match val {
            Value::Mesh(m) => self.last_mesh = Some(m.clone()),
            Value::Rig(r) => self.last_rig = Some(r.clone()),
            Value::Clip(c) => self.last_clip = Some(c.clone()),
            Value::Film(f) => self.last_film = Some(f.clone()),
            Value::World(w) => self.last_world = Some(w.clone()),
            Value::Document(d) => self.last_doc = Some(d.clone()),
            _ => {}
        }
    }

    pub fn build_document(&self) -> NodestDocument {
        if let Some(ref d) = self.last_doc {
            return d.clone();
        }
        NodestDocument {
            meshes: self
                .last_mesh
                .as_ref()
                .map(|m| m.parts.clone())
                .unwrap_or_default(),
            rigs: self.last_rig.iter().cloned().collect(),
            animations: self.last_clip.iter().cloned().collect(),
            films: self.last_film.iter().cloned().collect(),
            world: self.last_world.clone(),
            ..Default::default()
        }
    }

    pub fn execute(&mut self, program: &Program) -> Result<RunOutput, String> {
        for stmt in &program.stmts {
            if let Flow::Return(_) = self.exec_stmt(stmt)? {
                break;
            }
        }
        Ok(RunOutput {
            document: self.build_document(),
            logs: self.logs.clone(),
            exported_files: self.exported_files.clone(),
        })
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<Flow, String> {
        for s in stmts {
            let flow = self.exec_stmt(s)?;
            if matches!(flow, Flow::Return(_)) {
                return Ok(flow);
            }
        }
        Ok(Flow::None)
    }

    fn exec_import(&mut self, source: &str, from_format: &str, target: &str) -> Result<Value, String> {
        let target_path = self.resolve_path(target);
        if !target_path.is_file() {
            let hint = self.script_hint.as_deref().unwrap_or("<file.ns>");
            return Err(format!(
                "Imported asset '{}' has not been generated yet (from '{}' as {}). Run `node import {}` (or `node-rust import {}`) first.",
                target, source, from_format, hint, hint
            ));
        }
        let doc = NodestDocument::load_nodest(&target_path)?;
        let msg = format!(
            "Loaded imported asset '{}' ({} parts, {} verts, {} faces)",
            target,
            doc.meshes.len(),
            doc.total_vertices(),
            doc.total_faces()
        );
        self.logs.push(msg);

        self.last_doc = None;
        if !doc.rigs.is_empty() {
            self.last_rig = doc.rigs.first().cloned();
        }
        if !doc.animations.is_empty() {
            self.last_clip = doc.animations.first().cloned();
        }
        if !doc.films.is_empty() {
            self.last_film = doc.films.first().cloned();
        }
        if let Some(ref w) = doc.world {
            self.last_world = Some(w.clone());
        }
        let mesh = doc.to_mesh();
        self.last_mesh = Some(mesh.clone());
        Ok(Value::Mesh(mesh))
    }

    fn exec_stmt(&mut self, stmt: &Stmt) -> Result<Flow, String> {
        match stmt {
            Stmt::Let { name, value, .. } => {
                let v = self.eval_expr(value)?;
                self.define_var(name.clone(), v);
                Ok(Flow::None)
            }
            Stmt::Assign { name, value, .. } => {
                let v = self.eval_expr(value)?;
                self.assign_var(name, v)?;
                Ok(Flow::None)
            }
            Stmt::Import {
                source,
                from_format,
                target,
                ..
            } => {
                let val = self.exec_import(source, from_format, target)?;
                let stem = Path::new(target)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("imported");
                let var_name = sanitize_var_name(stem);
                self.define_var(var_name, val);
                Ok(Flow::None)
            }
            Stmt::Fn {
                name, params, body, ..
            } => {
                let f = Value::Function(UserFn {
                    name: name.clone(),
                    params: params.clone(),
                    body: body.clone(),
                });
                self.define_var(name.clone(), f);
                Ok(Flow::None)
            }
            Stmt::OnStart { body, .. } => {
                self.on_start_hooks.push(body.clone());
                self.logs.push("Registered on_start hook".to_string());
                Ok(Flow::None)
            }
            Stmt::OnUpdate { dt_param, body, .. } => {
                self.on_update_hooks.push((dt_param.clone(), body.clone()));
                self.logs
                    .push(format!("Registered on_update({dt_param}) hook"));
                Ok(Flow::None)
            }
            Stmt::If {
                branches,
                else_body,
                ..
            } => {
                for (cond, body) in branches {
                    if self.eval_expr(cond)?.as_bool() {
                        return self.exec_block(body);
                    }
                }
                if let Some(eb) = else_body {
                    return self.exec_block(eb);
                }
                Ok(Flow::None)
            }
            Stmt::ForRange {
                var,
                start,
                end,
                inclusive,
                body,
                ..
            } => {
                let s = self.eval_expr(start)?.as_i64("range start")?;
                let e = self.eval_expr(end)?.as_i64("range end")?;
                let limit = if *inclusive { e + 1 } else { e };
                for idx in s..limit {
                    self.scopes.push(HashMap::new());
                    self.scopes.last_mut().unwrap().insert(var.clone(), Value::Int(idx));
                    let flow = self.exec_block(body)?;
                    self.scopes.pop();
                    if matches!(flow, Flow::Return(_)) {
                        return Ok(flow);
                    }
                }
                Ok(Flow::None)
            }
            Stmt::ForEach {
                var,
                iterable,
                body,
                ..
            } => {
                let list = match self.eval_expr(iterable)? {
                    Value::List(items) => items,
                    other => return Err(format!("for-in expects a list, got {}", other.type_name())),
                };
                for item in list {
                    self.scopes.push(HashMap::new());
                    self.scopes.last_mut().unwrap().insert(var.clone(), item);
                    let flow = self.exec_block(body)?;
                    self.scopes.pop();
                    if matches!(flow, Flow::Return(_)) {
                        return Ok(flow);
                    }
                }
                Ok(Flow::None)
            }
            Stmt::Return { value, .. } => {
                let v = match value {
                    Some(e) => self.eval_expr(e)?,
                    None => Value::Null,
                };
                Ok(Flow::Return(Box::new(v)))
            }
            Stmt::Expr { expr, .. } => {
                let v = self.eval_expr(expr)?;
                self.track_latest(&v);
                Ok(Flow::None)
            }
        }
    }

    fn eval_expr(&mut self, expr: &Expr) -> Result<Value, String> {
        match expr {
            Expr::Int(n) => Ok(Value::Int(*n)),
            Expr::Float(f) => Ok(Value::Float(*f)),
            Expr::Str(s) => Ok(Value::Str(s.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Null => Ok(Value::Null),
            Expr::Ident(name, span) => self
                .get_var(name)
                .ok_or_else(|| format!("Line {}: Undefined variable '{name}'", span.line)),
            Expr::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for it in items {
                    out.push(self.eval_expr(it)?);
                }
                Ok(Value::List(out))
            }
            Expr::Unary { op, expr, .. } => {
                let v = self.eval_expr(expr)?;
                match op {
                    UnaryOp::Neg => match v {
                        Value::Int(n) => Ok(Value::Int(-n)),
                        Value::Float(f) => Ok(Value::Float(-f)),
                        _ => Err("Unary '-' requires a number".to_string()),
                    },
                    UnaryOp::Not => Ok(Value::Bool(!v.as_bool())),
                }
            }
            Expr::Binary { op, lhs, rhs, .. } => {
                let a = self.eval_expr(lhs)?;
                let b = self.eval_expr(rhs)?;
                self.eval_binary(*op, a, b)
            }
            Expr::Index { target, index, .. } => {
                let t = self.eval_expr(target)?;
                let idx = self.eval_expr(index)?.as_i64("list index")?;
                match t {
                    Value::List(items) => {
                        let len = items.len() as i64;
                        let real = if idx < 0 { len + idx } else { idx };
                        if real < 0 || real >= len {
                            return Err(format!("List index {idx} out of range (len={len})"));
                        }
                        Ok(items[real as usize].clone())
                    }
                    other => Err(format!("Cannot index into {}", other.type_name())),
                }
            }
            Expr::Import {
                source,
                from_format,
                target,
                ..
            } => self.exec_import(source, from_format, target),
            Expr::Call {
                callee,
                pos_args,
                named_args,
                span,
            } => {
                let mut pos = Vec::with_capacity(pos_args.len());
                for a in pos_args {
                    pos.push(self.eval_expr(a)?);
                }
                let mut named = HashMap::new();
                for (k, v) in named_args {
                    named.insert(k.clone(), self.eval_expr(v)?);
                }
                self.call_func(callee, pos, named, span.line)
            }
            Expr::Pipe {
                input,
                callee,
                pos_args,
                named_args,
                span,
            } => {
                let first = self.eval_expr(input)?;
                let mut pos = Vec::with_capacity(pos_args.len() + 1);
                pos.push(first);
                for a in pos_args {
                    pos.push(self.eval_expr(a)?);
                }
                let mut named = HashMap::new();
                for (k, v) in named_args {
                    named.insert(k.clone(), self.eval_expr(v)?);
                }
                self.call_func(callee, pos, named, span.line)
            }
        }
    }

    fn eval_binary(&self, op: BinOp, a: Value, b: Value) -> Result<Value, String> {
        match op {
            BinOp::Add => match (a, b) {
                (Value::Int(x), Value::Int(y)) => Ok(Value::Int(x + y)),
                (Value::Float(x), Value::Float(y)) => Ok(Value::Float(x + y)),
                (Value::Int(x), Value::Float(y)) => Ok(Value::Float(x as f64 + y)),
                (Value::Float(x), Value::Int(y)) => Ok(Value::Float(x + y as f64)),
                (Value::Str(x), Value::Str(y)) => Ok(Value::Str(x + &y)),
                (Value::List(mut x), Value::List(y)) => {
                    x.extend(y);
                    Ok(Value::List(x))
                }
                (Value::Mesh(x), Value::Mesh(y)) => Ok(Value::Mesh(merge_meshes(&[x, y]))),
                (l, r) => Err(format!("Cannot add {} and {}", l.type_name(), r.type_name())),
            },
            BinOp::Sub => match (a, b) {
                (Value::Int(x), Value::Int(y)) => Ok(Value::Int(x - y)),
                (x, y) => Ok(Value::Float(x.as_f64("lhs")? - y.as_f64("rhs")?)),
            },
            BinOp::Mul => match (a, b) {
                (Value::Int(x), Value::Int(y)) => Ok(Value::Int(x * y)),
                (x, y) => Ok(Value::Float(x.as_f64("lhs")? * y.as_f64("rhs")?)),
            },
            BinOp::Div => {
                let d = b.as_f64("divisor")?;
                if d.abs() < 1e-12 {
                    return Err("Division by zero".to_string());
                }
                Ok(Value::Float(a.as_f64("dividend")? / d))
            }
            BinOp::Mod => {
                let d = b.as_f64("divisor")?;
                if d.abs() < 1e-12 {
                    return Err("Modulo by zero".to_string());
                }
                Ok(Value::Float(a.as_f64("dividend")? % d))
            }
            BinOp::Eq => Ok(Value::Bool(values_eq(&a, &b))),
            BinOp::Ne => Ok(Value::Bool(!values_eq(&a, &b))),
            BinOp::Lt => Ok(Value::Bool(a.as_f64("lhs")? < b.as_f64("rhs")?)),
            BinOp::Le => Ok(Value::Bool(a.as_f64("lhs")? <= b.as_f64("rhs")?)),
            BinOp::Gt => Ok(Value::Bool(a.as_f64("lhs")? > b.as_f64("rhs")?)),
            BinOp::Ge => Ok(Value::Bool(a.as_f64("lhs")? >= b.as_f64("rhs")?)),
            BinOp::And => Ok(Value::Bool(a.as_bool() && b.as_bool())),
            BinOp::Or => Ok(Value::Bool(a.as_bool() || b.as_bool())),
        }
    }

    fn call_func(
        &mut self,
        name: &str,
        pos: Vec<Value>,
        named: HashMap<String, Value>,
        line: usize,
    ) -> Result<Value, String> {
        if let Some(Value::Function(user_fn)) = self.get_var(name) {
            self.scopes.push(HashMap::new());
            for (i, (pname, default_expr)) in user_fn.params.iter().enumerate() {
                let val = if let Some(v) = pos.get(i) {
                    v.clone()
                } else if let Some(v) = named.get(pname) {
                    v.clone()
                } else if let Some(def) = default_expr {
                    self.eval_expr(def)?
                } else {
                    self.scopes.pop();
                    return Err(format!("Line {line}: Missing argument '{pname}' for fn '{name}'"));
                };
                self.scopes.last_mut().unwrap().insert(pname.clone(), val);
            }
            let flow = self.exec_block(&user_fn.body)?;
            self.scopes.pop();
            return Ok(match flow {
                Flow::Return(v) => *v,
                Flow::None => Value::Null,
            });
        }

        let res = self.call_builtin(name, pos, named);
        res.map_err(|e| format!("Line {line}: {e}"))
    }

    fn call_builtin(
        &mut self,
        name: &str,
        pos: Vec<Value>,
        named: HashMap<String, Value>,
    ) -> Result<Value, String> {
        let get_arg = |idx: usize, key: &str| -> Option<&Value> {
            named.get(key).or_else(|| pos.get(idx))
        };
        let req_mesh = |idx: usize, key: &str| -> Result<Mesh, String> {
            match get_arg(idx, key) {
                Some(Value::Mesh(m)) => Ok(m.clone()),
                Some(other) => Err(format!("{name}() expects Mesh, got {}", other.type_name())),
                None => Err(format!("{name}() missing Mesh argument")),
            }
        };

        match name {
            // ---------------- 3D Primitives ----------------
            "cube" => {
                let size = get_arg(0, "size").map(|v| v.as_f32("size")).transpose()?;
                let w = if let Some(v) = named.get("width") {
                    v.as_f32("width")?
                } else if pos.len() >= 3 {
                    pos[0].as_f32("width")?
                } else {
                    size.unwrap_or(1.0)
                };
                let h = if let Some(v) = named.get("height") {
                    v.as_f32("height")?
                } else if pos.len() >= 3 {
                    pos[1].as_f32("height")?
                } else {
                    size.unwrap_or(1.0)
                };
                let d = if let Some(v) = named.get("depth") {
                    v.as_f32("depth")?
                } else if pos.len() >= 3 {
                    pos[2].as_f32("depth")?
                } else {
                    size.unwrap_or(1.0)
                };
                Ok(Value::Mesh(make_cube(w, h, d)))
            }
            "sphere" => {
                let r = get_arg(0, "radius").map(|v| v.as_f32("radius")).transpose()?.unwrap_or(1.0);
                let seg = get_arg(1, "segments").map(|v| v.as_i64("segments")).transpose()?.unwrap_or(16).max(3) as usize;
                let rng = get_arg(2, "rings").map(|v| v.as_i64("rings")).transpose()?.unwrap_or(12).max(2) as usize;
                Ok(Value::Mesh(make_sphere(r, seg, rng)))
            }
            "cylinder" => {
                let r = get_arg(0, "radius").map(|v| v.as_f32("radius")).transpose()?.unwrap_or(1.0);
                let h = get_arg(1, "height").map(|v| v.as_f32("height")).transpose()?.unwrap_or(2.0);
                let seg = get_arg(2, "segments").map(|v| v.as_i64("segments")).transpose()?.unwrap_or(24).max(3) as usize;
                let rt = get_arg(3, "radius_top")
                    .filter(|v| !matches!(v, Value::Null))
                    .map(|v| v.as_f32("radius_top"))
                    .transpose()?
                    .unwrap_or(r);
                Ok(Value::Mesh(make_cylinder(r, rt, h, seg)))
            }
            "cone" => {
                let r = get_arg(0, "radius").map(|v| v.as_f32("radius")).transpose()?.unwrap_or(1.0);
                let h = get_arg(1, "height").map(|v| v.as_f32("height")).transpose()?.unwrap_or(2.0);
                let seg = get_arg(2, "segments").map(|v| v.as_i64("segments")).transpose()?.unwrap_or(24).max(3) as usize;
                Ok(Value::Mesh(make_cone(r, h, seg)))
            }
            "pyramid" => {
                let base = get_arg(0, "base").map(|v| v.as_f32("base")).transpose()?.unwrap_or(1.0);
                let h = get_arg(1, "height").map(|v| v.as_f32("height")).transpose()?.unwrap_or(1.0);
                let sides = get_arg(2, "sides").map(|v| v.as_i64("sides")).transpose()?.unwrap_or(4).max(3) as usize;
                Ok(Value::Mesh(make_pyramid(base, h, sides)))
            }
            "plane" => {
                let w = get_arg(0, "width").map(|v| v.as_f32("width")).transpose()?.unwrap_or(1.0);
                let d = get_arg(1, "depth").map(|v| v.as_f32("depth")).transpose()?.unwrap_or(1.0);
                let sub = get_arg(2, "subdivisions").map(|v| v.as_i64("subdivisions")).transpose()?.unwrap_or(1).max(1) as usize;
                Ok(Value::Mesh(make_plane(w, d, sub)))
            }
            "capsule" => {
                let r = get_arg(0, "radius").map(|v| v.as_f32("radius")).transpose()?.unwrap_or(0.5);
                let h = get_arg(1, "height").map(|v| v.as_f32("height")).transpose()?.unwrap_or(1.0);
                let seg = get_arg(2, "segments").map(|v| v.as_i64("segments")).transpose()?.unwrap_or(16).max(6) as usize;
                let rng = get_arg(3, "rings").map(|v| v.as_i64("rings")).transpose()?.unwrap_or(6).max(2) as usize;
                Ok(Value::Mesh(make_capsule(r, h, seg, rng)))
            }
            "torus" => {
                let maj = get_arg(0, "major").map(|v| v.as_f32("major")).transpose()?.unwrap_or(1.5);
                let min_r = get_arg(1, "minor").map(|v| v.as_f32("minor")).transpose()?.unwrap_or(0.4);
                let us = get_arg(2, "segments").map(|v| v.as_i64("segments")).transpose()?.unwrap_or(24).max(6) as usize;
                let vs = get_arg(3, "tube_segments").map(|v| v.as_i64("tube_segments")).transpose()?.unwrap_or(12).max(4) as usize;
                Ok(Value::Mesh(make_torus(maj, min_r, us, vs)))
            }

            // ---------------- Transforms & Styling ----------------
            "move" | "translate" => {
                let m = req_mesh(0, "mesh")?;
                let x = get_arg(1, "x").map(|v| v.as_f32("x")).transpose()?.unwrap_or(0.0);
                let y = get_arg(2, "y").map(|v| v.as_f32("y")).transpose()?.unwrap_or(0.0);
                let z = get_arg(3, "z").map(|v| v.as_f32("z")).transpose()?.unwrap_or(0.0);
                Ok(Value::Mesh(move_mesh(&m, x, y, z)))
            }
            "rotate" => {
                let m = req_mesh(0, "mesh")?;
                let x = get_arg(1, "x").map(|v| v.as_f32("x")).transpose()?.unwrap_or(0.0);
                let y = get_arg(2, "y").map(|v| v.as_f32("y")).transpose()?.unwrap_or(0.0);
                let z = get_arg(3, "z").map(|v| v.as_f32("z")).transpose()?.unwrap_or(0.0);
                Ok(Value::Mesh(rotate_mesh(&m, x, y, z)))
            }
            "scale" => {
                let m = req_mesh(0, "mesh")?;
                let x = get_arg(1, "x").map(|v| v.as_f32("x")).transpose()?.unwrap_or(1.0);
                let y = get_arg(2, "y").filter(|v| !matches!(v, Value::Null)).map(|v| v.as_f32("y")).transpose()?.unwrap_or(x);
                let z = get_arg(3, "z").filter(|v| !matches!(v, Value::Null)).map(|v| v.as_f32("z")).transpose()?.unwrap_or(x);
                Ok(Value::Mesh(scale_mesh(&m, x, y, z)))
            }
            "color" => {
                let m = req_mesh(0, "mesh")?;
                let rgb = if let Some(Value::Str(s)) = get_arg(1, "hex") {
                    parse_color_str(s)?
                } else {
                    let r = get_arg(1, "r").map(|v| v.as_f32("r")).transpose()?.unwrap_or(1.0);
                    let g = get_arg(2, "g").map(|v| v.as_f32("g")).transpose()?.unwrap_or(1.0);
                    let b = get_arg(3, "b").map(|v| v.as_f32("b")).transpose()?.unwrap_or(1.0);
                    if r > 1.0 || g > 1.0 || b > 1.0 {
                        [r / 255.0, g / 255.0, b / 255.0]
                    } else {
                        [r, g, b]
                    }
                };
                Ok(Value::Mesh(color_mesh(&m, rgb)))
            }
            "material" => {
                let m = req_mesh(0, "mesh")?;
                let path = get_arg(1, "path").ok_or("material() requires path")?.as_str("path")?.to_string();
                let s = get_arg(2, "scale").map(|v| v.as_f32("scale")).transpose()?.unwrap_or(1.0);
                let rx = named.get("repeat_x").map(|v| v.as_f32("repeat_x")).transpose()?.unwrap_or(s);
                let ry = named.get("repeat_y").map(|v| v.as_f32("repeat_y")).transpose()?.unwrap_or(s);
                Ok(Value::Mesh(material_mesh(&m, path, rx, ry)))
            }
            "name" => {
                let m = req_mesh(0, "mesh")?;
                let label = get_arg(1, "label").ok_or("name() requires label")?.as_str("label")?;
                Ok(Value::Mesh(rename_mesh(&m, label)))
            }
            "merge" => {
                let mut meshes = Vec::new();
                for item in pos {
                    flatten_meshes(item, &mut meshes)?;
                }
                Ok(Value::Mesh(merge_meshes(&meshes)))
            }
            "info" => {
                if let Some(v) = pos.first() {
                    self.logs.push(v.display());
                    Ok(v.clone())
                } else {
                    Ok(Value::Null)
                }
            }
            "load" => {
                let path_s = get_arg(0, "filename").ok_or("load() requires filename")?.as_str("filename")?;
                let p = self.resolve_path(path_s);
                let doc = import_asset(&p, "auto")?;
                Ok(Value::Mesh(doc.to_mesh()))
            }

            // ---------------- Rigging ----------------
            "rig" => {
                let rname = get_arg(0, "name").map(|v| v.as_str("name")).transpose()?.unwrap_or("rig");
                let r = Rig::new(rname);
                self.last_rig = Some(r.clone());
                Ok(Value::Rig(r))
            }
            "add_bone" => {
                let mut r = match get_arg(0, "rig") {
                    Some(Value::Rig(r)) => r.clone(),
                    _ => return Err("add_bone() expects a Rig as first arg".to_string()),
                };
                let bname = get_arg(1, "name").ok_or("add_bone() requires bone name")?.as_str("name")?.to_string();
                let parent = get_arg(2, "parent").and_then(|v| match v {
                    Value::Str(s) if !s.is_empty() => Some(s.as_str()),
                    _ => None,
                });
                let x = get_arg(3, "x").map(|v| v.as_f32("x")).transpose()?.unwrap_or(0.0);
                let y = get_arg(4, "y").map(|v| v.as_f32("y")).transpose()?.unwrap_or(0.0);
                let z = get_arg(5, "z").map(|v| v.as_f32("z")).transpose()?.unwrap_or(0.0);
                let length = get_arg(6, "length").map(|v| v.as_f32("length")).transpose()?.unwrap_or(1.0);
                r.add_bone(bname, parent, [x, y, z], length)?;
                self.last_rig = Some(r.clone());
                Ok(Value::Rig(r))
            }
            "bind_rig" => {
                let m = req_mesh(0, "mesh")?;
                let r = match get_arg(1, "rig") {
                    Some(Value::Rig(r)) => r.clone(),
                    _ => return Err("bind_rig() expects a Rig as second arg".to_string()),
                };
                let skinned = auto_skin_mesh(&m, &r);
                self.last_mesh = Some(skinned.clone());
                self.last_rig = Some(r);
                Ok(Value::Mesh(skinned))
            }
            "pose_bone" => {
                let m = req_mesh(0, "mesh")?;
                let r = match get_arg(1, "rig") {
                    Some(Value::Rig(r)) => r,
                    _ => return Err("pose_bone() expects a Rig as second arg".to_string()),
                };
                let bone = get_arg(2, "bone").ok_or("pose_bone() requires bone name")?.as_str("bone")?;
                let rx = get_arg(3, "rx").map(|v| v.as_f32("rx")).transpose()?.unwrap_or(0.0);
                let ry = get_arg(4, "ry").map(|v| v.as_f32("ry")).transpose()?.unwrap_or(0.0);
                let rz = get_arg(5, "rz").map(|v| v.as_f32("rz")).transpose()?.unwrap_or(0.0);
                let mut pose = HashMap::new();
                pose.insert(
                    bone.to_string(),
                    BonePose {
                        position: None,
                        rotation: Some([rx, ry, rz]),
                        scale: None,
                    },
                );
                Ok(Value::Mesh(deform_mesh(&m, r, &pose)))
            }
            "deform" => {
                let m = req_mesh(0, "mesh")?;
                let r = match get_arg(1, "rig") {
                    Some(Value::Rig(r)) => r,
                    _ => return Err("deform() expects a Rig".to_string()),
                };
                let c = match get_arg(2, "clip") {
                    Some(Value::Clip(c)) => c,
                    _ => return Err("deform() expects a Clip".to_string()),
                };
                let t = get_arg(3, "time").map(|v| v.as_f32("time")).transpose()?.unwrap_or(0.0);
                let pose = sample_clip_pose(c, t);
                Ok(Value::Mesh(deform_mesh(&m, r, &pose)))
            }

            // ---------------- Animation & Film ----------------
            "clip" => {
                let cname = get_arg(0, "name").map(|v| v.as_str("name")).transpose()?.unwrap_or("clip");
                let fps = get_arg(1, "fps").map(|v| v.as_f32("fps")).transpose()?.unwrap_or(30.0);
                let dur = get_arg(2, "duration").map(|v| v.as_f32("duration")).transpose()?.unwrap_or(2.0);
                let looping = get_arg(3, "looping").map(Value::as_bool).unwrap_or(true);
                let c = AnimationClip::new(cname, fps, dur, looping);
                self.last_clip = Some(c.clone());
                Ok(Value::Clip(c))
            }
            "keyframe" => {
                let mut c = match get_arg(0, "clip") {
                    Some(Value::Clip(c)) => c.clone(),
                    _ => return Err("keyframe() expects a Clip".to_string()),
                };
                let target = get_arg(1, "target").ok_or("keyframe() requires target")?.as_str("target")?;
                let prop_s = get_arg(2, "prop").ok_or("keyframe() requires property")?.as_str("prop")?;
                let prop = match prop_s.to_ascii_lowercase().as_str() {
                    "position" | "pos" => TrackProperty::Position,
                    "rotation" | "rot" => TrackProperty::Rotation,
                    "scale" | "scl" => TrackProperty::Scale,
                    "fov" | "camera_fov" => TrackProperty::CameraFov,
                    other => return Err(format!("Unknown track property '{other}'")),
                };
                let time = get_arg(3, "time").ok_or("keyframe() requires time")?.as_f32("time")?;
                let x = get_arg(4, "x").map(|v| v.as_f32("x")).transpose()?.unwrap_or(0.0);
                let y = get_arg(5, "y").map(|v| v.as_f32("y")).transpose()?.unwrap_or(0.0);
                let z = get_arg(6, "z").map(|v| v.as_f32("z")).transpose()?.unwrap_or(0.0);
                let interp = match get_arg(7, "interp").and_then(|v| match v {
                    Value::Str(s) => Some(s.to_ascii_lowercase()),
                    _ => None,
                }) {
                    Some(s) if s == "step" => Interpolation::Step,
                    Some(s) if s == "smooth" => Interpolation::Smooth,
                    _ => Interpolation::Linear,
                };
                c.add_keyframe(target, prop, time, [x, y, z], interp);
                self.last_clip = Some(c.clone());
                Ok(Value::Clip(c))
            }
            "film" => {
                let fname = get_arg(0, "name").map(|v| v.as_str("name")).transpose()?.unwrap_or("film");
                let fps = get_arg(1, "fps").map(|v| v.as_f32("fps")).transpose()?.unwrap_or(24.0);
                let f = FilmSequence::new(fname, fps);
                self.last_film = Some(f.clone());
                Ok(Value::Film(f))
            }
            "add_shot" => {
                let mut f = match get_arg(0, "film") {
                    Some(Value::Film(f)) => f.clone(),
                    _ => return Err("add_shot() expects a Film".to_string()),
                };
                let sname = get_arg(1, "name").ok_or("add_shot() requires shot name")?.as_str("name")?;
                let cam = get_arg(2, "camera").ok_or("add_shot() requires camera name")?.as_str("camera")?;
                let start = get_arg(3, "start").map(|v| v.as_f32("start")).transpose()?.unwrap_or(0.0);
                let end = get_arg(4, "end").map(|v| v.as_f32("end")).transpose()?.unwrap_or(start + 3.0);
                let transition = get_arg(5, "transition").map(|v| v.as_str("transition")).transpose()?.unwrap_or("cut");
                f.add_shot(sname, cam, start, end, transition);
                self.last_film = Some(f.clone());
                Ok(Value::Film(f))
            }

            // ---------------- 3D Game World ----------------
            "world" => {
                let wname = get_arg(0, "name").map(|v| v.as_str("name")).transpose()?.unwrap_or("world");
                let grav = get_arg(1, "gravity").map(|v| v.as_f32("gravity")).transpose()?.unwrap_or(-9.81);
                let w = GameWorld::new(wname, grav);
                self.last_world = Some(w.clone());
                Ok(Value::World(w))
            }
            "spawn" => {
                let mut w = match get_arg(0, "world") {
                    Some(Value::World(w)) => w.clone(),
                    _ => return Err("spawn() expects a World".to_string()),
                };
                let ename = get_arg(1, "name").ok_or("spawn() requires entity name")?.as_str("name")?.to_string();
                let mesh_opt = match get_arg(2, "mesh") {
                    Some(Value::Mesh(m)) => {
                        let part_name = m.parts.first().map(|p| p.name.clone()).unwrap_or_else(|| ename.clone());
                        Some(part_name)
                    }
                    Some(Value::Str(s)) => Some(s.clone()),
                    _ => None,
                };
                let x = get_arg(3, "x").map(|v| v.as_f32("x")).transpose()?.unwrap_or(0.0);
                let y = get_arg(4, "y").map(|v| v.as_f32("y")).transpose()?.unwrap_or(0.0);
                let z = get_arg(5, "z").map(|v| v.as_f32("z")).transpose()?.unwrap_or(0.0);
                let body_type = match get_arg(6, "body").and_then(|v| match v {
                    Value::Str(s) => Some(s.to_ascii_lowercase()),
                    _ => None,
                }) {
                    Some(s) if s == "dynamic" => BodyType::Dynamic,
                    Some(s) if s == "kinematic" => BodyType::Kinematic,
                    _ => BodyType::Static,
                };
                let mass = get_arg(7, "mass").map(|v| v.as_f32("mass")).transpose()?.unwrap_or(1.0);
                let half_ext = match get_arg(2, "mesh") {
                    Some(Value::Mesh(m)) => {
                        let sz = m.size();
                        [(sz[0] * 0.5).max(0.05), (sz[1] * 0.5).max(0.05), (sz[2] * 0.5).max(0.05)]
                    }
                    _ => [0.5, 0.5, 0.5],
                };
                let rig_name = get_arg(8, "rig").and_then(|v| match v {
                    Value::Rig(r) => Some(r.name.clone()),
                    Value::Str(s) => Some(s.clone()),
                    _ => None,
                });
                w.entities.push(GameEntity {
                    name: ename,
                    mesh_name: mesh_opt,
                    rig_name,
                    position: [x, y, z],
                    rotation: [0.0; 3],
                    scale: [1.0; 3],
                    body: Some(RigidBody {
                        body_type,
                        mass,
                        ..Default::default()
                    }),
                    collider: Some(ColliderAabb {
                        half_extents: half_ext,
                        offset: [0.0; 3],
                    }),
                    tags: Vec::new(),
                });
                self.last_world = Some(w.clone());
                Ok(Value::World(w))
            }
            "set_pos" => {
                let mut w = match get_arg(0, "world") {
                    Some(Value::World(w)) => w.clone(),
                    _ => return Err("set_pos() expects a World".to_string()),
                };
                let ename = get_arg(1, "name").ok_or("set_pos() requires entity name")?.as_str("name")?;
                let x = get_arg(2, "x").map(|v| v.as_f32("x")).transpose()?.unwrap_or(0.0);
                let y = get_arg(3, "y").map(|v| v.as_f32("y")).transpose()?.unwrap_or(0.0);
                let z = get_arg(4, "z").map(|v| v.as_f32("z")).transpose()?.unwrap_or(0.0);
                if let Some(ent) = w.entity_mut(ename) {
                    ent.position = [x, y, z];
                }
                self.last_world = Some(w.clone());
                Ok(Value::World(w))
            }
            "get_pos" => {
                let w = match get_arg(0, "world") {
                    Some(Value::World(w)) => w,
                    _ => return Err("get_pos() expects a World".to_string()),
                };
                let ename = get_arg(1, "name").ok_or("get_pos() requires entity name")?.as_str("name")?;
                let ent = w.entity(ename).ok_or_else(|| format!("Entity '{ename}' not found"))?;
                Ok(Value::List(vec![
                    Value::Float(ent.position[0] as f64),
                    Value::Float(ent.position[1] as f64),
                    Value::Float(ent.position[2] as f64),
                ]))
            }
            "set_rot" => {
                let mut w = match get_arg(0, "world") {
                    Some(Value::World(w)) => w.clone(),
                    _ => return Err("set_rot() expects a World".to_string()),
                };
                let ename = get_arg(1, "name").ok_or("set_rot() requires entity name")?.as_str("name")?;
                let x = get_arg(2, "rx").map(|v| v.as_f32("rx")).transpose()?.unwrap_or(0.0);
                let y = get_arg(3, "ry").map(|v| v.as_f32("ry")).transpose()?.unwrap_or(0.0);
                let z = get_arg(4, "rz").map(|v| v.as_f32("rz")).transpose()?.unwrap_or(0.0);
                if let Some(ent) = w.entity_mut(ename) {
                    ent.rotation = [x, y, z];
                }
                self.last_world = Some(w.clone());
                Ok(Value::World(w))
            }
            "set_vel" => {
                let mut w = match get_arg(0, "world") {
                    Some(Value::World(w)) => w.clone(),
                    _ => return Err("set_vel() expects a World".to_string()),
                };
                let ename = get_arg(1, "name").ok_or("set_vel() requires entity name")?.as_str("name")?;
                let x = get_arg(2, "vx").map(|v| v.as_f32("vx")).transpose()?.unwrap_or(0.0);
                let y = get_arg(3, "vy").map(|v| v.as_f32("vy")).transpose()?.unwrap_or(0.0);
                let z = get_arg(4, "vz").map(|v| v.as_f32("vz")).transpose()?.unwrap_or(0.0);
                if let Some(ent) = w.entity_mut(ename) {
                    if let Some(ref mut body) = ent.body {
                        body.velocity = [x, y, z];
                    }
                }
                self.last_world = Some(w.clone());
                Ok(Value::World(w))
            }
            "add_camera" => {
                let mut w = match get_arg(0, "world") {
                    Some(Value::World(w)) => w.clone(),
                    _ => return Err("add_camera() expects a World".to_string()),
                };
                let cname = get_arg(1, "name").ok_or("add_camera() requires name")?.as_str("name")?.to_string();
                let x = get_arg(2, "x").map(|v| v.as_f32("x")).transpose()?.unwrap_or(0.0);
                let y = get_arg(3, "y").map(|v| v.as_f32("y")).transpose()?.unwrap_or(2.0);
                let z = get_arg(4, "z").map(|v| v.as_f32("z")).transpose()?.unwrap_or(6.0);
                let tx = get_arg(5, "tx").map(|v| v.as_f32("tx")).transpose()?.unwrap_or(0.0);
                let ty = get_arg(6, "ty").map(|v| v.as_f32("ty")).transpose()?.unwrap_or(0.0);
                let tz = get_arg(7, "tz").map(|v| v.as_f32("tz")).transpose()?.unwrap_or(0.0);
                let fov = get_arg(8, "fov").map(|v| v.as_f32("fov")).transpose()?.unwrap_or(60.0);
                w.cameras.push(CameraNode {
                    name: cname,
                    position: [x, y, z],
                    target: [tx, ty, tz],
                    fov_deg: fov,
                });
                self.last_world = Some(w.clone());
                Ok(Value::World(w))
            }
            "add_light" => {
                let mut w = match get_arg(0, "world") {
                    Some(Value::World(w)) => w.clone(),
                    _ => return Err("add_light() expects a World".to_string()),
                };
                let lname = get_arg(1, "name").ok_or("add_light() requires name")?.as_str("name")?.to_string();
                let kind = get_arg(2, "kind").map(|v| v.as_str("kind")).transpose()?.unwrap_or("directional").to_string();
                let x = get_arg(3, "x").map(|v| v.as_f32("x")).transpose()?.unwrap_or(5.0);
                let y = get_arg(4, "y").map(|v| v.as_f32("y")).transpose()?.unwrap_or(10.0);
                let z = get_arg(5, "z").map(|v| v.as_f32("z")).transpose()?.unwrap_or(5.0);
                let intensity = get_arg(6, "intensity").map(|v| v.as_f32("intensity")).transpose()?.unwrap_or(1.0);
                w.lights.push(LightNode {
                    name: lname,
                    kind,
                    position: [x, y, z],
                    color: [1.0, 1.0, 1.0],
                    intensity,
                });
                self.last_world = Some(w.clone());
                Ok(Value::World(w))
            }
            "step_physics" => {
                let mut w = match get_arg(0, "world") {
                    Some(Value::World(w)) => w.clone(),
                    _ => return Err("step_physics() expects a World".to_string()),
                };
                let dt = get_arg(1, "dt").map(|v| v.as_f32("dt")).transpose()?.unwrap_or(1.0 / 60.0);
                w.step_physics(dt);
                self.last_world = Some(w.clone());
                Ok(Value::World(w))
            }
            "simulate" => {
                let mut w = match get_arg(0, "world") {
                    Some(Value::World(w)) => w.clone(),
                    _ => return Err("simulate() expects a World".to_string()),
                };
                let seconds = get_arg(1, "seconds").map(|v| v.as_f32("seconds")).transpose()?.unwrap_or(1.0).max(0.0);
                let fps = get_arg(2, "fps").map(|v| v.as_f32("fps")).transpose()?.unwrap_or(60.0).max(1.0);
                let dt = 1.0 / fps;
                let steps = (seconds * fps).round() as usize;

                let start_hooks = self.on_start_hooks.clone();
                for body in &start_hooks {
                    self.exec_block(body)?;
                }
                let update_hooks = self.on_update_hooks.clone();
                for _ in 0..steps {
                    w.step_physics(dt);
                    for (dt_param, body) in &update_hooks {
                        self.scopes.push(HashMap::new());
                        self.scopes
                            .last_mut()
                            .unwrap()
                            .insert(dt_param.clone(), Value::Float(dt as f64));
                        self.exec_block(body)?;
                        self.scopes.pop();
                    }
                }
                self.logs.push(format!(
                    "Simulated '{}' for {:.2}s ({} steps at {} fps)",
                    w.name, seconds, steps, fps
                ));
                self.last_world = Some(w.clone());
                Ok(Value::World(w))
            }

            // ---------------- Document & Export ----------------
            "document" => {
                let mut doc = NodestDocument::default();
                for item in pos {
                    match item {
                        Value::Mesh(m) => doc.meshes.extend(m.parts),
                        Value::Rig(r) => doc.rigs.push(r),
                        Value::Clip(c) => doc.animations.push(c),
                        Value::Film(f) => doc.films.push(f),
                        Value::World(w) => doc.world = Some(w),
                        Value::List(list) => {
                            for sub in list {
                                match sub {
                                    Value::Mesh(m) => doc.meshes.extend(m.parts),
                                    Value::Rig(r) => doc.rigs.push(r),
                                    Value::Clip(c) => doc.animations.push(c),
                                    Value::Film(f) => doc.films.push(f),
                                    Value::World(w) => doc.world = Some(w),
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(Value::Mesh(m)) = named.get("meshes") {
                    doc.meshes = m.parts.clone();
                }
                if let Some(Value::List(list)) = named.get("rigs") {
                    for v in list {
                        if let Value::Rig(r) = v {
                            doc.rigs.push(r.clone());
                        }
                    }
                }
                if let Some(Value::Rig(r)) = named.get("rig") {
                    doc.rigs.push(r.clone());
                }
                if let Some(Value::Clip(c)) = named.get("clip") {
                    doc.animations.push(c.clone());
                }
                if let Some(Value::List(list)) = named.get("clips") {
                    for v in list {
                        if let Value::Clip(c) = v {
                            doc.animations.push(c.clone());
                        }
                    }
                }
                if let Some(Value::Film(f)) = named.get("film") {
                    doc.films.push(f.clone());
                }
                if let Some(Value::World(w)) = named.get("world") {
                    doc.world = Some(w.clone());
                }
                self.last_doc = Some(doc.clone());
                Ok(Value::Document(doc))
            }
            "export" | "save_nodest" => {
                let target_val = pos.first().cloned().ok_or("export() missing target")?;
                let filename = get_arg(1, "filename")
                    .map(|v| v.as_str("filename"))
                    .transpose()?
                    .unwrap_or("output.nodest");
                let doc = match &target_val {
                    Value::Document(d) => d.clone(),
                    Value::Mesh(m) => {
                        let mut d = self.build_document();
                        d.meshes = m.parts.clone();
                        d
                    }
                    Value::World(w) => {
                        let mut d = self.build_document();
                        d.world = Some(w.clone());
                        d
                    }
                    _ => return Err(format!("{name}() expects Mesh, World, or Document")),
                };
                let out_path = self.resolve_path(filename);
                if self.save_exports {
                    let fmt = export_document(&doc, &out_path)?;
                    self.exported_files.push(out_path.clone());
                    self.logs.push(format!(
                        "Exported {filename} [{fmt}] ({} meshes, {} verts, {} faces, {} rigs, {} clips)",
                        doc.meshes.len(),
                        doc.total_vertices(),
                        doc.total_faces(),
                        doc.rigs.len(),
                        doc.animations.len()
                    ));
                } else {
                    self.logs.push(format!("Preview {filename} (dry-run)"));
                }
                Ok(target_val)
            }

            // ---------------- Math & Utilities ----------------
            "sin" => Ok(Value::Float(pos.first().ok_or("sin() arg")?.as_f64("x")?.sin())),
            "cos" => Ok(Value::Float(pos.first().ok_or("cos() arg")?.as_f64("x")?.cos())),
            "tan" => Ok(Value::Float(pos.first().ok_or("tan() arg")?.as_f64("x")?.tan())),
            "sqrt" => Ok(Value::Float(pos.first().ok_or("sqrt() arg")?.as_f64("x")?.sqrt())),
            "abs" => Ok(Value::Float(pos.first().ok_or("abs() arg")?.as_f64("x")?.abs())),
            "floor" => Ok(Value::Int(pos.first().ok_or("floor() arg")?.as_f64("x")?.floor() as i64)),
            "ceil" => Ok(Value::Int(pos.first().ok_or("ceil() arg")?.as_f64("x")?.ceil() as i64)),
            "round" => Ok(Value::Float(pos.first().ok_or("round() arg")?.as_f64("x")?.round())),
            "pow" => {
                let a = pos.first().ok_or("pow() base")?.as_f64("base")?;
                let b = pos.get(1).ok_or("pow() exp")?.as_f64("exp")?;
                Ok(Value::Float(a.powf(b)))
            }
            "min" => {
                let a = pos.first().ok_or("min() arg")?.as_f64("a")?;
                let b = pos.get(1).ok_or("min() arg")?.as_f64("b")?;
                Ok(Value::Float(a.min(b)))
            }
            "max" => {
                let a = pos.first().ok_or("max() arg")?.as_f64("a")?;
                let b = pos.get(1).ok_or("max() arg")?.as_f64("b")?;
                Ok(Value::Float(a.max(b)))
            }
            "rad" => Ok(Value::Float(pos.first().ok_or("rad() arg")?.as_f64("deg")?.to_radians())),
            "deg" => Ok(Value::Float(pos.first().ok_or("deg() arg")?.as_f64("rad")?.to_degrees())),
            "print" | "println" => {
                let parts: Vec<String> = pos.iter().map(Value::display).collect();
                self.logs.push(parts.join(" "));
                Ok(Value::Null)
            }
            "str" => Ok(Value::Str(pos.first().map(Value::display).unwrap_or_default())),
            "int" => Ok(Value::Int(pos.first().ok_or("int() arg")?.as_i64("x")?)),
            "float" => Ok(Value::Float(pos.first().ok_or("float() arg")?.as_f64("x")?)),
            "len" => match pos.first() {
                Some(Value::List(l)) => Ok(Value::Int(l.len() as i64)),
                Some(Value::Str(s)) => Ok(Value::Int(s.chars().count() as i64)),
                _ => Err("len() expects a list or string".to_string()),
            },
            "push" => {
                let mut list = match pos.first() {
                    Some(Value::List(l)) => l.clone(),
                    _ => return Err("push() expects a list".to_string()),
                };
                if let Some(item) = pos.get(1) {
                    list.push(item.clone());
                }
                Ok(Value::List(list))
            }
            other => Err(format!("Unknown function '{other}'")),
        }
    }
}

fn flatten_meshes(val: Value, out: &mut Vec<Mesh>) -> Result<(), String> {
    match val {
        Value::Mesh(m) => {
            out.push(m);
            Ok(())
        }
        Value::List(items) => {
            for it in items {
                flatten_meshes(it, out)?;
            }
            Ok(())
        }
        other => Err(format!(
            "merge() expects Mesh or list of Mesh, got {}",
            other.type_name()
        )),
    }
}

fn values_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => (x - y).abs() < 1e-9,
        (Value::Int(x), Value::Float(y)) => (*x as f64 - y).abs() < 1e-9,
        (Value::Float(x), Value::Int(y)) => (x - *y as f64).abs() < 1e-9,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Null, Value::Null) => true,
        _ => false,
    }
}

fn sanitize_var_name(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.chars().next().unwrap().is_ascii_digit() {
        format!("asset_{out}")
    } else {
        out
    }
}
