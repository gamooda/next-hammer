use crate::{viewport::Camera, Brush, Vec3};
use egui::{Color32, Painter, Pos2, Rect, Stroke};

fn basis(camera: Camera) -> (Vec3, Vec3, Vec3) {
    let (sy, cy) = camera.yaw.sin_cos();
    let (sp, cp) = camera.pitch.sin_cos();
    let forward = Vec3 { x: cp * cy, y: cp * sy, z: sp };
    let right = Vec3 { x: -sy, y: cy, z: 0.0 };
    let up = Vec3 { x: -sp * cy, y: -sp * sy, z: cp };
    (forward, right, up)
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn project(v: Vec3, rect: Rect, camera: Camera) -> Option<Pos2> {
    let delta = Vec3 {
        x: v.x - camera.position.x,
        y: v.y - camera.position.y,
        z: v.z - camera.position.z,
    };
    let (forward, right, up) = basis(camera);
    let depth = dot(delta, forward);
    if depth <= 8.0 {
        return None;
    }
    let focal = 620.0;
    let scale = focal / depth;
    Some(Pos2::new(
        rect.center().x + dot(delta, right) * scale,
        rect.center().y - dot(delta, up) * scale,
    ))
}

pub fn draw_3d(p: &Painter, rect: Rect, brushes: &[Brush], selected: Option<usize>, camera: Camera) {
    p.rect_filled(rect, 0.0, Color32::from_rgb(25, 29, 36));

    let axis_length = 512.0;
    for (end, color) in [
        (Vec3 { x: axis_length, y: 0.0, z: 0.0 }, Color32::from_rgb(160, 75, 75)),
        (Vec3 { x: 0.0, y: axis_length, z: 0.0 }, Color32::from_rgb(75, 150, 95)),
        (Vec3 { x: 0.0, y: 0.0, z: axis_length }, Color32::from_rgb(80, 125, 190)),
    ] {
        if let (Some(a), Some(b)) = (project(Vec3 { x: 0.0, y: 0.0, z: 0.0 }, rect, camera), project(end, rect, camera)) {
            p.line_segment([a, b], Stroke::new(1.0, color));
        }
    }

    for (index, brush) in brushes.iter().enumerate() {
        let points = [
            Vec3 { x: brush.min.x, y: brush.min.y, z: brush.min.z },
            Vec3 { x: brush.max.x, y: brush.min.y, z: brush.min.z },
            Vec3 { x: brush.max.x, y: brush.max.y, z: brush.min.z },
            Vec3 { x: brush.min.x, y: brush.max.y, z: brush.min.z },
            Vec3 { x: brush.min.x, y: brush.min.y, z: brush.max.z },
            Vec3 { x: brush.max.x, y: brush.min.y, z: brush.max.z },
            Vec3 { x: brush.max.x, y: brush.max.y, z: brush.max.z },
            Vec3 { x: brush.min.x, y: brush.max.y, z: brush.max.z },
        ];
        let projected: Vec<Option<Pos2>> = points.iter().map(|point| project(*point, rect, camera)).collect();
        let edges = [
            (0, 1), (1, 2), (2, 3), (3, 0),
            (4, 5), (5, 6), (6, 7), (7, 4),
            (0, 4), (1, 5), (2, 6), (3, 7),
        ];
        let is_selected = Some(index) == selected;
        let color = if is_selected {
            Color32::from_rgb(255, 174, 75)
        } else {
            Color32::from_rgb(104, 164, 204)
        };
        for (a, b) in edges {
            if let (Some(a), Some(b)) = (projected[a], projected[b]) {
                p.line_segment([a, b], Stroke::new(if is_selected { 2.0 } else { 1.2 }, color));
            }
        }
        if let (Some(a), Some(b), Some(c), Some(d)) = (
            projected[4],
            projected[5],
            projected[6],
            projected[7],
        ) {
            p.add(egui::Shape::convex_polygon(
                vec![a, b, c, d],
                Color32::from_rgba_unmultiplied(85, 135, 175, 28),
                Stroke::NONE,
            ));
        }
    }
}
