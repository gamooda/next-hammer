use crate::AppConfig;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    thread,
};

pub fn load_config() -> AppConfig {
    fs::read_to_string(config_path())
        .ok()
        .and_then(|data| serde_json::from_str(&data).ok())
        .unwrap_or_default()
}

pub fn save_config(config: &AppConfig) {
    if let Ok(data) = serde_json::to_string_pretty(config) {
        let _ = fs::write(config_path(), data);
    }
}

fn config_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.join("next-hammer.json")))
        .unwrap_or_else(|| PathBuf::from("next-hammer.json"))
}

fn find_in_directory(directory: &Path, executable: &str, depth: usize) -> Option<PathBuf> {
    let entries = fs::read_dir(directory).ok()?;
    let mut directories = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path.file_name().and_then(|name| name.to_str())
                .map(|name| name.eq_ignore_ascii_case(executable))
                .unwrap_or(false)
        {
            return Some(path);
        }
        if depth > 0 && path.is_dir() {
            directories.push(path);
        }
    }
    for child in directories {
        if let Some(found) = find_in_directory(&child, executable, depth - 1) {
            return Some(found);
        }
    }
    None
}

pub fn find_executable(folder: &Path, executable: &str) -> Option<PathBuf> {
    let mut roots = vec![folder.to_path_buf(), folder.join("bin")];
    if let Some(parent) = folder.parent() {
        roots.push(parent.to_path_buf());
        roots.push(parent.join("bin"));
    }
    for root in roots {
        let candidate = root.join(executable);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    find_in_directory(folder, executable, 3)
}

pub fn find_game_directory(executable: &str) -> Option<PathBuf> {
    let path = Path::new(executable);
    let mut candidates = Vec::new();
    if path.is_dir() {
        candidates.push(path.to_path_buf());
    } else if let Some(parent) = path.parent() {
        candidates.push(parent.to_path_buf());
    }
    for base in candidates.clone() {
        candidates.push(base.join("garrysmod"));
        if let Some(parent) = base.parent() {
            candidates.push(parent.join("garrysmod"));
        }
    }
    for base in candidates {
        let mut current = Some(base.as_path());
        let mut depth = 0;
        while let Some(directory) = current {
            if directory.join("gameinfo.txt").is_file() {
                return Some(directory.to_path_buf());
            }
            let nested = directory.join("garrysmod");
            if nested.join("gameinfo.txt").is_file() {
                return Some(nested);
            }
            if depth >= 8 {
                break;
            }
            current = directory.parent();
            depth += 1;
        }
    }
    None
}

fn send_output(sender: &mpsc::Sender<String>, label: &str, output: std::process::Output) -> bool {
    let _ = sender.send(format!("{label}: завершено с кодом {:?}", output.status.code()));
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    for line in stdout.lines().chain(stderr.lines()) {
        let normalized = line.trim();
        if normalized.is_empty() {
            continue;
        }
        let lower = normalized.to_ascii_lowercase();
        if lower.contains("warning") || lower.contains("предупреждение") {
            let _ = sender.send(format!("Предупреждение {label}: {normalized}"));
        } else {
            let _ = sender.send(normalized.to_string());
        }
    }
    if !output.status.success() {
        let _ = sender.send(format!("Компиляция остановлена: ошибка {label}"));
        return false;
    }
    true
}

pub fn compile(config: AppConfig, map: PathBuf, sender: mpsc::Sender<String>) {
    thread::spawn(move || {
        let bsp = map.with_extension("bsp");
        let prt = map.with_extension("prt");
        let game_dir = find_game_directory(&config.gmod)
            .or_else(|| find_game_directory(&config.vbsp));
        let Some(game_dir) = game_dir else {
            let _ = sender.send("Не удалось найти папку Garry's Mod с gameinfo.txt. Проверьте пути к gmod.exe или vbsp.exe.".into());
            return;
        };
        let _ = sender.send(format!("Папка игры: {}", game_dir.display()));
        if config.vbsp.trim().is_empty() || config.vvis.trim().is_empty() || config.vrad.trim().is_empty() {
            let _ = sender.send("Компиляция отменена: укажите пути к VBSP, VVIS и VRAD.".into());
            return;
        }
        let _ = fs::remove_file(&prt);
        let _ = fs::remove_file(&bsp);
        let vbsp = Command::new(&config.vbsp)
            .arg("-game")
            .arg(&game_dir)
            .arg(&map)
            .current_dir(&game_dir)
            .output();
        match vbsp {
            Ok(output) => {
                if !send_output(&sender, "VBSP", output) {
                    return;
                }
            }
            Err(error) => {
                let _ = sender.send(format!("Не удалось запустить VBSP: {error}"));
                return;
            }
        }
        if !bsp.is_file() {
            let _ = sender.send(format!("VBSP завершился без BSP-файла: {}", bsp.display()));
            return;
        }
        if !prt.is_file() {
            let _ = sender.send("VBSP не создал .prt. Карта протекает или не образует закрытый мир; VVIS запускать нельзя. Проверьте геометрию и положение всех энтити.".into());
            if map.with_extension("lin").is_file() {
                let _ = sender.send(format!("Файл утечки: {}", map.with_extension("lin").display()));
            }
            return;
        }
        let vvis = Command::new(&config.vvis)
            .arg("-game")
            .arg(&game_dir)
            .arg(&bsp)
            .current_dir(&game_dir)
            .output();
        match vvis {
            Ok(output) => {
                if !send_output(&sender, "VVIS", output) {
                    return;
                }
            }
            Err(error) => {
                let _ = sender.send(format!("Не удалось запустить VVIS: {error}"));
                return;
            }
        }
        let vrad = Command::new(&config.vrad)
            .arg("-game")
            .arg(&game_dir)
            .arg(&bsp)
            .current_dir(&game_dir)
            .output();
        match vrad {
            Ok(output) => {
                if !send_output(&sender, "VRAD", output) {
                    return;
                }
            }
            Err(error) => {
                let _ = sender.send(format!("Не удалось запустить VRAD: {error}"));
                return;
            }
        }
        if !bsp.is_file() {
            let _ = sender.send(format!("Компиляция не оставила BSP-файл: {}", bsp.display()));
            return;
        }
        let maps_dir = game_dir.join("maps");
        if let Err(error) = fs::create_dir_all(&maps_dir) {
            let _ = sender.send(format!("Не удалось создать папку maps: {error}"));
            return;
        }
        let destination = maps_dir.join(bsp.file_name().unwrap_or_default());
        if let Err(error) = fs::copy(&bsp, &destination) {
            let _ = sender.send(format!("Не удалось скопировать BSP в {}: {error}", destination.display()));
            return;
        }
        let _ = sender.send(format!("BSP скопирован: {}", destination.display()));
        let _ = sender.send(format!("Компиляция завершена: {}", bsp.display()));
        if config.launch_game && !config.gmod.trim().is_empty() {
            let result = Command::new(&config.gmod)
                .args(["-dev", "-console", "+map"])
                .arg(map.file_stem().unwrap_or_default())
                .current_dir(&game_dir)
                .spawn();
            let _ = sender.send(format!(
                "Запуск игры: {}",
                if result.is_ok() { "выполнен" } else { "ошибка" }
            ));
        }
    });
}

pub fn save_map(brushes: &[crate::Brush], entities: &[crate::Entity], path: &Path) -> Result<(), String> {
    fs::write(path, crate::vmf::save(brushes, entities)).map_err(|error| error.to_string())
}
