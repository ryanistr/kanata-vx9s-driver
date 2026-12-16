use super::{key_label, load_texture, macro_name, shortcut_name, App, EXTENDED, MODES, NAMES};
use super::display_channel;
use egui::{pos2, vec2, Align2, Color32 as Color, Context, FontId, Rect, Sense, Stroke, TextureHandle, Ui};

pub(super) const SKY: Color = Color::from_rgb(103, 223, 255);
const BG: Color = Color::from_rgb(14, 20, 48);
const PANEL: Color = Color::from_rgb(25, 34, 68);
const FIELD: Color = Color::from_rgb(40, 52, 92);
const EDGE: Color = Color::from_rgb(67, 85, 135);
const MUTED: Color = Color::from_rgb(180, 199, 240);
const WHITE: Color = Color::WHITE;
const UV: Rect = Rect { min: pos2(0., 0.), max: pos2(1., 1.) };
const GOLD: Color = Color::from_rgb(255, 222, 130);
const BUTTONS: [&str; 6] = ["Left button", "Right button", "Scroll wheel", "DPI button", "Forward", "Back"];

pub(super) struct Art {
    dawn: TextureHandle,
    ridge: TextureHandle,
    logo: TextureHandle,
    device: TextureHandle,
}

impl Art {
    pub(super) fn new(ctx: &Context) -> Self {
        let mut v = egui::Visuals::dark();
        v.window_fill = PANEL;
        v.panel_fill = BG;
        v.extreme_bg_color = BG;
        v.window_stroke = Stroke::new(1., EDGE);
        v.override_text_color = Some(Color::from_rgb(226, 237, 255));
        v.window_corner_radius = egui::CornerRadius::same(14);
        v.menu_corner_radius = egui::CornerRadius::same(10);
        v.widgets.inactive.corner_radius = egui::CornerRadius::same(7);
        v.widgets.hovered.corner_radius = egui::CornerRadius::same(7);
        v.widgets.active.corner_radius = egui::CornerRadius::same(7);
        v.selection.bg_fill = Color::from_rgb(47, 89, 179);
        v.selection.stroke = Stroke::new(1., WHITE);
        v.widgets.inactive.weak_bg_fill = FIELD;
        v.widgets.hovered.weak_bg_fill = Color::from_rgb(47, 92, 164);
        v.widgets.hovered.bg_stroke = Stroke::new(1., SKY);
        v.widgets.active.weak_bg_fill = Color::from_rgb(42, 65, 151);
        v.interact_cursor = Some(egui::CursorIcon::PointingHand);
        ctx.set_visuals(v);
        Self {
            dawn: load_texture(ctx, "dawn", include_bytes!("../assets/dawn.jpg")),
            ridge: load_texture(ctx, "ridge", include_bytes!("../assets/ridge.jpg")),
            logo: load_texture(ctx, "kanata", include_bytes!("../assets/kanata.png")),
            device: load_texture(ctx, "device", include_bytes!("../assets/device.png")),
        }
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x,y), vec2(w,h))
}

fn text(ui: &Ui, x: f32, y: f32, s: &str, size: f32, color: Color) {
    ui.painter().text(pos2(x,y), Align2::LEFT_CENTER, s, FontId::proportional(size), color);
}

// Keep dynamic names and device errors on one line. Full text is available on hover.
fn fitted(ui: &Ui, r: Rect, s: &str) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        s.replace(['\r','\n'], " "), FontId::proportional(15.), WHITE);
    job.wrap.max_width = r.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let start = r.left_center() - vec2(0., galley.size().y / 2.);
    ui.painter().with_clip_rect(r).galley(start, galley, WHITE);
}

fn panel(ui: &Ui, r: Rect, title: &str) {
    ui.painter().rect_filled(r.translate(vec2(0.,3.)),16.,Color::from_black_alpha(34));
    ui.painter().rect_filled(r, 16., PANEL);
    ui.painter().rect_stroke(r,16.,Stroke::new(1.,Color::from_white_alpha(21)),egui::StrokeKind::Inside);
    star(ui, r.left()+18., r.top()+24., 8., GOLD);
    text(ui, r.left()+31., r.top()+24., title, 15., WHITE);
}

