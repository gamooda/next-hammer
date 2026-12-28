use crate::{
    compiler, renderer, viewport, Brush, EditorApp, Vec3,
};
use egui::{Color32, Sense, Stroke};

pub fn draw(app: &mut EditorApp, ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    let texture_root = compiler::find_game_directory(&app.config.gmod)
        .or_else(|| compiler::find_game_directory(&app.config.vbsp));
    if texture_root != app.texture_root {
        app.textures.clear();
        app.missing_textures.clear();
        app.texture_root = texture_root;
    }
    renderer::load_textures(
        ctx,
        &app.brushes,
        &app.config,
        &mut app.textures,
        &mut app.missing_textures,
    );

    if !ctx.wants_keyboard_input() {
        if ctx.input(|input| input.key_pressed(egui::Key::OpenBracket)) {
            app.grid = (app.grid * 0.5).max(1.0);
        }
        if ctx.input(|input| input.key_pressed(egui::Key::CloseBracket)) {
            app.grid = (app.grid * 2.0).min(512.0);
        }
        let copy = ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::C));
        let paste = ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::V));
        if copy {
            app.clipboard = app.selected.and_then(|index| app.brushes.get(index).cloned());
        }
        if paste {
            if let Some(mut brush) = app.clipboard.clone() {
                let offset = app.grid.max(1.0);
                brush.min.x += offset;
                brush.min.y += offset;
                brush.min.z += offset;
                brush.max.x += offset;
                brush.max.y += offset;
                brush.max.z += offset;
                app.brushes.push(brush);
                app.selected = Some(app.brushes.len() - 1);
                app.selected_face = None;
            }
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Enter)) {
            app.brush_create = None;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            if let Some((index, _, _)) = app.brush_create.take() {
                if index < app.brushes.len() {
                    app.brushes.remove(index);
                    app.selected = None;
                    app.selected_face = None;
                }
            }
        }
    }

    if !ctx.wants_keyboard_input() && ctx.input(|input| input.key_pressed(egui::Key::Delete)) {
        if let Some(index) = app.selected.take() {
            app.brush_drag = None;
            if index < app.brushes.len() {
                app.brushes.remove(index);
                app.logs.push("Браш удалён.".into());
                app.selected = if app.brushes.is_empty() {
                    None
                } else {
                    Some(index.min(app.brushes.len() - 1))
                };
                app.selected_face = None;
            }
        }
    }

    egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.heading("NEXT HAMMER");
            ui.separator();
            if ui.button("Новая карта").clicked() {
                app.brushes = crate::default_brushes();
                app.entities = vec![
                    crate::make_entity("info_player_start".into(), Vec3 { x: 0.0, y: 0.0, z: 16.0 }),
                    crate::make_entity("light".into(), Vec3 { x: 0.0, y: 0.0, z: 208.0 }),
                ];
                app.selected = Some(0);
                app.selected_face = None;
                app.brush_drag = None;
                app.path = None;
            }
            if ui.button("Открыть").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Valve Map Format", &["vmf"])
                    .pick_file()
                {
                    match std::fs::read_to_string(&path) {
                        Ok(data) => match crate::vmf::load(&data) {
                            Ok(brushes) => {
                                app.brushes = brushes;
                                app.entities = crate::vmf::load_entities(&data);
                                app.selected = None;
                                app.selected_face = None;
                                app.brush_drag = None;
                                app.brush_create = None;
                                app.path = Some(path);
                                app.logs.push("VMF загружен.".into());
                            }
                            Err(error) => app.logs.push(format!("Ошибка открытия VMF: {error}")),
                        },
                        Err(error) => app.logs.push(format!("Ошибка открытия VMF: {error}")),
                    }                }
            }
            if ui.button("Сохранить").clicked() {
                save(app);
            }
            if ui.button("Добавить блок").clicked() {
                let size = app.grid.max(1.0);
                app.brushes.push(Brush {
                    min: Vec3 { x: -size * 2.0, y: -size * 2.0, z: 0.0 },
                    max: Vec3 { x: size * 2.0, y: size * 2.0, z: size * 4.0 },
                    material: "DEV/DEV_MEASUREGENERIC01".into(),
                    face_materials: Vec::new(),
                    u_axes: Vec::new(),
                    v_axes: Vec::new(),
                });
                app.selected = Some(app.brushes.len() - 1);
                app.selected_face = None;
            }
            if ui.button("Настройки").clicked() {
                app.settings_open = true;
            }
            if ui.button("Консоль").clicked() {
                app.console_open = !app.console_open;
            }
            ui.separator();
            ui.label(format!("Объектов: {}", app.brushes.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label("F9 — компиляция");
            });
        });
    });

    if ctx.input(|input| input.key_pressed(egui::Key::F9)) {
        save(app);
        if let Some(path) = app.path.clone() {
            let (sender, receiver) = std::sync::mpsc::channel();
            app.receiver = Some(receiver);
            compiler::compile(app.config.clone(), path, sender);
            app.logs.push("Компиляция запущена.".into());
        } else {
            app.logs.push("Сначала сохраните карту.".into());
        }
    }

    egui::SidePanel::left("hammer_tools")
        .resizable(false)
        .default_width(150.0)
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.heading("TOOLS");
                ui.separator();
                for (index, label) in ["Выбор", "Камера", "Браш", "Энтити", "Текстуры"].iter().enumerate() {
                    if ui.selectable_label(app.active_tool == index, *label).clicked() {
                        app.active_tool = index;
                        if index != 4 {
                            app.selected_face = None;
                        }
                    }
                }
                if app.active_tool == 3 {
                    egui::ComboBox::from_label("Класс")
                        .selected_text(&app.entity_class)
                        .show_ui(ui, |ui| {
                            for classname in ["info_player_start", "light"] {
                                ui.selectable_value(&mut app.entity_class, classname.to_string(), classname);
                            }
                        });
                }
                ui.separator();
                ui.label("Сетка");
                ui.add(egui::DragValue::new(&mut app.grid).range(1.0..=512.0).speed(1.0));
            });
        });

    egui::SidePanel::right("hammer_properties")
        .resizable(true)
        .default_width(238.0)
        .show(ctx, |ui| {
            ui.heading("Текстура");
            if let Some(index) = app.selected {
                if let Some(brush) = app.brushes.get_mut(index) {
                    if app.active_tool == 4 {
                        if brush.face_materials.len() != 6 {
                            brush.face_materials = vec![brush.material.clone(); 6];
                        }
                        let face = app.selected_face.unwrap_or(0).min(5);
                        ui.label(format!("Материал грани {}", face + 1));
                        ui.text_edit_singleline(&mut brush.face_materials[face]);
                        for material in [
                            "DEV/DEV_MEASUREGENERIC01",
                            "TOOLS/TOOLSNODRAW",
                            "TOOLS/TOOLSSKYBOX",
                        ] {
                            if ui.selectable_label(brush.face_materials[face].eq_ignore_ascii_case(material), material).clicked() {
                                brush.face_materials[face] = material.to_string();
                            }
                        }
                    } else {
                        ui.label("Материал браша");
                        ui.text_edit_singleline(&mut brush.material);
                        for material in [
                            "DEV/DEV_MEASUREGENERIC01",
                            "TOOLS/TOOLSNODRAW",
                            "TOOLS/TOOLSSKYBOX",
                        ] {
                            if ui.selectable_label(brush.material.eq_ignore_ascii_case(material), material).clicked() {
                                brush.material = material.to_string();
                                if !brush.face_materials.is_empty() {
                                    brush.face_materials = vec![brush.material.clone(); 6];
                                }
                            }
                        }
                    }
                    ui.separator();
                    ui.heading("Свойства браша");
                    ui.label(format!("Индекс: {}", index + 1));
                    ui.label(format!("Мин: {:.0} {:.0} {:.0}", brush.min.x, brush.min.y, brush.min.z));
                    ui.label(format!("Макс: {:.0} {:.0} {:.0}", brush.max.x, brush.max.y, brush.max.z));
                    ui.label(format!(
                        "Размер: {:.0} × {:.0} × {:.0}",
                        (brush.max.x - brush.min.x).abs(),
                        (brush.max.y - brush.min.y).abs(),
                        (brush.max.z - brush.min.z).abs()
                    ));
                }
            } else {
                ui.label("Объект не выбран");
                ui.separator();
                ui.label("Выберите браш в окне проекции.");
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.label(format!("Объектов: {}", app.brushes.len()));
            });
        });

    egui::CentralPanel::default().show(ctx, |ui| {
        let available = ui.available_size();
        let gap = 6.0;
        let console_height = if app.console_open { 120.0 } else { 0.0 };
        let cell = egui::vec2(
            (available.x - gap) / 2.0,
            (available.y - gap - console_height) / 2.0,
        );

        for row in 0..2 {
            ui.horizontal(|ui| {
                for column in 0..2 {
                    let index = row * 2 + column;
                    let (rect, response) = ui.allocate_exact_size(cell, Sense::click_and_drag());
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, 4.0, Color32::from_rgb(25, 29, 36));
                    let title = match index {
                        0 => "Перспектива",
                        1 => "Сверху — XY",
                        2 => "Спереди — XZ",
                        _ => "Сбоку — YZ",
                    };
                    painter.text(
                        rect.left_top() + egui::vec2(10.0, 8.0),
                        egui::Align2::LEFT_TOP,
                        title,
                        egui::FontId::proportional(13.0),
                        Color32::from_gray(205),
                    );

                    if index == 0 {
                        renderer::draw_3d(&painter, rect, &app.brushes, app.selected, app.selected_face, app.camera, &app.textures);

                        if app.active_tool == 1 && (response.drag_started_by(egui::PointerButton::Secondary)
                            || (response.hovered()
                                && ctx.input(|input| input.pointer.button_pressed(egui::PointerButton::Secondary))))
                        {
                            response.request_focus();
                        }

                        if app.active_tool == 1 && response.dragged_by(egui::PointerButton::Secondary) {
                            let delta = ctx.input(|input| input.pointer.delta());
                            app.camera.yaw += delta.x * 0.008;
                            app.camera.pitch = (app.camera.pitch - delta.y * 0.008).clamp(-1.50, 1.50);
                        }

                        if app.active_tool == 1 && response.has_focus()
                            && ctx.input(|input| input.pointer.button_down(egui::PointerButton::Secondary))
                        {
                            let (forward, right, vertical, delta_time) = ctx.input(|input| {
                                let yaw = app.camera.yaw;
                                let pitch = app.camera.pitch;
                                let (sin_yaw, cos_yaw) = yaw.sin_cos();
                                let (sin_pitch, cos_pitch) = pitch.sin_cos();
                                (
                                    Vec3 {
                                        x: cos_pitch * cos_yaw,
                                        y: cos_pitch * sin_yaw,
                                        z: sin_pitch,
                                    },
                                    Vec3 {
                                        x: -sin_yaw,
                                        y: cos_yaw,
                                        z: 0.0,
                                    },
                                    Vec3 { x: 0.0, y: 0.0, z: 1.0 },
                                    input.stable_dt,
                                )
                            });
                            let movement = ctx.input(|input| {
                                let mut direction = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
                                if input.key_down(egui::Key::W) {
                                    direction.x += forward.x;
                                    direction.y += forward.y;
                                    direction.z += forward.z;
                                }
                                if input.key_down(egui::Key::S) {
                                    direction.x -= forward.x;
                                    direction.y -= forward.y;
                                    direction.z -= forward.z;
                                }
                                if input.key_down(egui::Key::D) {
                                    direction.x += right.x;
                                    direction.y += right.y;
                                }
                                if input.key_down(egui::Key::A) {
                                    direction.x -= right.x;
                                    direction.y -= right.y;
                                }
                                if input.key_down(egui::Key::Space) {
                                    direction.z += vertical.z;
                                }
                                if input.modifiers.shift {
                                    direction.z -= vertical.z;
                                }
                                direction
                            });
                            let length = (movement.x * movement.x
                                + movement.y * movement.y
                                + movement.z * movement.z)
                                .sqrt();
                            if length > 0.0 {
                                let speed = 420.0 * delta_time.max(0.0);
                                app.camera.position.x += movement.x / length * speed;
                                app.camera.position.y += movement.y / length * speed;
                                app.camera.position.z += movement.z / length * speed;
                            }
                        }

                        if response.clicked_by(egui::PointerButton::Primary) && (app.active_tool == 0 || app.active_tool == 4) {
                            if let Some(pointer) = response.interact_pointer_pos() {
                                if let Some((brush, face)) = renderer::pick_3d(rect, pointer, &app.brushes, app.camera) {
                                    app.selected = Some(brush);
                                    app.selected_face = if app.active_tool == 4 { Some(face) } else { None };
                                } else {
                                    app.selected = None;
                                    app.selected_face = None;
                                }
                            }
                        }
                    } else {
                        let axis = index - 1;
                        let mut view = app.views_2d[axis];

                        if response.hovered() {
                            let scroll = ctx.input(|input| input.smooth_scroll_delta.y);
                            if scroll.abs() > 0.0 {
                                if let Some(pointer) = ctx.input(|input| input.pointer.hover_pos()) {
                                    let before = viewport::screen_to_world(pointer, rect, view);
                                    view.zoom = (view.zoom * (scroll * 0.0015).exp()).clamp(0.035, 8.0);
                                    let center = rect.center();
                                    view.pan.x = before.x - (pointer.x - center.x) / view.zoom;
                                    view.pan.y = before.y - (center.y - pointer.y) / view.zoom;
                                }
                            }
                        }

                        if response.dragged_by(egui::PointerButton::Secondary)
                            || response.dragged_by(egui::PointerButton::Middle)
                        {
                            let delta = ctx.input(|input| input.pointer.delta());
                            view.pan.x -= delta.x / view.zoom;
                            view.pan.y += delta.y / view.zoom;
                        }

                        draw_grid(&painter, rect, app.grid, view);

                        for entity in &app.entities {
                            let point = viewport::project_2d(entity.origin, rect, view, axis);
                            painter.circle_filled(point, 5.0, Color32::from_rgb(230, 80, 70));
                            painter.line_segment([point - egui::vec2(8.0, 0.0), point + egui::vec2(8.0, 0.0)], Stroke::new(1.2, Color32::WHITE));
                            painter.line_segment([point - egui::vec2(0.0, 8.0), point + egui::vec2(0.0, 8.0)], Stroke::new(1.2, Color32::WHITE));
                        }

                        for (brush_index, brush) in app.brushes.iter().enumerate() {
                            let bounds = brush_rect(brush, rect, view, axis);
                            let is_selected = Some(brush_index) == app.selected;
                            let color = if is_selected {
                                Color32::from_rgb(230, 154, 66)
                            } else {
                                Color32::from_rgb(76, 126, 160)
                            };
                            painter.rect_filled(
                                bounds,
                                0.0,
                                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 65),
                            );
                            painter.rect_stroke(
                                bounds,
                                0.0,
                                Stroke::new(if is_selected { 2.0 } else { 1.2 }, color),
                                egui::StrokeKind::Inside,
                            );
                            if is_selected {
                                draw_handles(&painter, bounds);
                                let (width, height, _, _) = axis_bounds(brush, axis);
                                let dimensions = match axis {
                                    0 => format!("{:.1} × {:.1}", (brush.max.x - brush.min.x).abs(), (brush.max.y - brush.min.y).abs()),
                                    1 => format!("{:.1} × {:.1}", (brush.max.x - brush.min.x).abs(), (brush.max.z - brush.min.z).abs()),
                                    _ => format!("{:.1} × {:.1}", (brush.max.y - brush.min.y).abs(), (brush.max.z - brush.min.z).abs()),
                                };
                                let _ = (width, height);
                                painter.text(
                                    bounds.right_bottom() + egui::vec2(5.0, 5.0),
                                    egui::Align2::LEFT_TOP,
                                    dimensions,
                                    egui::FontId::monospace(11.0),
                                    Color32::from_rgb(255, 205, 145),
                                );
                            }
                        }

                        if response.drag_started_by(egui::PointerButton::Primary) && app.active_tool == 2 {
                            if let Some(pointer) = response.interact_pointer_pos() {
                                let world = viewport::screen_to_world(pointer, rect, view);
                                let step = app.grid.max(1.0);
                                let min = match axis {
                                    0 => Vec3 { x: viewport::snap(world.x, step), y: viewport::snap(world.y, step), z: 0.0 },
                                    1 => Vec3 { x: viewport::snap(world.x, step), y: 0.0, z: viewport::snap(world.y, step) },
                                    _ => Vec3 { x: 0.0, y: viewport::snap(world.x, step), z: viewport::snap(world.y, step) },
                                };
                                let max = match axis {
                                    0 => Vec3 { x: min.x + step, y: min.y + step, z: step * 4.0 },
                                    1 => Vec3 { x: min.x + step, y: step, z: min.z + step },
                                    _ => Vec3 { x: step, y: min.y + step, z: min.z + step },
                                };
                                app.brushes.push(Brush { min, max, material: "DEV/DEV_MEASUREGENERIC01".into(), face_materials: Vec::new(), u_axes: Vec::new(), v_axes: Vec::new() });
                                let created = app.brushes.len() - 1;
                                app.selected = Some(created);
                                app.selected_face = None;
                                app.brush_create = Some((created, axis, world));
                            }
                        } else if response.drag_started_by(egui::PointerButton::Primary) && app.active_tool == 0 {
                            if let Some(pointer) = response.interact_pointer_pos() {
                                let selected = app.selected.filter(|selected| *selected < app.brushes.len());
                                let mut target = None;
                                let mut mode = viewport::BrushDragMode::Move;

                                if let Some(selected_index) = selected {
                                    let bounds = brush_rect(&app.brushes[selected_index], rect, view, axis);
                                    if bounds.expand(12.0).contains(pointer) {
                                        target = Some(selected_index);
                                        if let Some((x, y)) = hit_handle(bounds, pointer) {
                                            mode = viewport::BrushDragMode::Resize { x, y };
                                        }
                                    }
                                }

                                if target.is_none() {
                                    target = app.brushes.iter().enumerate().rev().find_map(|(brush_index, brush)| {
                                        if brush_rect(brush, rect, view, axis).contains(pointer) {
                                            Some(brush_index)
                                        } else {
                                            None
                                        }
                                    });
                                }

                                if ctx.input(|input| input.modifiers.shift) {
                                    if let Some(index) = target {
                                        if index < app.brushes.len() {
                                            let duplicate = app.brushes[index].clone();
                                            app.brushes.push(duplicate);
                                            target = Some(app.brushes.len() - 1);
                                            mode = viewport::BrushDragMode::Move;
                                        }
                                    }
                                }
                                app.selected = target;
                                app.selected_face = None;
                                app.brush_drag = target.map(|brush_index| {
                                    let brush = &app.brushes[brush_index];
                                    viewport::BrushDrag {
                                        brush: brush_index,
                                        axis,
                                        mode,
                                        start_world: viewport::screen_to_world(pointer, rect, view),
                                        start_min: brush.min,
                                        start_max: brush.max,
                                    }
                                });
                            }
                        }

                        if response.dragged_by(egui::PointerButton::Primary) && app.brush_create.map(|state| state.1 == axis).unwrap_or(false) {
                            if let (Some((created, _, start)), Some(pointer)) = (
                                app.brush_create,
                                ctx.input(|input| input.pointer.interact_pos()),
                            ) {
                                let current = viewport::screen_to_world(pointer, rect, view);
                                let step = app.grid.max(1.0);
                                let a = viewport::snap(start.x, step);
                                let b = viewport::snap(start.y, step);
                                let c = viewport::snap(current.x, step);
                                let d = viewport::snap(current.y, step);
                                let brush = &mut app.brushes[created];
                                match axis {
                                    0 => {
                                        brush.min.x = a.min(c);
                                        brush.max.x = a.max(c).max(brush.min.x + step);
                                        brush.min.y = b.min(d);
                                        brush.max.y = b.max(d).max(brush.min.y + step);
                                    }
                                    1 => {
                                        brush.min.x = a.min(c);
                                        brush.max.x = a.max(c).max(brush.min.x + step);
                                        brush.min.z = b.min(d);
                                        brush.max.z = b.max(d).max(brush.min.z + step);
                                    }
                                    _ => {
                                        brush.min.y = a.min(c);
                                        brush.max.y = a.max(c).max(brush.min.y + step);
                                        brush.min.z = b.min(d);
                                        brush.max.z = b.max(d).max(brush.min.z + step);
                                    }
                                }
                            }
                        } else if response.dragged_by(egui::PointerButton::Primary) {
                            if let (Some(drag), Some(pointer)) = (
                                app.brush_drag.filter(|drag| drag.axis == axis),
                                ctx.input(|input| input.pointer.interact_pos()),
                            ) {
                                let current = viewport::screen_to_world(pointer, rect, view);
                                apply_brush_drag(app, drag, current);
                            }
                        }

                        if response.drag_stopped_by(egui::PointerButton::Primary) {
                            if app.brush_drag.map(|drag| drag.axis == axis).unwrap_or(false) {
                                app.brush_drag = None;
                            }
                        }

                        if response.clicked_by(egui::PointerButton::Primary) && app.active_tool == 3 {
                            if let Some(pointer) = response.interact_pointer_pos() {
                                let world = viewport::screen_to_world(pointer, rect, view);
                                let step = app.grid.max(1.0);
                                let origin = match axis {
                                    0 => Vec3 { x: viewport::snap(world.x, step), y: viewport::snap(world.y, step), z: 16.0 },
                                    1 => Vec3 { x: viewport::snap(world.x, step), y: 0.0, z: viewport::snap(world.y, step) },
                                    _ => Vec3 { x: 0.0, y: viewport::snap(world.x, step), z: viewport::snap(world.y, step) },
                                };
                                app.entities.push(crate::make_entity(app.entity_class.clone(), origin));
                                app.logs.push(format!("Энтити {} создана.", app.entity_class));
                            }
                        } else if response.clicked_by(egui::PointerButton::Primary) && app.brush_drag.is_none() && app.active_tool == 0 {
                            if let Some(pointer) = response.interact_pointer_pos() {
                                app.selected = app.brushes.iter().enumerate().rev().find_map(|(brush_index, brush)| {
                                    if brush_rect(brush, rect, view, axis).contains(pointer) {
                                        Some(brush_index)
                                    } else {
                                        None
                                    }
                                });
                                app.selected_face = None;
                            }
                        }

                        app.views_2d[axis] = view;
                        painter.text(
                            rect.right_bottom() - egui::vec2(10.0, 8.0),
                            egui::Align2::RIGHT_BOTTOM,
                            format!("Сетка: {} · Масштаб: {:.2}x", app.grid, view.zoom / 0.65),
                            egui::FontId::proportional(11.0),
                            Color32::from_gray(140),
                        );
                    }
                }
            });
            if row == 0 {
                ui.add_space(gap);
            }
        }

        if app.console_open {
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(105.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for line in app.logs.iter().rev().take(100).rev() {
                        ui.monospace(line);
                    }
                });
        }
    });

    if app.settings_open {
        egui::Window::new("Настройки компиляции")
            .open(&mut app.settings_open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Пути к инструментам Source SDK");
                if ui.button("Выбрать папку Garry's Mod / bin").clicked() {
                    if let Some(folder) = rfd::FileDialog::new()
                        .set_title("Выберите папку Garry's Mod или bin")
                        .pick_folder()
                    {
                        let vbsp = compiler::find_executable(&folder, "vbsp.exe");
                        let vvis = compiler::find_executable(&folder, "vvis.exe");
                        let vrad = compiler::find_executable(&folder, "vrad.exe");
                        let gmod = compiler::find_executable(&folder, "gmod.exe")
                            .or_else(|| folder.parent().and_then(|parent| compiler::find_executable(parent, "gmod.exe")));

                        if let Some(path) = vbsp {
                            app.config.vbsp = path.display().to_string();
                        }
                        if let Some(path) = vvis {
                            app.config.vvis = path.display().to_string();
                        }
                        if let Some(path) = vrad {
                            app.config.vrad = path.display().to_string();
                        }
                        if let Some(path) = gmod {
                            app.config.gmod = path.display().to_string();
                        }

                        let missing = [
                            ("VBSP", app.config.vbsp.is_empty()),
                            ("VVIS", app.config.vvis.is_empty()),
                            ("VRAD", app.config.vrad.is_empty()),
                            ("Garry's Mod", app.config.gmod.is_empty()),
                        ]
                        .iter()
                        .filter(|(_, is_empty)| *is_empty)
                        .map(|(name, _)| *name)
                        .collect::<Vec<_>>();

                        if missing.is_empty() {
                            app.logs.push("Пути к инструментам найдены.".into());
                        } else {
                            app.logs.push(format!(
                                "Не найдены: {}. Проверьте пути вручную.",
                                missing.join(", ")
                            ));
                        }
                    }
                }

                path_field(ui, "VBSP", &mut app.config.vbsp);
                path_field(ui, "VVIS", &mut app.config.vvis);
                path_field(ui, "VRAD", &mut app.config.vrad);
                path_field(ui, "Garry's Mod", &mut app.config.gmod);
                ui.checkbox(&mut app.config.launch_game, "Запускать игру после компиляции");
                if ui.button("Сохранить настройки").clicked() {
                    compiler::save_config(&app.config);
                    app.logs.push("Настройки сохранены.".into());
                }
            });
    }
}

