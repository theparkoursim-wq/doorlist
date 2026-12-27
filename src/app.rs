//! The window: road signs. Green for the way in, yellow for a warning.

use crate::{alert, demo, sign};
use doorlist::{
    Result, camera,
    door::Verdict,
    fetch,
    guard::{Entry, Guard, State, View},
    home,
    list::study,
    see::{Eyes, Print},
};
use eframe::egui::{self, Align2, Color32, FontFamily, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

const GREEN: Color32 = Color32::from_rgb(0x00, 0x57, 0x3F);
const DEEP: Color32 = Color32::from_rgb(0x00, 0x43, 0x30);
const WHITE: Color32 = Color32::from_rgb(0xF7, 0xF9, 0xF5);
const YELLOW: Color32 = Color32::from_rgb(0xFF, 0xC7, 0x2C);
const ORANGE: Color32 = Color32::from_rgb(0xF5, 0x8B, 0x2E);
const BLACK: Color32 = Color32::from_rgb(0x17, 0x19, 0x18);

type Studied = Result<(Vec<Print>, Vec<String>)>;
type Later<T> = Arc<Mutex<Option<T>>>;
type Download = (Arc<Mutex<String>>, Later<Result<()>>);

#[derive(Default)]
struct Form {
    open: bool,
    name: String,
    photos: Vec<PathBuf>,
    agreed: bool,
    busy: Option<Later<Studied>>,
    said: Vec<String>,
}

struct App {
    demo: Option<(State, Vec<String>)>,
    eyes: Option<Arc<Eyes>>,
    guard: Option<Guard>,
    getting: Option<Download>,
    problem: Option<String>,
    form: Form,
    removing: Option<String>,
    cover: bool,
    shown: HashMap<String, (usize, egui::TextureHandle)>,
}

pub fn open(demo: bool) -> Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1040.0, 760.0])
            .with_min_inner_size([820.0, 620.0])
            .with_title("doorlist"),
        ..Default::default()
    };
    eframe::run_native("doorlist", options, Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, demo))))).map_err(|e| e.to_string().into())
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// The colors of a sign: its ground and its letters.
fn colors(v: &Verdict) -> (Color32, Color32) {
    match v {
        Verdict::OnList(_) => (GREEN, WHITE),
        Verdict::NotOnList => (YELLOW, BLACK),
        Verdict::CouldNotTell => (ORANGE, BLACK),
    }
}

/// A road sign: round corners, and a line that follows the edge inside.
fn plate(ui: &Ui, r: Rect, (ground, ink): (Color32, Color32)) {
    ui.painter().rect_filled(r, 14, ground);
    ui.painter().rect_stroke(r.shrink(5.0), 10, Stroke::new(3.0, ink), StrokeKind::Inside);
}