fn tab_icon(ui: &Ui, index: usize, x: f32, color: Color) {
    let p=ui.painter();
    let stroke=Stroke::new(1.7,color);
    let center=pos2(x,132.);
    match index {
        0 => {
            p.rect_stroke(rect(x-7.,122.,14.,20.),7.,stroke,egui::StrokeKind::Middle);
            p.line_segment([center-vec2(0.,6.),center-vec2(0.,2.)],stroke);
        }
        1 => {
            for (i,h) in [3.,7.,10.,5.,8.].into_iter().enumerate() {
                let dx=x-8.+i as f32*4.;
                p.line_segment([pos2(dx,132.-h),pos2(dx,132.+h)],stroke);
            }
        }
        2 => {
            for (i,dx) in [-3.,5.,-1.].into_iter().enumerate() {
                let y=125.+i as f32*7.;
                p.line_segment([pos2(x-10.,y),pos2(x+10.,y)],stroke);
                p.circle_filled(pos2(x+dx,y),2.8,color);
            }
        }
        _ => {
            p.circle_stroke(center,5.,stroke);
            for i in 0..8 {
                let dir=egui::Vec2::angled(i as f32*std::f32::consts::FRAC_PI_4);
                p.line_segment([center+dir*8.,center+dir*11.],stroke);
            }
        }
    }
}

fn star(ui: &Ui, x: f32, y: f32, size: f32, c: Color) {
    let center=pos2(x,y);
    let points=[vec2(0.,-1.),vec2(0.2,-0.2),vec2(0.74,0.),vec2(0.2,0.2),
                vec2(0.,1.),vec2(-0.2,0.2),vec2(-0.74,0.),vec2(-0.2,-0.2)];
    for i in 0..8 {
        ui.painter().add(egui::Shape::convex_polygon(vec![center,center+points[i]*size,
            center+points[(i+1)%8]*size],c,Stroke::NONE));
    }
}

fn crest(ui: &Ui, x: f32, y: f32, scale: f32, time: f32) {
    let y=y+scale*4.*(time*2.).sin();
    let p=ui.painter();
    for sign in [-1.,1.] {
        for i in 0..4 {
            let i=i as f32;
            let mut wing=Vec::new();
            for j in 0..=30 {
                let t=j as f32/30.;
                let dx=sign*(16.+t*(100.-i*13.));
                let dy=i*9.+t*17.-t*t*(55.-8.*i+9.*(time*3.).sin());
                wing.push(pos2(x+scale*dx,y+scale*dy));
            }
            p.add(egui::Shape::line(wing,Stroke::new(scale*(8.-i),[WHITE,SKY,Color::from_rgb(171,190,255),WHITE][i as usize])));
        }
    }
    let top=pos2(x,y-41.*scale);
    p.add(egui::Shape::ellipse_stroke(top,vec2(42.,9.)*scale,Stroke::new(scale*5.,GOLD)));
    star(ui,x,y,43.*scale,GOLD);
    star(ui,x,y,30.*scale,WHITE);
    star(ui,x,y,16.*scale,SKY);
}

