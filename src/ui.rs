use crate::{compiler, renderer, viewport, Brush, EditorApp, Vec3};
use egui::{Color32, Sense, Stroke};

pub fn draw(app: &mut EditorApp, ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.heading("NEXT HAMMER");
            ui.separator();
            if ui.button("Новая карта").clicked() { app.brushes.clear(); app.selected=None; app.path=None; }
            if ui.button("Открыть").clicked() {
                if let Some(path)=rfd::FileDialog::new().add_filter("Valve Map Format",&["vmf"]).pick_file() {
                    match std::fs::read_to_string(&path).map_err(|e|e.to_string()).and_then(|s|crate::vmf::load(&s)) {
                        Ok(brushes)=>{app.brushes=brushes;app.selected=None;app.path=Some(path);app.logs.push("VMF загружен.".into());}
                        Err(e)=>app.logs.push(format!("Ошибка открытия VMF: {e}"))
                    }
                }
            }
            if ui.button("Сохранить").clicked() { save(app); }
            if ui.button("Добавить блок").clicked() {
                let s=app.grid.max(1.0);
                app.brushes.push(Brush { min:Vec3{x:-s*2.0,y:-s*2.0,z:0.0},max:Vec3{x:s*2.0,y:s*2.0,z:s*4.0},material:"DEV/DEV_MEASUREGENERIC01".into() });
                app.selected=Some(app.brushes.len()-1);
            }
            if ui.button("Настройки").clicked() { app.settings_open=true; }
            if ui.button("Консоль").clicked() { app.console_open=!app.console_open; }
            ui.separator();
            ui.label(format!("Объектов: {}",app.brushes.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label("F9 — компиляция");});
        });
    });

    if ctx.input(|i|i.key_pressed(egui::Key::F9)) {
        save(app);
        if let Some(path)=app.path.clone() {
            let (tx,rx)=std::sync::mpsc::channel();
            app.receiver=Some(rx);
            compiler::compile(app.config.clone(),path,tx);
            app.logs.push("Компиляция запущена.".into());
        } else { app.logs.push("Сначала сохраните карту.".into()); }
    }
    if ctx.input(|i|i.key_pressed(egui::Key::Open)) { }

    egui::CentralPanel::default().show(ctx,|ui| {
        let available=ui.available_size();
        let gap=6.0;
        let cell=egui::vec2((available.x-gap)/2.0,(available.y-gap- if app.console_open {120.0}else{0.0})/2.0);
        for row in 0..2 {
            ui.horizontal(|ui| {
                for col in 0..2 {
                    let index=row*2+col;
                    let (rect,response)=ui.allocate_exact_size(cell,Sense::click_and_drag());
                    let painter=ui.painter_at(rect);
                    painter.rect_filled(rect,4.0,Color32::from_rgb(25,29,36));
                    let title=match index {0=>"Перспектива",1=>"Сверху — XY",2=>"Спереди — XZ",_=>"Сбоку — YZ"};
                    painter.text(rect.left_top()+egui::vec2(10.0,8.0),egui::Align2::LEFT_TOP,title,egui::FontId::proportional(13.0),Color32::from_gray(205));
                    if index==0 {
                        renderer::draw_3d(&painter,rect,&app.brushes,app.selected,app.camera.yaw,app.camera.pitch);
                        if response.dragged_by(egui::PointerButton::Secondary) {
                            let d=response.drag_delta();
                            app.camera.yaw+=d.x*0.008;
                            app.camera.pitch=(app.camera.pitch+d.y*0.008).clamp(-1.45,1.45);
                        }
                        if response.hovered() && ctx.input(|i|i.pointer.button_down(egui::PointerButton::Secondary)) {
                            ctx.input(|i| {
                                let mut movement=Vec3{x:0.0,y:0.0,z:0.0};
                                if i.key_down(egui::Key::W){movement.y+=3.0;}
                                if i.key_down(egui::Key::S){movement.y-=3.0;}
                                if i.key_down(egui::Key::A){movement.x-=3.0;}
                                if i.key_down(egui::Key::D){movement.x+=3.0;}
                                app.camera.position.x+=movement.x;
                                app.camera.position.y+=movement.y;
                            });
                        }
                    } else {
                        draw_grid(&painter,rect,app.grid);
                        for (n,b) in app.brushes.iter().enumerate() {
                            let axis=index-1;
                            let (a,c)=match axis {0=>(Vec3{x:b.min.x,y:b.min.y,z:0.0},Vec3{x:b.max.x,y:b.max.y,z:0.0}),1=>(Vec3{x:b.min.x,y:0.0,z:b.min.z},Vec3{x:b.max.x,y:0.0,z:b.max.z}),_=>(Vec3{x:0.0,y:b.min.y,z:b.min.z},Vec3{x:0.0,y:b.max.y,z:b.max.z})};
                            let p1=viewport::project_2d(a,rect,0.65,axis);
                            let p2=viewport::project_2d(c,rect,0.65,axis);
                            let r=egui::Rect::from_two_pos(p1,p2);
                            let color=if Some(n)==app.selected {Color32::from_rgb(205,139,64)} else {Color32::from_rgb(76,126,160)};
                            painter.rect_filled(r,0.0,Color32::from_rgba_unmultiplied(color.r(),color.g(),color.b(),65));
                            painter.rect_stroke(r,0.0,Stroke::new(1.3,color),egui::StrokeKind::Inside);
                        }
                        if response.clicked() {
                            if let Some(pos)=response.interact_pointer_pos() {
                                app.selected=app.brushes.iter().enumerate().rev().find_map(|(n,b)| {
                                    let axis=index-1;
                                    let (a,c)=match axis {0=>(Vec3{x:b.min.x,y:b.min.y,z:0.0},Vec3{x:b.max.x,y:b.max.y,z:0.0}),1=>(Vec3{x:b.min.x,y:0.0,z:b.min.z},Vec3{x:b.max.x,y:0.0,z:b.max.z}),_=>(Vec3{x:0.0,y:b.min.y,z:b.min.z},Vec3{x:0.0,y:b.max.y,z:b.max.z})};
                                    let r=egui::Rect::from_two_pos(viewport::project_2d(a,rect,0.65,axis),viewport::project_2d(c,rect,0.65,axis));
                                    if r.expand(3.0).contains(pos){Some(n)}else{None}
                                });
                            }
                        }
                    }
                    painter.text(rect.right_bottom()-egui::vec2(10.0,8.0),egui::Align2::RIGHT_BOTTOM,if index==0 {"3D"} else {&format!("Сетка: {}",app.grid)},egui::FontId::proportional(11.0),Color32::from_gray(140));
                    if response.hovered() {
                        if ctx.input(|i|i.key_pressed(egui::Key::OpenBracket)){app.grid=(app.grid/2.0).max(1.0);}
                        if ctx.input(|i|i.key_pressed(egui::Key::CloseBracket)){app.grid=(app.grid*2.0).min(1024.0);}
                    }
                }
            });
            if row==0 { ui.add_space(gap); }
        }
        if app.console_open {
            ui.separator();
            egui::ScrollArea::vertical().max_height(105.0).stick_to_bottom(true).show(ui,|ui| {
                for line in app.logs.iter().rev().take(100).rev(){ui.monospace(line);}
            });
        }
    });

    if app.settings_open {
        egui::Window::new("Настройки компиляции").open(&mut app.settings_open).resizable(false).show(ctx,|ui| {
            ui.label("Пути к инструментам Source SDK");
            ui.horizontal(|ui|{ui.label("VBSP");ui.text_edit_singleline(&mut app.config.vbsp);});
            ui.horizontal(|ui|{ui.label("VVIS");ui.text_edit_singleline(&mut app.config.vvis);});
            ui.horizontal(|ui|{ui.label("VRAD");ui.text_edit_singleline(&mut app.config.vrad);});
            ui.horizontal(|ui|{ui.label("Garry's Mod");ui.text_edit_singleline(&mut app.config.gmod);});
            ui.checkbox(&mut app.config.launch_game,"Запускать игру после компиляции");
            if ui.button("Сохранить настройки").clicked(){compiler::save_config(&app.config);app.logs.push("Настройки сохранены.".into());}
        });
    }
}

