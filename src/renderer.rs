use crate::{viewport::Camera, AppConfig, Brush, Vec3};
use egui::{Color32, Painter, Pos2, Rect, Stroke, TextureHandle};
use std::collections::{HashMap, HashSet};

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

pub fn pick_3d(rect: Rect, pointer: Pos2, brushes: &[Brush], camera: Camera) -> Option<(usize, usize)> {
    if !rect.contains(pointer) {
        return None;
    }
    let (forward, right, up) = basis(camera);
    let direction = Vec3 {
        x: forward.x + right.x * ((pointer.x - rect.center().x) / 620.0) - up.x * ((pointer.y - rect.center().y) / 620.0),
        y: forward.y + right.y * ((pointer.x - rect.center().x) / 620.0) - up.y * ((pointer.y - rect.center().y) / 620.0),
        z: forward.z + right.z * ((pointer.x - rect.center().x) / 620.0) - up.z * ((pointer.y - rect.center().y) / 620.0),
    };
    let mut nearest = f32::INFINITY;
    let mut selected = None;
    for (index, brush) in brushes.iter().enumerate() {
        let bounds = [
            (camera.position.x, direction.x, brush.min.x.min(brush.max.x), brush.min.x.max(brush.max.x), 0, 1),
            (camera.position.y, direction.y, brush.min.y.min(brush.max.y), brush.min.y.max(brush.max.y), 2, 3),
            (camera.position.z, direction.z, brush.min.z.min(brush.max.z), brush.min.z.max(brush.max.z), 4, 5),
        ];
        let mut near = f32::NEG_INFINITY;
        let mut far = f32::INFINITY;
        let mut near_face = 0;
        let mut far_face = 0;
        let mut valid = true;
        for (origin, ray, min, max, min_face, max_face) in bounds {
            if ray.abs() < 0.00001 {
                if origin < min || origin > max {
                    valid = false;
                    break;
                }
            } else {
                let (entry, exit, entry_face, exit_face) = if ray > 0.0 {
                    ((min - origin) / ray, (max - origin) / ray, min_face, max_face)
                } else {
                    ((max - origin) / ray, (min - origin) / ray, max_face, min_face)
                };
                if entry > near {
                    near = entry;
                    near_face = entry_face;
                }
                if exit < far {
                    far = exit;
                    far_face = exit_face;
                }
            }
        }
        if !valid || far < near || far < 0.0 {
            continue;
        }
        let (hit, face) = if near >= 0.0 { (near, near_face) } else { (far, far_face) };
        if hit < nearest {
            nearest = hit;
            selected = Some((index, face));
        }
    }
    selected
}

fn material_stem(material: &str) -> Option<String> {
    let mut value = material.trim().replace('\\', "/");
    while value.starts_with('/') {
        value.remove(0);
    }
    if value.to_ascii_lowercase().starts_with("materials/") {
        value = value[10..].to_string();
    }
    if value.to_ascii_lowercase().ends_with(".vmt") || value.to_ascii_lowercase().ends_with(".vtf") {
        value.truncate(value.rfind('.')?);
    }
    if value.is_empty() || value.split('/').any(|part| part.is_empty() || part == "." || part == "..") {
        return None;
    }
    Some(value)
}

fn load_vtf_bytes(filesystem: &source_fs::FileSystem, material: &str) -> Option<Vec<u8>> {
    let stem = material_stem(material)?;
    let vmt_path = format!("materials/{stem}.vmt");
    let texture_name = filesystem
        .read(&vmt_path, "game")
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| vformats::vmt::basetexture(&text, &vformats::Limits::default()))
        .unwrap_or_else(|| stem.clone());
    let texture_stem = material_stem(&texture_name)?;
    filesystem.read(&format!("materials/{texture_stem}.vtf"), "game").ok()
}