impl App {
    fn new(ctx: &egui::Context, demo: bool) -> App {
        let mut fonts = egui::FontDefinitions::default();
        for (name, data) in [
            ("body", &include_bytes!("../assets/body.ttf")[..]),
            ("bold", include_bytes!("../assets/bold.ttf")),
        ] {
            fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(data)));
        }
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "body".into());
        fonts.families.insert(FontFamily::Name("bold".into()), vec!["bold".into(), "body".into()]);
        ctx.set_fonts(fonts);
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|s| {
            s.text_styles.iter_mut().for_each(|(_, f)| f.size = 17.0);
            s.spacing.button_padding = vec2(14.0, 6.0);
            s.spacing.interact_size.y = 32.0;
            let v = &mut s.visuals;
            v.override_text_color = Some(WHITE);
            (v.panel_fill, v.window_fill, v.extreme_bg_color) = (GREEN, GREEN, DEEP);
            v.selection.bg_fill = Color32::from_rgb(0x2B, 0x8A, 0x6C);
            for (w, line) in [
                (&mut v.widgets.inactive, 1.5),
                (&mut v.widgets.hovered, 3.0),
                (&mut v.widgets.active, 3.0),
                (&mut v.widgets.open, 3.0),
            ] {
                (w.weak_bg_fill, w.bg_fill) = (DEEP, DEEP);
                w.bg_stroke = Stroke::new(line, WHITE);
                w.corner_radius = 7.into();
                w.expansion = 0.0;
            }
        });
        let mut app = App {
            demo: demo.then(demo::state),
            eyes: None,
            guard: None,
            getting: None,
            problem: None,
            form: Form::default(),
            removing: None,
            cover: false,
            shown: HashMap::new(),
        };
        if !demo && fetch::ready() {
            app.begin();
        }
        app
    }

    fn begin(&mut self) {
        self.guard = None;
        let start = || -> Result<(Arc<Eyes>, Guard)> {
            let eyes = match &self.eyes {
                Some(e) => e.clone(),
                None => Arc::new(Eyes::open(&fetch::folder())?),
            };
            let guard = Guard::start(&home(), eyes.clone(), camera::all(&home())?, alert)?;
            Ok((eyes, guard))
        };
        match start() {
            Ok((e, g)) => (self.eyes, self.guard, self.problem) = (Some(e), Some(g), None),
            Err(e) => self.problem = Some(e.to_string()),
        }
    }

    fn state(&self) -> (State, Vec<String>) {
        if let Some(d) = &self.demo {
            return d.clone();
        }
        let Some(g) = &self.guard else { return Default::default() };
        let people = g.list.lock().unwrap().people.iter().map(|p| p.name.clone()).collect();
        (g.state.lock().unwrap().clone(), people)
    }

    fn welcome(&mut self, ui: &mut Ui) {
        ui.add_space(60.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("One download first").font(bold(40.0)));
            ui.add_space(8.0);
            ui.label("Three models, 58 MB. After this, doorlist does not use the internet.");
            ui.add_space(20.0);
            if let Some((step, done)) = &self.getting {
                ui.spinner();
                ui.label(step.lock().unwrap().clone());
                let done = done.lock().unwrap().take();
                if let Some(result) = done {
                    self.getting = None;
                    match result {
                        Ok(()) => self.begin(),
                        Err(e) => self.problem = Some(e.to_string()),
                    }
                }
            } else if ui.button("Download the models").clicked() {
                self.problem = None;
                let (step, done) = (Arc::new(Mutex::new(String::new())), Arc::new(Mutex::new(None)));
                self.getting = Some((step.clone(), done.clone()));
                thread::spawn(move || {
                    let r = fetch::get(|t| *step.lock().unwrap() = t);
                    *done.lock().unwrap() = Some(r);
                });
            }
        });
    }

    fn view(&mut self, ui: &mut Ui, v: &View, size: egui::Vec2) {
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect_filled(r, 10, DEEP);
        let Some(p) = &v.picture else {
            let text = v.problem.clone().unwrap_or("Waiting for the first picture".into());
            ui.painter()
                .text(r.center() - vec2(0.0, 12.0), Align2::CENTER_CENTER, &v.name, bold(22.0), WHITE);
            ui.painter().text(r.center() + vec2(0.0, 14.0), Align2::CENTER_CENTER, text, body(16.0), WHITE);
            return;
        };
        let id = Arc::as_ptr(p) as usize;
        if self.shown.get(&v.name).is_none_or(|s| s.0 != id) {
            let rgb: Vec<u8> = p.bgr.as_chunks::<3>().0.iter().flat_map(|c| [c[2], c[1], c[0]]).collect();
            let image = egui::ColorImage::from_rgb([p.w, p.h], &rgb);
            match self.shown.get_mut(&v.name) {
                Some(s) => {
                    s.0 = id;
                    s.1.set(image, egui::TextureOptions::LINEAR);
                }
                None => {
                    self.shown
                        .insert(v.name.clone(), (id, ui.ctx().load_texture(&v.name, image, egui::TextureOptions::LINEAR)));
                }
            }
        }
        let scale = (r.width() / p.w as f32).min(r.height() / p.h as f32);
        let at = Rect::from_center_size(r.center(), vec2(p.w as f32, p.h as f32) * scale);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(self.shown[&v.name].1.id(), at, whole, Color32::WHITE);
        let paint = ui.painter().with_clip_rect(at);
        let place = |b: &doorlist::see::Rect| Rect::from_min_size(at.min + vec2(b.x, b.y) * scale, vec2(b.w, b.h) * scale);
        for one in &v.people {
            let b = place(&one.at);
            if let Some(f) = one.face.as_ref().filter(|_| self.cover) {
                paint.circle_filled(place(f).center(), f.w.max(f.h) * scale * 0.62, BLACK);
            }
            let (words, (ground, ink)) = match &one.verdict {
                Some(v) => (v.words(), colors(v)),
                None => ("Looking", (WHITE, BLACK)),
            };
            paint.rect_stroke(b, 6, Stroke::new(3.0, ground), StrokeKind::Inside);
            let text = paint.layout_no_wrap(words.into(), bold(17.0), ink);
            let tag = Rect::from_min_size(pos2(b.min.x, (b.min.y - 30.0).max(at.min.y)), text.size() + vec2(18.0, 8.0));
            paint.rect_filled(tag, 6, ground);
            paint.galley(tag.min + vec2(9.0, 5.0), text, ink);
        }
        let name = ui.painter().layout_no_wrap(v.name.clone(), bold(16.0), WHITE);
        let tag = Rect::from_min_size(r.left_bottom() - vec2(-10.0, 36.0), name.size() + vec2(18.0, 8.0));
        ui.painter().rect_filled(tag, 6, GREEN);
        ui.painter().galley(tag.min + vec2(9.0, 5.0), name, WHITE);
        if let Some(why) = &v.problem {
            ui.painter().rect_filled(at, 0, Color32::from_black_alpha(170));
            ui.painter()
                .text(at.center(), Align2::CENTER_CENTER, format!("Not live: {why}"), body(17.0), WHITE);
        }
    }

    fn form(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Add someone").font(bold(24.0)));
        ui.add_space(6.0);
        ui.label("Name");
        ui.text_edit_singleline(&mut self.form.name);
        ui.add_space(6.0);
        ui.label(match self.form.photos.len() {
            0 => "Drop 3 to 10 photos here. One clear face in each, looking at the camera.".to_string(),
            1 => "1 photo. Three or more work better.".into(),
            n => format!("{n} photos"),
        });
        for file in ui.ctx().input(|i| i.raw.dropped_files.clone()) {
            let path = file.path().to_path_buf();
            if !self.form.photos.contains(&path) && self.form.photos.len() < 10 {
                self.form.photos.push(path);
            }
        }
        ui.add_space(6.0);
        ui.checkbox(&mut self.form.agreed, "They said yes to being recognised");
        ui.add_space(6.0);
        let ready = self.form.agreed && !self.form.photos.is_empty() && !self.form.name.trim().is_empty() && self.eyes.is_some();
        ui.horizontal(|ui| {
            if self.form.busy.is_some() {
                ui.spinner();
            } else if ui.add_enabled(ready, egui::Button::new("Add")).clicked() {
                let (done, photos) = (Arc::new(Mutex::new(None)), self.form.photos.clone());
                self.form.busy = Some(done.clone());
                if let Some(eyes) = self.eyes.clone() {
                    thread::spawn(move || *done.lock().unwrap() = Some(study(&eyes, &photos)));
                }
            }
            if ui.button("Close").clicked() {
                self.form = Form::default();
            }
        });
        for line in &self.form.said {
            ui.label(RichText::new(line).size(15.0));
        }
        let done = self.form.busy.as_ref().and_then(|b| b.lock().unwrap().take());
        let (Some(result), Some(guard)) = (done, &self.guard) else { return };
        self.form.busy = None;
        self.form.said = match result {
            Err(e) => vec![e.to_string()],
            Ok((prints, left_out)) => {
                let used = prints.len();
                let mut said: Vec<String> = left_out.iter().map(|l| format!("Not used, {l}")).collect();
                match guard.list.lock().unwrap().add(&self.form.name, prints) {
                    Ok(()) => {
                        said.insert(
                            0,
                            format!("{} is on the list, from {used} photos. The photos were not kept.", self.form.name.trim()),
                        );
                        (self.form.name, self.form.photos, self.form.agreed) = Default::default();
                    }
                    Err(e) => said.insert(0, e.to_string()),
                }
                said
            }
        };
    }

    fn side(&mut self, ui: &mut Ui, s: &State, people: &[String]) {
        if self.form.open {
            return self.form(ui);
        }
        ui.label(RichText::new("Visits").font(bold(24.0)));
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .id_salt("visits")
            .max_height((ui.available_height() - 190.0).max(80.0))
            .show(ui, |ui| {
                if s.entries.is_empty() {
                    ui.label("Nobody yet.");
                }
                for e in s.entries.iter().take(60) {
                    row(ui, e);
                }
            });
        ui.add_space(14.0);
        ui.label(RichText::new("The list").font(bold(24.0)));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for name in people {
                if ui.button(name).on_hover_text("Click to forget this person").clicked() {
                    self.removing = Some(name.clone());
                }
            }
            if people.is_empty() {
                ui.label("Nobody is on the list, so everyone is a stranger.");
            }
        });
        if let Some(name) = self.removing.clone() {
            ui.label(format!("Forget {name}? This cannot be undone."));
            ui.horizontal(|ui| {
                if ui.button("Forget").clicked() {
                    self.removing = None;
                    if let Some(g) = &self.guard
                        && let Err(e) = g.list.lock().unwrap().remove(&name)
                    {
                        self.problem = Some(e.to_string());
                    }
                }
                if ui.button("Keep").clicked() {
                    self.removing = None;
                }
            });
        }
    }
}

