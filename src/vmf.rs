use crate::{Brush, Entity, Vec3};

#[derive(Debug)]
enum Token {
    Word(String),
    Open,
    Close,
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close),
            '"' => {
                let mut value = String::new();
                while let Some(ch) = chars.next() {
                    if ch == '"' {
                        break;
                    }
                    if ch == '\\' {
                        if let Some(next) = chars.next() {
                            value.push(next);
                        }
                    } else {
                        value.push(ch);
                    }
                }
                out.push(Token::Word(value));
            }
            c if c.is_whitespace() => {}
            _ => {
                let mut value = String::from(c);
                while let Some(&ch) = chars.peek() {
                    if ch.is_whitespace() || ch == '{' || ch == '}' {
                        break;
                    }
                    value.push(ch);
                    chars.next();
                }
                out.push(Token::Word(value));
            }
        }
    }
    out
}

pub fn load(input: &str) -> Result<Vec<Brush>, String> {
    let tokens = tokenize(input);
    let mut brushes = Vec::new();
    let mut i = 0;
    while i + 1 < tokens.len() {
        if let Token::Word(key) = &tokens[i] {
            if key == "solid" && matches!(tokens.get(i + 1), Some(Token::Open)) {
                let mut depth = 1;
                let mut j = i + 2;
                let mut points = Vec::new();
                let mut material = "DEV/DEV_MEASUREGENERIC01".to_string();
                while j < tokens.len() && depth > 0 {
                    match &tokens[j] {
                        Token::Open => depth += 1,
                        Token::Close => depth -= 1,
                        Token::Word(k) if k == "plane" => {
                            if let Some(Token::Word(value)) = tokens.get(j + 1) {
                                let numbers: Vec<f32> = value
                                    .split(|c: char| !c.is_numeric() && c != '-' && c != '.' && c != 'e' && c != 'E' && c != '+')
                                    .filter_map(|part| part.parse().ok())
                                    .collect();
                                for chunk in numbers.chunks(3) {
                                    if chunk.len() == 3 {
                                        points.push(Vec3 { x: chunk[0], y: chunk[1], z: chunk[2] });
                                    }
                                }
                            }
                        }
                        Token::Word(k) if k == "material" => {
                            if let Some(Token::Word(value)) = tokens.get(j + 1) {
                                material = value.clone();
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                if !points.is_empty() {
                    let min = Vec3 {
                        x: points.iter().map(|v| v.x).fold(f32::INFINITY, f32::min),
                        y: points.iter().map(|v| v.y).fold(f32::INFINITY, f32::min),
                        z: points.iter().map(|v| v.z).fold(f32::INFINITY, f32::min),
                    };
                    let max = Vec3 {
                        x: points.iter().map(|v| v.x).fold(f32::NEG_INFINITY, f32::max),
                        y: points.iter().map(|v| v.y).fold(f32::NEG_INFINITY, f32::max),
                        z: points.iter().map(|v| v.z).fold(f32::NEG_INFINITY, f32::max),
                    };
                    if max.x > min.x && max.y > min.y && max.z > min.z {
                        brushes.push(Brush { min, max, material });
                    }
                }
                i = j;
                continue;
            }
        }
        i += 1;
    }
    Ok(brushes)
}

fn number(value: f32) -> String {
    if !value.is_finite() || value.abs() < 0.00001 {
        "0".to_string()
    } else {
        let text = format!("{value:.4}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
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

pub fn save(brushes: &[Brush], entities: &[Entity]) -> String {
    let mut out = String::from(
        "versioninfo\n{\n \"editorversion\" \"400\"\n \"editorbuild\" \"0\"\n \"mapversion\" \"1\"\n \"formatversion\" \"100\"\n \"prefab\" \"0\"\n}\nvisgroups\n{\n}\nviewsettings\n{\n \"bSnapToGrid\" \"1\"\n \"bShowGrid\" \"1\"\n \"bShowLogicalGrid\" \"0\"\n \"nGridSpacing\" \"16\"\n \"bShow3DGrid\" \"0\"\n}\nworld\n{\n \"id\" \"1\"\n \"mapversion\" \"1\"\n \"classname\" \"worldspawn\"\n \"skyname\" \"sky_day01_01\"\n",
    );

    let mut next_id = 2_i64;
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
        if ![min.x, min.y, min.z, max.x, max.y, max.z].iter().all(|v| v.is_finite())
            || max.x - min.x < 0.01
            || max.y - min.y < 0.01
            || max.z - min.z < 0.01
        {
            continue;
        }

        let x0 = min.x;
        let y0 = min.y;
        let z0 = min.z;
        let x1 = max.x;
        let y1 = max.y;
        let z1 = max.z;

        let faces = [
            (
                plane(
                    Vec3 { x: x0, y: y0, z: z0 },
                    Vec3 { x: x0, y: y1, z: z0 },
                    Vec3 { x: x0, y: y1, z: z1 },
                ),
                "[0 1 0 0] 0.25",
                "[0 0 -1 0] 0.25",
            ),
            (
                plane(
                    Vec3 { x: x1, y: y1, z: z0 },
                    Vec3 { x: x1, y: y0, z: z0 },
                    Vec3 { x: x1, y: y0, z: z1 },
                ),
                "[0 1 0 0] 0.25",
                "[0 0 -1 0] 0.25",
            ),
            (
                plane(
                    Vec3 { x: x1, y: y0, z: z0 },
                    Vec3 { x: x0, y: y0, z: z0 },
                    Vec3 { x: x0, y: y0, z: z1 },
                ),
                "[1 0 0 0] 0.25",
                "[0 0 -1 0] 0.25",
            ),
            (
                plane(
                    Vec3 { x: x0, y: y1, z: z0 },
                    Vec3 { x: x1, y: y1, z: z0 },
                    Vec3 { x: x1, y: y1, z: z1 },
                ),
                "[1 0 0 0] 0.25",
                "[0 0 -1 0] 0.25",
            ),
            (
                plane(
                    Vec3 { x: x0, y: y1, z: z0 },
                    Vec3 { x: x0, y: y0, z: z0 },
                    Vec3 { x: x1, y: y0, z: z0 },
                ),
                "[1 0 0 0] 0.25",
                "[0 -1 0 0] 0.25",
            ),
            (
                plane(
                    Vec3 { x: x0, y: y0, z: z1 },
                    Vec3 { x: x0, y: y1, z: z1 },
                    Vec3 { x: x1, y: y1, z: z1 },
                ),
                "[1 0 0 0] 0.25",
                "[0 -1 0 0] 0.25",
            ),
        ];

        let solid_id = next_id;
        next_id += 1;
        out.push_str(&format!(" solid\n {{\n  \"id\" \"{}\"\n", solid_id));
        for (face, (plane_text, uaxis, vaxis)) in faces.iter().enumerate() {
            out.push_str(&format!(
                "  side\n  {{\n   \"id\" \"{}\"\n   \"plane\" \"{}\"\n   \"material\" \"DEV/DEV_MEASUREGENERIC01\"\n   \"uaxis\" \"{}\"\n   \"vaxis\" \"{}\"\n   \"rotation\" \"0\"\n   \"lightmapscale\" \"16\"\n   \"smoothing_groups\" \"0\"\n  }}\n",
                next_id, plane_text, uaxis, vaxis,
            ));
            next_id += 1;
        }
        out.push_str(" }\n");
    }

    out.push_str("}\n");
    for entity in entities {
        out.push_str(&format!(
            "entity\n{{\n \"id\" \"{}\"\n \"classname\" \"{}\"\n \"origin\" \"{} {} {}\"\n \"angles\" \"0 0 0\"\n}}\n",
            next_id,
            entity.classname.replace('"', ""),
            number(entity.origin.x),
            number(entity.origin.y),
            number(entity.origin.z),
        ));
        next_id += 1;
    }
    out.push_str("cameras\n{\n \"activecamera\" \"-1\"\n}\ncordon\n{\n \"mins\" \"(-1024 -1024 -1024)\"\n \"maxs\" \"(1024 1024 1024)\"\n \"active\" \"0\"\n}\n");
    out
}

pub fn load_entities(input: &str) -> Vec<Entity> {
    let tokens = tokenize(input);
    let mut entities = Vec::new();
    let mut i = 0;
    while i + 1 < tokens.len() {
        if matches!(&tokens[i], Token::Word(key) if key == "entity") && matches!(tokens.get(i + 1), Some(Token::Open)) {
            let mut depth = 1;
            let mut j = i + 2;
            let mut classname = String::new();
            let mut origin = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
            while j < tokens.len() && depth > 0 {
                match &tokens[j] {
                    Token::Open => depth += 1,
                    Token::Close => depth -= 1,
                    Token::Word(key) if key == "classname" => {
                        if let Some(Token::Word(value)) = tokens.get(j + 1) { classname = value.clone(); }
                    }
                    Token::Word(key) if key == "origin" => {
                        if let Some(Token::Word(value)) = tokens.get(j + 1) {
                            let values = value.split_whitespace().filter_map(|part| part.parse::<f32>().ok()).collect::<Vec<_>>();
                            if values.len() >= 3 { origin = Vec3 { x: values[0], y: values[1], z: values[2] }; }
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            if !classname.is_empty() { entities.push(Entity { classname, origin }); }
            i = j;
        } else {
            i += 1;
        }
    }
    entities
}
