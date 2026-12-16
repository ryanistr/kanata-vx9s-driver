//! An illustrative renderer for the draft profile. No USB or profile writes.
use super::{button, hit, rect, text, App, Color, Ui, BUTTONS, INK, SKY, UV};
use crate::{display_channel, Profile};
use egui::{pos2, Rect};
use std::f32::consts::{PI, TAU};

const SHELLS: [&str;3] = ["White", "Black", "Pink"];

pub(super) fn saved_shell() -> usize {
    std::fs::read_to_string(crate::data_dir().join("preview-color.txt")).ok()
        .and_then(|s| SHELLS.iter().position(|&name| name == s.trim()))
        .unwrap_or(0)
}

pub(super) struct Playback {
    mode: i32,
    phase: f32,
    last_time: Option<f64>,
    paused: bool,
    source: usize,
    reacting: bool,
    hovered: Option<usize>,
}

impl Playback {
    pub(super) fn new(motion: bool) -> Self {
        Self { mode: -1, phase: 0., last_time: None, paused: !motion, source: 0, reacting: false, hovered: None }
    }

    pub(super) fn trigger(&mut self, source: usize) {
        self.source = source;
        self.last_time = None;
        self.reacting = true;
        self.phase = if self.paused { 0.35 } else { 0. };
    }

    pub(super) fn hovered(&self) -> Option<usize> { self.hovered }
    pub(super) fn suspend(&mut self) { self.last_time=None; }
}

// Estimated seconds per visible breath, pass or flash. USB reports contain
// a speed index, not measured periods. Keep timing separate from the shaders.
fn period(mode: i32, speed: i32) -> f32 {
    let nominal = match mode {
        0 | 1 => 2.2,
        3 => 2.8, // a full palette passes in one traversal
        4 => 1.45,
        5 => 1.15,
        6 => 2.6,
        7 => 1.95,
        8 => 0.85,
        10 => 1.3,
        11 => 1.85,
        _ => 1.,
    };
    nominal * [2.2, 1.65, 1.28, 1., 0.78, 0.60][speed.clamp(0,5) as usize]
}

// Label and physical button share a target. Leader lines stop on the shell;
// the label locations stay fixed while the light pattern changes underneath.
fn guide(ui:&Ui, i:usize, active:bool) {
    let area=button_area(i);
    let target=area.center();
    let left=matches!(i,0|4|5);
    let label=["Left","Right","Wheel","DPI","Forward","Back"][i];
    let y=label_area(i).center().y;
    let start=pos2(if left {99.} else {303.},y);
    let elbow=pos2(if left {111.} else {289.},y);
    let color=if active {SKY} else {INK};
    let align=if left {egui::Align2::RIGHT_CENTER} else {egui::Align2::LEFT_CENTER};
    ui.painter().text(pos2(if left {93.} else {309.},y),align,label,egui::FontId::proportional(14.),color);
    let points=vec![start,elbow,target];
    ui.painter().add(egui::Shape::line(points.clone(),egui::Stroke::new(2.5,Color::from_white_alpha(165))));
    ui.painter().add(egui::Shape::line(points,egui::Stroke::new(1.,color)));
    ui.painter().circle_filled(target,if active {5.} else {3.5},Color::WHITE);
    ui.painter().circle_filled(target,if active {3.5} else {2.},SKY);
}

fn label_area(i:usize) -> Rect {
    let y=[276.,311.,276.,349.,348.,392.][i];
    rect(if matches!(i,0|4|5) {26.} else {296.},y-15.,76.,30.)
}

// Coordinates on the straight-on product view, shared by hit testing and hover.
pub(super) fn button_area(i: usize) -> Rect {
    match i {
        0 => rect(130.,241.,59.,122.),
        1 => rect(219.,241.,59.,122.),
        2 => rect(189.,254.,30.,56.),
        3 => rect(189.,326.,30.,42.),
        4 => rect(103.,324.,27.,40.),
        _ => rect(103.,368.,27.,44.),
    }
}

fn rgb(p: &Profile, prefix: &str, i:usize) -> Color {
    let c = |channel| display_channel(p[&format!("{prefix}{i}_{channel}")]);
    Color::from_rgb(c('R'),c('G'),c('B'))
}

fn spectrum(h: f32) -> Color {
    egui::ecolor::Hsva::new(h.rem_euclid(1.),0.98,1.,1.).into()
}

fn mix(a:Color, b:Color, t:f32) -> Color {
    let c=|x:u8,y:u8| (x as f32+(y as f32-x as f32)*t).round() as u8;
    Color::from_rgb(c(a.r(),b.r()),c(a.g(),b.g()),c(a.b(),b.b()))
}

