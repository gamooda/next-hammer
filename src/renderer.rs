use crate::{Brush, Vec3};
use egui::{Color32, Painter, Pos2, Rect, Stroke};

fn rotate(v: Vec3, yaw: f32, pitch: f32) -> Vec3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let x = v.x * cy - v.y * sy;
    let y = v.x * sy + v.y * cy;
    Vec3 { x, y: y * cp - v.z * sp, z: y * sp + v.z * cp }
}

fn project(v: Vec3, rect: Rect, yaw: f32, pitch: f32) -> Option<Pos2> {
    let p = rotate(Vec3 { x: v.x - 120.0, y: v.y, z: v.z - 80.0 }, yaw, pitch);
    let depth = p.y + 520.0;
    if depth < 10.0 { return None; }
    let scale = 520.0 / depth;
    Some(Pos2::new(rect.center().x + p.x * scale, rect.center().y - p.z * scale))
}

pub fn draw_3d(p: &Painter, rect: Rect, brushes: &[Brush], selected: Option<usize>, yaw: f32, pitch: f32) {
    p.rect_filled(rect, 0.0, Color32::from_rgb(25, 29, 36));
    let mut corners = Vec::new();
    for x in [-512.0, 512.0] { for y in [-512.0, 512.0] {
        if let Some(pos) = project(Vec3 { x, y, z: 0.0 }, rect, yaw, pitch) { corners.push(pos); }
    }}
    for pos in corners { p.circle_filled(pos, 2.0, Color32::from_gray(75)); }
    for (index, b) in brushes.iter().enumerate() {
        let points = [
            Vec3 { x:b.min.x,y:b.min.y,z:b.min.z }, Vec3 { x:b.max.x,y:b.min.y,z:b.min.z },
            Vec3 { x:b.max.x,y:b.max.y,z:b.min.z }, Vec3 { x:b.min.x,y:b.max.y,z:b.min.z },
            Vec3 { x:b.min.x,y:b.min.y,z:b.max.z }, Vec3 { x:b.max.x,y:b.min.y,z:b.max.z },
            Vec3 { x:b.max.x,y:b.max.y,z:b.max.z }, Vec3 { x:b.min.x,y:b.max.y,z:b.max.z }
        ];
        let projected: Vec<Option<Pos2>> = points.iter().map(|v| project(*v, rect, yaw, pitch)).collect();
        let edges = [(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),(0,4),(1,5),(2,6),(3,7)];
        let color = if Some(index) == selected { Color32::from_rgb(255, 174, 75) } else { Color32::from_rgb(104, 164, 204) };
        for (a,b) in edges {
            if let (Some(a),Some(b)) = (projected[a],projected[b]) {
                p.line_segment([a,b], Stroke::new(if Some(index)==selected {2.0} else {1.2_f32}, color));
            }
        }
        if let (Some(a),Some(b),Some(c)) = (projected[4],projected[5],projected[6]) {
            p.add(egui::Shape::convex_polygon(vec![a,b,c], Color32::from_rgba_unmultiplied(85,135,175,35), Stroke::NONE));
        }
    }
}
