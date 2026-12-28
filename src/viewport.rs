use crate::Vec3;

#[derive(Clone, Copy)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub position: Vec3,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 2.22,
            pitch: -0.45,
            position: Vec3 { x: 340.0, y: -440.0, z: 270.0 },
        }
    }
}

#[derive(Clone, Copy)]
pub struct View2D {
    pub pan: egui::Vec2,
    pub zoom: f32,
}

impl Default for View2D {
    fn default() -> Self {
        Self {
            pan: egui::Vec2::ZERO,
            zoom: 0.65,
        }
    }
}

#[derive(Clone, Copy)]
pub enum BrushDragMode {
    Move,
    Resize { x: i8, y: i8 },
}

#[derive(Clone, Copy)]
pub struct BrushDrag {
    pub brush: usize,
    pub axis: usize,
    pub mode: BrushDragMode,
    pub start_world: egui::Vec2,
    pub start_min: Vec3,
    pub start_max: Vec3,
}

pub fn snap(value: f32, step: f32) -> f32 {
    (value / step.max(1.0)).round() * step.max(1.0)
}

pub fn screen_to_world(pos: egui::Pos2, rect: egui::Rect, view: View2D) -> egui::Vec2 {
    let center = rect.center();
    egui::vec2(
        view.pan.x + (pos.x - center.x) / view.zoom,
        view.pan.y + (center.y - pos.y) / view.zoom,
    )
}

pub fn project_2d(v: Vec3, rect: egui::Rect, view: View2D, axis: usize) -> egui::Pos2 {
    let center = rect.center();
    let (a, b) = match axis {
        0 => (v.x, v.y),
        1 => (v.x, v.z),
        _ => (v.y, v.z),
    };
    egui::pos2(
        center.x + (a - view.pan.x) * view.zoom,
        center.y - (b - view.pan.y) * view.zoom,
    )
}