fn path_field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::TextEdit::singleline(value).desired_width(350.0));
        if ui.button("Обзор...").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Исполняемый файл", &["exe"])
                .pick_file()
            {
                *value = path.display().to_string();
            }
        }
    });
}

fn axis_bounds(brush: &Brush, axis: usize) -> (f32, f32, f32, f32) {
    match axis {
        0 => (brush.min.x, brush.max.x, brush.min.y, brush.max.y),
        1 => (brush.min.x, brush.max.x, brush.min.z, brush.max.z),
        _ => (brush.min.y, brush.max.y, brush.min.z, brush.max.z),
    }
}

fn brush_rect(brush: &Brush, rect: egui::Rect, view: viewport::View2D, axis: usize) -> egui::Rect {
    let (min_x, max_x, min_y, max_y) = axis_bounds(brush, axis);
    let first = match axis {
        0 | 1 => Vec3 { x: min_x, y: if axis == 0 { min_y } else { 0.0 }, z: if axis == 1 { min_y } else { 0.0 } },
        _ => Vec3 { x: 0.0, y: min_x, z: min_y },
    };
    let second = match axis {
        0 | 1 => Vec3 { x: max_x, y: if axis == 0 { max_y } else { 0.0 }, z: if axis == 1 { max_y } else { 0.0 } },
        _ => Vec3 { x: 0.0, y: max_x, z: max_y },
    };
    egui::Rect::from_two_pos(
        viewport::project_2d(first, rect, view, axis),
        viewport::project_2d(second, rect, view, axis),
    )
}

