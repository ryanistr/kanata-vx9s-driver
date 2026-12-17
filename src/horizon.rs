use super::{key_label, load_texture, macro_name, shortcut_name, App, EXTENDED, MODES, NAMES};
use super::display_channel;
use crate::icons::{Icon, Icons};
use egui::{pos2, vec2, Align2, Color32 as Color, Context, FontId, Rect, Sense, Stroke, TextureHandle, Ui};

#[path = "studio.rs"]
mod studio;
#[path = "preview.rs"]
mod preview;

pub(super) const SKY: Color = Color::from_rgb(35, 79, 197);
pub(super) const INK: Color = Color::from_rgb(19, 35, 76);
pub(super) const MUTED: Color = Color::from_rgb(63, 79, 116);
pub(super) const PANEL: Color = Color::from_rgb(249, 251, 255);
pub(super) const FIELD: Color = Color::from_rgb(229, 237, 252);
pub(super) const HOVER: Color = Color::from_rgb(207, 224, 255);
const UV: Rect = Rect { min: pos2(0., 0.), max: pos2(1., 1.) };
const BUTTONS: [&str; 6] = ["Left button", "Right button", "Scroll wheel", "DPI button", "Forward", "Back"];

pub(super) struct Art {
    mist: TextureHandle,
    halo: TextureHandle,
    logo: TextureHandle,
    shells: [(TextureHandle,TextureHandle);3],
    shell_index: usize,
    shadow: TextureHandle,
    pub(super) icons: Icons,
    preview: preview::Playback,
    motion: bool,
}

impl Art {
    pub(super) fn new(ctx: &Context) -> Self {
        let mut v = egui::Visuals::light();
        v.window_fill = PANEL;
        v.panel_fill = PANEL;
        v.extreme_bg_color = FIELD;
        v.window_stroke = Stroke::NONE;
        v.override_text_color = Some(INK);
        v.window_corner_radius = egui::CornerRadius::same(18);
        v.menu_corner_radius = egui::CornerRadius::same(12);
        v.selection.bg_fill = HOVER;
        v.selection.stroke = Stroke::new(2., SKY);
        v.interact_cursor = Some(egui::CursorIcon::PointingHand);
        for widget in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            widget.bg_stroke = Stroke::NONE;
            widget.corner_radius = egui::CornerRadius::same(8);
            widget.expansion = 0.;
            widget.weak_bg_fill = FIELD;
        }
        v.widgets.hovered.weak_bg_fill = HOVER;
        v.widgets.active.weak_bg_fill = HOVER;
        ctx.set_visuals(v);
        let motion = crate::platform::motion_enabled();
        ctx.style_mut(|s| {
            s.animation_time = if motion {0.14} else {0.};
            s.spacing.button_padding = vec2(9., 5.);
            s.spacing.window_margin = egui::Margin::same(18);
            s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(15.));
            s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(15.));
        });
        Self {
            mist: load_texture(ctx, "mist", include_bytes!("../assets/mist.jpg")),
            halo: load_texture(ctx, "halo", include_bytes!("../assets/halo.png")),
            logo: load_texture(ctx, "kanata", include_bytes!("../assets/signature.png")),
            shells: [
                (load_texture(ctx,"white",include_bytes!("../assets/shell.png")),
                 load_texture(ctx,"white-logo",include_bytes!("../assets/emitter.png"))),
                (load_texture(ctx,"black",include_bytes!("../assets/shell-black.png")),
                 load_texture(ctx,"black-logo",include_bytes!("../assets/emitter-black.png"))),
                (load_texture(ctx,"pink",include_bytes!("../assets/shell-pink.png")),
                 load_texture(ctx,"pink-logo",include_bytes!("../assets/emitter-pink.png"))),
            ],
            shell_index: preview::saved_shell(),
            shadow: load_texture(ctx, "shadow", include_bytes!("../assets/shadow.png")),
            icons: Icons::new(ctx),
            preview: preview::Playback::new(motion),
            motion,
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
        s.replace(['\r','\n'], " "), FontId::proportional(15.), INK);
    job.wrap.max_width = r.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let start = r.left_center() - vec2(0., galley.size().y / 2.);
    ui.painter().with_clip_rect(r).galley(start, galley, INK);
}