struct Pattern {
    mode: i32,
    phase: f32,
    brightness: f32,
    direction: i32,
    mirrored: bool,
    dpi: Color,
    palette: Vec<Color>,
}

impl Pattern {
    fn sample(&self, position: f32) -> Color {
        let t=self.phase;
        // Match the observed device order on the rear arc: direction 0
        // travels left to right. Preserve Two way and Overwrite.
        let pos=if self.mirrored {
            (2.*position-1.).abs()
        } else { position };
        let x=if self.direction==1 {1.-pos} else {pos};
        let reverse=self.direction==2 && t.rem_euclid(2.)>=1.;
        let wave=(t-if reverse {1.-x} else {x}).rem_euclid(1.);
        let pulse=0.12+0.88*(PI*t).sin().powi(2);
        let palette=|i:usize| self.palette[i%self.palette.len()];
        let current=palette(t.floor() as usize);
        let (color,gain)=match self.mode {
            0 => (self.dpi,pulse),
            1 => (current,pulse),
            2 => (self.dpi,1.),
            3 if self.direction==3 => (palette(t.floor() as usize+usize::from(x<t.fract())),1.),
            3 => {
                let index=wave*self.palette.len() as f32;
                let i=index.floor() as usize;
                (mix(palette(i),palette(i+1),index.fract()),0.72+0.28*(TAU*wave).cos())
            }
            4 => (current,0.06+0.94*(PI*wave).sin().powi(8)),
            5 => (current,(-7.*wave).exp()),
            // The saved breathing sample has 24[4]=e0 and 48[3]=3f:
            // zero-based mode 6, not 7 as the original note called it.
            6 => (spectrum(t*0.24),0.28+0.72*pulse),
            7 => (spectrum(x-t),1.),
            // Soften the flash and keep it confined to the LEDs.
            8 => (spectrum(t.floor()*0.19),0.16+0.84*(PI*t).sin().powi(4)),
            9 => (if !(0.1..=0.9).contains(&position) {Color::YELLOW}
                  else {Color::from_rgb(36,88,255)},1.),
            10 => (spectrum(t*0.22),0.08+0.92*(PI*wave).cos().powi(6)),
            11 => (spectrum(0.5+0.45*(TAU*(x+t*0.4)).sin()),0.57+0.43*(TAU*(x-t)).cos()),
            _ => (Color::BLACK,0.),
        };
        color.gamma_multiply(gain*self.brightness)
    }
}

// A continuous gradient follows the lower arc of the shell. The shell itself
// masks the inside edge; the outer bands feather into the backdrop.
fn underglow(ui:&Ui, pattern:&Pattern) {
    let mut mesh=egui::Mesh::default();
    const STEPS:u32=96;
    const BANDS:[(f32,f32);6]=[(-11.,1.),(1.,1.),(6.,0.92),(12.,0.55),(22.,0.19),(34.,0.)];
    let width=BANDS.len() as u32;
    for i in 0..=STEPS {
        let x=i as f32/STEPS as f32;
        let angle=(x-0.5)*PI;
        let light=pattern.sample(x);
        let fade=(x.min(1.-x)*18.).min(1.);
        for (spread,alpha) in BANDS {
            let point=pos2(204.+(86.5+spread)*angle.sin(),456.4+(88.+spread)*angle.cos());
            mesh.colored_vertex(point,light.gamma_multiply(alpha*fade));
        }
        if i>0 {
            for j in 0..width-1 {
                let a=(i-1)*width+j;
                mesh.add_triangle(a,a+1,a+width);
                mesh.add_triangle(a+1,a+width+1,a+width);
            }
        }
    }
    ui.painter().add(mesh);
}

