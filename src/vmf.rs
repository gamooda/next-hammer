use crate::{Brush, Entity, Vec3};
use std::collections::HashMap;

#[derive(Debug, Clone)]
enum Token {
    Word(String),
    Open,
    Close,
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '{' => tokens.push(Token::Open),
            '}' => tokens.push(Token::Close),
            '"' => {
                let mut value = String::new();
                while let Some(next) = chars.next() {
                    if next == '"' {
                        break;
                    }
                    if next == '\\' {
                        if let Some(escaped) = chars.next() {
                            value.push(escaped);
                        }
                    } else {
                        value.push(next);
                    }
                }
                tokens.push(Token::Word(value));
            }
            '/' if chars.peek() == Some(&'/') => {
                chars.next();
                while let Some(next) = chars.next() {
                    if next == '\n' {
                        break;
                    }
                }
            }
            value if value.is_whitespace() => {}
            value => {
                let mut word = String::from(value);
                while let Some(next) = chars.peek().copied() {
                    if next.is_whitespace() || next == '{' || next == '}' || next == '"' {
                        break;
                    }
                    word.push(next);
                    chars.next();
                }
                tokens.push(Token::Word(word));
            }
        }
    }
    tokens
}

fn parse_block(tokens: &[Token], open: usize) -> (HashMap<String, String>, usize) {
    let mut values = HashMap::new();
    if !matches!(tokens.get(open), Some(Token::Open)) {
        return (values, open);
    }
    let mut depth = 1_i32;
    let mut index = open + 1;
    while index < tokens.len() && depth > 0 {
        match &tokens[index] {
            Token::Open => depth += 1,
            Token::Close => depth -= 1,
            Token::Word(key) if depth == 1 => {
                if let Some(Token::Word(value)) = tokens.get(index + 1) {
                    values.insert(key.to_ascii_lowercase(), value.clone());
                    index += 1;
                }
            }
            _ => {}
        }
        index += 1;
    }
    (values, index)
}

fn numbers(value: &str) -> Vec<f32> {
    let mut output = Vec::new();
    let mut current = String::new();
    for ch in value.chars() {
        if ch.is_ascii_digit() || matches!(ch, '-' | '+' | '.' | 'e' | 'E') {
            current.push(ch);
        } else if !current.is_empty() {
            if let Ok(number) = current.parse::<f32>() {
                output.push(number);
            }
            current.clear();
        }
    }
    if !current.is_empty() {
        if let Ok(number) = current.parse::<f32>() {
            output.push(number);
        }
    }
    output
}

fn axis(value: Option<&String>, fallback: [f32; 5]) -> [f32; 5] {
    let Some(value) = value else {
        return fallback;
    };
    let parsed = numbers(value);
    if parsed.len() >= 5 && parsed[..5].iter().all(|value| value.is_finite()) {
        [parsed[0], parsed[1], parsed[2], parsed[3], parsed[4]]
    } else {
        fallback
    }
}

fn default_u_axes() -> [[f32; 5]; 6] {
    [
        [0.0, 1.0, 0.0, 0.0, 0.25],
        [0.0, 1.0, 0.0, 0.0, 0.25],
        [1.0, 0.0, 0.0, 0.0, 0.25],
        [1.0, 0.0, 0.0, 0.0, 0.25],
        [1.0, 0.0, 0.0, 0.0, 0.25],
        [1.0, 0.0, 0.0, 0.0, 0.25],
    ]
}

fn default_v_axes() -> [[f32; 5]; 6] {
    [
        [0.0, 0.0, -1.0, 0.0, 0.25],
        [0.0, 0.0, -1.0, 0.0, 0.25],
        [0.0, 0.0, -1.0, 0.0, 0.25],
        [0.0, 0.0, -1.0, 0.0, 0.25],
        [0.0, -1.0, 0.0, 0.0, 0.25],
        [0.0, -1.0, 0.0, 0.0, 0.25],
    ]
}

