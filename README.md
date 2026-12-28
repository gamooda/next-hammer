# Next Hammer

Современный редактор карт для Garry's Mod на Rust, egui и wgpu.

## Первая версия

- Четыре окна: перспектива, сверху XY, спереди XZ и сбоку YZ.
- Базовая отрисовка брашей и выбор объектов.
- Открытие и сохранение VMF.
- Настройка инструментов VBSP, VVIS и VRAD.
- Запуск компиляции клавишей F9.
- Русский интерфейс.

## Сборка

Требуется Rust stable и инструменты сборки Visual Studio C++ для Windows.

```powershell
cargo build --release
```

Готовый Windows ZIP публикуется как артефакт GitHub Actions. Для создания GitHub Release отправьте тег вида `v0.1.0`.