fn handle_points(rect: egui::Rect) -> [(egui::Pos2, i8, i8); 8] {
    let left = rect.left();
    let right = rect.right();
    let top = rect.top();
    let bottom = rect.bottom();
    let middle_x = rect.center().x;
    let middle_y = rect.center().y;
    [
        (egui::pos2(left, top), -1, 1),
        (egui::pos2(middle_x, top), 0, 1),
        (egui::pos2(right, top), 1, 1),
        (egui::pos2(right, middle_y), 1, 0),
        (egui::pos2(right, bottom), 1, -1),
        (egui::pos2(middle_x, bottom), 0, -1),
        (egui::pos2(left, bottom), -1, -1),
        (egui::pos2(left, middle_y), -1, 0),
    ]
}

fn draw_handles(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_stroke(
        rect.expand(2.0),
        0.0,
        Stroke::new(1.0, Color32::from_rgb(255, 190, 105)),
        egui::StrokeKind::Outside,
    );
    for (point, _, _) in handle_points(rect) {
        let marker = egui::Rect::from_center_size(point, egui::vec2(8.0, 8.0));
        painter.rect_filled(marker, 0.0, Color32::from_rgb(255, 190, 105));
        painter.rect_stroke(
            marker,
            0.0,
            Stroke::new(1.0, Color32::from_rgb(35, 36, 40)),
            egui::StrokeKind::Inside,
        );
    }
}