fn draw_grid(p:&egui::Painter,rect:egui::Rect,step:f32) {
    let spacing=(step*0.65).max(4.0);
    let mut x=rect.left()+((rect.center().x-rect.left())%spacing);
    while x<rect.right(){p.line_segment([egui::pos2(x,rect.top()),egui::pos2(x,rect.bottom())],Stroke::new(0.5,Color32::from_gray(43)));x+=spacing;}
    let mut y=rect.top()+((rect.center().y-rect.top())%spacing);
    while y<rect.bottom(){p.line_segment([egui::pos2(rect.left(),y),egui::pos2(rect.right(),y)],Stroke::new(0.5,Color32::from_gray(43)));y+=spacing;}
    p.line_segment([egui::pos2(rect.center().x,rect.top()),egui::pos2(rect.center().x,rect.bottom())],Stroke::new(1.0,Color32::from_rgb(120,65,65)));
    p.line_segment([egui::pos2(rect.left(),rect.center().y),egui::pos2(rect.right(),rect.center().y)],Stroke::new(1.0,Color32::from_rgb(65,115,75)));
}

fn save(app:&mut EditorApp) {
    let path=app.path.clone().or_else(||rfd::FileDialog::new().add_filter("Valve Map Format",&["vmf"]).set_file_name("untitled.vmf").save_file());
    if let Some(path)=path {
        match compiler::save_map(&app.brushes,&path) {
            Ok(())=>{app.path=Some(path);app.logs.push("Карта сохранена.".into());}
            Err(e)=>app.logs.push(format!("Ошибка сохранения: {e}"))
        }
    }
}