fn panel(ui: &Ui, r: Rect, title: &str) {
    ui.painter().rect_filled(r, 20., Color::from_rgba_unmultiplied(249,251,255,210));
    text(ui, r.left()+24., r.top()+27., title, 18., INK);
}

pub(super) fn dialog_frame(ctx: &Context) -> egui::Frame {
    egui::Frame::popup(&ctx.style()).fill(PANEL)
        .corner_radius(egui::CornerRadius::same(20)).inner_margin(egui::Margin::same(24))
}

pub(super) fn dialog_heading(ui: &mut Ui, title: &str) {
    ui.label(egui::RichText::new(title).size(23.).color(INK));
    ui.add_space(8.);
}

// Fixed label column keeps every control in a dialog on one left edge.
pub(super) fn dialog_row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(92., 28.), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            // Keep the column at its full width even when the label is short.
            ui.set_min_width(92.);
            ui.label(egui::RichText::new(label).size(13.).color(MUTED));
        });
        add(ui)
    }).inner
}

// Segmented choice for one-of-a-few options; returns true when the value changed.
pub(super) fn dialog_segments<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for (option, label) in options {
            if ui.selectable_label(*value == *option, egui::RichText::new(*label).size(13.)).clicked() {
                *value = *option;
                changed = true;
            }
        }
    });
    changed
}

pub(super) fn dialog_caption(ui: &mut Ui, text: &str) {
    let _ = ui.label(egui::RichText::new(text).size(12.).color(MUTED));
}

// Supporting line aligned with the control column, not with the row label.
pub(super) fn dialog_note(ui: &mut Ui, text: &str) {
    dialog_row(ui, "", |ui| dialog_caption(ui, text));
}

// Primary action at the trailing edge; destructive confirmation stays neutral.
pub(super) fn dialog_actions(ui: &mut Ui, label: &str, enabled: bool, prominent: bool) -> (bool,bool) {
    ui.add_space(16.);
    ui.allocate_ui_with_layout(vec2(ui.available_width(),38.),egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let mut apply=false;
        if !label.is_empty() {
            let mut action=egui::Button::new(egui::RichText::new(label)
                .color(if prominent {Color::WHITE} else {INK})).min_size(vec2(112.,38.));
            if prominent { action=action.fill(SKY); }
            apply=ui.add_enabled(enabled,action).clicked();
        }
        let cancel=ui.add(egui::Button::new(if label.is_empty() {"Done"} else {"Cancel"})
            .frame(false).min_size(vec2(96.,38.))).clicked();
        (apply,cancel)
    }).inner
}

// ---------- icon controls shared by the dialogs ----------

/// Top-level tab: icon above a short label.
pub(super) fn icon_tab(ui: &mut Ui, icons: &Icons, icon: Icon, label: &str, selected: bool, size: egui::Vec2) -> bool {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover = ui.ctx().animate_bool(resp.id.with("tab"), resp.hovered());
    let p = ui.painter();
    if selected {
        p.rect_filled(r, 12., SKY);
    } else if hover > 0. {
        p.rect_filled(r, 12., Color::from_rgba_unmultiplied(75,119,236,(30.*hover) as u8));
    }
    let fg = if selected { Color::WHITE } else if resp.hovered() { SKY } else { INK };
    icons.paint(ui, Rect::from_center_size(r.center()-vec2(0.,9.), vec2(20.,20.)), icon, fg);
    p.text(r.center()+vec2(0.,14.), Align2::CENTER_CENTER, label, FontId::proportional(12.5), fg);
    resp.clicked()
}

/// Rounded pill with an icon and a label. `width` forces a size for equal rows.
pub(super) fn icon_chip(ui: &mut Ui, icons: &Icons, icon: Icon, label: &str, selected: bool, width: Option<f32>) -> bool {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(13.5), INK);
    let w = width.unwrap_or(14. + 16. + 6. + galley.size().x + 14.);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 32.), Sense::click());
    let fill = if selected { SKY } else if resp.hovered() { HOVER } else { FIELD };
    let fg = if selected { Color::WHITE } else { INK };
    ui.painter().rect_filled(r, 10., fill);
    let group = 16. + 6. + galley.size().x;
    let x = r.center().x - group / 2.;
    icons.paint(ui, Rect::from_min_size(pos2(x, r.center().y-8.), vec2(16.,16.)), icon, fg);
    let g = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(13.5), fg);
    ui.painter().galley(pos2(x+22., r.center().y-g.size().y/2.), g, fg);
    resp.clicked()
}

