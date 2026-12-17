//! An illustrative renderer for the draft profile. No USB or profile writes.
use super::{button, hit, rect, text, App, Color, Ui, BUTTONS, INK, SKY, UV};
use crate::{display_channel, Profile};
use egui::{pos2, Rect};
use std::f32::consts::PI;

const SHELLS: [&str;3] = ["White", "Black", "Pink"];

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(mode:i32, phase:f32) -> Pattern {
        Pattern {mode, phase, brightness:1., direction:0, mirrored:false,
            dpi:Color::RED, palette:vec![Color::RED, Color::BLUE]}
    }

    #[test]
    fn slowest_fade_and_color_intervals() {
        assert_eq!(period(0,0)/2.,10.);
        assert_eq!(period(3,0),3.);
        assert_eq!(period(4,0),1.);
        assert_eq!(period(5,0),2.);
        assert_eq!(period(8,0),1.);
        assert_eq!(period(10,0),1.);
        assert_eq!(period(11,0),1.);
        for mode in [1,6] {
            assert_eq!(period(mode,0),10.);
            assert_ne!(frame(mode,0.5).sample(0.5),frame(mode,1.5).sample(0.5));
        }
    }

    #[test]
    fn breathing_turns_on_fast_and_fades_slow() {
        let level=|mode,t| frame(mode,t).sample(0.5).a();
        assert_eq!(level(0,0.),level(1,0.));
        assert_eq!(level(0,10.),level(0,0.));
        assert_eq!(level(1,1.),level(1,0.));
        assert!(level(1,0.125)>level(1,0.625));
        assert_eq!(level(1,0.25),255);
        assert!(level(1,0.05)>level(1,0.)+60);
        assert!(level(1,0.5)>level(1,0.75));
        assert_eq!(level(6,0.25),255);
        assert!(level(6,0.05)>level(6,0.)+60);
    }

    #[test]
    fn clockwise_crosses_rear_from_right_to_left() {
        let mut p=frame(5,0.25);
        assert!(p.sample(0.75).r()>p.sample(0.25).r());
        p.direction=1;
        assert!(p.sample(0.75).r()<p.sample(0.25).r());
        let mut p=frame(7,0.);
        assert!(p.sample(0.99).r()>p.sample(0.01).r());
        p.direction=1;
        assert!(p.sample(0.99).r()<p.sample(0.01).r());
    }

    #[test]
    fn zones_blend_without_spacing() {
        let p=frame(7,0.);
        for i in 0..=20 {
            assert_eq!(p.sample(i as f32/20.).a(),255);
        }
        let left=p.sample(0.01);
        let center=p.sample(0.5);
        let mid=p.sample(0.11);
        assert_ne!(mid,left);
        assert_ne!(mid,center);
        assert!(mid.r()>0&&mid.g()>0);
        assert_eq!(p.sample(0.5),p.sample(0.3));
        assert_eq!(p.sample(0.5),p.sample(0.7));
    }

    #[test]
    fn flowing_water_spreads_from_center_to_sides_with_symmetry() {
        let frame_at=|direction, t| {
            let mut p=frame(3,t);
            p.direction=direction;
            p.mirrored=true;
            p
        };
        for direction in [0,1,2] {
            let early=frame_at(direction,0.25);
            assert!(early.sample(0.5).r()>0);
            assert_eq!(early.sample(0.05).r(),0);
            assert_eq!(early.sample(0.95).r(),0);
            let peak=frame_at(direction,0.5);
            assert!(peak.sample(0.05).r()>0);
            assert!(peak.sample(0.95).r()>0);
            let late=frame_at(direction,0.75);
            assert!(late.sample(0.5).r()>0);
            assert_eq!(late.sample(0.05).r(),0);
            assert_eq!(late.sample(0.95).r(),0);
        }
        assert_ne!(frame_at(0,0.25).sample(0.5),frame_at(0,1.25).sample(0.5));
        assert_eq!(frame_at(0,1.25).sample(0.5),Color::BLUE);
    }

    #[test]
    fn flowing_water_without_symmetry_fills_from_the_sides() {
        let frame_at=|direction, t| {
            let mut p=frame(3,t);
            p.direction=direction;
            p
        };
        for (direction,start,end) in [(0,0.01,0.99),(1,0.99,0.01)] {
            let early=frame_at(direction,0.25);
            assert!(early.sample(start).a()>0);
            assert_eq!(early.sample(end).a(),0);
            let peak=frame_at(direction,0.8);
            assert!(peak.sample(start).a()>0);
            assert!(peak.sample(end).a()>0);
            let back=frame_at(direction,0.94);
            assert!(back.sample(start).a()>0);
            assert_eq!(back.sample(end).a(),0);
        }
        let cw=frame_at(2,0.25);
        assert!(cw.sample(0.01).a()>0);
        assert_eq!(cw.sample(0.99).a(),0);
        let ccw=frame_at(2,1.25);
        assert_eq!(ccw.sample(0.01).a(),0);
        assert!(ccw.sample(0.99).a()>0);
        assert_eq!(ccw.sample(0.99).b(),255);
        let again=frame_at(2,2.25);
        assert!(again.sample(0.01).a()>0);
        assert_eq!(again.sample(0.99).a(),0);
    }

    #[test]
    fn overwrite_alternates_without_symmetry_and_spreads_from_center_with_symmetry() {
        let frame_at=|t, mirrored| {
            let mut p=frame(3,t);
            p.direction=3;
            p.mirrored=mirrored;
            p
        };
        let first=frame_at(0.25,false);
        assert_eq!(first.sample(0.1),Color::BLUE);
        assert_eq!(first.sample(0.6),Color::RED);
        let second=frame_at(1.25,false);
        assert_eq!(second.sample(0.9),Color::RED);
        assert_eq!(second.sample(0.4),Color::BLUE);

        let first=frame_at(0.25,true);
        assert_eq!(first.sample(0.5),Color::BLUE);
        assert_eq!(first.sample(0.01),Color::RED);
        let second=frame_at(1.25,true);
        assert_eq!(second.sample(0.5),Color::RED);
        assert_eq!(second.sample(0.01),Color::BLUE);
    }

    #[test]
    fn mono_water_expands_out_and_restarts_at_center_with_symmetry() {
        let frame_at=|direction, t| {
            let mut p=frame(4,t);
            p.direction=direction;
            p.mirrored=true;
            p
        };
        for direction in [0,1,2] {
            let early=frame_at(direction,0.25);
            assert!(early.sample(0.5).r()>0);
            assert_eq!(early.sample(0.05).r(),0);
            assert_eq!(early.sample(0.95).r(),0);
            let mid=frame_at(direction,0.6);
            assert!(mid.sample(0.5).r()>0);
            assert_eq!(mid.sample(0.05).r(),0);
            let end=frame_at(direction,0.98);
            assert_eq!(end.sample(0.5).r(),0);
            let next=frame_at(direction,1.25);
            assert_eq!(next.sample(0.5),Color::BLUE);
            assert_eq!(next.sample(0.05).r(),0);
        }
    }

    #[test]
    fn mono_water_without_symmetry_slides_between_sides() {
        let frame_at=|direction, t| {
            let mut p=frame(4,t);
            p.direction=direction;
            p
        };
        let cw=frame_at(0,0.25);
        assert!(cw.sample(0.05).a()>0);
        assert_eq!(cw.sample(0.95).a(),0);
        let ccw=frame_at(1,0.25);
        assert_eq!(ccw.sample(0.05).a(),0);
        assert!(ccw.sample(0.95).a()>0);
        let both=frame_at(2,0.25);
        assert!(both.sample(0.05).a()>0);
        assert_eq!(both.sample(0.95).a(),0);
        let reversed=frame_at(2,1.25);
        assert_eq!(reversed.sample(0.05).a(),0);
        assert!(reversed.sample(0.95).a()>0);
        assert_eq!(reversed.sample(0.95),Color::BLUE);
        let again=frame_at(2,2.25);
        assert!(again.sample(0.05).a()>0);
        assert_eq!(again.sample(0.95).a(),0);
        let done=frame_at(0,0.98);
        assert_eq!(done.sample(0.5).a(),0);
    }

    #[test]
    fn comet_streak_plays_for_half_the_cycle() {
        let playing=frame(5,0.25);
        assert!(playing.sample(0.75).r()>0);
        let off=frame(5,0.75);
        for i in 0..=20 {
            assert_eq!(off.sample(i as f32/20.).a(),0);
        }
        let next=frame(5,1.25);
        assert_eq!(next.sample(0.5),Color::BLUE);
    }

    #[test]
    fn ambilight_falls_logo_then_center_then_sides() {
        let mut p=frame(7,0.);
        p.mirrored=true;
        let logo=p.logo();
        let center=p.sample(0.5);
        let side=p.sample(0.01);
        assert_ne!(logo,center);
        assert_ne!(center,side);
        assert_ne!(logo,side);
        assert_eq!(side,p.sample(0.99));
    }

    #[test]
    fn flicker_hides_inactive_zones_instead_of_black() {
        let sides=frame(8,0.25);
        assert!(sides.sample(0.01).a()>0);
        assert_eq!(sides.sample(0.5).a(),0);
        let center=frame(8,0.75);
        assert_eq!(center.sample(0.01).a(),0);
        assert!(center.sample(0.5).a()>0);
        assert_ne!(sides.sample(0.01),center.sample(0.5));
        let next=frame(8,1.25);
        assert!(next.sample(0.01).a()>0);
        assert_ne!(next.sample(0.01),sides.sample(0.01));
        let mid=center.sample(0.11);
        assert!(mid.a()>0&&mid.a()<center.sample(0.5).a());
    }

    #[test]
    fn ripple_fades_and_glows_back_with_ease_out() {
        assert_eq!(period(10,0),1.);
        let all=frame(10,0.);
        assert_eq!(all.sample(0.01).a(),255);
        assert_eq!(all.sample(0.5).a(),255);
        let sides_fading=frame(10,0.5);
        let fading=sides_fading.sample(0.01).a();
        assert!(fading>0&&fading<255);
        assert_eq!(sides_fading.sample(0.5).a(),255);
        let sides_dim=frame(10,0.75);
        assert_eq!(sides_dim.sample(0.01).a(),0);
        let sides_glow=frame(10,0.875);
        let glowing=sides_glow.sample(0.01).a();
        assert!(glowing>127&&glowing<255);
        assert_eq!(frame(10,1.).sample(0.01).a(),255);
        assert_eq!(frame(10,1.).sample(0.5).a(),255);
        let center_fading=frame(10,1.5);
        assert_eq!(center_fading.sample(0.01).a(),255);
        assert!(center_fading.sample(0.5).a()>0&&center_fading.sample(0.5).a()<255);
        let center_dim=frame(10,1.75);
        assert_eq!(center_dim.sample(0.5).a(),0);
        assert_eq!(center_dim.sample(0.01).a(),255);
        let center_glow=frame(10,1.875);
        let center_glowing=center_glow.sample(0.5).a();
        assert!(center_glowing>127&&center_glowing<255);
        assert_eq!(frame(10,2.).sample(0.5).a(),255);
        let full_on=frame(10,2.5);
        assert_eq!(full_on.sample(0.5),all.sample(0.5));
        assert_eq!(frame(10,3.).sample(0.01),all.sample(0.01));
        assert_eq!(frame(10,3.5).sample(0.01),sides_fading.sample(0.01));

        let mut reversed=frame(10,0.5);
        reversed.direction=1;
        assert_eq!(reversed.sample(0.01).a(),255);
        assert!(reversed.sample(0.5).a()>0&&reversed.sample(0.5).a()<255);
        let mut reverse_dim=frame(10,0.75);
        reverse_dim.direction=1;
        assert_eq!(reverse_dim.sample(0.5).a(),0);
        assert_eq!(reverse_dim.sample(0.01).a(),255);
        let mut reverse_glow=frame(10,0.875);
        reverse_glow.direction=1;
        let reverse_glowing=reverse_glow.sample(0.5).a();
        assert!(reverse_glowing>127&&reverse_glowing<255);
        let mut back=frame(10,1.5);
        back.direction=1;
        assert!(back.sample(0.01).a()>0&&back.sample(0.01).a()<255);
        assert_eq!(back.sample(0.5).a(),255);
        let mut reverse_sides_dim=frame(10,1.75);
        reverse_sides_dim.direction=1;
        assert_eq!(reverse_sides_dim.sample(0.01).a(),0);
        assert_eq!(reverse_sides_dim.sample(0.5).a(),255);
        let mut reverse_sides_glow=frame(10,1.875);
        reverse_sides_glow.direction=1;
        let reverse_sides_glowing=reverse_sides_glow.sample(0.01).a();
        assert!(reverse_sides_glowing>127&&reverse_sides_glowing<255);
        assert_eq!(reverse_sides_glow.sample(0.5).a(),255);

        assert_eq!(frame(10,0.).sample(0.5),frame(10,9.5).sample(0.5));
        assert_ne!(frame(10,0.).sample(0.5),frame(10,10.).sample(0.5));
        assert_eq!(frame(10,10.).sample(0.5),frame(10,19.).sample(0.5));
        assert_ne!(frame(10,10.).sample(0.5),frame(10,20.).sample(0.5));
    }

    #[test]
    fn logo_and_bar_have_distinct_stages() {
        let center=frame(8,0.75);
        let sides=frame(8,0.25);
        assert_eq!(center.logo(),center.sample(0.5));
        assert_ne!(center.logo(),center.sample(0.01));
        assert_eq!(sides.logo(),sides.sample(0.99));
        assert_ne!(sides.logo(),sides.sample(0.5));
        let first=frame(11,0.5).logo();
        assert_ne!(first,frame(11,1.5).logo());
        assert_eq!(first,frame(11,1.5).sample(0.5));
        for x in [0.01,0.99] { assert_eq!(first,frame(11,2.5).sample(x)); }
        assert_ne!(frame(11,0.5).sample(0.24),frame(11,0.5).sample(0.05));
    }
}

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
    let speed=speed.clamp(0,5) as usize;
    if matches!(mode,0|1|6) {
        // Only the slowest interval is measured. DPI fades back in for another interval.
        let interval=[10.,7.5,5.8,4.5,3.5,2.7][speed];
        return if mode==0 {2.*interval} else {interval};
    }
    if mode==11 {
        // Reported 1 s per movement at the slowest stop; faster stops are estimated.
        return [1.,0.75,0.58,0.45,0.35,0.27][speed];
    }
    if mode==3 {
        // Reported 3 s per cycle at the slowest stop; faster stops are estimated.
        return [3.,2.25,1.74,1.35,1.05,0.81][speed];
    }
    if mode==4 {
        // Reported 1 s per color at the slowest stop; faster stops are estimated.
        return [1.,0.75,0.58,0.45,0.35,0.27][speed];
    }
    if mode==5 {
        // Reported 1 s play plus 1 s off at the slowest stop; faster stops are estimated.
        return [2.,1.50,1.16,0.91,0.71,0.55][speed];
    }
    if mode==10 {
        // Reported 3 s sequence and 10 s color hold at the slowest stop.
        return [1.,0.75,0.58,0.45,0.35,0.27][speed];
    }
    if mode==8 {
        // Reported 1 s cycle at the slowest stop (0.5 s per zone); faster stops are estimated.
        return [1.,0.75,0.58,0.45,0.35,0.27][speed];
    }
    let nominal = match mode {
        7 => 1.95,
        _ => 1.,
    };
    nominal * [2.2, 1.65, 1.28, 1., 0.78, 0.60][speed]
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

