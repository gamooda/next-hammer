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
    find_in_directory(folder, executable, 2)
}

pub fn compile(config: AppConfig, map: PathBuf, sender: mpsc::Sender<String>) {
    thread::spawn(move || {
        let bsp = map.with_extension("bsp");
        let game_dir = Path::new(&config.gmod).parent().map(Path::to_path_buf);
        for (label, executable, input) in [
            ("VBSP", config.vbsp.as_str(), map.as_path()),
            ("VVIS", config.vvis.as_str(), bsp.as_path()),
            ("VRAD", config.vrad.as_str(), bsp.as_path()),
        ] {
            if executable.trim().is_empty() {
                let _ = sender.send(format!("{label}: не указан путь к программе"));
                return;
            }
            let mut command = Command::new(executable);
            if let Some(directory) = &game_dir {
                command.arg("-game").arg(directory);
            }
            let result = command.arg(input).output();
            match result {
                Ok(output) => {
                    let _ = sender.send(format!("{label}: завершено с кодом {:?}", output.status.code()));
                    for line in String::from_utf8_lossy(&output.stdout).lines() {
                        let _ = sender.send(line.to_string());
                    }
                    for line in String::from_utf8_lossy(&output.stderr).lines() {
                        let _ = sender.send(line.to_string());
                    }
                    if !output.status.success() {
                        let _ = sender.send(format!("Компиляция остановлена: ошибка {label}"));
                        return;
                    }
                }
                Err(error) => {
                    let _ = sender.send(format!("Не удалось запустить {label}: {error}"));
                    return;
                }
            }
        }
        let _ = sender.send(format!("Компиляция завершена: {}", bsp.display()));
        if config.launch_game && !config.gmod.trim().is_empty() {
            let result = Command::new(config.gmod)
                .args(["-dev", "-console", "+map"])
                .arg(map.file_stem().unwrap_or_default())
                .spawn();
            let _ = sender.send(format!(
                "Запуск игры: {}",
                if result.is_ok() { "выполнен" } else { "ошибка" }
            ));
        }
    });
}

pub fn save_map(brushes: &[crate::Brush], path: &Path) -> Result<(), String> {
    fs::write(path, crate::vmf::save(brushes)).map_err(|error| error.to_string())
}