/// Text-only pill. `width` forces a size for equal rows.
pub(super) fn text_chip(ui: &mut Ui, label: &str, selected: bool, width: Option<f32>) -> bool {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(13.5), INK);
    let w = width.unwrap_or(galley.size().x + 28.);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 30.), Sense::click());
    let fill = if selected { SKY } else if resp.hovered() { HOVER } else { FIELD };
    let fg = if selected { Color::WHITE } else { INK };
    ui.painter().rect_filled(r, 9., fill);
    let g = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(13.5), fg);
    ui.painter().galley(r.center()-g.size()/2., g, fg);
    resp.clicked()
}

/// Full-width row for exclusive choices or menu entries.
pub(super) fn icon_option(ui: &mut Ui, icons: &Icons, icon: Icon, label: &str, selected: bool, enabled: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if selected { SKY } else if enabled && resp.hovered() { HOVER } else { FIELD };
    let fg = if selected { Color::WHITE } else if enabled { INK } else { MUTED.gamma_multiply(0.55) };
    ui.painter().rect_filled(r, 12., fill);
    icons.paint(ui, Rect::from_min_size(pos2(r.left()+14., r.center().y-10.), vec2(20.,20.)), icon, fg);
    ui.painter().text(pos2(r.left()+46., r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(15.), fg);
    enabled && resp.clicked()
}

/// Subtle inline action with an icon, used for adding a row.
pub(super) fn icon_button(ui: &mut Ui, icons: &Icons, icon: Icon, label: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(14.), INK);
    let (r, resp) = ui.allocate_exact_size(vec2(14. + 16. + 6. + galley.size().x + 14., 30.), Sense::click());
    if resp.hovered() { ui.painter().rect_filled(r, 9., HOVER); }
    let fg = if resp.hovered() { SKY } else { INK };
    let x = r.left() + 14.;
    icons.paint(ui, Rect::from_min_size(pos2(x, r.center().y-8.), vec2(16.,16.)), icon, fg);
    ui.painter().text(pos2(x+22., r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(14.), fg);
    resp.clicked()
}

/// Square icon-only button, used for removing a row.
pub(super) fn icon_square(ui: &mut Ui, icons: &Icons, icon: Icon, enabled: bool, size: f32) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if enabled && resp.hovered() { ui.painter().rect_filled(r, 8., HOVER); }
    let fg = if !enabled { MUTED.gamma_multiply(0.45) } else if resp.hovered() { SKY } else { MUTED };
    icons.paint(ui, Rect::from_center_size(r.center(), vec2(16.,16.)), icon, fg);
    enabled && resp.clicked()
}