fn step_color(phase:f32) -> Color {
    spectrum(phase.floor().rem_euclid(6.)/6.)
}

// Quick ease-out turn-on, then a long linear fade-out.
fn ease_out(x:f32) -> f32 {
    1.-(1.-x).powi(3)
}

fn breathe(t:f32) -> f32 {
    const RISE:f32=0.25;
    let phase=t.rem_euclid(1.);
    let level=if phase<RISE {
        ease_out(phase/RISE)
    } else {
        1.-(phase-RISE)/(1.-RISE)
    };
    0.12+0.88*level
}

// Ripple zone: slow fade-out, then a fast ease-out glow back to full.
fn ripple_zone(local:f32) -> f32 {
    const GLOW:f32=0.25;
    if local<1.-GLOW {
        1.-local/(1.-GLOW)
    } else {
        ease_out((local-(1.-GLOW))/GLOW)
    }
}

fn smooth(a:f32,b:f32,x:f32) -> f32 {
    let t=((x-a)/(b-a)).clamp(0.,1.);
    t*t*(3.-2.*t)
}

// Slow fill across the bar, then a quick return to the starting side.
fn shore(phase:f32) -> f32 {
    const RETURN:f32=0.18;
    if phase<1.-RETURN {phase/(1.-RETURN)} else {(1.-phase)/RETURN}
}