fn hit_handle(rect: egui::Rect, pointer: egui::Pos2) -> Option<(i8, i8)> {
    handle_points(rect)
        .into_iter()
        .find_map(|(point, x, y)| {
            if point.distance_sq(pointer) <= 100.0 {
                Some((x, y))
            } else {
                None
            }
        })
}

fn apply_brush_drag(app: &mut EditorApp, drag: viewport::BrushDrag, current: egui::Vec2) {
    if drag.brush >= app.brushes.len() {
        return;
    }
    let step = app.grid.max(1.0);
    let mut min_x;
    let mut max_x;
    let mut min_y;
    let mut max_y;

    match drag.axis {
        0 => {
            min_x = drag.start_min.x;
            max_x = drag.start_max.x;
            min_y = drag.start_min.y;
            max_y = drag.start_max.y;
        }
        1 => {
            min_x = drag.start_min.x;
            max_x = drag.start_max.x;
            min_y = drag.start_min.z;
            max_y = drag.start_max.z;
        }
        _ => {
            min_x = drag.start_min.y;
            max_x = drag.start_max.y;
            min_y = drag.start_min.z;
            max_y = drag.start_max.z;
        }
    }

    match drag.mode {
        viewport::BrushDragMode::Move => {
            let dx = viewport::snap(current.x - drag.start_world.x, step);
            let dy = viewport::snap(current.y - drag.start_world.y, step);
            min_x += dx;
            max_x += dx;
            min_y += dy;
            max_y += dy;
        }
        viewport::BrushDragMode::Resize { x, y } => {
            if x < 0 {
                min_x = viewport::snap(current.x, step).min(max_x - step);
            } else if x > 0 {
                max_x = viewport::snap(current.x, step).max(min_x + step);
            }
            if y < 0 {
                min_y = viewport::snap(current.y, step).min(max_y - step);
            } else if y > 0 {
                max_y = viewport::snap(current.y, step).max(min_y + step);
            }
        }
    }

    let brush = &mut app.brushes[drag.brush];
    match drag.axis {
        0 => {
            brush.min.x = min_x;
            brush.max.x = max_x;
            brush.min.y = min_y;
            brush.max.y = max_y;
        }
        1 => {
            brush.min.x = min_x;
            brush.max.x = max_x;
            brush.min.z = min_y;
            brush.max.z = max_y;
        }
        _ => {
            brush.min.y = min_x;
            brush.max.y = max_x;
            brush.min.z = min_y;
            brush.max.z = max_y;
        }
    }
}

