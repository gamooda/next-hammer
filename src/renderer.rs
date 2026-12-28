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

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    Vec3 { x: a.x - b.x, y: a.y - b.y, z: a.z - b.z }
}

fn project(v: Vec3, rect: Rect, camera: Camera) -> Option<Pos2> {
    let delta = sub(v, camera.position);
    let (forward, right, up) = basis(camera);
    let depth = dot(delta, forward);
    if depth <= 8.0 {
        return None;
    }
    let scale = 620.0 / depth;
    Some(Pos2::new(
        rect.center().x + dot(delta, right) * scale,
        rect.center().y - dot(delta, up) * scale,
    ))
}

fn corners(brush: &Brush) -> [Vec3; 8] {
    [
        Vec3 { x: brush.min.x, y: brush.min.y, z: brush.min.z },
        Vec3 { x: brush.max.x, y: brush.min.y, z: brush.min.z },
        Vec3 { x: brush.max.x, y: brush.max.y, z: brush.min.z },
        Vec3 { x: brush.min.x, y: brush.max.y, z: brush.min.z },
        Vec3 { x: brush.min.x, y: brush.min.y, z: brush.max.z },
        Vec3 { x: brush.max.x, y: brush.min.y, z: brush.max.z },
        Vec3 { x: brush.max.x, y: brush.max.y, z: brush.max.z },
        Vec3 { x: brush.min.x, y: brush.max.y, z: brush.max.z },
    ]
}

pub fn pick_3d(rect: Rect, pointer: Pos2, brushes: &[Brush], camera: Camera) -> Option<usize> {
    if !rect.contains(pointer) {
        return None;
    }
    let (forward, right, up) = basis(camera);
    let direction = Vec3 {
        x: forward.x + right.x * ((pointer.x - rect.center().x) / 620.0)
            - up.x * ((pointer.y - rect.center().y) / 620.0),
        y: forward.y + right.y * ((pointer.x - rect.center().x) / 620.0)
            - up.y * ((pointer.y - rect.center().y) / 620.0),
        z: forward.z + right.z * ((pointer.x - rect.center().x) / 620.0)
            - up.z * ((pointer.y - rect.center().y) / 620.0),
    };
    let mut nearest = f32::INFINITY;
    let mut selected = None;
    for (index, brush) in brushes.iter().enumerate() {
        let mut near = f32::NEG_INFINITY;
        let mut far = f32::INFINITY;
        for (origin, direction, min, max) in [
            (camera.position.x, direction.x, brush.min.x.min(brush.max.x), brush.min.x.max(brush.max.x)),
            (camera.position.y, direction.y, brush.min.y.min(brush.max.y), brush.min.y.max(brush.max.y)),
            (camera.position.z, direction.z, brush.min.z.min(brush.max.z), brush.min.z.max(brush.max.z)),
        ] {
            if direction.abs() < 0.00001 {
                if origin < min || origin > max {
                    near = f32::INFINITY;
                    break;
                }
            } else {
                let a = (min - origin) / direction;
                let b = (max - origin) / direction;
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
        }
        let hit = if near >= 0.0 { near } else { far };
        if far >= near && hit >= 0.0 && hit < nearest {
            nearest = hit;
            selected = Some(index);
        }
    }
    selected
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

    let faces: [[usize; 4]; 6] = [
        [0, 3, 7, 4],
        [1, 5, 6, 2],
        [0, 4, 5, 1],
        [3, 2, 6, 7],
        [0, 1, 2, 3],
        [4, 7, 6, 5],
    ];
    let shades = [
        Color32::from_rgb(76, 103, 128),
        Color32::from_rgb(103, 135, 163),
        Color32::from_rgb(67, 91, 116),
        Color32::from_rgb(91, 119, 145),
        Color32::from_rgb(55, 77, 100),
        Color32::from_rgb(123, 151, 174),
    ];
    let mut polygons = Vec::new();
    for (index, brush) in brushes.iter().enumerate() {
        let points = corners(brush);
        for (face_index, face) in faces.iter().enumerate() {
            let vertices = face.iter().map(|corner| points[*corner]).collect::<Vec<_>>();
            let center = Vec3 {
                x: vertices.iter().map(|v| v.x).sum::<f32>() / 4.0,
                y: vertices.iter().map(|v| v.y).sum::<f32>() / 4.0,
                z: vertices.iter().map(|v| v.z).sum::<f32>() / 4.0,
            };
            let depth = dot(sub(center, camera.position), basis(camera).0);
            let projected = vertices.iter().map(|v| project(*v, rect, camera)).collect::<Option<Vec<_>>>();
            if let Some(projected) = projected {
                let fill = if Some(index) == selected {
                    Color32::from_rgb(194, 124, 57)
                } else {
                    shades[face_index]
                };
                polygons.push((depth, index, projected, fill));
            }
        }
    }
    polygons.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, index, points, fill) in polygons {
        p.add(egui::Shape::convex_polygon(points, fill, Stroke::new(0.7, Color32::from_rgb(18, 22, 28))));
        if Some(index) == selected {
            let brush = &brushes[index];
            let points = corners(brush);
            let projected = points.iter().map(|v| project(*v, rect, camera)).collect::<Vec<_>>();
            let edges = [
                (0, 1), (1, 2), (2, 3), (3, 0),
                (4, 5), (5, 6), (6, 7), (7, 4),
                (0, 4), (1, 5), (2, 6), (3, 7),
            ];
            for (a, b) in edges {
                if let (Some(a), Some(b)) = (projected[a], projected[b]) {
                    p.line_segment([a, b], Stroke::new(2.0, Color32::from_rgb(255, 190, 95)));
                }
            }
        }
    }
}