// Three light zones: two short side strips and a wide center strip. Their
// glow overlaps, so neighboring colors cross-fade with no dark spacing.
fn zone_weights(position:f32) -> [f32;3] {
    let left=1.-smooth(0.02,0.20,position);
    let right=smooth(0.80,0.98,position);
    [left,1.-left-right,right]
}

fn blend_zones(weights:[f32;3], colors:[Color;3]) -> Color {
    let channel=|f: fn(&Color)->u8| {
        (weights[0]*f(&colors[0]) as f32
            + weights[1]*f(&colors[1]) as f32
            + weights[2]*f(&colors[2]) as f32).round() as u8
    };
    Color::from_rgb(channel(|c| c.r()),channel(|c| c.g()),channel(|c| c.b()))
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
    fn logo(&self) -> Color {
        match self.mode {
            7 => {
                let (_, offset)=self.ambilight_offsets();
                spectrum(offset/3.-self.phase).gamma_multiply(self.brightness)
            }
            8 => step_color(self.phase*2.).gamma_multiply(self.brightness),
            11 => step_color(self.phase).gamma_multiply(self.brightness),
            _ => self.sample(0.5),
        }
    }

    // Hue offsets for [left, center, right] and the logo, which extends the
    // same falling progression one step before the center strip.
    fn ambilight_offsets(&self) -> ([f32;3], f32) {
        let base:[f32;3]=if self.mirrored {[1.,0.,1.]} else {[0.,1.,2.]};
        let zones:[f32;3]=base.map(|o| if self.direction==0 {2.-o} else {o});
        let logo=(zones[1]-(zones[2]-zones[1])).rem_euclid(3.);
        (zones,logo)
    }

    fn sample(&self, position: f32) -> Color {
        let t=self.phase;
        let pos=if self.mirrored {
            (2.*position-1.).abs()
        } else { position };
        let flip=match self.mode {
            4|5|7 => self.direction==0,
            _ => self.direction==1,
        };
        let x=if flip {1.-pos} else {pos};
        let reverse=self.direction==2 && t.rem_euclid(2.)>=1.;
        let wave=(t-if reverse {1.-x} else {x}).rem_euclid(1.);
        let pulse=breathe(t);
        let palette=|i:usize| self.palette[i%self.palette.len()];
        let current=palette(t.floor() as usize);
        let (color,gain)=match self.mode {
            0 => (self.dpi,pulse),
            1 => (current,pulse),
            2 => (self.dpi,1.),
            3 if self.direction==3 && self.mirrored => {
                // With symmetry on, overwrite spreads from the center outward.
                let cycle=t.floor();
                let local=t.fract();
                let distance=(2.*position-1.).abs();
                (palette(cycle as usize+usize::from(distance<local)),1.)
            }
            3 if self.direction==3 => {
                // Without symmetry, alternate full-width sweeps and colors.
                let cycle=t.floor();
                let local=t.fract();
                let front=if (cycle as i64).rem_euclid(2)==0 {position} else {1.-position};
                (palette(cycle as usize+usize::from(front<local)),1.)
            }
            3 if !self.mirrored => {
                // Without symmetry, water fills from one side and quickly
                // returns. Two way alternates clockwise and counterclockwise.
                let cycle=t.floor();
                let distance=if self.direction==0
                    || (self.direction==2 && (cycle as i64).rem_euclid(2)==0) {
                    position
                } else {
                    1.-position
                };
                let reach=shore(t.fract());
                let coverage=((reach*1.15-distance)/0.15).clamp(0.,1.);
                (current,coverage)
            }
            3 => {
                // With symmetry on, the beach-shore tide rises from the center
                // to the sides, falls back to center, then uses the next color.
                let distance=(2.*position-1.).abs();
                let reach=(PI*t.fract()).sin().powi(2);
                let coverage=((reach*1.15-distance)/0.15).clamp(0.,1.);
                (current,coverage)
            }
            4 if !self.mirrored => {
                // Without symmetry, the mono wave slides across the bar from
                // one side, fades away, then restarts with the next color.
                // Two way alternates clockwise and counterclockwise.
                let cycle=t.floor();
                let distance=if self.direction==0
                    || (self.direction==2 && (cycle as i64).rem_euclid(2)==0) {
                    position
                } else {
                    1.-position
                };
                let front=t.fract();
                let coverage=((front*1.15-distance)/0.15).clamp(0.,1.);
                (current,coverage*(1.-smooth(0.80,0.98,front)))
            }
            4 => {
                // With symmetry on, the mono wave grows from the center
                // outwards, fades away, then restarts at the center.
                let distance=(2.*position-1.).abs();
                let front=t.fract();
                let coverage=((front*1.15-distance)/0.15).clamp(0.,1.);
                (current,coverage*(1.-smooth(0.80,0.98,front)))
            }
            5 => {
                let cycle=t.rem_euclid(1.);
                if cycle>=0.5 {
                    (current,0.)
                } else {
                    let anim=cycle*2.;
                    let wave=(anim-if reverse {1.-x} else {x}).rem_euclid(1.);
                    (current,(-7.*wave).exp())
                }
            }
            6 => (spectrum(t/6.),0.28+0.72*pulse),
            7 => {
                let (zones,_)=self.ambilight_offsets();
                let colors=zones.map(|offset| spectrum(offset/3.-t));
                (blend_zones(zone_weights(position),colors),1.)
            }
            8 => {
                // Sides for half a second, then center for half a second, with
                // a new color on each switch.
                let sides=(t*2.).floor() as i64%2==0;
                let weights=zone_weights(position);
                let coverage=if sides {weights[0]+weights[2]} else {weights[1]};
                (step_color(t*2.),coverage)
            }
            9 => (if !(0.1..=0.9).contains(&position) {Color::YELLOW}
                  else {Color::from_rgb(36,88,255)},1.),
            10 => {
                // Ripple: each 1 s zone phase fades out then glows back with a
                // fast ease-out; the final second keeps everything on. Color
                // jumps every 10 s. Direction 1 starts with the center.
                let cycle=t.rem_euclid(3.);
                let segment=cycle.floor() as i32;
                let local=cycle.fract();
                let sides_first=self.direction==0;
                let fading_sides=if sides_first {segment==0} else {segment==1};
                let fading_center=if sides_first {segment==1} else {segment==0};
                let active=ripple_zone(local);
                let sides_gain=if fading_sides {active} else {1.};
                let center_gain=if fading_center {active} else {1.};
                let weights=zone_weights(position);
                let sides=weights[0]+weights[2];
                let center=weights[1];
                (step_color(t/10.),sides*sides_gain+center*center_gain)
            }
            11 => {
                let center=step_color(t-1.);
                let sides=step_color(t-2.);
                (blend_zones(zone_weights(position),[sides,center,sides]),1.)
            }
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
            state.phase=match selected {0=>0.5, 1|6=>0., _=>0.35};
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
        }
        if dynamic && !state.paused && !self.busy && ui.input(|i|i.focused) {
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
            phase:state.phase,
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
        ui.painter().image(emitter.id(),rect(178.4,459.6,51.2,51.2),UV,pattern.logo());
        if !lighting || selected==12 {
            for i in 0..6 { guide(ui,i,state.hovered==Some(i)); }
        }
    }
}
