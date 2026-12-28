use crate::{Brush, Vec3};

#[derive(Debug)]
enum Token { Word(String), Open, Close }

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
                    if ch == '"' { break; }
                    if ch == '\\' {
                        if let Some(next) = chars.next() { value.push(next); }
                    } else { value.push(ch); }
                }
                out.push(Token::Word(value));
            }
            c if c.is_whitespace() => {}
            _ => {
                let mut value = String::from(c);
                while let Some(&ch) = chars.peek() {
                    if ch.is_whitespace() || ch == '{' || ch == '}' { break; }
                    value.push(ch);
                    chars.next();
                }
                out.push(Token::Word(value));
            }
        }
    }
    out
}

fn parse_vec3(s: &str) -> Option<Vec3> {
    let n: Vec<f32> = s.split_whitespace().filter_map(|v| v.parse().ok()).collect();
    if n.len() == 3 { Some(Vec3 { x:n[0], y:n[1], z:n[2] }) } else { None }
}

pub fn load(input: &str) -> Result<Vec<Brush>, String> {
    let tokens = tokenize(input);
    let mut brushes = Vec::new();
    let mut i = 0;
    while i + 1 < tokens.len() {
        if let Token::Word(key) = &tokens[i] {
            if key == "solid" && matches!(tokens[i + 1], Token::Open) {
                let mut depth = 1;
                let mut j = i + 2;
                let mut mins = Vec::new();
                let mut maxs = Vec::new();
                let mut material = "DEV/DEV_MEASUREGENERIC01".to_string();
                while j < tokens.len() && depth > 0 {
                    match &tokens[j] {
                        Token::Open => depth += 1,
                        Token::Close => depth -= 1,
                        Token::Word(k) if k == "plane" => {
                            if let (Some(Token::Word(v)), Some(Token::Word(_))) = (tokens.get(j+1), tokens.get(j+2)) {
                                let nums: Vec<f32> = v.split(|c: char| !c.is_numeric() && c != '-' && c != '.').filter_map(|x| x.parse().ok()).collect();
                                if nums.len() >= 9 {
                                    for p in nums.chunks(3).take(3) {
                                        mins.push(Vec3{x:p[0],y:p[1],z:p[2]});
                                        maxs.push(Vec3{x:p[0],y:p[1],z:p[2]});
                                    }
                                }
                            }
                        }
                        Token::Word(k) if k == "material" => {
                            if let Some(Token::Word(v)) = tokens.get(j+1) { material = v.clone(); }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                if !mins.is_empty() {
                    let min = Vec3 { x: mins.iter().map(|v|v.x).fold(f32::INFINITY,f32::min), y:mins.iter().map(|v|v.y).fold(f32::INFINITY,f32::min), z:mins.iter().map(|v|v.z).fold(f32::INFINITY,f32::min) };
                    let max = Vec3 { x: maxs.iter().map(|v|v.x).fold(f32::NEG_INFINITY,f32::max), y:maxs.iter().map(|v|v.y).fold(f32::NEG_INFINITY,f32::max), z:maxs.iter().map(|v|v.z).fold(f32::NEG_INFINITY,f32::max) };
                    if max.x > min.x && max.y > min.y && max.z > min.z { brushes.push(Brush { min, max, material }); }
                }
                i = j;
                continue;
            }
        }
        i += 1;
    }
    Ok(brushes)
}

pub fn save(brushes: &[Brush]) -> String {
    let mut out = String::from("versioninfo\n{\n \"editorversion\" \"400\"\n \"editorbuild\" \"0\"\n \"mapversion\" \"1\"\n \"formatversion\" \"100\"\n \"prefab\" \"0\"\n}\nworld\n{\n \"id\" \"1\"\n \"classname\" \"worldspawn\"\n");
    for (index,b) in brushes.iter().enumerate() {
        let x0=b.min.x; let y0=b.min.y; let z0=b.min.z; let x1=b.max.x; let y1=b.max.y; let z1=b.max.z;
        let planes = [
            format!("({x0} {y0} {z0}) ({x0} {y1} {z0}) ({x0} {y1} {z1})"),
            format!("({x1} {y0} {z0}) ({x1} {y1} {z1}) ({x1} {y1} {z0})"),
            format!("({x0} {y0} {z0}) ({x1} {y0} {z1}) ({x1} {y0} {z0})"),
            format!("({x0} {y1} {z0}) ({x1} {y1} {z0}) ({x1} {y1} {z1})"),
            format!("({x0} {y0} {z0}) ({x0} {y1} {z1}) ({x1} {y1} {z1})"),
            format!("({x0} {y0} {z1}) ({x1} {y1} {z1}) ({x0} {y1} {z1})")
        ];
        out.push_str(&format!(" solid\n {{\n  \"id\" \"{}\"\n", index+2));
        for (side,plane) in planes.iter().enumerate() {
            out.push_str(&format!("  side\n  {{\n   \"id\" \"{}\"\n   \"plane\" \"{}\"\n   \"material\" \"{}\"\n   \"uaxis\" \"[1 0 0 0] 0.25\"\n   \"vaxis\" \"[0 -1 0 0] 0.25\"\n   \"rotation\" \"0\"\n   \"lightmapscale\" \"16\"\n   \"smoothing_groups\" \"0\"\n  }}\n", index*6+side+2, plane, b.material));
        }
        out.push_str(" }\n");
    }
    out.push_str("}\n");
    out
}
