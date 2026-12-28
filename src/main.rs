mod compiler;
mod renderer;
mod ui;
mod viewport;
mod vmf;

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, path::PathBuf, sync::mpsc};

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Brush {
    pub min: Vec3,
    pub max: Vec3,
    pub material: String,
    #[serde(default)]
    pub face_materials: Vec<String>,
    #[serde(default)]
    pub u_axes: Vec<[f32; 5]>,
    #[serde(default)]
    pub v_axes: Vec<[f32; 5]>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Entity {
    pub classname: String,
    pub origin: Vec3,
    #[serde(default)]
    pub properties: HashMap<String, String>,
}

pub fn make_entity(classname: String, origin: Vec3) -> Entity {
    let mut properties = HashMap::new();
    if classname.eq_ignore_ascii_case("light") {
        properties.insert("_light".into(), "255 245 225 450".into());
        properties.insert("_quadratic_attn".into(), "1".into());
        properties.insert("_constant_attn".into(), "0".into());
        properties.insert("_linear_attn".into(), "0".into());
    }
    Entity { classname, origin, properties }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct AppConfig {
    pub vbsp: String,
    pub vvis: String,
    pub vrad: String,
    pub gmod: String,
    pub launch_game: bool,
}

pub struct EditorApp {
    pub brushes: Vec<Brush>,
    pub entities: Vec<Entity>,
    pub entity_class: String,
    pub selected: Option<usize>,
    pub selected_face: Option<usize>,
    pub camera: viewport::Camera,
    pub views_2d: [viewport::View2D; 3],
    pub brush_drag: Option<viewport::BrushDrag>,
    pub grid: f32,
    pub path: Option<PathBuf>,
    pub config: AppConfig,
    pub settings_open: bool,
    pub console_open: bool,
    pub logs: Vec<String>,
    pub receiver: Option<mpsc::Receiver<String>>,
    pub active_tool: usize,
    pub textures: HashMap<String, egui::TextureHandle>,
    pub missing_textures: HashSet<String>,
    pub texture_root: Option<PathBuf>,
    pub clipboard: Option<Brush>,
    pub brush_create: Option<(usize, usize, egui::Vec2)>,
}

pub fn default_brushes() -> Vec<Brush> {
    let material = "DEV/DEV_MEASUREGENERIC01".to_string();
    vec![
        Brush { min: Vec3 { x: -256.0, y: -256.0, z: -16.0 }, max: Vec3 { x: 256.0, y: 256.0, z: 0.0 }, material: material.clone(), face_materials: Vec::new(), u_axes: Vec::new(), v_axes: Vec::new() },
        Brush { min: Vec3 { x: -256.0, y: -256.0, z: 256.0 }, max: Vec3 { x: 256.0, y: 256.0, z: 272.0 }, material: material.clone(), face_materials: Vec::new(), u_axes: Vec::new(), v_axes: Vec::new() },
        Brush { min: Vec3 { x: -256.0, y: -256.0, z: 0.0 }, max: Vec3 { x: -240.0, y: 256.0, z: 256.0 }, material: material.clone(), face_materials: Vec::new(), u_axes: Vec::new(), v_axes: Vec::new() },
        Brush { min: Vec3 { x: 240.0, y: -256.0, z: 0.0 }, max: Vec3 { x: 256.0, y: 256.0, z: 256.0 }, material: material.clone(), face_materials: Vec::new(), u_axes: Vec::new(), v_axes: Vec::new() },
        Brush { min: Vec3 { x: -240.0, y: -256.0, z: 0.0 }, max: Vec3 { x: 240.0, y: -240.0, z: 256.0 }, material: material.clone(), face_materials: Vec::new(), u_axes: Vec::new(), v_axes: Vec::new() },
        Brush { min: Vec3 { x: -240.0, y: 240.0, z: 0.0 }, max: Vec3 { x: 240.0, y: 256.0, z: 256.0 }, material, face_materials: Vec::new(), u_axes: Vec::new(), v_axes: Vec::new() },
    ]
}

impl Default for EditorApp {
    fn default() -> Self {
        Self {
            brushes: default_brushes(),
            entities: vec![
                make_entity("info_player_start".into(), Vec3 { x: 0.0, y: 0.0, z: 16.0 }),
                make_entity("light".into(), Vec3 { x: 0.0, y: 0.0, z: 208.0 }),
            ],
            entity_class: "info_player_start".into(),
            selected: Some(0),
            selected_face: None,
            camera: viewport::Camera::default(),
            views_2d: [viewport::View2D::default(); 3],
            brush_drag: None,
            grid: 16.0,
            path: None,
            config: compiler::load_config(),
            settings_open: false,
            console_open: true,
            logs: vec!["Редактор готов.".into()],
            receiver: None,
            active_tool: 0,
            textures: HashMap::new(),
            missing_textures: HashSet::new(),
            texture_root: None,
            clipboard: None,
            brush_create: None,
        }
    }
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        loop {
            let message = match self.receiver.as_ref() {
                Some(rx) => rx.try_recv(),
                None => break,
            };
            match message {
                Ok(line) => self.logs.push(line),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.receiver = None;
                    break;
                }
            }
        }
        ui::draw(self, ctx);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([900.0, 600.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native("Next Hammer", options, Box::new(|_cc| Ok(Box::new(EditorApp::default()))))
}
