use crate::AppConfig;
use std::{fs, path::{Path, PathBuf}, process::Command, sync::mpsc, thread};

pub fn load_config() -> AppConfig {
    fs::read_to_string(config_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save_config(config: &AppConfig) {
    if let Ok(data) = serde_json::to_string_pretty(config) { let _ = fs::write(config_path(), data); }
}

fn config_path() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p|p.join("next-hammer.json"))).unwrap_or_else(||PathBuf::from("next-hammer.json"))
}

pub fn compile(config: AppConfig, map: PathBuf, sender: mpsc::Sender<String>) {
    thread::spawn(move || {
        let bsp = map.with_extension("bsp");
        let game_dir = Path::new(&config.gmod).parent().map(Path::to_path_buf);
        for (label, executable, input) in [
            ("VBSP", config.vbsp.as_str(), map.as_path()),
            ("VVIS", config.vvis.as_str(), bsp.as_path()),
            ("VRAD", config.vrad.as_str(), bsp.as_path())
        ] {
            if executable.trim().is_empty() { let _=sender.send(format!("{label}: не указан путь к программе")); return; }
            let mut command = Command::new(executable);
            if let Some(dir) = &game_dir { command.arg("-game").arg(dir); }
            let result = command.arg(input).output();
            match result {
                Ok(output) => {
                    let _=sender.send(format!("{label}: завершено с кодом {:?}",output.status.code()));
                    for line in String::from_utf8_lossy(&output.stdout).lines() { let _=sender.send(line.to_string()); }
                    for line in String::from_utf8_lossy(&output.stderr).lines() { let _=sender.send(line.to_string()); }
                    if !output.status.success() { let _=sender.send(format!("Компиляция остановлена: ошибка {label}")); return; }
                }
                Err(e) => { let _=sender.send(format!("Не удалось запустить {label}: {e}")); return; }
            }
        }
        let _=sender.send(format!("Компиляция завершена: {}",bsp.display()));
        if config.launch_game && !config.gmod.trim().is_empty() {
            let result=Command::new(config.gmod).args(["-dev","-console","+map"]).arg(map.file_stem().unwrap_or_default()).spawn();
            let _=sender.send(format!("Запуск игры: {}",if result.is_ok() {"выполнен"} else {"ошибка"}));
        }
    });
}

pub fn save_map(brushes: &[crate::Brush], path: &Path) -> Result<(),String> {
    fs::write(path,crate::vmf::save(brushes)).map_err(|e|e.to_string())
}