fn hit(ui: &Ui, r: Rect) -> egui::Response {
    ui.interact(r, ui.id().with((r.left() as i32, r.top() as i32)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn button(ui: &Ui, r: Rect, s: &str, active: bool) -> bool {
    let resp = hit(ui,r);
    let fill = match (resp.is_pointer_button_down_on(),resp.hovered(),active) {
        (true,_,_) => Color::from_rgb(70, 63, 152),
        (_,true,true) => Color::from_rgb(80, 112, 230),
        (_,true,false) => Color::from_rgb(45, 87, 162),
        (_,_,true) => Color::from_rgb(48, 95, 209),
        _ => FIELD,
    };
    ui.painter().rect_filled(r, 10., fill);
    ui.painter().rect_stroke(r,10.,Stroke::new(1.,Color::from_white_alpha(if active {55} else {16})),egui::StrokeKind::Inside);
    if resp.hovered() {
        ui.painter().rect_stroke(r,10., Stroke::new(1., SKY),egui::StrokeKind::Inside);
    }
    ui.painter().text(r.center(), Align2::CENTER_CENTER,s,FontId::proportional(15.),WHITE);
    resp.clicked()
}

fn switch(ui: &Ui, x: f32, y: f32, on: bool) -> bool {
    let r = rect(x,y-10.,36.,20.);
    let resp = hit(ui,r);
    ui.painter().rect_filled(r,10., if on { SKY } else { EDGE });
    let progress=ui.ctx().animate_bool_with_time(resp.id.with("thumb"),on,0.14);
    ui.painter().circle_filled(pos2(x+10.+16.*progress, y), if resp.hovered() {8.5} else {7.5},WHITE);
    resp.clicked()
}

impl App {
    fn splash(&self, ui: &Ui, t: f32) {
        let p = ui.painter();
        let rise = (1.-t*1.35).max(0.).powi(3);
        p.image(self.art.dawn.id(),rect(0.,rise*105.,1024.,500.),UV,WHITE);
        crest(ui,512.,171.+rise*120.,1.4-rise,t);
        let span = (t*1.7).min(1.)*250.;
        let crop = rect(512.-span,387.,span*2.,90.);
        p.with_clip_rect(crop).image(self.art.logo.id(),rect(272.,397.,480.,69.),UV,WHITE);
        for i in 0..40 {
            let x = 10.+(i as f32*157. + t*28.)%1004.;
            let y = 350. - (i as f32*83.+t*(28.+(i%7) as f32*5.))%340.;
            if i%4==0 { star(ui,x,y,5.+(t*4.+x).sin()*3.,GOLD); }
            else { p.line_segment([pos2(x,y),pos2(x+3.,y-2.)],Stroke::new(1.5, WHITE)); }
        }
        let sweep = (t*1.8).min(1.)*298.;
        p.line_segment([pos2(512.-sweep,477.),pos2(512.+sweep,477.)],Stroke::new(1.,SKY));
        p.text(pos2(512.,516.),Align2::CENTER_CENTER,"V X 9 S     /     B E Y O N D   T H E   H O R I Z O N",FontId::proportional(14.),WHITE);
        p.text(pos2(512.,634.),Align2::CENTER_CENTER,"Connecting to mouse",FontId::proportional(14.),MUTED);
        for i in 0..9 {
            let a = (t*5.-i as f32*0.55).cos()*0.5+0.5;
            p.rect_filled(rect(431.+i as f32*18.,662.,15.,3.),1.,SKY.gamma_multiply(a));
        }
    }

    pub(super) fn dashboard(&mut self, ctx: &Context) {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BG)).show(ctx, |ui| {
            if let Some(start) = self.boot {
                if self.busy {
                    self.splash(ui,start.elapsed().as_secs_f32());
                    return;
                }
                self.boot = None;
            }
            ui.painter().image(self.art.ridge.id(),rect(0.,0.,1024.,108.),UV,WHITE);
            crest(ui,520.,54.,0.70,ctx.input(|i|i.time as f32));
            if ctx.input(|i|i.focused) {
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
            ui.painter().image(self.art.logo.id(),rect(29.,23.,286.,41.),UV,WHITE);
            text(ui,31.,81.,"VX9S     /     GAMING MOUSE",12.,MUTED);
            if ui.interact(rect(0.,0.,733.,99.),ui.id().with("drag"),Sense::drag()).drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if button(ui,rect(913.,19.,38.,31.),"—",false) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            if button(ui,rect(958.,19.,38.,31.),"×",false) && !self.busy {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if self.busy { ui.disable(); }
            let connected = self.raw.is_some();
            if button(ui,rect(752.,19.,144.,31.),if connected {"USB connected"} else {"Reconnect USB"},false) {
                self.start_reload();
            }
            ui.painter().circle_filled(pos2(761.,34.),3.,if connected {Color::from_rgb(91,232,185)} else {SKY});
            let rail=rect(24.,106.,976.,52.);
            ui.painter().rect_filled(rail,16.,PANEL);
            ui.painter().rect_stroke(rail,16.,Stroke::new(1.,Color::from_white_alpha(22)),egui::StrokeKind::Inside);
            let offset=ctx.animate_value_with_time(ui.id().with("page"),self.tab as f32,0.18);
            let selected=rect(29.+offset*242.,111.,240.,42.);
            ui.painter().rect_filled(selected,12.,Color::from_rgb(48,75,139));
            ui.painter().rect_stroke(selected,12.,Stroke::new(1.,Color::from_rgb(92,148,213)),egui::StrokeKind::Inside);
            for (i,name) in ["Buttons","Macros","Advanced","Lighting"].iter().enumerate() {
                let x = 29.+i as f32*242.;
                let r = rect(x,111.,240.,42.);
                let resp = hit(ui,r);
                let active = i==self.tab;
                if resp.hovered() {
                    ui.painter().rect_filled(r,12.,Color::from_white_alpha(14));
                }
                let icon_x=x+if i==2 {69.} else {77.};
                tab_icon(ui,i,icon_x,if active {SKY} else {MUTED});
                text(ui,icon_x+23.,132.,name,17.,if active || resp.hovered() {WHITE} else {MUTED});
                if resp.clicked() {
                    self.tab=i;
                    self.open_menu=None;
                    self.recording=false;
                }
            }
            match self.tab {
                1 => self.draw_macros(ui),
                2 => self.draw_advanced(ui),
                _ => {
                    self.mouse(ui);
                    if self.tab==0 { self.assignments(ui,false); } else { self.draw_led(ui); }
                }
            }
            let message = if self.recording {"Recording keys · Esc to finish"} else if self.notice.is_empty() {
                match self.tab {
                    0 => "Select a button action or scroll the list for shortcuts and macros.",
                    1 => "Macro edits save locally. Assign a macro in Buttons, then apply it to the mouse.",
                    2 => "Apply saves the selected DPI stage and pointer settings.",
                    _ => "Choose a lighting pattern. Apply writes your changes to the mouse.",
                }
            } else {&self.notice};
            let status = rect(28.,616.,965.,32.);
            fitted(ui,status,message);
            if message.len()>105 { ui.interact(status,ui.id().with("status"),Sense::hover()).on_hover_text(message); }
            ui.painter().rect_filled(rect(0.,660.,1024.,77.),0.,PANEL);
            text(ui,25.,698.,"PROFILE",13.,MUTED);
            for i in 0..4 {
                if button(ui,rect(101.+i as f32*47.,679.,40.,38.),&(i+1).to_string(),self.index==i) && self.index!=i {
                    self.index=i;
                    self.p=self.store.profiles[i].clone();
                    self.stage=self.p["DPI_LEVEL"] as usize;
                    self.notice=format!("Local profile {} · Apply to write to mouse",i+1);
                }
            }
            for (i,s) in ["Import","Export","Reset"].into_iter().enumerate() {
                if button(ui,rect(317.+91.*i as f32,679.,83.,38.),s,false) {
                    match i { 0=>self.import_profile(), 1=>self.export_profile(), _=>self.reset_profile() }
                }
            }
            if button(ui,rect(717.,678.,122.,40.),"Reload",false) { self.start_reload(); }
            if button(ui,rect(850.,678.,150.,40.),"Apply",true) { self.start_apply(); }
            if self.busy {
                self.open_menu=None;
                ui.painter().rect_filled(ui.max_rect(),0.,Color::from_black_alpha(184));
                panel(ui,rect(314.,317.,396.,104.),"VX9S   /   USB SYNC");
                ui.put(rect(338.,374.,24.,24.),egui::Spinner::new().color(SKY));
                fitted(ui,rect(380.,367.,308.,36.),&self.notice);
            }
        });
        if !self.busy { self.draw_dialogs(ctx); }
    }

    fn mouse(&self, ui: &Ui) {
        let r = rect(24.,172.,360.,438.);
        egui::Image::new(&self.art.device).corner_radius(16).paint_at(ui,r);
        text(ui,42.,196.,"VX9S",15.,WHITE);
        let t=ui.input(|i| i.time as f32);
        let center=pos2(195.,228.+(t*2.).sin()*3.);
        ui.painter().add(egui::Shape::ellipse_stroke(center,vec2(51.,10.),Stroke::new(3.,GOLD)));
        star(ui,center.x+51.*t.cos(),center.y+10.*t.sin(),7.,WHITE);
        let dpi = vx9s_standalone::DPI[self.p[&format!("DPI_SET{}",self.stage.min(5))] as usize];
        text(ui,269.,196.,&format!("{dpi} DPI"),14.,MUTED);
    }

    fn dropdown(&mut self, ui: &Ui, id: &str, r: Rect, current: &str, items: &[String]) -> Option<usize> {
        let mut resp = hit(ui,r);
        if current.len()>30 { resp=resp.on_hover_text(current); }
        let mut open = self.open_menu.as_deref()==Some(id);
        if resp.clicked() {
            open = !open;
            self.open_menu = open.then(|| id.to_owned());
        }
        let p = ui.painter();
        p.rect_filled(r,10.,FIELD);
        p.rect_stroke(r,10.,Stroke::new(1., if open || resp.hovered() {SKY} else {EDGE}),egui::StrokeKind::Inside);
        fitted(ui,rect(r.left()+13.,r.top(),r.width()-48.,r.height()),current);
        let a = r.right_center()-vec2(19.,0.);
        let dy = if open {-2.} else {2.};
        p.add(egui::Shape::line(vec![a+vec2(-5.,-dy),a+vec2(0.,dy),a+vec2(5.,-dy)],Stroke::new(2.,SKY)));
        if !open { return None; }
        let mut chosen=None;
        let below=737.-r.bottom();
        let down=below>=r.top() || below>=items.len() as f32*30.+20.;
        let space=if down { below } else {r.top()};
        let h = (items.len() as f32*30.).min(420.).min(((space-20.)/30.).floor()*30.);
        let y = if down {r.bottom()+4.} else {r.top()-h-18.};
        let popup = egui::Area::new(egui::Id::new(("choices",id)))
            .default_size(vec2(r.width(),h+14.)).fixed_pos(pos2(r.left(),y)).movable(false).order(egui::Order::Foreground)
            .show(ui.ctx(),|ui| {
                egui::Frame::popup(ui.style()).fill(PANEL).inner_margin(6).show(ui,|ui| {
                    ui.set_width(r.width()-14.);
                    ui.spacing_mut().item_spacing.y=0.;
                    egui::ScrollArea::vertical().max_height(h).scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).show(ui,|ui| {
                        for (i,item) in items.iter().enumerate() {
                            let (row,click) = ui.allocate_exact_size(vec2(ui.available_width(),30.),Sense::click());
                            if click.hovered() || current==item {
                                ui.painter().rect_filled(row,4.,if click.hovered() { Color::from_rgb(46,89,167) } else { FIELD });
                            }
                            if current==item { ui.painter().rect_filled(rect(row.left(),row.top()+5.,3.,20.),1.,SKY); }
                            fitted(ui,row.shrink2(vec2(9.,0.)),item);
                            let mut click=click.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if item.len()>30 {click=click.on_hover_text(item);}
                            if click.clicked() { chosen=Some(i); }
                        }
                    });
                });
            });
        if chosen.is_some() || (!resp.clicked() && popup.response.clicked_elsewhere()) || ui.input(|i|i.key_pressed(egui::Key::Escape)) {
            self.open_menu=None;
        }
        chosen
    }

    fn assignments(&mut self, ui: &Ui, lighting: bool) {
        let mut items: Vec<String> = if lighting {
            [1,3,5,4].map(|i| MODES[i].to_owned()).into()
        } else {
            NAMES[1..].iter().map(|s|s.to_string()).chain(std::iter::once("Shortcut…".into()))
                .chain(EXTENDED.iter().map(|(_,s)|s.to_string())).collect()
        };
        let first_macro=items.len();
        if !lighting {
            panel(ui,rect(400.,172.,600.,438.),"BUTTON ASSIGNMENTS");
            items.extend(self.macros.iter().map(|m|format!("{} / {}",m.group,macro_name(&m.record))));
        }
        for (i,name) in BUTTONS.iter().enumerate() {
            let y = if lighting {268.+i as f32*59.} else {249.+i as f32*63.};
            let highlight = match &self.open_menu {
                Some(id) => id == &format!("K{i}") || id == &format!("LED_REACT_TYPE{i}"),
                None => ui.rect_contains_pointer(rect(414.,y-23.,566.,46.)),
            };
            if highlight {
                let (mx,my)=[(158.,314.),(239.,284.),(209.,321.),(229.,379.),(131.,398.),(147.,438.)][i];
                let t=ui.input(|i|i.time as f32);
                ui.painter().circle_stroke(pos2(mx,my),19.+2.*(t*5.).sin(),Stroke::new(2.,GOLD));
                ui.painter().rect_filled(rect(410.,y-23.,4.,46.),2.,GOLD);
            }
            let key=format!("K{i}");
            let code=self.p[&key];
            let mk=format!("MACRO{i}");
            let effect=format!("LED_REACT_TYPE{i}");
            let current = if lighting {
                items[self.p.get(&effect).copied().unwrap_or(0) as usize].clone()
            } else if code==9 {
                self.macros.get(self.p[&mk] as usize).map(|m|format!("{} / {}",m.group,macro_name(&m.record))).unwrap_or("Macro".into())
            } else { key_label(code) };
            text(ui,423.,y,&format!("0{}",i+1),14.,SKY);
            text(ui,466.,y,name,16.,WHITE);
            if lighting {
                let en=format!("LED_REACT_EN{i}");
                let enabled=self.p.get(&en).copied().unwrap_or(1)!=0;
                if switch(ui,592.,y,enabled) { self.set_key(&en,(!enabled) as i32); }
            }
            let id=if lighting {&effect} else {&key};
            if let Some(n)=self.dropdown(ui,id,rect(649.,y-19.,328.,38.),&current,&items) {
                if lighting { self.set_key(&effect,n as i32); }
                else if n==6 {
                    self.shortcut_for=Some(i);
                    self.shortcut_key=if code>=4096 {shortcut_name(code as u8)} else {String::new()};
                    self.shortcut_mods=std::array::from_fn(|b|code>=4096 && code & (1<<(8+b))!=0);
                } else if n>=first_macro {
                    self.set_key(&key,9);
                    self.set_key(&mk,(n-first_macro) as i32);
                } else {
                    self.set_key(&key,if n<6 {n as i32+1} else {EXTENDED[n-7].0});
                }
            }
        }
    }

    fn swatch(&mut self, ui: &Ui, prefix: &str, i: usize, r: Rect) {
        let channel=|c|display_channel(self.p[&format!("{prefix}{i}_{c}")]);
        let rgb=Color::from_rgb(channel("R"),channel("G"),channel("B"));
        ui.painter().rect_filled(r,5.,rgb);
        let resp=hit(ui,r).on_hover_text("Edit color");
        if resp.hovered() { ui.painter().rect_stroke(r.expand(3.),6.,Stroke::new(1.,WHITE),egui::StrokeKind::Inside); }
        if resp.clicked() {
            self.color_for=Some((prefix.into(),i));
            self.color_val=rgb;
        }
    }

    fn draw_advanced(&mut self, ui: &mut Ui) {
        for (i,(title,key,lo,hi)) in [("Pointer sensitivity","DPI_SPEED",1,11),("Scroll speed","WHEEL_SPEED",1,11),("Double-click interval","FIRE_TIME",8,300)].into_iter().enumerate() {
            let y=172.+i as f32*151.;
            panel(ui,rect(24.,y,360.,136.),title);
            let value=self.p[key];
            let unit=if i==2 {"ms"} else {"/ 11"};
            text(ui,272.,y+25.,&format!("{value} {unit}"),15.,SKY);
            if let Some(v)=self.slider(ui,53.,y+70.,301.,value,lo,hi,false) {self.set_key(key,v);}
            text(ui,49.,y+106.,if i==2 {"8 ms"} else {"Slow"},13.,MUTED);
            text(ui,310.,y+106.,if i==2 {"300 ms"} else {"Fast"},13.,MUTED);
        }
        panel(ui,rect(400.,172.,600.,438.),"DPI STAGES");
        text(ui,429.,230.,"Select a stage to tune it. Toggle stages to include them in the DPI loop.",15.,MUTED);
        for i in 0..6 {
            let x=427.+i as f32*92.;
            let en=format!("DPI_SET_EN{i}");
            if switch(ui,x+20.,287.,self.p[&en]==1) {self.set_key(&en,1-self.p[&en]);}
            let dpi=vx9s_standalone::DPI[self.p[&format!("DPI_SET{i}")] as usize];
            if button(ui,rect(x,315.,77.,44.),&dpi.to_string(),self.stage==i) {
                self.stage=i;
                self.set_key("DPI_LEVEL",i as i32);
            }
            self.swatch(ui,"DPI",i,rect(x,374.,77.,23.));
        }
        let k=format!("DPI_SET{}",self.stage.min(5));
        let dpi=vx9s_standalone::DPI[self.p[&k] as usize];
        text(ui,430.,454.,&format!("Stage {}    /    {dpi} DPI",self.stage+1),21.,WHITE);
        if let Some(v)=self.slider(ui,438.,511.,522.,self.p[&k],0,16,false) {self.set_key(&k,v);}
        text(ui,429.,564.,"Click a color swatch to edit the stage lighting.",14.,MUTED);
    }

    fn draw_led(&mut self, ui: &mut Ui) {
        panel(ui,rect(400.,172.,600.,438.),"LIGHTING MODE");
        const ORDER: [usize;14]=[12,13,0,1,2,3,4,5,6,7,8,9,10,11];
        let mode=self.p["LED_TYPE"] as usize;
        let items=ORDER.map(|i|MODES[i].to_owned());
        if let Some(i)=self.dropdown(ui,"mode",rect(649.,186.,328.,38.),MODES[mode],&items) {
            self.set_key("LED_TYPE",ORDER[i] as i32);
        }
        if mode==12 { self.assignments(ui,true); return; }
        if matches!(mode,9|13) {
            text(ui,425.,275.,if mode==13 {"Lighting is off."} else {"Star Trek uses a fixed pattern."},16.,MUTED);
            return;
        }
        let mut y=272.;
        if matches!(mode,1|3|4|5) {
            text(ui,424.,y,"Palette   /   Click to edit colors",15.,MUTED);
            for i in 0..7 {
                let x=426.+i as f32*80.;
                self.swatch(ui,"LED_USER",i,rect(x,y+25.,60.,30.));
                let mask=self.p["CYC_7COL_EN"];
                if switch(ui,x+12.,y+80.,mask&(1<<i)!=0) {self.set_key("CYC_7COL_EN",mask^(1<<i));}
            }
            y+=127.;
        }
        for (visible,key,title,max,inv) in [(matches!(mode,2..=5),"LED_BRIGHT","Brightness",6,true),(mode!=2,"LED_CYCTIME","Speed",5,false)] {
            if visible {
                text(ui,425.,y,title,16.,WHITE);
                if let Some(v)=self.slider(ui,600.,y,363.,self.p[key],0,max,inv) { self.set_key(key,v); }
                y+=54.;
            }
        }
        if matches!(mode,3|4|5|7) {
            text(ui,425.,y,"Symmetry",16.,WHITE);
            let k="LED_FEATURE_SYMMETRY";
            if switch(ui,594.,y,self.p[k]==1) { self.set_key(k,1-self.p[k]); }
            y+=54.;
        }
        let count=match mode {3=>4,4|5=>3,7|10=>2,_=>0};
        if count>0 {
            let dirs=["Clockwise","Counterclockwise","Two way","Overwrite"].map(String::from);
            let k="LED_FEATURE_DIREC";
            text(ui,425.,y,"Direction",16.,WHITE);
            let current=dirs[..count].get(self.p[k] as usize).map(String::as_str).unwrap_or("Select direction");
            if let Some(i)=self.dropdown(ui,k,rect(594.,y-19.,383.,38.),current,&dirs[..count]) {self.set_key(k,i as i32);}
        }
    }

    pub(super) fn macro_panels(&self, ui: &Ui) {
        for (i,name) in ["LIBRARY","EVENTS","LIGHTING","PLAYBACK"].into_iter().enumerate() {
            panel(ui,rect(24.+241.*i as f32,172.,if i==3 {253.} else {230.},438.),name);
        }
        text(ui,286.,579.,"Double-click to edit",14.,MUTED);
    }
}