fn face_index(points: &[Vec3], min: Vec3, max: Vec3) -> Option<usize> {
    if points.len() < 3 {
        return None;
    }
    let a = Vec3 {
        x: points[1].x - points[0].x,
        y: points[1].y - points[0].y,
        z: points[1].z - points[0].z,
    };
    let b = Vec3 {
        x: points[2].x - points[0].x,
        y: points[2].y - points[0].y,
        z: points[2].z - points[0].z,
    };
    let normal = Vec3 {
        x: a.y * b.z - a.z * b.y,
        y: a.z * b.x - a.x * b.z,
        z: a.x * b.y - a.y * b.x,
    };
    let center = Vec3 {
        x: points.iter().map(|point| point.x).sum::<f32>() / 3.0,
        y: points.iter().map(|point| point.y).sum::<f32>() / 3.0,
        z: points.iter().map(|point| point.z).sum::<f32>() / 3.0,
    };
    if normal.x.abs() >= normal.y.abs() && normal.x.abs() >= normal.z.abs() {
        Some(if center.x < (min.x + max.x) * 0.5 { 0 } else { 1 })
    } else if normal.y.abs() >= normal.z.abs() {
        Some(if center.y < (min.y + max.y) * 0.5 { 2 } else { 3 })
    } else {
        Some(if center.z < (min.z + max.z) * 0.5 { 4 } else { 5 })
    }
}

pub fn load(input: &str) -> Result<Vec<Brush>, String> {
    let tokens = tokenize(input);
    let mut brushes = Vec::new();
    let mut index = 0;
    while index + 1 < tokens.len() {
        if matches!(&tokens[index], Token::Word(key) if key.eq_ignore_ascii_case("solid"))
            && matches!(tokens.get(index + 1), Some(Token::Open))
        {
            let mut depth = 1_i32;
            let mut cursor = index + 2;
            let mut sides = Vec::new();
            while cursor < tokens.len() && depth > 0 {
                match &tokens[cursor] {
                    Token::Open => depth += 1,
                    Token::Close => depth -= 1,
                    Token::Word(key)
                        if depth == 1
                            && key.eq_ignore_ascii_case("side")
                            && matches!(tokens.get(cursor + 1), Some(Token::Open)) =>
                    {
                        let (properties, next) = parse_block(&tokens, cursor + 1);
                        sides.push(properties);
                        cursor = next.saturating_sub(1);
                    }
                    _ => {}
                }
                cursor += 1;
            }
            let mut points = Vec::new();
            let mut parsed_sides = Vec::new();
            for side in &sides {
                let Some(plane) = side.get("plane") else {
                    continue;
                };
                let values = numbers(plane);
                if values.len() < 9 {
                    continue;
                }
                let plane_points = values[..9]
                    .chunks_exact(3)
                    .map(|point| Vec3 { x: point[0], y: point[1], z: point[2] })
                    .collect::<Vec<_>>();
                points.extend(plane_points.iter().copied());
                parsed_sides.push((side, plane_points));
            }
            if points.len() >= 18 {
                let min = Vec3 {
                    x: points.iter().map(|point| point.x).fold(f32::INFINITY, f32::min),
                    y: points.iter().map(|point| point.y).fold(f32::INFINITY, f32::min),
                    z: points.iter().map(|point| point.z).fold(f32::INFINITY, f32::min),
                };
                let max = Vec3 {
                    x: points.iter().map(|point| point.x).fold(f32::NEG_INFINITY, f32::max),
                    y: points.iter().map(|point| point.y).fold(f32::NEG_INFINITY, f32::max),
                    z: points.iter().map(|point| point.z).fold(f32::NEG_INFINITY, f32::max),
                };
                if [min.x, min.y, min.z, max.x, max.y, max.z].iter().all(|value| value.is_finite())
                    && max.x > min.x && max.y > min.y && max.z > min.z
                {
                    let defaults_u = default_u_axes();
                    let defaults_v = default_v_axes();
                    let mut face_materials = vec![String::new(); 6];
                    let mut u_axes = defaults_u.to_vec();
                    let mut v_axes = defaults_v.to_vec();
                    for (side, plane_points) in parsed_sides {
                        if let Some(face) = face_index(&plane_points, min, max) {
                            face_materials[face] = side.get("material").cloned().unwrap_or_default();
                            u_axes[face] = axis(side.get("uaxis"), defaults_u[face]);
                            v_axes[face] = axis(side.get("vaxis"), defaults_v[face]);
                        }
                    }
                    let material = face_materials.iter().find(|value| !value.is_empty()).cloned().unwrap_or_else(|| "DEV/DEV_MEASUREGENERIC01".into());
                    for value in &mut face_materials {
                        if value.is_empty() {
                            *value = material.clone();
                        }
                    }
                    brushes.push(Brush { min, max, material, face_materials, u_axes, v_axes });
                }
            }
            index = cursor;
        } else {
            index += 1;
        }
    }
    if brushes.is_empty() {
        return Err("В VMF не найдено ни одного корректного world solid.".into());
    }
    Ok(brushes)
}

