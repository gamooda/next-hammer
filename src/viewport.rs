use crate::Vec3;

#[derive(Clone, Copy)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub position: Vec3,
}

impl Default for Camera {
    fn default() -> Self {
        Self { yaw: 0.7, pitch: 0.35, position: Vec3 { x: 260.0, y: -300.0, z: 230.0 } }
    }
}

pub fn snap(value: f32, step: f32) -> f32 {
    (value / step).round() * step
}

pub fn screen_to_world(pos: egui::Pos2, _rect: egui::Rect, center: egui::Pos2, zoom: f32, axis: usize, depth: f32) -> Vec3 {
    let a = (pos.x - center.x) / zoom;
    let b = (center.y - pos.y) / zoom;
    match axis {
        0 => Vec3 { x: a, y: b, z: depth },
        1 => Vec3 { x: a, y: depth, z: b },
        _ => Vec3 { x: depth, y: a, z: b },
    }
}

pub fn project_2d(v: Vec3, rect: egui::Rect, zoom: f32, axis: usize) -> egui::Pos2 {
    let center = rect.center();
    match axis {
        0 => egui::pos2(center.x + v.x * zoom, center.y - v.y * zoom),
        1 => egui::pos2(center.x + v.x * zoom, center.y - v.z * zoom),
        _ => egui::pos2(center.x + v.y * zoom, center.y - v.z * zoom),
    }
}