fn hit(ui: &Ui, r: Rect) -> egui::Response {
    ui.interact(r, ui.id().with((r.left() as i32, r.top() as i32)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn button(ui: &Ui, r: Rect, s: &str, active: bool) -> bool {
    let resp = hit(ui,r);
    let hover = ui.ctx().animate_bool(resp.id.with("hover"), resp.hovered());
    let fill = if active {
        if resp.is_pointer_button_down_on() { INK } else { SKY }
    } else if resp.is_pointer_button_down_on() { HOVER } else { Color::TRANSPARENT };
    let painter=ui.painter();
    painter.rect_filled(r, 12., fill);
    if hover > 0. {
        let tint=if active { Color::from_white_alpha((36.*hover) as u8) }
            else {Color::from_rgba_unmultiplied(75,119,236,(38.*hover) as u8)};
        painter.rect_filled(r,12.,tint);
    }
    painter.text(r.center(), Align2::CENTER_CENTER,s,FontId::proportional(16.),
        if active { Color::WHITE } else if resp.hovered() { SKY } else { INK });
    resp.clicked()
}

fn switch(ui: &Ui, x: f32, y: f32, on: bool) -> bool {
    let resp = hit(ui,rect(x-3.,y-15.,42.,30.));
    let progress=ui.ctx().animate_bool(resp.id.with("thumb"),on);
    ui.painter().rect_filled(rect(x,y-10.,36.,20.),10.,if on {SKY} else {Color::from_rgb(141,159,192)});
    ui.painter().circle_filled(pos2(x+10.+16.*progress, y), if resp.hovered() {8.5} else {7.5},Color::WHITE);
    resp.clicked()
}

impl App {
    fn splash(&self, ui: &Ui, t: f32) {
        let p = ui.painter();
        let t = if self.art.motion { t } else { 1. };
        let rise = (1.-t/0.85).clamp(0.,1.).powi(3);
        let x = 512.+rise*84.;
        let y = 248.+rise*56.;
        let size=112.-rise*44.;
        p.image(self.art.halo.id(),Rect::from_center_size(pos2(x,y),vec2(size,size)),UV,Color::WHITE);
        p.image(self.art.logo.id(),rect(301.,335.+rise*24.,422.,71.),UV,Color::WHITE.gamma_multiply(1.-rise));
        p.text(pos2(512.,456.),Align2::CENTER_CENTER,"B E Y O N D   T H E   H O R I Z O N",FontId::proportional(15.),INK);
        p.text(pos2(512.,633.),Align2::CENTER_CENTER,"Reading VX9S settings…",FontId::proportional(16.),INK);
        if self.art.motion {
            let pos=512.+(t*3.).sin()*64.;
            p.rect_filled(rect(pos-22.,662.,44.,3.),2.,SKY);
        }
    }

    pub(super) fn dashboard(&mut self, ctx: &Context) {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(PANEL)).show(ctx, |ui| {
            ui.painter().image(self.art.mist.id(),ui.max_rect(),UV,Color::WHITE);
            if let Some(start) = self.boot {
                if self.busy {
                    self.splash(ui,start.elapsed().as_secs_f32());
                    return;
                }
                self.boot = None;
            }
            ui.painter().image(self.art.logo.id(),rect(34.,24.,208.,35.),UV,Color::WHITE);
            if ui.interact(rect(0.,0.,735.,87.),ui.id().with("drag"),Sense::drag()).drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if button(ui,rect(913.,19.,38.,36.),"—",false) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            if button(ui,rect(958.,19.,38.,36.),"×",false) && !self.busy {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if self.busy { ui.disable(); }
            let connected=self.raw.is_some();
            if button(ui,rect(744.,19.,155.,36.),if connected {"USB connected"} else {"Reconnect USB"},false) {
                self.start_reload();
            }
            for (i,(name,icon)) in [("Buttons",Icon::Mouse),("Macros",Icon::Key),("Advanced",Icon::Dpi),("Lighting",Icon::Led)].iter().enumerate() {
                let x=24.+i as f32*246.;
                let r=rect(x,99.,238.,51.);
                let resp=hit(ui,r);
                if resp.clicked() {
                    self.tab=i;
                    self.open_menu=None;
                    self.recording=false;
                }
                let active=i==self.tab;
                let fg = if active || resp.hovered() {SKY} else {INK};
                let galley = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(19.), fg);
                let group = 22. + 9. + galley.size().x;
                let x0 = r.center().x - group/2.;
                self.art.icons.paint(ui, Rect::from_min_size(pos2(x0, r.center().y-11.), vec2(22.,22.)), *icon, fg);
                ui.painter().galley(pos2(x0+31., r.center().y-galley.size().y/2.), galley, fg);
            }
            let page=self.tab as f32;
            let offset=if self.art.motion {ctx.animate_value_with_time(ui.id().with("page"),page,0.19)} else {page};
            ui.painter().rect_filled(rect(119.+246.*offset,148.,48.,3.),2.,SKY);
            if !matches!(self.tab,0|3) { self.art.preview.suspend(); }
            match self.tab {
                1 => self.draw_macros(ui),
                2 => self.draw_advanced(ui),
                _ => {
                    self.preview_mouse(ui);
                    if self.tab==0 { self.assignments(ui,false); } else { self.draw_led(ui); }
                }
            }
            let message = if self.recording {"Recording keys · Esc to finish"} else if !connected {
                "Mouse not detected · Please plug in the VX9S mouse, then click Reconnect USB."
            } else if self.notice.is_empty() {
                match self.tab {
                    0 => "Click a mouse button or label to assign an action, then click Apply.",
                    1 => "Macro edits save locally. Assign a macro in Buttons, then apply it to the mouse.",
                    2 if !crate::platform::POINTER_SETTINGS => "Apply saves the selected DPI stage and double-click interval to the mouse.",
                    2 => "Apply saves the selected DPI stage and pointer settings.",
                    3 if self.p["LED_TYPE"]==12 => "Click a button or label on the mouse to preview its effect.",
                    _ => "Lighting is simulated. Click Apply to save the effect to your mouse.",
                }
            } else {&self.notice};
            let status = rect(28.,619.,968.,32.);
            let line = ui.painter().layout_no_wrap(message.replace(['\r','\n']," "), FontId::proportional(15.),INK);
            if line.size().x <= status.width() {
                ui.painter().galley(status.center()-line.size()*0.5,line,INK);
            } else {
                fitted(ui,status,message);
                ui.interact(status,ui.id().with("status"),Sense::hover()).on_hover_text(message);
            }
            ui.painter().rect_filled(rect(0.,660.,1024.,77.),0.,Color::from_rgba_unmultiplied(244,249,255,170));
            text(ui,25.,698.,"Profile",16.,MUTED);
            for i in 0..4 {
                let x=101.+i as f32*47.;
                if self.index==i {ui.painter().rect_filled(rect(x+12.,716.,16.,2.),1.,SKY);}
                if button(ui,rect(x,679.,40.,38.),&(i+1).to_string(),false) && self.index!=i {
                    self.index=i;
                    self.p=self.store.profiles[i].clone();
                    self.stage=self.p["DPI_LEVEL"] as usize;
                    self.notice=format!("Local profile {} · Apply to write to mouse",i+1);
                }
            }
            if button(ui,rect(319.,679.,108.,38.),"Backups",false) {
                self.recording=false;
                self.open_menu=None;
                self.backups=Some(super::Backups::Menu);
            }
            if button(ui,rect(430.,679.,90.,38.),"Reset",false) { self.reset_profile(); }
            if button(ui,rect(717.,678.,122.,40.),"Reload",false) { self.start_reload(); }
            if button(ui,rect(850.,678.,150.,40.),"Apply",true) { self.start_apply(); }
            if self.busy {
                self.open_menu=None;
                ui.painter().rect_filled(ui.max_rect(),0.,Color::from_black_alpha(184));
                panel(ui,rect(314.,317.,396.,104.),"Syncing VX9S");
                ui.put(rect(338.,374.,24.,24.),egui::Spinner::new().color(SKY));
                fitted(ui,rect(380.,367.,308.,36.),&self.notice);
            }
        });
        if !self.busy { self.draw_dialogs(ctx); }
    }

    fn dropdown(&mut self, ui: &Ui, id: &str, r: Rect, current: &str, items: &[String], icons: &[Icon]) -> Option<usize> {
        let icon_set = self.art.icons.clone();
        let mut resp = hit(ui,r);
        if current.len()>30 { resp=resp.on_hover_text(current); }
        let mut open = self.open_menu.as_deref()==Some(id);
        if resp.clicked() {
            open = !open;
            self.open_menu = open.then(|| id.to_owned());
        }
        let p = ui.painter();
        let hover=ui.ctx().animate_bool(resp.id.with("menu"),open || resp.hovered());
        p.rect_filled(r,10.,FIELD);
        p.rect_filled(r,10.,Color::from_rgba_unmultiplied(62,109,230,(hover*32.) as u8));
        fitted(ui,rect(r.left()+13.,r.top(),r.width()-48.,r.height()),current);
        let a = r.right_center()-vec2(19.,0.);
        let dy = if open {-2.} else {2.};
        p.add(egui::Shape::line(vec![a+vec2(-5.,-dy),a+vec2(0.,dy),a+vec2(5.,-dy)],Stroke::new(2.,SKY)));
        if !open { return None; }
        let mut chosen=None;
        const ROW: f32 = 30.;
        const MARGIN: f32 = 6.;
        const GAP: f32 = 4.;
        let view=ui.ctx().screen_rect();
        let content_h=items.len() as f32*ROW;
        let below=view.bottom()-r.bottom()-GAP-MARGIN;
        let above=r.top()-view.top()-GAP-MARGIN;
        // Prefer the side that shows every option without scrolling.
        let down=content_h<=below || (content_h>above && below>=above);
        let space=if down { below } else { above };
        let full=content_h<=space;
        let visible_h=if full { content_h } else {(space/ROW).floor().max(1.)*ROW };
        let h=visible_h;
        let outer_h=h+2.*MARGIN;
        let y=if down { r.bottom()+GAP } else { r.top()-outer_h-GAP };
        let popup = egui::Area::new(egui::Id::new(("choices",id)))
            .default_size(vec2(r.width(),outer_h)).fixed_pos(pos2(r.left(),y)).movable(false).order(egui::Order::Foreground)
            .show(ui.ctx(),|ui| {
                egui::Frame::popup(ui.style()).fill(PANEL).inner_margin(MARGIN as i8).show(ui,|ui| {
                    ui.set_width(r.width()-14.);
                    ui.spacing_mut().item_spacing.y=0.;
                    let rows=|ui:&mut Ui,chosen:&mut Option<usize>| {
                        for (i,item) in items.iter().enumerate() {
                            let (row,click) = ui.allocate_exact_size(vec2(ui.available_width(),ROW),Sense::click());
                            if click.hovered() || current==item {
                                ui.painter().rect_filled(row,4.,if click.hovered() { HOVER } else { FIELD });
                            }
                            let icon = icons.get(i).copied();
                            if let Some(icon) = icon {
                                icon_set.paint(ui, Rect::from_min_size(pos2(row.left()+9., row.center().y-8.), vec2(16.,16.)),
                                    icon, if current==item { SKY } else if click.hovered() { SKY } else { INK });
                            }
                            fitted(ui,Rect::from_min_max(pos2(row.left()+if icon.is_some() {35.} else {9.}, row.top()),
                                pos2(row.right()-9., row.bottom())),item);
                            let mut click=click.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if item.len()>30 {click=click.on_hover_text(item);}
                            if click.clicked() { *chosen=Some(i); }
                        }
                    };
                    if full {
                        rows(ui,&mut chosen);
                    } else {
                        egui::ScrollArea::vertical().max_height(visible_h).scroll_bar_visibility(
                            egui::scroll_area::ScrollBarVisibility::AlwaysVisible).show(ui,|ui| rows(ui,&mut chosen));
                    }
                });
            });
        let preview_click=self.tab==0 && self.art.preview.hovered().is_some();
        if chosen.is_some() || (!preview_click && !resp.clicked() && popup.response.clicked_elsewhere()) || ui.input(|i|i.key_pressed(egui::Key::Escape)) {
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
            panel(ui,rect(400.,172.,600.,438.),"Button assignments");
            items.extend(self.macros.iter().map(|m|format!("{} / {}",m.group,macro_name(&m.record))));
        }
        for (i,name) in BUTTONS.iter().enumerate() {
            let y = if lighting {268.+i as f32*59.} else {249.+i as f32*63.};
            let highlight = match &self.open_menu {
                Some(id) => id == &format!("K{i}") || id == &format!("LED_REACT_TYPE{i}"),
                None => self.art.preview.hovered()==Some(i) || ui.rect_contains_pointer(rect(414.,y-23.,566.,46.)),
            };
            let glow=ui.ctx().animate_bool(ui.id().with(("button-glow",i)),highlight);
            if glow>0. {
                let point=preview::button_area(i).center();
                for radius in [26.,19.,12.] {
                    ui.painter().circle_filled(point,radius,Color::from_rgba_unmultiplied(84,184,255,(glow*58.) as u8));
                }
                ui.painter().circle_filled(point,5.,Color::from_white_alpha((glow*255.) as u8));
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
            text(ui,426.,y,name,16.,if highlight {SKY} else {INK});
            if lighting {
                let en=format!("LED_REACT_EN{i}");
                let enabled=self.p.get(&en).copied().unwrap_or(1)!=0;
                if switch(ui,592.,y,enabled) {
                    self.set_key(&en,(!enabled) as i32);
                    self.art.preview.trigger(i);
                }
            }
            let id=if lighting {&effect} else {&key};
            if let Some(n)=self.dropdown(ui,id,rect(649.,y-19.,328.,38.),&current,&items,&[]) {
                if lighting {
                    self.set_key(&effect,n as i32);
                    self.art.preview.trigger(i);
                }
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
        let resp=hit(ui,r).on_hover_text("Edit color");
        let chip=if resp.hovered() {r.expand(2.)} else {r};
        // A diffuse shadow keeps even a white LED swatch visible on pearl.
        for spread in 0..5 {
            let shadow=chip.translate(vec2(0.,2.)).expand(spread as f32);
            ui.painter().rect_filled(shadow,7.+spread as f32,Color::from_rgba_unmultiplied(31,55,105,16));
        }
        ui.painter().rect_filled(chip,7.,rgb);
        if resp.clicked() {
            self.color_for=Some((prefix.into(),i));
            self.color_val=rgb;
        }
    }

    fn draw_advanced(&mut self, ui: &mut Ui) {
        // FIRE_TIME is stored in whole 8 ms units, truncated on write.
        for (i,(title,key,step,stops)) in [("Pointer sensitivity","DPI_SPEED",1,11),("Scroll speed","WHEEL_SPEED",1,11),("Double-click interval","FIRE_TIME",8,37)].into_iter().enumerate() {
            let y=172.+i as f32*151.;
            panel(ui,rect(24.,y,360.,136.),title);
            if i<2 && !crate::platform::POINTER_SETTINGS {
                text(ui,49.,y+62.,"Set by your desktop's mouse settings.",15.,MUTED);
                text(ui,49.,y+88.,"DPI stages below are stored on the mouse.",14.,MUTED);
                continue;
            }
            let index=self.p[key]/step;
            let value=index*step;
            let unit=if i==2 {"ms"} else {"/ 11"};
            text(ui,272.,y+25.,&format!("{value} {unit}"),15.,SKY);
            if let Some(v)=self.slider(ui,53.,y+70.,301.,index,1,stops,false) {self.set_key(key,v*step);}
            text(ui,49.,y+106.,if i==2 {"8 ms"} else {"Slow"},13.,MUTED);
            text(ui,310.,y+106.,if i==2 {"296 ms"} else {"Fast"},13.,MUTED);
            if i==2 { text(ui,168.,y+106.,"8 ms steps",13.,MUTED); }
        }
        panel(ui,rect(400.,172.,600.,438.),"DPI stages");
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
        text(ui,430.,454.,&format!("Stage {}    /    {dpi} DPI",self.stage+1),21.,INK);
        if let Some(v)=self.slider(ui,438.,511.,522.,self.p[&k],0,16,false) {self.set_key(&k,v);}
        text(ui,429.,564.,"Click a color swatch to edit the stage lighting.",14.,MUTED);
    }

    fn draw_led(&mut self, ui: &mut Ui) {
        panel(ui,rect(400.,172.,600.,438.),"Lighting mode");
        const ORDER: [usize;14]=[12,13,0,1,2,3,4,5,6,7,8,9,10,11];
        let mode=self.p["LED_TYPE"] as usize;
        let items=ORDER.map(|i|MODES[i].to_owned());
        if let Some(i)=self.dropdown(ui,"mode",rect(649.,186.,328.,38.),MODES[mode],&items,&[]) {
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
                text(ui,425.,y,title,16.,INK);
                if let Some(v)=self.slider(ui,600.,y,363.,self.p[key],0,max,inv) { self.set_key(key,v); }
                y+=54.;
            }
        }
        if matches!(mode,3|4|5|7) {
            text(ui,425.,y,"Symmetry",16.,INK);
            let k="LED_FEATURE_SYMMETRY";
            if switch(ui,594.,y,self.p[k]==1) { self.set_key(k,1-self.p[k]); }
            y+=54.;
        }
        let count=match mode {3=>4,4|5=>3,7|10=>2,_=>0};
        if count>0 {
            let dirs=["Clockwise","Counterclockwise","Two way","Overwrite"].map(String::from);
            let k="LED_FEATURE_DIREC";
            text(ui,425.,y,"Direction",16.,INK);
            let current=dirs[..count].get(self.p[k] as usize).map(String::as_str).unwrap_or("Select direction");
            if let Some(i)=self.dropdown(ui,k,rect(594.,y-19.,383.,38.),current,&dirs[..count],&[]) {self.set_key(k,i as i32);}
        }
    }

}
