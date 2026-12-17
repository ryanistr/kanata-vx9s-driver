use super::{button, fitted, panel, rect, text, FIELD, HOVER, INK, MUTED, SKY};
use crate::{describe_event, event_icon, macro_name, rec_events, rec_set_events, App, Edit, Event, LedProgram};
use crate::icons::Icon;
use egui::{vec2, ScrollArea, Sense, Ui, UiBuilder};

impl App {
    pub(crate) fn draw_macros(&mut self, ui: &mut Ui) {
        panel(ui, rect(24.,172.,282.,438.), "My macros");
        panel(ui, rect(322.,172.,678.,438.), "Sequence");
        if button(ui,rect(179.,181.,111.,36.),"+ New",false) {
            self.new_macro();
        }
        let mut selected = None;
        ui.scope_builder(UiBuilder::new().id_salt("library")
            .max_rect(rect(39.,229.,252.,304.)), |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                for (i,m) in self.macros.iter().enumerate() {
                    let (r,resp)=ui.allocate_exact_size(vec2(ui.available_width(),57.),Sense::click());
                    let name=macro_name(&m.record);
                    if self.macro_sel==i || resp.hovered() {
                        ui.painter().rect_filled(r,10.,if self.macro_sel==i {HOVER} else {FIELD});
                    }
                    fitted(ui,rect(r.left()+12.,r.top()+4.,r.width()-24.,25.),&name);
                    fitted(ui,rect(r.left()+12.,r.top()+28.,r.width()-24.,23.),&format!("Group: {}",m.group));
                    if resp.on_hover_text(format!("{} / {name}",m.group)).clicked() {
                        selected=Some(i);
                    }
                }
            });
        });
        if let Some(i)=selected {
            self.macro_sel=i;
            self.recording=false;
            self.event_row=None;
        }
        let manage=["Rename macro","New group","Rename group","Import group (DAT)",
            "Export group (TXT)","Export group (DAT)","Delete group…","Reset all groups…"].map(String::from);
        let manage_icons=[Icon::Pencil,Icon::FolderPlus,Icon::Folder,Icon::Import,
            Icon::Text,Icon::Database,Icon::Trash,Icon::Undo];
        if let Some(i)=self.dropdown(ui,"library_actions",rect(41.,551.,248.,39.),"Manage library",&manage,&manage_icons) {
            self.recording=false;
            match i {
                3 => self.import_group(),
                4 | 5 => self.export_group(i==4),
                _ => {
                    let op=match i {
                        0=>Edit::RenameMacro, 1=>Edit::Create, 2=>Edit::Rename,
                        6=>Edit::Delete, _=>Edit::Reset,
                    };
                    if let Some(m)=self.macros.get(self.macro_sel) {
                        let name=match op {
                            Edit::Create=>String::new(),
                            Edit::RenameMacro=>macro_name(&m.record),
                            _=>m.group.clone(),
                        };
                        self.group_dialog=Some((op,self.macro_sel,name));
                    }
                }
            }
        }
        let Some(entry)=self.macros.get(self.macro_sel) else {return};
        let events=rec_events(&entry.record);
        let mode=entry.record[60].min(2) as usize;
        let mut count=entry.record[61].max(1);
        let steps=if events.len()==1 {"1 step".to_string()} else {format!("{} steps",events.len())};
        text(ui,450.,200.,&steps,14.,MUTED);
        if button(ui,rect(708.,182.,135.,36.),"+ Add event",false) {
            self.open_event(false);
        }
        if button(ui,rect(852.,182.,124.,36.),if self.recording {"Stop"} else {"Record"},true) {
            if !self.recording && !crate::data_dir().join("profiles.json").exists() {
                if let Err(e)=self.persist() {
                    self.notice=format!("Could not save before recording: {e}");
                    return;
                }
            }
            self.recording=!self.recording;
            self.recording_saved=false;
        }
        if events.is_empty() {
            text(ui,368.,324.,if self.recording {"Listening for keys…"} else {"Start your sequence"},23.,INK);
            text(ui,368.,369.,"Record captures your keystrokes. Press Esc to stop.",16.,MUTED);
            text(ui,368.,399.,"Add event inserts a click, delay, movement, DPI or lighting change.",16.,MUTED);
        } else {
            self.sequence(ui,&events);
        }
        text(ui,347.,564.,"Playback",17.,INK);
        let modes=["Repeat a set number of times","Press to start or stop","Repeat while held"].map(String::from);
        let next=self.dropdown(ui,"playback",rect(450.,545.,326.,38.),&modes[mode],&modes,&[]);
        let mut changed=false;
        if mode==0 {
            changed=ui.put(rect(797.,545.,75.,38.),egui::DragValue::new(&mut count).range(1..=255)).changed();
            text(ui,884.,564.,if count==1 {"time"} else {"times"},16.,INK);
        }
        if changed || next.is_some() {
            let rec=&mut self.macros[self.macro_sel].record;
            rec[60]=next.unwrap_or(mode) as u8;
            rec[61]=count;
            self.save_macros();
        }
    }

    fn sequence(&mut self, ui: &mut Ui, events: &[[u8;8]]) {
        let mut remove=None;
        let mut edit=false;
        ui.scope_builder(UiBuilder::new().id_salt(("steps",self.macro_sel))
            .max_rect(rect(344.,238.,632.,240.)), |ui| {
            ScrollArea::vertical().stick_to_bottom(self.recording).show(ui, |ui| {
                for (i,e) in events.iter().enumerate() {
                    let (r,resp)=ui.allocate_exact_size(vec2(ui.available_width(),37.),Sense::click());
                    if self.event_row==Some(i) || resp.hovered() {
                        ui.painter().rect_filled(r,8.,if self.event_row==Some(i) {HOVER} else {FIELD});
                    }
                    text(ui,r.left()+12.,r.center().y,&(i+1).to_string(),14.,MUTED);
                    self.art.icons.paint(ui, rect(r.left()+34.,r.center().y-8.,16.,16.), event_icon(e),
                        if self.event_row==Some(i) {SKY} else {MUTED});
                    fitted(ui,rect(r.left()+60.,r.top(),r.width()-76.,r.height()),&describe_event(e));
                    if resp.clicked() || resp.double_clicked() {
                        self.event_row=Some(i);
                        edit=resp.double_clicked();
                    }
                    if e[1]==249 && self.event_row==Some(i) {
                        let rec=&self.macros[self.macro_sel].record;
                        match Event::read(rec,*e).and_then(|ev|LedProgram::parse(&ev.led)) {
                            Ok(p)=>for step in p.steps { ui.label(step.description()); },
                            Err(_)=>{ ui.label("Invalid LED parameters"); }
                        }
                    }
                }
            });
        });
        if let Some(i)=self.event_row.filter(|&i|i<events.len()) {
            text(ui,348.,503.,&format!("Step {}",i+1),15.,SKY);
            if edit || button(ui,rect(753.,485.,96.,36.),"Edit",false) { self.open_event(true); }
            if button(ui,rect(860.,485.,112.,36.),"Remove",false) { remove=Some(i); }
        } else {
            text(ui,348.,503.,"Select a step to edit or remove it.",15.,MUTED);
        }
        if let Some(i)=remove {
            let mut remaining=events.to_vec();
            remaining.remove(i);
            rec_set_events(&mut self.macros[self.macro_sel].record,&remaining);
            self.recording=false;
            self.event_row=None;
            self.save_macros();
        }
    }
}
