use crate::{viewport::Camera, AppConfig, Brush, Vec3};
use egui::{Color32, Painter, Pos2, Rect, Stroke, TextureHandle};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
};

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

fn material_path(material: &str) -> Option<PathBuf> {
    let normalized = material.replace('\\', "/").trim_matches('/').to_string();
    let mut path = PathBuf::new();
    for component in Path::new(&normalized).components() {
        match component {
            Component::Normal(value) => path.push(value),
            _ => return None,
        }
    }
    path.set_extension("vtf");
    Some(path)
}

fn collect_vpk_paths(directory: &Path, depth: usize, output: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if path.file_name().and_then(|name| name.to_str())
                .map(|name| name.to_ascii_lowercase().ends_with("_dir.vpk"))
                .unwrap_or(false)
            {
                output.push(path);
            }
        } else if depth > 0 && path.is_dir() {
            collect_vpk_paths(&path, depth - 1, output);
        }
    }
}

fn read_vpk_entry(directory_path: &Path, directory_bytes: &[u8], entry: &vformats::vpk::VpkEntry<'_>) -> Option<Vec<u8>> {
    use vformats::vpk::VpkLocation;
    let chunk = match entry.location {
        VpkLocation::InDirectory { offset, len } => {
            let start = usize::try_from(offset).ok()?;
            let end = start.checked_add(usize::try_from(len).ok()?)?;
            directory_bytes.get(start..end)?.to_vec()
        }
        VpkLocation::InArchive { archive, offset, len } => {
            let directory_name = directory_path.file_name()?.to_str()?;
            let archive_name = vformats::vpk::sibling_archive_name(directory_name, archive)?;
            let archive_bytes = fs::read(directory_path.parent()?.join(archive_name)).ok()?;
            let start = usize::try_from(offset).ok()?;
            let end = start.checked_add(usize::try_from(len).ok()?)?;
            archive_bytes.get(start..end)?.to_vec()
        }
    };
    Some(entry.assemble(&chunk))
}

fn load_asset_bytes(game_dir: &Path, relative: &Path) -> Option<Vec<u8>> {
    let loose = game_dir.join("materials").join(relative);
    if let Ok(bytes) = fs::read(loose) {
        return Some(bytes);
    }
    let mut archives = Vec::new();
    collect_vpk_paths(game_dir, 3, &mut archives);
    for archive in archives {
        let Ok(bytes) = fs::read(&archive) else {
            continue;
        };
        let limits = vformats::Limits::default();
        let Ok(directory) = vformats::vpk::parse(&bytes, &limits) else {
            continue;
        };
        let target = format!("materials/{}", relative.to_string_lossy().replace('\\', "/"));
        if let Some(entry) = directory.entries().iter().find(|entry| entry.path.eq_ignore_ascii_case(&target)) {
            if let Some(payload) = read_vpk_entry(&archive, &bytes, entry) {
                return Some(payload);
            }
        }
    }
    None
}

fn load_vtf_bytes(game_dir: &Path, material: &str) -> Option<Vec<u8>> {
    let relative = material_path(material)?;
    let mut vmt_path = relative.clone();
    vmt_path.set_extension("vmt");
    let limits = vformats::Limits::default();
    let texture_name = load_asset_bytes(game_dir, &vmt_path)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| vformats::vmt::basetexture(&text, &limits))
        .unwrap_or_else(|| material.trim_matches('/').replace('\\', "/"));
    let texture_path = material_path(&texture_name)?;
    load_asset_bytes(game_dir, &texture_path)
}

pub fn load_textures(
    ctx: &egui::Context,
    brushes: &[Brush],
    config: &AppConfig,
    textures: &mut HashMap<String, TextureHandle>,
    missing: &mut HashSet<String>,
) {
    let game_dir = crate::compiler::find_game_directory(&config.gmod)
        .or_else(|| crate::compiler::find_game_directory(&config.vbsp));
    let Some(game_dir) = game_dir else {
        return;
    };
    for brush in brushes {
        let key = brush.material.to_ascii_lowercase();
        if textures.contains_key(&key) || missing.contains(&key) {
            continue;
        }
        let Some(bytes) = load_vtf_bytes(&game_dir, &brush.material) else {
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
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [image.width as usize, image.height as usize],
            &image.rgba,
        );
        let texture = ctx.load_texture(
            format!("source-material-{key}"),
            color_image,
            egui::TextureOptions::LINEAR,
        );
        textures.insert(key, texture);
    }
}

pub fn draw_3d(
    p: &Painter,
    rect: Rect,
    brushes: &[Brush],
    selected: Option<usize>,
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
            let projected = vertices.iter().map(|v| project(*v, rect, camera)).collect::<Option<Vec<_>>>();
            if let Some(projected) = projected {
                let fill = shades[face_index];
                let texture = textures.get(&brush.material.to_ascii_lowercase());
                polygons.push((depth, index, projected, fill, texture.map(|value| value.id())));
            }
        }
    }
    polygons.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, index, points, fill, texture_id) in polygons {
        if let Some(texture_id) = texture_id {
            let mut mesh = egui::Mesh::with_texture(texture_id);
            let uv = [
                egui::pos2(0.0, 0.0),
                egui::pos2(1.0, 0.0),
                egui::pos2(1.0, 1.0),
                egui::pos2(0.0, 1.0),
            ];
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
            p.add(egui::Shape::convex_polygon(
                points.to_vec(),
                Color32::from_rgba_unmultiplied(255, 72, 24, 54),
                Stroke::NONE,
            ));
        }
    }
    if let Some(index) = selected.filter(|index| *index < brushes.len()) {
        let points = corners(&brushes[index]);
        let projected = points.iter().map(|v| project(*v, rect, camera)).collect::<Vec<_>>();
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