pub fn load_textures(
    ctx: &egui::Context,
    brushes: &[Brush],
    config: &AppConfig,
    textures: &mut HashMap<String, TextureHandle>,
    missing: &mut HashSet<String>,
) {
    let pending = brushes.iter().flat_map(|brush| {
        brush.face_materials.iter().chain(std::iter::once(&brush.material))
    }).any(|material| {
        let key = material.to_ascii_lowercase();
        !textures.contains_key(&key) && !missing.contains(&key)
    });
    if !pending {
        return;
    }
    let game_dir = crate::compiler::find_game_directory(&config.gmod)
        .or_else(|| crate::compiler::find_game_directory(&config.vbsp));
    let Some(game_dir) = game_dir else {
        return;
    };
    let filesystem = match source_fs::create_fs_custom::<source_fs::providers::SimpleWithMount, _>(&game_dir) {
        Ok(filesystem) => filesystem,
        Err(_) => return,
    };
    let materials = brushes.iter().flat_map(|brush| {
        brush.face_materials.iter().chain(std::iter::once(&brush.material))
    }).cloned().collect::<HashSet<_>>();
    for material in materials {
        let key = material.to_ascii_lowercase();
        if textures.contains_key(&key) || missing.contains(&key) {
            continue;
        }
        let Some(bytes) = load_vtf_bytes(&filesystem, &material) else {
            missing.insert(key);
            continue;
        };
        let limits = vformats::Limits::default();
        let Ok(vtf) = vformats::vtf::parse(&bytes, &limits) else {
            missing.insert(key);
            continue;
        };
        let Ok(image) = vtf.decode_rgba(0, 0, 0, &limits) else {
            missing.insert(key);
            continue;
        };
        if image.width == 0 || image.height == 0 || image.rgba.len() != image.width as usize * image.height as usize * 4 {
            missing.insert(key);
            continue;
        }
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [image.width as usize, image.height as usize],
            &image.rgba,
        );
        let texture = ctx.load_texture(
            format!("source-material-{key}"),
            color_image,
            egui::TextureOptions::LINEAR_REPEAT,
        );
        textures.insert(key, texture);
    }
}

fn face_indices() -> [[usize; 4]; 6] {
    [
        [0, 3, 7, 4],
        [1, 5, 6, 2],
        [0, 4, 5, 1],
        [3, 2, 6, 7],
        [0, 1, 2, 3],
        [4, 7, 6, 5],
    ]
}

fn default_axes() -> ([[f32; 5]; 6], [[f32; 5]; 6]) {
    (
        [
            [0.0, 1.0, 0.0, 0.0, 0.25],
            [0.0, 1.0, 0.0, 0.0, 0.25],
            [1.0, 0.0, 0.0, 0.0, 0.25],
            [1.0, 0.0, 0.0, 0.0, 0.25],
            [1.0, 0.0, 0.0, 0.0, 0.25],
            [1.0, 0.0, 0.0, 0.0, 0.25],
        ],
        [
            [0.0, 0.0, -1.0, 0.0, 0.25],
            [0.0, 0.0, -1.0, 0.0, 0.25],
            [0.0, 0.0, -1.0, 0.0, 0.25],
            [0.0, 0.0, -1.0, 0.0, 0.25],
            [0.0, -1.0, 0.0, 0.0, 0.25],
            [0.0, -1.0, 0.0, 0.0, 0.25],
        ],
    )
}