fn draw_grid(painter: &egui::Painter, rect: egui::Rect, step: f32, view: viewport::View2D) {
    let spacing = (step * view.zoom).max(4.0);
    let origin_x = rect.center().x - view.pan.x * view.zoom;
    let origin_y = rect.center().y + view.pan.y * view.zoom;
    let mut x = rect.left() + (origin_x - rect.left()).rem_euclid(spacing);
    while x < rect.right() {
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            Stroke::new(0.5, Color32::from_gray(43)),
        );
        x += spacing;
    }
    let mut y = rect.top() + (origin_y - rect.top()).rem_euclid(spacing);
    while y < rect.bottom() {
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(0.5, Color32::from_gray(43)),
        );
        y += spacing;
    }
    if rect.left() <= origin_x && origin_x <= rect.right() {
        painter.line_segment(
            [egui::pos2(origin_x, rect.top()), egui::pos2(origin_x, rect.bottom())],
            Stroke::new(1.0, Color32::from_rgb(120, 65, 65)),
        );
    }
    if rect.top() <= origin_y && origin_y <= rect.bottom() {
        painter.line_segment(
            [egui::pos2(rect.left(), origin_y), egui::pos2(rect.right(), origin_y)],
            Stroke::new(1.0, Color32::from_rgb(65, 115, 75)),
        );
    }
}

fn save(app: &mut EditorApp) {
    let path = app.path.clone().or_else(|| {
        rfd::FileDialog::new()
            .add_filter("Valve Map Format", &["vmf"])
            .set_file_name("untitled.vmf")
            .save_file()
    });
    if let Some(path) = path {
        match compiler::save_map(&app.brushes, &app.entities, &path) {
            Ok(()) => {
                app.path = Some(path);
                app.logs.push("Карта сохранена.".into());
            }
            Err(error) => app.logs.push(format!("Ошибка сохранения: {error}")),
        }
    }
}