fn number(value: f32) -> String {
    if !value.is_finite() || value.abs() < 0.00001 {
        "0".to_string()
    } else {
        format!("{value:.4}").trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn plane(a: Vec3, b: Vec3, c: Vec3) -> String {
    format!(
        "({} {} {}) ({} {} {}) ({} {} {})",
        number(a.x), number(a.y), number(a.z),
        number(b.x), number(b.y), number(b.z),
        number(c.x), number(c.y), number(c.z),
    )
}

fn axis_text(axis: [f32; 5]) -> String {
    format!(
        "[{} {} {} {}] {}",
        number(axis[0]),
        number(axis[1]),
        number(axis[2]),
        number(axis[3]),
        number(axis[4]),
    )
}

fn safe_value(value: &str) -> String {
    value.replace('\\', "/").replace('"', "")
}

pub fn save(brushes: &[Brush], entities: &[Entity]) -> String {
    let mut out = String::from(
        "versioninfo\n{\n \"editorversion\" \"400\"\n \"editorbuild\" \"0\"\n \"mapversion\" \"1\"\n \"formatversion\" \"100\"\n \"prefab\" \"0\"\n}\nvisgroups\n{\n}\nviewsettings\n{\n \"bSnapToGrid\" \"1\"\n \"bShowGrid\" \"1\"\n \"bShowLogicalGrid\" \"0\"\n \"nGridSpacing\" \"16\"\n \"bShow3DGrid\" \"0\"\n}\nworld\n{\n \"id\" \"1\"\n \"mapversion\" \"1\"\n \"classname\" \"worldspawn\"\n \"skyname\" \"sky_day01_01\"\n",
    );
    let mut next_id = 2_i64;
    let default_u = default_u_axes();
    let default_v = default_v_axes();
    for brush in brushes {
        let min = Vec3 {
            x: brush.min.x.min(brush.max.x),
            y: brush.min.y.min(brush.max.y),
            z: brush.min.z.min(brush.max.z),
        };
        let max = Vec3 {
            x: brush.min.x.max(brush.max.x),
            y: brush.min.y.max(brush.max.y),
            z: brush.min.z.max(brush.max.z),
        };
        if ![min.x, min.y, min.z, max.x, max.y, max.z].iter().all(|value| value.is_finite())
            || max.x - min.x < 0.01 || max.y - min.y < 0.01 || max.z - min.z < 0.01
        {
            continue;
        }
        let x0 = min.x;
        let y0 = min.y;
        let z0 = min.z;
        let x1 = max.x;
        let y1 = max.y;
        let z1 = max.z;
        let planes = [
            plane(Vec3 { x: x0, y: y0, z: z0 }, Vec3 { x: x0, y: y1, z: z0 }, Vec3 { x: x0, y: y1, z: z1 }),
            plane(Vec3 { x: x1, y: y1, z: z0 }, Vec3 { x: x1, y: y0, z: z0 }, Vec3 { x: x1, y: y0, z: z1 }),
            plane(Vec3 { x: x1, y: y0, z: z0 }, Vec3 { x: x0, y: y0, z: z0 }, Vec3 { x: x0, y: y0, z: z1 }),
            plane(Vec3 { x: x0, y: y1, z: z0 }, Vec3 { x: x1, y: y1, z: z0 }, Vec3 { x: x1, y: y1, z: z1 }),
            plane(Vec3 { x: x0, y: y1, z: z0 }, Vec3 { x: x0, y: y0, z: z0 }, Vec3 { x: x1, y: y0, z: z0 }),
            plane(Vec3 { x: x0, y: y0, z: z1 }, Vec3 { x: x0, y: y1, z: z1 }, Vec3 { x: x1, y: y1, z: z1 }),
        ];
        let solid_id = next_id;
        next_id += 1;
        out.push_str(&format!(" solid\n {{\n  \"id\" \"{}\"\n", solid_id));
        for face in 0..6 {
            let material = brush.face_materials.get(face).filter(|value| !value.is_empty()).unwrap_or(&brush.material);
            let u = brush.u_axes.get(face).copied().unwrap_or(default_u[face]);
            let v = brush.v_axes.get(face).copied().unwrap_or(default_v[face]);
            out.push_str(&format!(
                "  side\n  {{\n   \"id\" \"{}\"\n   \"plane\" \"{}\"\n   \"material\" \"{}\"\n   \"uaxis\" \"{}\"\n   \"vaxis\" \"{}\"\n   \"rotation\" \"0\"\n   \"lightmapscale\" \"16\"\n   \"smoothing_groups\" \"0\"\n  }}\n",
                next_id,
                planes[face],
                safe_value(material),
                axis_text(u),
                axis_text(v),
            ));
            next_id += 1;
        }
        out.push_str(" }\n");
    }
    out.push_str("}\n");
    for entity in entities {
        out.push_str(&format!(
            "entity\n{{\n \"id\" \"{}\"\n \"classname\" \"{}\"\n \"origin\" \"{} {} {}\"\n",
            next_id,
            safe_value(&entity.classname),
            number(entity.origin.x),
            number(entity.origin.y),
            number(entity.origin.z),
        ));
        let mut properties = entity.properties.clone();
        properties.remove("classname");
        properties.remove("origin");
        properties.entry("angles".into()).or_insert_with(|| "0 0 0".into());
        let mut entries = properties.into_iter().collect::<Vec<_>>();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, value) in entries {
            out.push_str(&format!(" \"{}\" \"{}\"\n", safe_value(&key), safe_value(&value)));
        }
        out.push_str("}\n");
        next_id += 1;
    }
    out.push_str("cameras\n{\n \"activecamera\" \"-1\"\n}\ncordon\n{\n \"mins\" \"(-1024 -1024 -1024)\"\n \"maxs\" \"(1024 1024 1024)\"\n \"active\" \"0\"\n}\n");
    out
}

pub fn load_entities(input: &str) -> Vec<Entity> {
    let tokens = tokenize(input);
    let mut entities = Vec::new();
    let mut index = 0;
    while index + 1 < tokens.len() {
        if matches!(&tokens[index], Token::Word(key) if key.eq_ignore_ascii_case("entity"))
            && matches!(tokens.get(index + 1), Some(Token::Open))
        {
            let (properties, next) = parse_block(&tokens, index + 1);
            if let Some(classname) = properties.get("classname") {
                let origin = properties.get("origin").map(|value| numbers(value)).unwrap_or_default();
                if origin.len() >= 3 {
                    let mut entity_properties = properties.clone();
                    entity_properties.remove("classname");
                    entity_properties.remove("origin");
                    entities.push(Entity {
                        classname: classname.clone(),
                        origin: Vec3 { x: origin[0], y: origin[1], z: origin[2] },
                        properties: entity_properties,
                    });
                }
            }
            index = next;
        } else {
            index += 1;
        }
    }
    entities
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vmf_round_trip_preserves_face_materials_axes_and_entity_keyvalues() {
        let mut brush = crate::default_brushes().remove(0);
        brush.face_materials = (0..6).map(|index| format!("test/material_{index}")).collect();
        brush.u_axes = default_u_axes().to_vec();
        brush.v_axes = default_v_axes().to_vec();
        let entity = crate::make_entity(
            "light".into(),
            Vec3 { x: 12.0, y: 24.0, z: 96.0 },
        );
        let data = save(&[brush], &[entity]);
        let loaded_brushes = load(&data).unwrap();
        let loaded_entities = load_entities(&data);
        assert_eq!(loaded_brushes.len(), 1);
        assert_eq!(loaded_brushes[0].face_materials, (0..6).map(|index| format!("test/material_{index}")).collect::<Vec<_>>());
        assert_eq!(loaded_brushes[0].u_axes, default_u_axes().to_vec());
        assert_eq!(loaded_brushes[0].v_axes, default_v_axes().to_vec());
        assert_eq!(loaded_entities.len(), 1);
        assert_eq!(loaded_entities[0].classname, "light");
        assert_eq!(loaded_entities[0].properties.get("_light").map(String::as_str), Some("255 245 225 450"));
    }
}