fn row(ui: &mut Ui, e: &Entry) {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let (ground, ink) = colors(&e.verdict);
    if ground != GREEN {
        ui.painter().rect_filled(r.shrink2(vec2(0.0, 2.0)), 6, ground);
    }
    let y = r.center().y + 1.0;
    ui.painter()
        .text(pos2(r.min.x + 10.0, y), Align2::LEFT_CENTER, e.at.format("%H:%M").to_string(), body(17.0), ink);
    ui.painter()
        .text(pos2(r.min.x + 66.0, y), Align2::LEFT_CENTER, e.verdict.words(), bold(17.0), ink);
    ui.painter().text(pos2(r.max.x - 10.0, y), Align2::RIGHT_CENTER, &e.camera, body(15.0), ink);
    if let Some(p) = &e.picture {
        response.on_hover_text(p.display().to_string());
    }
}

/// The big sign: the latest visit.
fn headline(ui: &mut Ui, s: &State) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 116.0), Sense::hover());
    let left = r.min + vec2(28.0, 0.0);
    let Some(e) = s.entries.front() else {
        plate(ui, r, (GREEN, WHITE));
        ui.painter()
            .text(pos2(left.x, r.center().y + 2.0), Align2::LEFT_CENTER, "Nobody at the door", bold(44.0), WHITE);
        return;
    };
    let paint = colors(&e.verdict);
    plate(ui, r, paint);
    ui.painter()
        .text(pos2(left.x, r.min.y + 48.0), Align2::LEFT_CENTER, e.verdict.words(), bold(46.0), paint.1);
    let ago = (chrono::Local::now() - e.at).num_minutes();
    let ago = match ago {
        ..1 => "just now".to_string(),
        1..60 => format!("{ago} min ago"),
        _ => e.at.format("at %H:%M").to_string(),
    };
    ui.painter().text(
        pos2(left.x, r.min.y + 88.0),
        Align2::LEFT_CENTER,
        format!("{}, {ago}", e.camera),
        body(20.0),
        paint.1,
    );
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        ui.ctx().request_repaint_after(Duration::from_millis(200));
        let (s, people) = self.state();
        let frame = egui::Frame::new().fill(GREEN).inner_margin(egui::Margin::symmetric(24, 18));
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            if let Some(p) = self.problem.as_ref().or(s.problem.as_ref()) {
                ui.label(RichText::new(p).color(YELLOW));
            }
            if self.demo.is_none() && self.guard.is_none() {
                if !fetch::ready() {
                    self.welcome(ui);
                } else if ui.button("Try again").clicked() {
                    self.begin();
                }
                return;
            }
            headline(ui, &s);
            ui.add_space(14.0);
            let (whole, _) = ui.allocate_exact_size(vec2(ui.available_width(), ui.available_height() - 50.0), Sense::hover());
            let split = whole.min.x + whole.width() * 0.6;
            let mut cams = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(whole.min, pos2(split, whole.max.y))));
            if s.views.is_empty() {
                cams.label(RichText::new("No cameras yet").font(bold(24.0)));
                cams.label(format!(
                    "Write one on each line of {}, then press \"Read the cameras again\".",
                    home().join("cameras.txt").display()
                ));
            } else {
                let gap = 10.0;
                let each = (whole.height() - gap * (s.views.len() - 1) as f32) / s.views.len() as f32;
                egui::ScrollArea::vertical().id_salt("cameras").show(&mut cams, |ui| {
                    ui.spacing_mut().item_spacing.y = gap;
                    for v in &s.views {
                        self.view(ui, v, vec2(ui.available_width(), each.max(200.0)));
                    }
                });
            }
            let side = Rect::from_min_max(pos2(split + 24.0, whole.min.y), whole.max);
            self.side(&mut ui.new_child(egui::UiBuilder::new().max_rect(side)), &s, &people);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(self.demo.is_none(), egui::Button::new("Add someone")).clicked() {
                    self.form.open = true;
                }
                if ui.add_enabled(self.demo.is_none(), egui::Button::new("Read the cameras again")).clicked() {
                    self.begin();
                }
                if ui.button("Save a door sign").clicked() {
                    let file = home().join("door-sign.svg");
                    let saved = std::fs::create_dir_all(home()).and_then(|_| std::fs::write(&file, sign::SVG));
                    self.problem = Some(match saved {
                        Ok(()) => format!("The sign is in {}", file.display()),
                        Err(e) => e.to_string(),
                    });
                }
                ui.checkbox(&mut self.cover, "Cover faces");
            });
        });
    }
}