pub fn draw_3d(
    p: &Painter,
    rect: Rect,
    brushes: &[Brush],
    selected: Option<usize>,
    selected_face: Option<usize>,
    camera: Camera,
    textures: &HashMap<String, TextureHandle>,
) {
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
    let faces = face_indices();
    let shades = [
        Color32::from_rgb(76, 103, 128),
        Color32::from_rgb(103, 135, 163),
        Color32::from_rgb(67, 91, 116),
        Color32::from_rgb(91, 119, 145),
        Color32::from_rgb(55, 77, 100),
        Color32::from_rgb(123, 151, 174),
    ];
    let (fallback_u, fallback_v) = default_axes();
    let mut polygons = Vec::new();
    for (index, brush) in brushes.iter().enumerate() {
        let points = corners(brush);
        for (face_index, face) in faces.iter().enumerate() {
            let vertices = face.iter().map(|corner| points[*corner]).collect::<Vec<_>>();
            let center = Vec3 {
                x: vertices.iter().map(|value| value.x).sum::<f32>() / 4.0,
                y: vertices.iter().map(|value| value.y).sum::<f32>() / 4.0,
                z: vertices.iter().map(|value| value.z).sum::<f32>() / 4.0,
            };
            let edge_a = sub(vertices[1], vertices[0]);
            let edge_b = sub(vertices[2], vertices[0]);
            let normal = Vec3 {
                x: edge_a.y * edge_b.z - edge_a.z * edge_b.y,
                y: edge_a.z * edge_b.x - edge_a.x * edge_b.z,
                z: edge_a.x * edge_b.y - edge_a.y * edge_b.x,
            };
            if dot(normal, sub(camera.position, center)) >= 0.0 {
                continue;
            }
            let depth = dot(sub(center, camera.position), basis(camera).0);
            let Some(projected) = vertices.iter().map(|value| project(*value, rect, camera)).collect::<Option<Vec<_>>>() else {
                continue;
            };
            let material = brush.face_materials.get(face_index).filter(|value| !value.is_empty()).unwrap_or(&brush.material);
            let texture = textures.get(&material.to_ascii_lowercase());
            let u_axis = brush.u_axes.get(face_index).copied().unwrap_or(fallback_u[face_index]);
            let v_axis = brush.v_axes.get(face_index).copied().unwrap_or(fallback_v[face_index]);
            let uv = vertices.iter().map(|vertex| {
                let u = (vertex.x * u_axis[0] + vertex.y * u_axis[1] + vertex.z * u_axis[2] + u_axis[3]) * u_axis[4];
                let v = (vertex.x * v_axis[0] + vertex.y * v_axis[1] + vertex.z * v_axis[2] + v_axis[3]) * v_axis[4];
                let width = texture.map(|handle| handle.size()[0] as f32).unwrap_or(1.0).max(1.0);
                let height = texture.map(|handle| handle.size()[1] as f32).unwrap_or(1.0).max(1.0);
                egui::pos2(u / width, v / height)
            }).collect::<Vec<_>>();
            polygons.push((depth, index, face_index, projected, uv, shades[face_index], texture.map(|handle| handle.id())));
        }
    }
    polygons.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, index, face_index, points, uv, fill, texture_id) in polygons {
        if let Some(texture_id) = texture_id {
            let mut mesh = egui::Mesh::with_texture(texture_id);
            for corner in 0..4 {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: points[corner],
                    uv: uv[corner],
                    color: Color32::WHITE,
                });
            }
            mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
            p.add(egui::Shape::mesh(mesh));
        } else {
            p.add(egui::Shape::convex_polygon(
                points.clone(),
                fill,
                Stroke::new(0.7, Color32::from_rgb(18, 22, 28)),
            ));
        }
        if Some(index) == selected {
            let tint = if selected_face == Some(face_index) {
                Color32::from_rgba_unmultiplied(255, 112, 32, 110)
            } else {
                Color32::from_rgba_unmultiplied(255, 72, 24, 48)
            };
            p.add(egui::Shape::convex_polygon(points.clone(), tint, Stroke::NONE));
        }
    }
    if let Some(index) = selected.filter(|index| *index < brushes.len()) {
        let points = corners(&brushes[index]);
        let projected = points.iter().map(|value| project(*value, rect, camera)).collect::<Vec<_>>();
        let edges = [
            (0, 1), (1, 2), (2, 3), (3, 0),
            (4, 5), (5, 6), (6, 7), (7, 4),
            (0, 4), (1, 5), (2, 6), (3, 7),
        ];
        for (a, b) in edges {
            if let (Some(a), Some(b)) = (projected[a], projected[b]) {
                let delta = b - a;
                let length = delta.length();
                if length > 0.0 {
                    let direction = delta / length;
                    let mut offset = 0.0;
                    while offset < length {
                        let end = (offset + 6.0).min(length);
                        p.line_segment(
                            [a + direction * offset, a + direction * end],
                            Stroke::new(2.0, Color32::from_rgb(255, 126, 54)),
                        );
                        offset += 10.0;
                    }
                }
            }
        }
    }
}