impl App {
    pub(super) fn preview_mouse(&mut self, ui:&Ui) {
        let lighting=self.tab==3;
        let p=&self.p;
        let selected=p["LED_TYPE"];
        let stage=self.stage.min(5);
        let dpi=vx9s_standalone::DPI[p[&format!("DPI_SET{stage}")] as usize];
        text(ui,38.,196.,"VX9S",22.,INK);
        text(ui,38.,224.,&format!("{dpi} DPI"),16.,INK);
        ui.painter().image(self.art.halo.id(),rect(264.,185.,61.,61.),UV,Color::WHITE);
        let state=&mut self.art.preview;
        if state.mode!=selected {
            state.mode=selected;
            state.suspend();
            state.phase=0.35;
            state.reacting=false;
        }
        let mut mode=selected;
        state.hovered=None;
        let mut shell=ui.interact(rect(115.,220.,178.,325.),ui.id().with("mouse-shell"),egui::Sense::click());
        if !lighting || selected==12 {
            for i in 0..6 {
                let resp=hit(ui,button_area(i)).union(hit(ui,label_area(i)));
                shell=shell.union(resp.clone());
                if resp.hovered() {state.hovered=Some(i);}
                if resp.clicked() {
                    if lighting {state.trigger(i);}
                    else {self.open_menu=Some(format!("K{i}"));}
                }
            }
        }
        if state.hovered.is_none() {
            shell=shell.on_hover_text("Right-click to change mouse color");
        }
        shell.context_menu(|menu| {
            menu.set_min_width(145.);
            menu.label("Mouse color");
            for (i,name) in SHELLS.into_iter().enumerate() {
                if menu.selectable_label(self.art.shell_index==i,name).clicked() {
                    self.art.shell_index=i;
                    let dir=crate::data_dir();
                    if let Err(e)=std::fs::create_dir_all(&dir)
                        .and_then(|_|std::fs::write(dir.join("preview-color.txt"),name)) {
                        self.notice=format!("Could not remember mouse color: {e}");
                    }
                    menu.close_menu();
                }
            }
        });
        if mode==12 {
            let i=state.source;
            let enabled=p.get(&format!("LED_REACT_EN{i}"))!=Some(&0);
            let kind=p.get(&format!("LED_REACT_TYPE{i}")).copied().unwrap_or(0);
            mode=if enabled && state.reacting {[1,3,5,4][kind as usize]} else {13};
            if lighting {
                let label=if let Some(index)=state.hovered {
                    if p.get(&format!("LED_REACT_EN{index}"))==Some(&0) {
                        format!("{} is off",BUTTONS[index])
                    } else {format!("Try {}",BUTTONS[index])}
                } else if !state.reacting {String::new()}
                else if !enabled {format!("{} is off",BUTTONS[i])}
                else {BUTTONS[i].into()};
                text(ui,36.,594.,&label,15.,INK);
            }
        }
        let dynamic=!matches!(mode,2|9|13);
        let previous=state.last_time.take();
        if lighting && dynamic {
            let x=if selected==12 {225.} else {131.};
            if button(ui,rect(x,576.,146.,36.),if state.paused {"Play preview"} else {"Pause preview"},false) {
                state.paused=!state.paused;
            }
            if !state.paused && !self.busy && ui.input(|i|i.focused) {
                let now=ui.input(|i|i.time);
                state.last_time=Some(now);
                let dt=(now-previous.unwrap_or(now)).max(0.) as f32;
                let seconds=if selected==12 {1.64} else {period(mode,p["LED_CYCTIME"])};
                state.phase+=dt/seconds;
                if selected==12 && state.phase>=1. {
                    state.reacting=false;
                    mode=13;
                }
                ui.ctx().request_repaint();
            }
        }
        let draft_color=|prefix:&str,i| match &self.color_for {
            Some((key,index)) if key==prefix && *index==i => self.color_val,
            _ => rgb(p,prefix,i),
        };
        let mut palette:Vec<_>=(0..7).filter(|&i|p["CYC_7COL_EN"]&(1<<i)!=0)
            .map(|i|draft_color("LED_USER",i)).collect();
        if palette.is_empty() {palette.push(Color::TRANSPARENT);}
        let directional=matches!(selected,3|4|5|7|10);
        let pattern=Pattern {
            mode,
            phase:if lighting {state.phase} else {0.35},
            brightness:if matches!(selected,2..=5) {1.-p["LED_BRIGHT"] as f32/6.} else {1.},
            direction:if directional {p["LED_FEATURE_DIREC"]} else {1},
            mirrored:directional && selected!=10 && p["LED_FEATURE_SYMMETRY"]==1,
            dpi:draft_color("DPI",stage),
            palette,
        };
        ui.painter().image(self.art.shadow.id(),rect(69.6,142.,268.8,448.),UV,Color::WHITE);
        if mode!=13 {underglow(ui,&pattern);}
        let (device,emitter)=&self.art.shells[self.art.shell_index];
        ui.painter().image(device.id(),rect(101.6,174.,204.8,384.),UV,Color::WHITE);
        ui.painter().image(emitter.id(),rect(178.4,459.6,51.2,51.2),UV,pattern.sample(0.5));
        if !lighting || selected==12 {
            for i in 0..6 { guide(ui,i,state.hovered==Some(i)); }
        }
    }
}
