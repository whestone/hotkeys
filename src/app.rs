//! Grafische Oberfläche (egui).

use crate::actions;
use crate::config::{self, ActionData, ActionKind, Binding, CondKind, Condition, Config, DiscordConfig, MediaKey, Step, TriggerKind, WEEKDAYS};
use crate::{discord, engine, input, system, updater};
use eframe::egui::{self, pos2, vec2, Color32, FontFamily, FontId, Id, Key, Rect, RichText, Stroke, Vec2};
use global_hotkey::{hotkey::HotKey, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ---------- Farbschema ----------

const BG: Color32 = Color32::from_rgb(0x13, 0x15, 0x1a);
const SURFACE: Color32 = Color32::from_rgb(0x1b, 0x1e, 0x25);
const SURFACE_HI: Color32 = Color32::from_rgb(0x24, 0x28, 0x31);
const INPUT: Color32 = Color32::from_rgb(0x0f, 0x11, 0x15);
const BORDER: Color32 = Color32::from_rgb(0x2a, 0x2e, 0x38);
const TEXT: Color32 = Color32::from_rgb(0xe9, 0xeb, 0xf1);
const TEXT_DIM: Color32 = Color32::from_rgb(0x8a, 0x90, 0xa0);
const ACCENT: Color32 = Color32::from_rgb(0x6c, 0x8c, 0xff);
const OK: Color32 = Color32::from_rgb(0x3e, 0xcf, 0x8e);
const WARN: Color32 = Color32::from_rgb(0xf5, 0xa5, 0x24);
const ERR: Color32 = Color32::from_rgb(0xf0, 0x50, 0x6e);

const ROW_H: f32 = 58.0;
const ROW_GAP: f32 = 8.0;
const TOGGLE_SIZE: Vec2 = vec2(40.0, 22.0);
const SLIDE_TIME: f32 = 0.18;

fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let dir = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("Fonts");
    let add = |fonts: &mut egui::FontDefinitions, name: &str, file: &str| -> bool {
        match std::fs::read(dir.join(file)) {
            Ok(bytes) => {
                fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
                true
            }
            Err(_) => false,
        }
    };
    let has_ui = add(&mut fonts, "segoe", "segoeui.ttf");
    let has_sym = add(&mut fonts, "segoe_sym", "seguisym.ttf");
    let has_sb = add(&mut fonts, "segoe_sb", "seguisb.ttf");
    let has_mono = add(&mut fonts, "mono", "CascadiaMono.ttf") || add(&mut fonts, "mono", "consola.ttf");

    let prop = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    if has_ui {
        prop.insert(0, "segoe".into());
    }
    if has_sym {
        prop.push("segoe_sym".into());
    }
    let prop_list = prop.clone();
    let mono = fonts.families.get_mut(&FontFamily::Monospace).unwrap();
    if has_mono {
        mono.insert(0, "mono".into());
    }
    if has_sym {
        mono.push("segoe_sym".into());
    }
    let mut sb = Vec::new();
    if has_sb {
        sb.push("segoe_sb".to_string());
    }
    sb.extend(prop_list);
    fonts.families.insert(semibold(), sb);
    ctx.set_fonts(fonts);
}

fn setup_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut(|s| {
        use egui::TextStyle as T;
        s.text_styles.insert(T::Body, FontId::proportional(14.0));
        s.text_styles.insert(T::Button, FontId::proportional(14.0));
        s.text_styles.insert(T::Small, FontId::proportional(12.0));
        s.text_styles.insert(T::Monospace, FontId::monospace(13.0));
        s.text_styles.insert(T::Heading, FontId::new(22.0, semibold()));

        s.spacing.item_spacing = vec2(10.0, 8.0);
        s.spacing.button_padding = vec2(14.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.combo_height = 300.0;

        let v = &mut s.visuals;
        v.dark_mode = true;
        v.panel_fill = BG;
        v.window_fill = SURFACE;
        v.faint_bg_color = SURFACE;
        v.extreme_bg_color = INPUT;
        v.code_bg_color = INPUT;
        v.hyperlink_color = ACCENT;
        v.override_text_color = None;
        v.selection.bg_fill = ACCENT.gamma_multiply(0.55);
        v.selection.stroke = Stroke::new(1.0_f32, TEXT);
        v.window_stroke = Stroke::new(1.0_f32, BORDER);
        v.window_corner_radius = 14.into();
        v.menu_corner_radius = 10.into();
        v.window_shadow = egui::Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(120) };
        v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(100) };
        v.text_cursor.stroke = Stroke::new(2.0_f32, ACCENT);

        let w = &mut v.widgets;
        w.noninteractive.bg_fill = SURFACE;
        w.noninteractive.weak_bg_fill = SURFACE;
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
        w.noninteractive.corner_radius = 8.into();

        w.inactive.bg_fill = SURFACE_HI;
        w.inactive.weak_bg_fill = SURFACE_HI;
        w.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        w.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
        w.inactive.corner_radius = 8.into();
        w.inactive.expansion = 0.0;

        w.hovered.bg_fill = Color32::from_rgb(0x2d, 0x32, 0x3d);
        w.hovered.weak_bg_fill = Color32::from_rgb(0x2d, 0x32, 0x3d);
        w.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0x3b, 0x41, 0x4e));
        w.hovered.fg_stroke = Stroke::new(1.5_f32, TEXT);
        w.hovered.corner_radius = 8.into();
        w.hovered.expansion = 0.0;

        w.active.bg_fill = Color32::from_rgb(0x34, 0x3a, 0x47);
        w.active.weak_bg_fill = Color32::from_rgb(0x34, 0x3a, 0x47);
        w.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        w.active.fg_stroke = Stroke::new(1.5_f32, TEXT);
        w.active.corner_radius = 8.into();
        w.active.expansion = 0.0;

        w.open = w.active;
    });
}

// ---------- kleine Bausteine ----------

fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::default()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(12)
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn section(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).family(semibold()).size(15.0).color(TEXT));
        ui.label(dim(sub).size(12.5));
    });
    ui.add_space(2.0);
}

fn input(text: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text).margin(vec2(10.0, 6.0))
}

fn primary(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).color(Color32::WHITE).family(semibold())).fill(ACCENT).stroke(Stroke::NONE)
}

fn danger(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).color(ERR))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, ERR.gamma_multiply(0.5)))
}

fn dim(text: impl Into<String>) -> RichText {
    RichText::new(text).color(TEXT_DIM)
}

fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(dim(text));
}

fn action_icon(kind: ActionKind) -> &'static str {
    match kind {
        ActionKind::Run => "▶",
        ActionKind::Open => "↗",
        ActionKind::RunCommand => "❯",
        ActionKind::TypeText => "✎",
        ActionKind::SendKeys => "⌨",
        ActionKind::Media => "♫",
        ActionKind::LockScreen => "⏻",
        ActionKind::Wait => "⧗",
        ActionKind::DiscordOpen => "#",
        ActionKind::DiscordVoice => "◉",
        ActionKind::DiscordLeave => "✕",
        ActionKind::DiscordMute => "🎙",
        ActionKind::DiscordDeafen => "🎧",
    }
}

fn trigger_icon(kind: TriggerKind) -> &'static str {
    match kind {
        TriggerKind::Hotkey => "⌨",
        TriggerKind::Startup => "⏻",
        TriggerKind::ProcessStart => "▶",
        TriggerKind::ProcessExit => "■",
        TriggerKind::Time => "◷",
    }
}

fn action_color(kind: ActionKind) -> Color32 {
    match kind {
        ActionKind::Run | ActionKind::RunCommand => ACCENT,
        ActionKind::Open => Color32::from_rgb(0x4f, 0xc3, 0xd9),
        ActionKind::TypeText | ActionKind::SendKeys => Color32::from_rgb(0xf0, 0xa4, 0x5a),
        ActionKind::Media | ActionKind::LockScreen | ActionKind::Wait => Color32::from_rgb(0x3e, 0xcf, 0x8e),
        _ => Color32::from_rgb(0x8f, 0x7c, 0xff),
    }
}

/// Zeichnet ein abgerundetes Icon-Quadrat.
fn paint_icon(painter: &egui::Painter, rect: Rect, kind: ActionKind, size: f32) {
    let c = action_color(kind);
    painter.rect_filled(rect, 10.0, c.gamma_multiply(0.16));
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, action_icon(kind), FontId::proportional(size), c);
}

/// Zeichnet den Schalter (t = 0 aus … 1 an).
fn paint_switch(painter: &egui::Painter, rect: Rect, t: f32, hovered: bool, pressed: bool) {
    let off = Color32::from_rgb(0x3a, 0x3f, 0x4b);
    let mut fill: Color32 = egui::lerp(egui::Rgba::from(off)..=egui::Rgba::from(OK), t).into();
    if hovered {
        fill = fill.gamma_multiply(1.12);
    }
    let r = rect.height() / 2.0;
    painter.rect_filled(rect, r, fill);
    let x = egui::lerp((rect.left() + r)..=(rect.right() - r), t);
    let knob = if pressed { r - 2.0 } else { r - 3.0 };
    painter.circle_filled(pos2(x, rect.center().y + 1.0), knob, Color32::from_black_alpha(60));
    painter.circle_filled(pos2(x, rect.center().y), knob, Color32::WHITE);
}

fn toggle_at(ui: &mut egui::Ui, rect: Rect, id: Id, on: &mut bool) -> egui::Response {
    let mut resp = ui.interact(rect, id, egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *on, "Aktiv"));
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_responsive(id, *on);
        paint_switch(ui.painter(), rect, t, resp.hovered(), resp.is_pointer_button_down_on());
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn toggle(ui: &mut egui::Ui, id: Id, on: &mut bool) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(TOGGLE_SIZE, egui::Sense::hover());
    toggle_at(ui, rect, id, on)
}

/// Einzeiliger Text, bei Überlänge mit … gekürzt.
fn one_line(ui: &egui::Ui, text: &str, font: FontId, color: Color32, max_w: f32) -> Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::single_section(text.to_string(), egui::TextFormat { font_id: font, color, ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: max_w, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    ui.fonts(|f| f.layout_job(job))
}

/// "ctrl+alt+n" → "Ctrl + Alt + N"
fn pretty_keys(keys: &str) -> String {
    keys.split('+')
        .map(|k| {
            let k = k.trim();
            let mut c = k.chars();
            match c.next() {
                Some(f) => f.to_uppercase().chain(c).collect::<String>(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

/// Tasten als einzelne "Keycaps" zeichnen.
fn paint_keycaps(ui: &egui::Ui, painter: &egui::Painter, keys: &str, pos: egui::Pos2, max_w: f32) {
    let mut x = pos.x;
    for k in pretty_keys(keys).split(" + ") {
        let g = ui.fonts(|f| f.layout_no_wrap(k.to_string(), FontId::monospace(11.5), TEXT));
        let w = g.size().x + 12.0;
        if x + w > pos.x + max_w {
            painter.text(pos2(x, pos.y + 9.0), egui::Align2::LEFT_CENTER, "…", FontId::proportional(12.0), TEXT_DIM);
            break;
        }
        let r = Rect::from_min_size(pos2(x, pos.y), vec2(w, 19.0));
        painter.rect_filled(r.translate(vec2(0.0, 1.5)), 5.0, Color32::from_black_alpha(90));
        painter.rect_filled(r, 5.0, Color32::from_rgb(0x2c, 0x31, 0x3c));
        painter.galley(pos2(r.left() + 6.0, r.center().y - g.size().y / 2.0), g, TEXT);
        x += w + 4.0;
    }
}

/// Neuer Eintrag aus einer per Drag & Drop abgelegten Datei.
fn binding_from_path(p: &std::path::Path) -> Binding {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let name = p
        .file_stem()
        .or(p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string());
    let path = p.display().to_string();
    let mut b = Binding { name, ..Binding::default() };
    if p.is_file() && matches!(ext.as_str(), "exe" | "lnk" | "bat" | "cmd" | "com") {
        b.act.action = ActionKind::Run;
        b.act.program = path;
    } else {
        b.act.action = ActionKind::Open;
        b.act.target = path;
    }
    b
}

fn recording_badge(ui: &mut egui::Ui, time: f64) {
    let pulse = 0.55 + 0.45 * (time * 5.0).sin() as f32;
    ui.add(
        egui::Button::new(RichText::new("●  Tasten drücken …   Esc = Abbruch").color(ACCENT))
            .fill(ACCENT.gamma_multiply(0.10))
            .stroke(Stroke::new(1.5_f32, ACCENT.gamma_multiply(pulse))),
    );
    ui.ctx().request_repaint();
}

/// Wochentage als kleine Umschalt-Chips.
fn day_chips(ui: &mut egui::Ui, days: &mut Vec<u8>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for d in 0..7u8 {
            let on = days.contains(&d);
            let btn = egui::Button::new(RichText::new(WEEKDAYS[d as usize]).size(12.5).color(if on { TEXT } else { TEXT_DIM }))
                .fill(if on { ACCENT.gamma_multiply(0.45) } else { SURFACE_HI })
                .stroke(Stroke::NONE)
                .min_size(vec2(34.0, 26.0));
            if ui.add(btn).clicked() {
                if on {
                    days.retain(|&x| x != d);
                } else {
                    days.push(d);
                    days.sort_unstable();
                }
            }
        }
    });
}

/// Programmname eingeben oder aus den laufenden Programmen wählen.
fn program_picker(ui: &mut egui::Ui, value: &mut String, salt: Id) {
    ui.horizontal(|ui| {
        ui.add(input(value).hint_text("z. B. discord.exe").desired_width(200.0));
        ui.menu_button("Laufende ▾", |ui| {
            // Liste alle 2 Sekunden auffrischen
            let now = ui.input(|i| i.time);
            let id = salt.with("running");
            let cached: Option<(f64, Vec<String>)> = ui.data(|d| d.get_temp(id));
            let list = match cached {
                Some((t, l)) if now - t < 2.0 => l,
                _ => {
                    let mut l: Vec<String> = system::running_exes().into_iter().collect();
                    l.sort();
                    ui.data_mut(|d| d.insert_temp(id, (now, l.clone())));
                    l
                }
            };
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for e in list {
                    if ui.button(&e).clicked() {
                        *value = e;
                        ui.close_menu();
                    }
                }
            });
        })
        .response
        .on_hover_text("Aus laufenden Programmen wählen");
    });
}

/// Editor für eine Bedingung. Gibt true zurück, wenn sie entfernt werden soll.
fn condition_row(ui: &mut egui::Ui, c: &mut Condition, salt: Id, removable: bool) -> bool {
    let mut remove = false;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt(salt.with("kind"))
            .width(230.0)
            .selected_text(c.kind.label())
            .show_ui(ui, |ui| {
                for k in CondKind::ALL {
                    ui.selectable_value(&mut c.kind, k, k.label());
                }
            });
        match c.kind {
            CondKind::ProcessRunning | CondKind::ProcessNotRunning | CondKind::ForegroundApp => {
                program_picker(ui, &mut c.program, salt);
            }
            CondKind::TimeBetween => {
                ui.label(dim("von"));
                ui.add(input(&mut c.from).hint_text("08:00").desired_width(60.0));
                ui.label(dim("bis"));
                ui.add(input(&mut c.to).hint_text("22:00").desired_width(60.0));
                day_chips(ui, &mut c.days);
            }
        }
        if removable && ui.add(egui::Button::new(dim("✕")).fill(Color32::TRANSPARENT)).on_hover_text("Bedingung entfernen").clicked() {
            remove = true;
        }
    });
    remove
}

/// Gemeinsamer Zustand für die Aktions-Felder (Discord-Auswahl usw.)
struct FieldEnv<'a> {
    jobs: &'a Sender<Job>,
    dc_shared: &'a Arc<Mutex<DcCache>>,
    dc: &'a DcCache,
    dc_ready: bool,
    time: f64,
}

impl FieldEnv<'_> {
    /// Lädt Discord-Daten nach, falls noch nicht geschehen.
    fn request(&self, key: &str, job: impl FnOnce() -> Job) {
        let mut c = self.dc_shared.lock().unwrap();
        if !c.loading.contains(key) {
            c.loading.insert(key.to_string());
            let _ = self.jobs.send(job());
        }
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

/// Nähert einen gespeicherten Wert pro Bild exponentiell an `target` an (ease-out,
/// unabhängig von der Bildrate). `speed`: höher = schneller.
fn smooth_to(ctx: &egui::Context, id: Id, target: f32, speed: f32) -> f32 {
    let dt = ctx.input(|i| i.stable_dt).min(0.05);
    let cur: f32 = ctx.data(|d| d.get_temp(id)).unwrap_or(target);
    let mut next = cur + (target - cur) * (1.0 - (-speed * dt).exp());
    if (target - next).abs() < 0.3 {
        next = target;
    } else {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, next));
    next
}

/// Auswahlfeld, das eine große, durchsuchbare Liste als Dialog öffnet
/// (statt eines kleinen Dropdowns, das am Fensterrand zusammengestaucht wird).
/// `items`: (ID, Anzeigetext); `None` = wird noch geladen (`load` fordert nach).
fn search_picker(
    ui: &mut egui::Ui,
    id: Id,
    title: &str,
    current: &str,
    items: Option<Vec<(String, String)>>,
    selected: &str,
    empty: &str,
    load: impl Fn(),
) -> Option<String> {
    let open_id = id.with("open");
    let query_id = id.with("query");
    let ctx = ui.ctx().clone();
    let mut open: bool = ctx.data(|d| d.get_temp(open_id)).unwrap_or(false);

    let btn = egui::Button::new(RichText::new(current).color(TEXT))
        .shortcut_text(dim("▾"))
        .fill(INPUT)
        .min_size(vec2(300.0, 30.0));
    if ui.add(btn).clicked() {
        open = true;
        ctx.data_mut(|d| d.insert_temp(query_id, String::new()));
    }

    // Ein-/Ausblenden: Dialog gleitet leicht nach oben und blendet auf
    let t = ctx.animate_bool_with_time(id.with("anim"), open, 0.16);
    let mut picked = None;
    if open || t > 0.0 {
        if items.is_none() {
            load();
        }
        let ease = 1.0 - (1.0 - t).powi(3);
        let mut query: String = ctx.data(|d| d.get_temp(query_id)).unwrap_or_default();
        let modal = egui::Modal::new(id.with("modal"))
            .backdrop_color(Color32::from_black_alpha((150.0 * ease) as u8))
            .frame(
                egui::Frame::default()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(14)
                    .inner_margin(egui::Margin::same(16))
                    .shadow(egui::epaint::Shadow { offset: [0, 10], blur: 32, spread: 0, color: Color32::from_black_alpha(110) }),
            )
            .show(&ctx, |ui| {
                ui.set_opacity(ease);
                ui.add_space((1.0 - ease) * 14.0);
                ui.set_width(400.0);
                ui.label(RichText::new(title).family(semibold()).size(16.0).color(TEXT));
                ui.add_space(10.0);
                let search = ui.add(input(&mut query).hint_text("🔍  Suchen …").desired_width(f32::INFINITY));
                if !search.has_focus() && open && t < 1.0 {
                    search.request_focus();
                }
                ui.add_space(8.0);
                let q = query.to_lowercase();
                let max_h = (ctx.screen_rect().height() * 0.62 - 120.0).clamp(150.0, 440.0);
                egui::ScrollArea::vertical().max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                    ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        match &items {
                            None => {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(dim("Lade aus Discord …"));
                                });
                            }
                            Some(list) => {
                                let mut first = None;
                                for (iid, label) in list.iter().filter(|(_, l)| q.is_empty() || l.to_lowercase().contains(&q)) {
                                    first.get_or_insert(iid);
                                    let sel = iid == selected;
                                    let row = egui::Button::new(RichText::new(label).size(14.0).color(TEXT))
                                        .fill(if sel { ACCENT.gamma_multiply(0.35) } else { Color32::TRANSPARENT })
                                        .stroke(Stroke::NONE)
                                        .corner_radius(8)
                                        .min_size(vec2(0.0, 32.0));
                                    let r = ui.add(row);
                                    if sel && t < 1.0 {
                                        r.scroll_to_me(Some(egui::Align::Center));
                                    }
                                    if r.clicked() {
                                        picked = Some(iid.clone());
                                    }
                                }
                                match first {
                                    None if list.is_empty() => {
                                        ui.label(dim(empty));
                                    }
                                    None => {
                                        ui.label(dim("Kein Treffer."));
                                    }
                                    Some(f) if search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) => {
                                        picked = Some(f.clone());
                                    }
                                    _ => {}
                                }
                            }
                        }
                    });
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(dim("Enter = ersten Treffer · Esc = schließen").size(11.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Abbrechen").clicked() {
                            open = false;
                        }
                    });
                });
            });
        if modal.should_close() || picked.is_some() {
            open = false;
        }
        ctx.data_mut(|d| d.insert_temp(query_id, query));
    }
    ctx.data_mut(|d| d.insert_temp(open_id, open));
    picked
}

/// Discord: Server und Channel per Name auswählen.
fn discord_fields(ui: &mut egui::Ui, a: &mut ActionData, salt: Id, env: &FieldEnv, voice: bool) {
    if !env.dc_ready {
        if !voice {
            field_label(ui, "Server-ID");
            ui.add(input(&mut a.guild_id).hint_text("Rechtsklick auf Server → ID kopieren").desired_width(300.0));
            ui.end_row();
        }
        field_label(ui, "Channel-ID");
        ui.add(input(&mut a.channel_id).hint_text("Rechtsklick auf Channel → ID kopieren").desired_width(300.0));
        ui.end_row();
        ui.label("");
        ui.label(dim("Tipp: Mit eingerichteter Discord-App (Tab „Discord“) wählst du Server und Channel per Name."));
        ui.end_row();
        return;
    }

    // Server
    field_label(ui, "Server");
    let mut pick_guild = None;
    ui.horizontal(|ui| {
        let text = if !a.guild_name.is_empty() {
            a.guild_name.clone()
        } else if !a.guild_id.is_empty() {
            a.guild_id.clone()
        } else {
            "Server wählen …".into()
        };
        let items = env.dc.guilds.as_ref().map(|gs| gs.iter().map(|g| (g.id.clone(), g.name.clone())).collect());
        let picked = search_picker(ui, salt.with("guild"), "Server wählen", &text, items, &a.guild_id, "Keine Server gefunden.", || {
            env.request("guilds", || Job::DiscordGuilds)
        });
        if let Some(id) = picked {
            pick_guild = env.dc.guilds.iter().flatten().find(|g| g.id == id).cloned();
        }
        if let Some(e) = &env.dc.error {
            ui.label(RichText::new("⚠").color(ERR)).on_hover_text(e);
            if ui.small_button("Erneut laden").clicked() {
                let mut c = env.dc_shared.lock().unwrap();
                *c = DcCache::default();
            }
        }
    });
    ui.end_row();
    if let Some(g) = pick_guild {
        if g.id != a.guild_id {
            a.channel_id.clear();
            a.channel_name.clear();
        }
        a.guild_id = g.id;
        a.guild_name = g.name;
    }

    // Channel
    field_label(ui, if voice { "Voice-Channel" } else { "Channel" });
    let mut pick_channel = None;
    ui.add_enabled_ui(!a.guild_id.is_empty(), |ui| {
        let text = if !a.channel_name.is_empty() {
            a.channel_name.clone()
        } else if !a.channel_id.is_empty() {
            a.channel_id.clone()
        } else {
            "Channel wählen …".into()
        };
        let is_voice = |k: i64| k == 2 || k == 13;
        let channels = env.dc.channels.get(&a.guild_id);
        let items = channels.map(|cs| {
            cs.iter()
                .filter(|c| !voice || is_voice(c.kind))
                .map(|c| (c.id.clone(), format!("{}  {}", if is_voice(c.kind) { "◉" } else { "#" }, c.name)))
                .collect()
        });
        let title = if voice { "Voice-Channel wählen" } else { "Channel wählen" };
        let gid = a.guild_id.clone();
        let picked = search_picker(ui, salt.with("channel"), title, &text, items, &a.channel_id, "Keine passenden Channels.", || {
            env.request(&gid.clone(), || Job::DiscordChannels(gid.clone()))
        });
        if let Some(id) = picked {
            pick_channel = channels.and_then(|cs| cs.iter().find(|c| c.id == id)).cloned();
        }
    });
    ui.end_row();
    if let Some(c) = pick_channel {
        a.channel_id = c.id;
        a.channel_name = c.name;
    }
}

/// Felder einer Aktion (innerhalb eines 2-spaltigen Grids). Gibt true zurück,
/// wenn die Tastenaufnahme für "Tastenkombination senden" starten soll.
fn action_fields(ui: &mut egui::Ui, a: &mut ActionData, salt: Id, rec_send: bool, env: &FieldEnv) -> bool {
    let mut start_rec = false;
    egui::Grid::new(salt.with("grid")).num_columns(2).spacing([18.0, 12.0]).min_col_width(110.0).show(ui, |ui| {
        field_label(ui, "Aktion");
        egui::ComboBox::from_id_salt(salt.with("kind"))
            .width(300.0)
            .height(560.0)
            .selected_text(format!("{}   {}", action_icon(a.action), a.action.label()))
            .show_ui(ui, |ui| {
                for (gi, (group, kinds)) in ActionKind::GROUPS.iter().enumerate() {
                    if gi > 0 {
                        ui.add_space(4.0);
                    }
                    ui.label(RichText::new(*group).size(11.5).color(TEXT_DIM).family(semibold()));
                    for &k in kinds.iter() {
                        ui.selectable_value(&mut a.action, k, format!("{}   {}", action_icon(k), k.label()));
                    }
                }
            });
        ui.end_row();

        match a.action {
            ActionKind::Run => {
                field_label(ui, "Programm");
                ui.horizontal(|ui| {
                    ui.add(input(&mut a.program).hint_text("C:\\…\\programm.exe").desired_width(ui.available_width() - 160.0));
                    if ui.button("Durchsuchen …").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Programme", &["exe", "lnk", "bat", "cmd", "ps1"])
                            .add_filter("Alle Dateien", &["*"])
                            .pick_file()
                        {
                            a.program = p.display().to_string();
                        }
                    }
                });
                ui.end_row();

                field_label(ui, "Argumente");
                let id = salt.with("args");
                let mut buf: String = ui.data(|d| d.get_temp(id)).unwrap_or_default();
                if config::split_args(&buf) != a.args {
                    buf = config::join_args(&a.args);
                }
                if ui
                    .add(input(&mut buf).hint_text("optional, \"mit Leerzeichen\" in Anführungszeichen").desired_width(f32::INFINITY))
                    .changed()
                {
                    a.args = config::split_args(&buf);
                }
                ui.data_mut(|d| d.insert_temp(id, buf));
                ui.end_row();

                field_label(ui, "Arbeitsordner");
                folder_field(ui, &mut a.cwd);
                ui.end_row();

                field_label(ui, "Schon offen?");
                ui.horizontal(|ui| {
                    toggle(ui, salt.with("focus"), &mut a.focus_existing);
                    ui.label(dim(if a.focus_existing {
                        "Fenster nach vorne holen – nochmal drücken minimiert"
                    } else {
                        "immer eine neue Instanz starten"
                    }));
                });
                ui.end_row();
            }
            ActionKind::Open => {
                field_label(ui, "Ziel");
                ui.horizontal(|ui| {
                    ui.add(input(&mut a.target).hint_text("Datei, Ordner oder https://…").desired_width(ui.available_width() - 240.0));
                    if ui.button("Datei …").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_file() {
                            a.target = p.display().to_string();
                        }
                    }
                    if ui.button("Ordner …").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            a.target = p.display().to_string();
                        }
                    }
                });
                ui.end_row();
            }
            ActionKind::RunCommand => {
                field_label(ui, "Befehl");
                ui.add(
                    egui::TextEdit::multiline(&mut a.command)
                        .code_editor()
                        .desired_rows(3)
                        .margin(vec2(10.0, 8.0))
                        .hint_text("z. B. ipconfig /flushdns\noder: powershell -c \"Get-Date | Set-Clipboard\"")
                        .desired_width(f32::INFINITY),
                );
                ui.end_row();

                field_label(ui, "Unsichtbar");
                ui.horizontal(|ui| {
                    toggle(ui, salt.with("hidden"), &mut a.hidden);
                    ui.label(dim(if a.hidden { "läuft im Hintergrund, ohne Fenster" } else { "zeigt ein Konsolenfenster mit der Ausgabe" }));
                });
                ui.end_row();

                field_label(ui, "Arbeitsordner");
                folder_field(ui, &mut a.cwd);
                ui.end_row();
            }
            ActionKind::TypeText => {
                field_label(ui, "Text");
                ui.add(
                    egui::TextEdit::multiline(&mut a.text)
                        .desired_rows(4)
                        .margin(vec2(10.0, 8.0))
                        .hint_text("Wird an der Cursorposition eingetippt.\nZeilenumbrüche werden als Enter gesendet.")
                        .desired_width(f32::INFINITY),
                );
                ui.end_row();
            }
            ActionKind::SendKeys => {
                field_label(ui, "Senden");
                ui.horizontal(|ui| {
                    if rec_send {
                        recording_badge(ui, env.time);
                    } else {
                        ui.add(input(&mut a.send_keys).hint_text("z. B. ctrl+shift+m").desired_width(190.0));
                        if ui.button("⏺  Aufnehmen").clicked() {
                            start_rec = true;
                        }
                    }
                });
                ui.end_row();
            }
            ActionKind::Media => {
                field_label(ui, "Taste");
                egui::ComboBox::from_id_salt(salt.with("media")).width(220.0).selected_text(a.media.label()).show_ui(ui, |ui| {
                    for m in MediaKey::ALL {
                        ui.selectable_value(&mut a.media, m, m.label());
                    }
                });
                ui.end_row();
            }
            ActionKind::Wait => {
                field_label(ui, "Dauer");
                ui.add(egui::DragValue::new(&mut a.seconds).range(0.0..=3600.0).speed(0.1).suffix(" Sekunden").max_decimals(1));
                ui.end_row();
            }
            ActionKind::DiscordOpen => discord_fields(ui, a, salt, env, false),
            ActionKind::DiscordVoice => discord_fields(ui, a, salt, env, true),
            ActionKind::LockScreen | ActionKind::DiscordLeave | ActionKind::DiscordMute | ActionKind::DiscordDeafen => {}
        }
    });
    start_rec
}

fn folder_field(ui: &mut egui::Ui, value: &mut String) {
    ui.horizontal(|ui| {
        ui.add(input(value).hint_text("optional").desired_width(ui.available_width() - 160.0));
        if ui.button("Durchsuchen …").clicked() {
            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                *value = p.display().to_string();
            }
        }
    });
}

// ---------- Protokoll ----------

#[derive(Clone)]
struct Log {
    lines: Arc<Mutex<Vec<(String, String, bool)>>>,
    ctx: egui::Context,
}

impl Log {
    fn push(&self, text: impl Into<String>, error: bool) {
        let mut l = self.lines.lock().unwrap();
        l.push((actions::local_time(), text.into(), error));
        if l.len() > 500 {
            l.remove(0);
        }
        drop(l);
        self.ctx.request_repaint();
    }
    fn info(&self, t: impl Into<String>) {
        self.push(t, false)
    }
    fn error(&self, t: impl Into<String>) {
        self.push(t, true)
    }
}

// ---------- Hintergrund-Aufgaben ----------

enum Job {
    /// Auslöser (PC-Start, Programm, Uhrzeit) hat gefeuert
    Fire(Binding),
    /// Tastenkürzel mit dieser ID wurde gedrückt
    Hotkey(u32),
    /// aus der Oberfläche getestet
    Test(Binding),
    DiscordTest,
    DiscordGuilds,
    DiscordChannels(String),
    CheckUpdate { manual: bool },
    InstallUpdate(updater::Release),
}

#[derive(Clone, Default)]
struct DcCache {
    guilds: Option<Vec<discord::Named>>,
    channels: HashMap<String, Vec<discord::Named>>,
    /// laufende oder fehlgeschlagene Anfragen ("guilds" bzw. Server-ID)
    loading: HashSet<String>,
    error: Option<String>,
}

#[derive(Clone)]
enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(updater::Release),
    Installing,
    Done,
    Error(String),
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Shortcuts,
    Discord,
    Settings,
    Log,
}

#[derive(PartialEq, Clone, Copy)]
enum RecTarget {
    Trigger,
    /// 0 = erste Aktion, j+1 = Schritt j
    Send(usize),
}

struct DragState {
    from: usize,
    grab: Vec2,
}

pub struct HotkeyApp {
    cfg_path: PathBuf,
    config: Config,
    saved: Config,
    load_error: Option<String>,

    manager: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
    /// Status je Eintrag der gespeicherten Konfiguration (None = ausgeschaltet)
    reg_status: Vec<Option<Result<(), String>>>,
    active: Arc<Mutex<HashMap<u32, Vec<Binding>>>>,
    rules: Arc<Mutex<Vec<Binding>>>,
    discord_cfg: Arc<Mutex<DiscordConfig>>,
    dc_cache: Arc<Mutex<DcCache>>,
    update: Arc<Mutex<UpdateState>>,

    log: Log,
    jobs: Sender<Job>,
    passthrough: Receiver<u32>,
    reregister: Vec<(HotKey, Instant)>,

    tab: Tab,
    selected: Option<usize>,
    rec: Option<(usize, RecTarget)>,
    show_secret: bool,
    autostart: bool,
    confirm_close: bool,
    allow_close: bool,
    start_minimized: bool,

    row_keys: Vec<u64>,
    next_key: u64,
    drag: Option<DragState>,
    landing: Option<u64>,
}

impl HotkeyApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        setup_fonts(&ctx);
        setup_style(&ctx);
        updater::cleanup();

        let log = Log { lines: Arc::default(), ctx: ctx.clone() };
        let cfg_path = config::default_path();
        let (config, load_error) = match config::load(&cfg_path) {
            Ok(c) => (c, None),
            Err(e) => {
                log.error(format!("{e:#}"));
                (Config::default(), Some(format!("{e:#}")))
            }
        };

        let manager = match GlobalHotKeyManager::new() {
            Ok(m) => Some(m),
            Err(e) => {
                log.error(format!("Hotkey-System konnte nicht starten: {e}"));
                None
            }
        };

        let active: Arc<Mutex<HashMap<u32, Vec<Binding>>>> = Arc::default();
        let rules: Arc<Mutex<Vec<Binding>>> = Arc::default();
        let discord_cfg = Arc::new(Mutex::new(config.discord.clone()));
        let dc_cache: Arc<Mutex<DcCache>> = Arc::default();
        let update = Arc::new(Mutex::new(UpdateState::Idle));
        let (tx, rx) = mpsc::channel::<Job>();
        let (pass_tx, pass_rx) = mpsc::channel::<u32>();

        // Worker-Thread: verteilt Aufgaben, Aktionsketten laufen in eigenen Threads
        {
            let log = log.clone();
            let dc = discord_cfg.clone();
            let active = active.clone();
            let cache = dc_cache.clone();
            let update = update.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let run = |b: Binding, log: Log, dc: DiscordConfig, delay: bool| {
                    std::thread::spawn(move || {
                        if delay {
                            log.info("In 3 Sekunden wird gesendet – jetzt das Zielfenster anklicken …");
                            std::thread::sleep(Duration::from_secs(3));
                        }
                        actions::run_chain(&b, &dc, &|t, e| log.push(t, e));
                    });
                };
                for job in rx {
                    let cfg = dc.lock().unwrap().clone();
                    match job {
                        Job::Fire(b) => {
                            if actions::conditions_met(&b) {
                                run(b, log.clone(), cfg, false);
                            } else {
                                log.info(format!("↷ {}: ausgelöst, aber Bedingungen nicht erfüllt", b.title()));
                            }
                        }
                        Job::Hotkey(id) => {
                            let list = active.lock().unwrap().get(&id).cloned().unwrap_or_default();
                            let matching: Vec<Binding> = list.iter().filter(|b| actions::conditions_met(b)).cloned().collect();
                            if matching.is_empty() && !list.is_empty() {
                                // keine Bedingung passt → Tastendruck an das aktive Programm weiterreichen
                                let _ = pass_tx.send(id);
                                ctx.request_repaint();
                            }
                            for b in matching {
                                run(b, log.clone(), cfg.clone(), false);
                            }
                        }
                        Job::Test(b) => {
                            if !actions::conditions_met(&b) {
                                log.info("Hinweis: Die Bedingungen sind gerade nicht erfüllt – der Test läuft trotzdem.");
                            }
                            let delay = b.all_actions().any(|a| matches!(a.action, ActionKind::TypeText | ActionKind::SendKeys));
                            run(b, log.clone(), cfg, delay);
                        }
                        Job::DiscordTest => {
                            log.info("Discord: verbinde … (beim ersten Mal Popup in Discord bestätigen)");
                            match discord::test_connection(&cfg) {
                                Ok(user) => log.info(format!("✓ Discord verbunden als {user}")),
                                Err(e) => log.error(format!("✕ Discord: {e:#}")),
                            }
                        }
                        Job::DiscordGuilds => {
                            let res = discord::list_guilds(&cfg);
                            let mut c = cache.lock().unwrap();
                            match res {
                                Ok(g) => {
                                    c.guilds = Some(g);
                                    c.loading.remove("guilds");
                                    c.error = None;
                                }
                                Err(e) => {
                                    log.error(format!("✕ Discord-Server laden: {e:#}"));
                                    c.error = Some(format!("{e:#}"));
                                }
                            }
                            ctx.request_repaint();
                        }
                        Job::DiscordChannels(gid) => {
                            let res = discord::list_channels(&cfg, &gid);
                            let mut c = cache.lock().unwrap();
                            match res {
                                Ok(ch) => {
                                    c.channels.insert(gid.clone(), ch);
                                    c.loading.remove(&gid);
                                }
                                Err(e) => {
                                    log.error(format!("✕ Discord-Channels laden: {e:#}"));
                                    c.error = Some(format!("{e:#}"));
                                }
                            }
                            ctx.request_repaint();
                        }
                        Job::CheckUpdate { manual } => {
                            *update.lock().unwrap() = UpdateState::Checking;
                            ctx.request_repaint();
                            let st = match updater::check() {
                                Ok(Some(r)) => {
                                    log.info(format!("Update verfügbar: Version {}", r.version));
                                    UpdateState::Available(r)
                                }
                                Ok(None) => {
                                    if manual {
                                        log.info(format!("Hotkeys ist aktuell (Version {})", updater::CURRENT));
                                    }
                                    UpdateState::UpToDate
                                }
                                Err(e) => {
                                    if manual {
                                        log.error(format!("Update-Prüfung: {e:#}"));
                                    }
                                    UpdateState::Error(format!("{e:#}"))
                                }
                            };
                            *update.lock().unwrap() = st;
                            ctx.request_repaint();
                        }
                        Job::InstallUpdate(r) => {
                            *update.lock().unwrap() = UpdateState::Installing;
                            ctx.request_repaint();
                            log.info(format!("Lade Version {} …", r.version));
                            let st = match updater::install(&r) {
                                Ok(()) => UpdateState::Done,
                                Err(e) => {
                                    log.error(format!("Update fehlgeschlagen: {e:#}"));
                                    UpdateState::Error(format!("{e:#}"))
                                }
                            };
                            *update.lock().unwrap() = st;
                            ctx.request_repaint();
                        }
                    }
                }
            });
        }

        // Globale Hotkey-Ereignisse → Worker
        {
            let tx = tx.clone();
            GlobalHotKeyEvent::set_event_handler(Some(move |ev: GlobalHotKeyEvent| {
                if ev.state() == HotKeyState::Pressed {
                    let _ = tx.send(Job::Hotkey(ev.id()));
                }
            }));
        }

        // Überwachung für Programm- und Uhrzeit-Auslöser
        {
            let tx = tx.clone();
            engine::spawn(rules.clone(), move |b| {
                let _ = tx.send(Job::Fire(b));
            });
        }

        let mut app = HotkeyApp {
            cfg_path,
            saved: config.clone(),
            selected: if config.hotkeys.is_empty() { None } else { Some(0) },
            config,
            load_error,
            manager,
            registered: Vec::new(),
            reg_status: Vec::new(),
            active,
            rules,
            discord_cfg,
            dc_cache,
            update,
            log,
            jobs: tx,
            passthrough: pass_rx,
            reregister: Vec::new(),
            tab: Tab::Shortcuts,
            rec: None,
            show_secret: false,
            autostart: actions::autostart_enabled(),
            confirm_close: false,
            allow_close: false,
            start_minimized: std::env::args().any(|a| a == "--minimized"),
            row_keys: Vec::new(),
            next_key: 1,
            drag: None,
            landing: None,
        };
        app.register_saved();
        app.log.info(format!("Hotkeys {} · Konfiguration: {}", updater::CURRENT, app.cfg_path.display()));

        // Auslöser "Beim PC-Start": einmal pro Hochfahren
        if system::first_start_since_boot() {
            for b in app.saved.hotkeys.iter().filter(|b| b.enabled && b.trigger == TriggerKind::Startup) {
                if actions::validate_binding(b).is_ok() {
                    app.log.info(format!("PC-Start: {}", b.title()));
                    let _ = app.jobs.send(Job::Fire(b.clone()));
                }
            }
        }
        if app.saved.settings.auto_update_check {
            let _ = app.jobs.send(Job::CheckUpdate { manual: false });
        }
        if std::env::args().any(|a| a == "--after-update") {
            app.log.info(format!("✓ Aktualisiert auf Version {}", updater::CURRENT));
        }
        app
    }

    fn dirty(&self) -> bool {
        self.config != self.saved
    }

    fn sync_keys(&mut self) {
        let n = self.config.hotkeys.len();
        self.row_keys.truncate(n);
        while self.row_keys.len() < n {
            self.row_keys.push(self.next_key);
            self.next_key += 1;
        }
    }

    fn reset_list(&mut self) {
        self.row_keys.clear();
        self.drag = None;
    }

    fn unregister_all(&mut self) {
        if let Some(m) = &self.manager {
            let _ = m.unregister_all(&self.registered);
        }
        self.registered.clear();
        self.reregister.clear();
        self.active.lock().unwrap().clear();
    }

    /// Meldet Tastenkürzel an und übergibt die übrigen Auslöser an die Überwachung.
    fn register_saved(&mut self) {
        self.unregister_all();
        *self.discord_cfg.lock().unwrap() = self.saved.discord.clone();

        let mut status = Vec::new();
        let mut rules = Vec::new();
        let mut map: HashMap<u32, Vec<Binding>> = HashMap::new();
        let mut ok = 0;
        for b in &self.saved.hotkeys {
            if !b.enabled {
                status.push(None);
                continue;
            }
            let res: Result<(), String> = (|| {
                actions::validate_binding(b).map_err(|e| e.to_string())?;
                if b.trigger == TriggerKind::Hotkey {
                    let hk = HotKey::from_str(b.keys.trim()).map_err(|e| format!("ungültiges Tastenkürzel: {e}"))?;
                    if let Some(v) = map.get_mut(&hk.id()) {
                        // gleiches Kürzel, mehrere Einträge (z.B. mit unterschiedlichen Bedingungen)
                        v.push(b.clone());
                    } else {
                        let Some(m) = &self.manager else { return Err("Hotkey-System nicht verfügbar".into()) };
                        m.register(hk).map_err(|_| "Tastenkürzel ist von einem anderen Programm belegt".to_string())?;
                        self.registered.push(hk);
                        map.insert(hk.id(), vec![b.clone()]);
                    }
                } else {
                    rules.push(b.clone());
                }
                Ok(())
            })();
            match &res {
                Ok(()) => ok += 1,
                Err(e) => self.log.error(format!("⚠ {}: {e}", b.title())),
            }
            status.push(Some(res));
        }
        *self.active.lock().unwrap() = map;
        *self.rules.lock().unwrap() = rules;
        self.reg_status = status;
        self.log.info(format!("{ok} Eintrag/Einträge aktiv"));
    }

    fn save(&mut self) {
        match config::save(&self.cfg_path, &self.config) {
            Ok(()) => {
                self.saved = self.config.clone();
                self.load_error = None;
                self.log.info("Gespeichert");
                self.register_saved();
            }
            Err(e) => self.log.error(format!("{e:#}")),
        }
    }

    fn persist_quietly(&mut self) {
        match config::save(&self.cfg_path, &self.config) {
            Ok(()) => self.saved = self.config.clone(),
            Err(e) => self.log.error(format!("{e:#}")),
        }
    }

    fn reload(&mut self) {
        match config::load(&self.cfg_path) {
            Ok(c) => {
                self.config = c.clone();
                self.saved = c;
                self.load_error = None;
                self.selected = if self.config.hotkeys.is_empty() { None } else { Some(0) };
                self.reset_list();
                self.log.info("Konfiguration neu geladen");
                self.register_saved();
            }
            Err(e) => {
                self.load_error = Some(format!("{e:#}"));
                self.log.error(format!("{e:#}"));
            }
        }
    }

    fn move_item(&mut self, from: usize, to: usize) {
        if from == to {
            return;
        }
        let was_clean = !self.dirty();
        let item = self.config.hotkeys.remove(from);
        self.config.hotkeys.insert(to, item);
        let key = self.row_keys.remove(from);
        self.row_keys.insert(to, key);
        self.selected = self.selected.map(|s| {
            if s == from {
                to
            } else if from < s && s <= to {
                s - 1
            } else if to <= s && s < from {
                s + 1
            } else {
                s
            }
        });
        if was_clean {
            self.persist_quietly();
            self.register_saved();
        }
    }

    fn delete_item(&mut self, i: usize) {
        self.config.hotkeys.remove(i);
        if i < self.row_keys.len() {
            self.row_keys.remove(i);
        }
        self.selected = if self.config.hotkeys.is_empty() { None } else { Some(i.min(self.config.hotkeys.len() - 1)) };
    }

    /// Schalter: wirkt sofort, wenn der Eintrag ansonsten gespeichert ist.
    fn set_enabled(&mut self, i: usize, on: bool) {
        self.config.hotkeys[i].enabled = on;
        let rest_saved = self.saved.hotkeys.get(i).is_some_and(|s| {
            let mut s = s.clone();
            s.enabled = on;
            s == self.config.hotkeys[i]
        });
        if rest_saved {
            self.saved.hotkeys[i].enabled = on;
            let b = self.saved.hotkeys[i].clone();
            match config::save(&self.cfg_path, &self.saved) {
                Ok(()) => self.log.info(format!("{} {}", b.title(), if on { "eingeschaltet" } else { "ausgeschaltet" })),
                Err(e) => self.log.error(format!("{e:#}")),
            }
            self.register_saved();
        }
    }

    fn status_of(&self, b: &Binding) -> (Color32, String) {
        if !b.enabled {
            return (TEXT_DIM, "ausgeschaltet".into());
        }
        let Some(j) = self.saved.hotkeys.iter().position(|s| s == b) else {
            return (WARN, "ungespeichert – mit „Speichern“ aktivieren".into());
        };
        match self.reg_status.get(j) {
            Some(Some(Ok(()))) => (OK, "aktiv".into()),
            Some(Some(Err(e))) => (ERR, e.clone()),
            _ => (TEXT_DIM, "nicht aktiv".into()),
        }
    }

    // ---------- Weiterreichen nicht zutreffender Tastenkürzel ----------

    fn handle_passthrough(&mut self, ctx: &egui::Context) {
        while let Ok(id) = self.passthrough.try_recv() {
            if self.rec.is_some() {
                continue;
            }
            let Some(pos) = self.registered.iter().position(|h| h.id() == id) else { continue };
            let hk = self.registered[pos];
            let keys = self.active.lock().unwrap().get(&id).and_then(|v| v.first().map(|b| b.keys.clone()));
            if let (Some(m), Some(keys)) = (&self.manager, keys) {
                let _ = m.unregister(hk);
                let _ = input::passthrough(&keys);
                self.reregister.push((hk, Instant::now() + Duration::from_millis(150)));
                ctx.request_repaint_after(Duration::from_millis(160));
            }
        }
        let now = Instant::now();
        let due: Vec<HotKey> = self.reregister.iter().filter(|(_, t)| *t <= now).map(|(h, _)| *h).collect();
        self.reregister.retain(|(_, t)| *t > now);
        if let Some(m) = &self.manager {
            for hk in due {
                if m.register(hk).is_err() {
                    self.log.error("Tastenkürzel konnte nach dem Weiterreichen nicht wieder angemeldet werden");
                }
            }
        }
        if !self.reregister.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    // ---------- Tastenkombination aufnehmen ----------

    fn start_recording(&mut self, i: usize, target: RecTarget) {
        // Eigene Hotkeys kurz abmelden, damit die Kombination im Fenster ankommt
        self.unregister_all();
        self.rec = Some((i, target));
    }

    fn handle_recording(&mut self, ctx: &egui::Context) {
        let Some((idx, target)) = self.rec else { return };
        let mut result: Option<Option<String>> = None;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } = ev {
                    let key = physical_key.unwrap_or(*key);
                    if key == Key::Escape && !modifiers.any() {
                        result = Some(None);
                        break;
                    }
                    let mut parts: Vec<&str> = Vec::new();
                    if modifiers.ctrl {
                        parts.push("ctrl");
                    }
                    if modifiers.alt {
                        parts.push("alt");
                    }
                    if modifiers.shift {
                        parts.push("shift");
                    }
                    let name = key_name(key);
                    parts.push(&name);
                    result = Some(Some(parts.join("+")));
                    break;
                }
            }
        });
        let Some(r) = result else { return };
        self.rec = None;
        if let (Some(keys), Some(b)) = (r, self.config.hotkeys.get_mut(idx)) {
            match target {
                RecTarget::Trigger => {
                    if HotKey::from_str(&keys).is_ok() {
                        b.keys = keys;
                    } else {
                        self.log.error(format!("Taste \"{keys}\" wird nicht unterstützt – bitte von Hand eintragen"));
                    }
                }
                RecTarget::Send(j) => match input::parse_combo(&keys) {
                    Ok(_) => {
                        let a = if j == 0 { Some(&mut b.act) } else { b.steps.get_mut(j - 1).map(|s| &mut s.act) };
                        if let Some(a) = a {
                            a.send_keys = keys;
                        }
                    }
                    Err(e) => self.log.error(format!("Taste \"{keys}\" wird nicht unterstützt: {e}")),
                },
            }
        }
        self.register_saved();
    }

    // ---------- Dateien aus dem Explorer ----------

    fn handle_file_drop(&mut self, ctx: &egui::Context) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        let paths: Vec<PathBuf> = files.into_iter().filter_map(|f| f.path).collect();
        if paths.is_empty() {
            return;
        }
        self.tab = Tab::Shortcuts;
        for p in &paths {
            let b = binding_from_path(p);
            self.log.info(format!("Neuer Eintrag aus Datei: {}", b.title()));
            self.config.hotkeys.push(b);
        }
        let last = self.config.hotkeys.len() - 1;
        self.selected = Some(last);
        if paths.len() == 1 {
            self.start_recording(last, RecTarget::Trigger);
        }
    }

    fn file_drop_overlay(&self, ctx: &egui::Context) {
        if ctx.input(|i| i.raw.hovered_files.is_empty()) {
            return;
        }
        let screen = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::new("file_drop")));
        painter.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(10, 12, 16, 215));
        let inner = screen.shrink(28.0);
        painter.rect_filled(inner, 18.0, ACCENT.gamma_multiply(0.06));
        painter.rect_stroke(inner, 18.0, Stroke::new(2.0_f32, ACCENT.gamma_multiply(0.8)), egui::StrokeKind::Inside);
        painter.text(inner.center() - vec2(0.0, 18.0), egui::Align2::CENTER_CENTER, "↓", FontId::proportional(40.0), ACCENT);
        painter.text(
            inner.center() + vec2(0.0, 26.0),
            egui::Align2::CENTER_CENTER,
            "Loslassen, um einen Eintrag anzulegen",
            FontId::new(20.0, semibold()),
            TEXT,
        );
    }

    // ---------- Kopfzeile ----------

    fn top_bar(&mut self, ctx: &egui::Context) {
        let update = self.update.lock().unwrap().clone();
        egui::TopBottomPanel::top("top")
            .frame(egui::Frame::default().fill(BG).inner_margin(egui::Margin::symmetric(18, 12)))
            .show_separator_line(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 9.0, ACCENT);
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "⌘", FontId::proportional(17.0), Color32::WHITE);
                    ui.label(RichText::new("Hotkeys").family(semibold()).size(18.0).color(TEXT));
                    ui.add_space(18.0);

                    let errors = self.log.lines.lock().unwrap().iter().filter(|l| l.2).count();
                    let log_label = if errors > 0 { format!("Protokoll · {errors}") } else { "Protokoll".into() };
                    egui::Frame::default().fill(INPUT).corner_radius(10).inner_margin(egui::Margin::same(3)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        ui.horizontal(|ui| {
                            // Markierung wird hinter die Buttons gemalt, sobald ihre Position bekannt ist
                            let ctx = ui.ctx().clone();
                            let ctx = &ctx;
                            let pill = ui.painter().add(egui::Shape::Noop);
                            let mut sel_rect = None;
                            for (i, (tab, label)) in [
                                (Tab::Shortcuts, "Automationen".to_string()),
                                (Tab::Discord, "Discord".into()),
                                (Tab::Settings, "Einstellungen".into()),
                                (Tab::Log, log_label),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let sel = self.tab == tab;
                                let k = ctx.animate_bool_with_time(Id::new(("tab_text", i)), sel, 0.2);
                                let color = lerp_color(TEXT_DIM, TEXT, k);
                                let btn = egui::Button::new(RichText::new(label).color(color))
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(8);
                                let hover_bg = ui.painter().add(egui::Shape::Noop);
                                let r = ui.add(btn);
                                let h = ctx.animate_bool_with_time(Id::new(("tab_hover", i)), r.hovered() && !sel, 0.12);
                                if h > 0.0 {
                                    ui.painter().set(hover_bg, egui::Shape::rect_filled(r.rect, 8.0, SURFACE_HI.gamma_multiply(0.45 * h)));
                                }
                                if sel {
                                    sel_rect = Some(r.rect);
                                }
                                if r.clicked() {
                                    self.tab = tab;
                                }
                            }
                            if let Some(t) = sel_rect {
                                // Gleitet mit Ausklang (ease-out) zum gewählten Tab; die vorauslaufende
                                // Kante ist etwas schneller, dadurch wirkt es leicht elastisch.
                                let moving_left = ctx.data(|d| d.get_temp::<f32>(Id::new("tab_pill_l"))).is_some_and(|l| l > t.left());
                                let (sl, sr) = if moving_left { (24.0, 14.0) } else { (14.0, 24.0) };
                                let l = smooth_to(ctx, Id::new("tab_pill_l"), t.left(), sl);
                                let r = smooth_to(ctx, Id::new("tab_pill_r"), t.right(), sr);
                                let rect = Rect::from_x_y_ranges(l..=r.max(l + 8.0), t.y_range());
                                ui.painter().set(pill, egui::Shape::rect_filled(rect, 8.0, SURFACE_HI));
                            }
                        });
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.dirty() {
                            if ui.add(primary("Speichern")).on_hover_text("Strg+S").clicked() {
                                self.save();
                            }
                            if ui.button("Verwerfen").clicked() {
                                self.config = self.saved.clone();
                                self.reset_list();
                            }
                            ui.label(RichText::new("● Ungespeichert").color(WARN));
                        } else {
                            ui.label(dim("✓ Alles gespeichert"));
                        }
                        if let UpdateState::Available(r) = &update {
                            ui.add_space(8.0);
                            let b = egui::Button::new(RichText::new(format!("⬆ Update {}", r.version)).color(ACCENT))
                                .fill(ACCENT.gamma_multiply(0.12))
                                .stroke(Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.6)));
                            if ui.add(b).clicked() {
                                self.tab = Tab::Settings;
                            }
                        }
                    });
                });
            });

        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::S)) && self.dirty() {
            self.save();
        }
    }

    fn error_banner(&mut self, ctx: &egui::Context) {
        let Some(err) = self.load_error.clone() else { return };
        egui::TopBottomPanel::top("err")
            .frame(egui::Frame::default().fill(ERR.gamma_multiply(0.12)).inner_margin(egui::Margin::symmetric(18, 10)))
            .show(ctx, |ui| {
                ui.label(RichText::new("Die Konfigurationsdatei konnte nicht gelesen werden").color(ERR).family(semibold()));
                ui.label(dim(err));
                ui.horizontal(|ui| {
                    if ui.button("In Editor öffnen").clicked() {
                        let _ = actions::shell_open("notepad.exe", &format!("\"{}\"", self.cfg_path.display()), "");
                    }
                    if ui.button("Neu laden").clicked() {
                        self.reload();
                    }
                    ui.label(dim("Speichern überschreibt die Datei mit den Einstellungen aus der App."));
                });
            });
    }

    // ---------- Automationen-Tab ----------

    fn shortcuts_tab(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("list")
            .resizable(true)
            .default_width(340.0)
            .min_width(270.0)
            .frame(egui::Frame::default().fill(BG).inner_margin(egui::Margin { left: 14, right: 10, top: 16, bottom: 8 }))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Automationen").family(semibold()).size(16.0));
                    ui.label(dim(self.config.hotkeys.len().to_string()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(primary("+ Neu")).clicked() {
                            self.config.hotkeys.push(Binding::default());
                            self.selected = Some(self.config.hotkeys.len() - 1);
                        }
                    });
                });
                ui.label(dim("Ziehen zum Sortieren · Dateien hier ablegen").size(12.0));
                ui.add_space(6.0);
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.list(ui));
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BG).inner_margin(egui::Margin::symmetric(24, 18)))
            .show(ctx, |ui| match self.selected {
                Some(i) if i < self.config.hotkeys.len() => {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.editor(ui, i));
                }
                _ => {
                    ui.centered_and_justified(|ui| ui.label(dim("Links einen Eintrag auswählen oder neu anlegen.")));
                }
            });
    }

    // ---------- animierte Liste ----------

    fn list(&mut self, ui: &mut egui::Ui) {
        self.sync_keys();
        let n = self.config.hotkeys.len();
        if n == 0 {
            self.drag = None;
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("⌘").size(34.0).color(TEXT_DIM));
                ui.label(dim("Noch keine Einträge.\nLege einen an oder zieh ein Programm\naus dem Explorer hierher."));
            });
            return;
        }
        if self.drag.as_ref().is_some_and(|d| d.from >= n) {
            self.drag = None;
        }

        let ctx = ui.ctx().clone();
        let pitch = ROW_H + ROW_GAP;
        let w = ui.available_width() - 4.0;
        let (area, _) = ui.allocate_exact_size(vec2(w, n as f32 * pitch), egui::Sense::hover());
        let pointer = ctx.pointer_latest_pos();

        let mut lifted_rect = None;
        let to = match (&self.drag, pointer) {
            (Some(d), Some(p)) => {
                let top = p.y - d.grab.y;
                lifted_rect = Some(Rect::from_min_size(pos2(p.x - d.grab.x, top), vec2(w, ROW_H)));
                Some((((top - area.top()) / pitch).round().max(0.0) as usize).min(n - 1))
            }
            _ => None,
        };
        let from = self.drag.as_ref().map(|d| d.from);

        if let Some(t) = to {
            let y = ctx.animate_value_with_time(Id::new("placeholder_y"), area.top() + t as f32 * pitch, SLIDE_TIME);
            let r = Rect::from_min_size(pos2(area.left(), y), vec2(w, ROW_H));
            ui.painter().rect_filled(r, 12.0, ACCENT.gamma_multiply(0.07));
            ui.painter().rect_stroke(r, 12.0, Stroke::new(1.5_f32, ACCENT.gamma_multiply(0.45)), egui::StrokeKind::Inside);
        }

        let (mut clicked, mut run, mut toggled, mut start) = (None, None, None, None);
        let mut drop_now = false;

        for i in 0..n {
            let key = self.row_keys[i];
            let lifted = from == Some(i);
            let slot = match (from, to) {
                (Some(f), Some(t)) if !lifted => {
                    let mut s = if i > f { i - 1 } else { i };
                    if s >= t {
                        s += 1;
                    }
                    s
                }
                _ => i,
            };
            let target = if lifted { lifted_rect.map(|r| r.top()).unwrap_or(area.top()) } else { area.top() + slot as f32 * pitch };
            let y = ctx.animate_value_with_time(Id::new(("row_y", key)), target, if lifted { 0.0 } else { SLIDE_TIME });
            let x_target = if lifted { lifted_rect.map(|r| r.left()).unwrap_or(area.left()) } else { area.left() };
            let x = ctx.animate_value_with_time(Id::new(("row_x", key)), x_target, if lifted { 0.0 } else { SLIDE_TIME });
            let rect = Rect::from_min_size(pos2(x, y), vec2(w, ROW_H));

            let resp = ui.interact(rect, Id::new(("hk_row", key)), egui::Sense::click_and_drag());
            if resp.drag_started() {
                if let Some(p) = resp.interact_pointer_pos() {
                    start = Some(DragState { from: i, grab: p - rect.min });
                }
            }
            if lifted && (resp.drag_stopped() || !ctx.input(|i| i.pointer.primary_down())) {
                drop_now = true;
            }
            if resp.clicked() {
                clicked = Some(i);
            }
            if resp.double_clicked() {
                run = Some(i);
            }

            if lifted {
                continue;
            }
            if self.landing == Some(key) {
                if (y - target).abs() < 0.5 && (x - x_target).abs() < 0.5 {
                    self.landing = None;
                } else {
                    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("landing_card")));
                    let lift = ((y - target).abs() + (x - x_target).abs()).min(40.0) / 40.0;
                    painter.add(
                        egui::Shadow { offset: [0, (14.0 * lift) as i8], blur: (32.0 * lift) as u8, spread: 0, color: Color32::from_black_alpha(150) }
                            .as_shape(rect, 12),
                    );
                    self.paint_card(ui, &painter, i, rect, false, true);
                    let sw = Rect::from_center_size(pos2(rect.right() - 32.0, rect.center().y), TOGGLE_SIZE);
                    paint_switch(&painter, sw, if self.config.hotkeys[i].enabled { 1.0 } else { 0.0 }, false, false);
                    continue;
                }
            }
            let hovered = from.is_none() && resp.hovered();
            self.paint_card(ui, ui.painter(), i, rect, hovered, false);

            let sw = Rect::from_center_size(pos2(rect.right() - 32.0, rect.center().y), TOGGLE_SIZE);
            let mut on = self.config.hotkeys[i].enabled;
            if from.is_none() {
                if toggle_at(ui, sw, Id::new(("hk_toggle", key)), &mut on).changed() {
                    toggled = Some((i, on));
                }
                let handle = Rect::from_min_size(rect.min, vec2(24.0, rect.height()));
                if resp.hover_pos().is_some_and(|p| handle.contains(p)) {
                    ctx.set_cursor_icon(egui::CursorIcon::Grab);
                }
                let (_, tip) = self.status_of(&self.config.hotkeys[i]);
                resp.on_hover_text_at_pointer(format!("{tip}\nDoppelklick: jetzt ausführen"));
            } else {
                let t = ctx.animate_bool_responsive(Id::new(("hk_toggle", key)), on);
                paint_switch(ui.painter(), sw, t, false, false);
            }
        }

        if let (Some(f), Some(r)) = (from, lifted_rect) {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("lifted_card")));
            let r = r.expand(2.0);
            painter.add(egui::Shadow { offset: [0, 14], blur: 32, spread: 0, color: Color32::from_black_alpha(150) }.as_shape(r, 12));
            self.paint_card(ui, &painter, f, r, false, true);
            let sw = Rect::from_center_size(pos2(r.right() - 32.0, r.center().y), TOGGLE_SIZE);
            paint_switch(&painter, sw, if self.config.hotkeys[f].enabled { 1.0 } else { 0.0 }, false, false);

            if let Some(p) = pointer {
                let clip = ui.clip_rect();
                if p.y < clip.top() + 30.0 {
                    ui.scroll_with_delta(vec2(0.0, 8.0));
                } else if p.y > clip.bottom() - 30.0 {
                    ui.scroll_with_delta(vec2(0.0, -8.0));
                }
            }
            ctx.request_repaint();
        }

        if let Some(s) = start {
            self.selected = Some(s.from);
            self.drag = Some(s);
        }
        if drop_now {
            if let Some(d) = self.drag.take() {
                self.landing = self.row_keys.get(d.from).copied();
                if let Some(t) = to {
                    self.move_item(d.from, t);
                }
            }
        }
        if let Some(i) = clicked {
            self.selected = Some(i);
        }
        if let Some(i) = run {
            let _ = self.jobs.send(Job::Test(self.config.hotkeys[i].clone()));
        }
        if let Some((i, on)) = toggled {
            self.set_enabled(i, on);
        }
    }

    fn paint_card(&self, ui: &egui::Ui, p: &egui::Painter, i: usize, rect: Rect, hovered: bool, lifted: bool) {
        let b = &self.config.hotkeys[i];
        let selected = self.selected == Some(i);

        let fill = if lifted {
            Color32::from_rgb(0x2a, 0x2f, 0x3b)
        } else if selected {
            SURFACE_HI
        } else if hovered {
            Color32::from_rgb(0x20, 0x24, 0x2c)
        } else {
            SURFACE
        };
        p.rect_filled(rect, 12.0, fill);
        let stroke = if lifted {
            Stroke::new(1.5_f32, ACCENT)
        } else if selected {
            Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.8))
        } else {
            Stroke::new(1.0_f32, BORDER)
        };
        p.rect_stroke(rect, 12.0, stroke, egui::StrokeKind::Inside);

        let dot = if hovered || lifted { TEXT_DIM } else { TEXT_DIM.gamma_multiply(0.5) };
        for dx in [0.0, 5.0] {
            for dy in [-5.0, 0.0, 5.0] {
                p.circle_filled(pos2(rect.left() + 11.0 + dx, rect.center().y + dy), 1.4, dot);
            }
        }

        let icon = Rect::from_min_size(pos2(rect.left() + 26.0, rect.center().y - 17.0), vec2(34.0, 34.0));
        paint_icon(p, icon, b.act.action, 15.0);

        let left = icon.right() + 12.0;
        let max_w = (rect.right() - 64.0 - left).max(30.0);
        let (status, _) = self.status_of(b);
        let title_color = if b.enabled { TEXT } else { TEXT_DIM };
        let extra = if b.steps.is_empty() { String::new() } else { format!("+{}", b.steps.len()) };
        let extra_w = if extra.is_empty() { 0.0 } else { 26.0 };
        let title = one_line(ui, b.title(), FontId::new(14.5, semibold()), title_color, max_w - 14.0 - extra_w);
        let tw = title.size().x;
        p.galley(pos2(left, rect.top() + 9.0), title, title_color);
        p.circle_filled(pos2(left + tw + 9.0, rect.top() + 19.0), 3.5, status);
        if !extra.is_empty() {
            p.text(pos2(left + tw + 18.0, rect.top() + 19.0), egui::Align2::LEFT_CENTER, extra, FontId::proportional(11.5), TEXT_DIM);
        }

        // Auslöser
        if b.trigger == TriggerKind::Hotkey && !b.keys.trim().is_empty() {
            paint_keycaps(ui, p, &b.keys, pos2(left, rect.top() + 30.0), max_w);
        } else {
            let text = format!("{}  {}", trigger_icon(b.trigger), actions::describe_trigger(b));
            let g = one_line(ui, &text, FontId::proportional(12.0), TEXT_DIM, max_w);
            p.galley(pos2(left, rect.top() + 32.0), g, TEXT_DIM);
        }
    }

    // ---------- Editor ----------

    fn editor(&mut self, ui: &mut egui::Ui, i: usize) {
        self.sync_keys();
        let key = self.row_keys[i];
        let rec = self.rec.filter(|(ri, _)| *ri == i).map(|(_, t)| t);
        let time = ui.input(|i| i.time);
        let dc_ready = !self.saved.discord.client_id.trim().is_empty() && !self.saved.discord.client_secret.trim().is_empty();
        let cache = self.dc_cache.lock().unwrap().clone();
        let autostart = self.autostart;
        let env = FieldEnv { jobs: &self.jobs, dc_shared: &self.dc_cache, dc: &cache, dc_ready, time };

        let mut start_rec: Option<RecTarget> = None;
        let mut delete = false;
        let mut test = false;
        let mut toggled: Option<bool> = None;
        let mut remove_cond: Option<usize> = None;
        let mut remove_step: Option<usize> = None;
        let mut move_step: Option<(usize, usize)> = None;
        let mut goto_settings = false;

        let b = &mut self.config.hotkeys[i];

        // Kopf
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), egui::Sense::hover());
            paint_icon(ui.painter(), r, b.act.action, 22.0);
            ui.vertical(|ui| {
                ui.add_space(2.0);
                ui.set_max_width(ui.available_width() - 110.0);
                ui.add(egui::Label::new(RichText::new(b.title()).family(semibold()).size(21.0).color(TEXT)).truncate());
                let n = 1 + b.steps.len();
                let summary = format!(
                    "{} {}  →  {}",
                    trigger_icon(b.trigger),
                    actions::describe_trigger(b),
                    if n == 1 { actions::describe(&b.act) } else { format!("{n} Aktionen") }
                );
                ui.add(egui::Label::new(dim(summary)).truncate());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut on = b.enabled;
                if toggle(ui, Id::new(("editor_toggle", key)), &mut on).changed() {
                    toggled = Some(on);
                }
                ui.label(dim(if on { "Aktiv" } else { "Aus" }));
            });
        });

        // WENN
        section(ui, "Wenn", "– was löst den Eintrag aus?");
        card(ui, |ui| {
            egui::Grid::new(("trigger", key)).num_columns(2).spacing([18.0, 12.0]).min_col_width(110.0).show(ui, |ui| {
                field_label(ui, "Name");
                ui.add(input(&mut b.name).desired_width(f32::INFINITY));
                ui.end_row();

                field_label(ui, "Auslöser");
                egui::ComboBox::from_id_salt(("trigger_kind", key))
                    .width(300.0)
                    .selected_text(format!("{}   {}", trigger_icon(b.trigger), b.trigger.label()))
                    .show_ui(ui, |ui| {
                        for k in TriggerKind::ALL {
                            ui.selectable_value(&mut b.trigger, k, format!("{}   {}", trigger_icon(k), k.label()));
                        }
                    });
                ui.end_row();

                match b.trigger {
                    TriggerKind::Hotkey => {
                        field_label(ui, "Tastenkürzel");
                        ui.horizontal(|ui| {
                            if rec == Some(RecTarget::Trigger) {
                                recording_badge(ui, time);
                            } else {
                                ui.add(input(&mut b.keys).hint_text("z. B. ctrl+alt+n").desired_width(190.0));
                                if ui.button("⏺  Aufnehmen").on_hover_text("Tastenkombination drücken statt tippen").clicked() {
                                    start_rec = Some(RecTarget::Trigger);
                                }
                                if !b.keys.trim().is_empty() {
                                    if let Err(e) = HotKey::from_str(b.keys.trim()) {
                                        ui.label(RichText::new(format!("ungültig: {e}")).color(ERR));
                                    }
                                }
                            }
                        });
                        ui.end_row();
                    }
                    TriggerKind::Startup => {
                        ui.label("");
                        ui.vertical(|ui| {
                            ui.label(dim("Läuft einmal, wenn Hotkeys nach dem Hochfahren des PCs startet."));
                            if !autostart {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("⚠ „Mit Windows starten“ ist aus.").color(WARN));
                                    if ui.link("Einschalten …").clicked() {
                                        goto_settings = true;
                                    }
                                });
                            }
                        });
                        ui.end_row();
                    }
                    TriggerKind::ProcessStart | TriggerKind::ProcessExit => {
                        field_label(ui, "Programm");
                        program_picker(ui, &mut b.trigger_program, Id::new(("trig_prog", key)));
                        ui.end_row();
                    }
                    TriggerKind::Time => {
                        field_label(ui, "Uhrzeit");
                        ui.horizontal(|ui| {
                            ui.add(input(&mut b.time).hint_text("08:00").desired_width(80.0));
                            if !b.time.trim().is_empty() && config::parse_hhmm(&b.time).is_none() {
                                ui.label(RichText::new("Format HH:MM").color(ERR));
                            }
                        });
                        ui.end_row();
                        field_label(ui, "Tage");
                        ui.horizontal(|ui| {
                            day_chips(ui, &mut b.days);
                            ui.label(dim(if b.days.is_empty() { "täglich" } else { "" }));
                        });
                        ui.end_row();
                    }
                }
            });
        });

        // NUR WENN
        section(ui, "Nur wenn", "– optional, alle müssen zutreffen");
        card(ui, |ui| {
            if b.conditions.is_empty() {
                ui.label(dim("Keine Bedingungen – wird immer ausgeführt."));
            }
            for (ci, c) in b.conditions.iter_mut().enumerate() {
                if condition_row(ui, c, Id::new(("cond", key, ci)), true) {
                    remove_cond = Some(ci);
                }
            }
            ui.add_space(4.0);
            if ui.button("+ Bedingung").clicked() {
                b.conditions.push(Condition::default());
            }
        });

        // DANN
        section(ui, "Dann", "– Aktionen werden nacheinander ausgeführt");
        card(ui, |ui| {
            step_badge(ui, 1, "Aktion");
            if action_fields(ui, &mut b.act, Id::new(("act", key, 0usize)), rec == Some(RecTarget::Send(0)), &env) {
                start_rec = Some(RecTarget::Send(0));
            }
            let n_steps = b.steps.len();
            for (j, s) in b.steps.iter_mut().enumerate() {
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    step_badge(ui, j + 2, "Dann");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(dim("✕")).fill(Color32::TRANSPARENT)).on_hover_text("Aktion entfernen").clicked() {
                            remove_step = Some(j);
                        }
                        if j + 1 < n_steps && ui.add(egui::Button::new(dim("↓")).fill(Color32::TRANSPARENT)).on_hover_text("nach unten").clicked() {
                            move_step = Some((j, j + 1));
                        }
                        if j > 0 && ui.add(egui::Button::new(dim("↑")).fill(Color32::TRANSPARENT)).on_hover_text("nach oben").clicked() {
                            move_step = Some((j, j - 1));
                        }
                    });
                });
                let mut has_cond = s.only_if.is_some();
                ui.horizontal(|ui| {
                    if toggle(ui, Id::new(("only_if", key, j)), &mut has_cond).changed() {
                        s.only_if = if has_cond { Some(Condition::default()) } else { None };
                    }
                    ui.label(dim(if has_cond { "Nur wenn …" } else { "Immer ausführen" }));
                });
                if let Some(c) = &mut s.only_if {
                    ui.indent(("only_if_ind", key, j), |ui| {
                        condition_row(ui, c, Id::new(("step_cond", key, j)), false);
                    });
                }
                if action_fields(ui, &mut s.act, Id::new(("act", key, j + 1)), rec == Some(RecTarget::Send(j + 1)), &env) {
                    start_rec = Some(RecTarget::Send(j + 1));
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("+ Weitere Aktion").clicked() {
                    b.steps.push(Step::default());
                }
                if ui.button("+ Warten").on_hover_text("Pause zwischen zwei Aktionen").clicked() {
                    b.steps.push(Step { act: ActionData { action: ActionKind::Wait, seconds: 2.0, ..Default::default() }, only_if: None });
                }
            });
        });

        // Hinweise
        ui.add_space(10.0);
        if b.all_actions().any(|a| a.action.needs_discord_rpc()) && !dc_ready {
            ui.label(dim("Discord-Voice/Stumm-Aktionen benötigen einmalig Client-ID und Secret im Tab „Discord“."));
        }
        if b.all_actions().any(|a| matches!(a.action, ActionKind::TypeText | ActionKind::SendKeys)) {
            ui.label(dim("Eingaben gehen an das gerade aktive Fenster. „Jetzt testen“ wartet 3 Sekunden – so lange Zielfenster anklicken."));
        }
        if b.trigger == TriggerKind::Hotkey && !b.conditions.is_empty() {
            ui.label(dim("Treffen die Bedingungen nicht zu, wird der Tastendruck normal an das aktive Programm weitergegeben."));
        }
        if let Err(e) = actions::validate_binding(b) {
            ui.label(RichText::new(format!("⚠  {e}")).color(WARN));
        }

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if ui.button("▶  Jetzt testen").on_hover_text("Führt die Aktionen sofort aus").clicked() {
                test = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(danger("Löschen")).clicked() {
                    delete = true;
                }
            });
        });
        ui.add_space(10.0);

        if let Some(ci) = remove_cond {
            b.conditions.remove(ci);
        }
        if let Some(j) = remove_step {
            b.steps.remove(j);
        }
        if let Some((a, c)) = move_step {
            b.steps.swap(a, c);
        }
        if let Some(t) = start_rec {
            self.start_recording(i, t);
        }
        if test {
            let _ = self.jobs.send(Job::Test(self.config.hotkeys[i].clone()));
        }
        if let Some(on) = toggled {
            self.set_enabled(i, on);
        }
        if delete {
            self.delete_item(i);
        }
        if goto_settings {
            self.tab = Tab::Settings;
        }
    }

    // ---------- Discord-Tab ----------

    fn discord_tab(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BG).inner_margin(egui::Margin::symmetric(24, 18)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    ui.set_max_width(720.0);
                    ui.heading("Discord");
                    ui.label(dim("„Channel anzeigen“ funktioniert mit IDs auch ohne Einrichtung. Für Voice joinen/verlassen, Stumm/Ton aus und die Auswahl von Server und Channel per Name braucht es einmalig eine eigene, kostenlose Discord-App."));
                    ui.add_space(14.0);

                    card(ui, |ui| {
                        ui.label(RichText::new("Einrichtung").family(semibold()).size(15.0));
                        ui.add_space(6.0);
                        let steps = [
                            "Developer Portal öffnen und „New Application“ anlegen.",
                            "Links „OAuth2“: Client-ID kopieren und bei Client-Secret „Reset Secret“ → Wert kopieren.",
                            "Darunter bei „Redirects“ → „Add Redirect“: http://localhost eintragen und speichern. (Nicht ins Feld „Interactions Endpoint URL“ und nicht den „URL-Generator“ verwenden – beides wird nicht gebraucht.)",
                            "Unten eintragen, speichern, „Verbindung testen“ und in Discord „Autorisieren“ klicken.",
                        ];
                        for (n, s) in steps.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
                                ui.painter().circle_filled(r.center(), 11.0, ACCENT.gamma_multiply(0.18));
                                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, (n + 1).to_string(), FontId::new(12.0, semibold()), ACCENT);
                                ui.add(egui::Label::new(*s).wrap());
                            });
                        }
                        ui.add_space(6.0);
                        if ui.link("discord.com/developers/applications öffnen ↗").clicked() {
                            let _ = actions::shell_open("https://discord.com/developers/applications", "", "");
                        }
                    });
                    ui.add_space(12.0);

                    card(ui, |ui| {
                        let d = &mut self.config.discord;
                        egui::Grid::new("discord").num_columns(2).spacing([18.0, 12.0]).min_col_width(110.0).show(ui, |ui| {
                            field_label(ui, "Client-ID");
                            ui.add(input(&mut d.client_id).desired_width(340.0));
                            ui.end_row();
                            field_label(ui, "Client-Secret");
                            ui.horizontal(|ui| {
                                ui.add(input(&mut d.client_secret).password(!self.show_secret).desired_width(340.0));
                                if ui.button(if self.show_secret { "Verbergen" } else { "Anzeigen" }).clicked() {
                                    self.show_secret = !self.show_secret;
                                }
                            });
                            ui.end_row();
                            field_label(ui, "Redirect-URI");
                            ui.add(input(&mut d.redirect_uri).desired_width(340.0));
                            ui.end_row();
                        });
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            let dirty = self.config.discord != self.saved.discord;
                            if ui.add_enabled(!dirty, primary("Verbindung testen")).on_disabled_hover_text("Erst speichern").clicked() {
                                let _ = self.jobs.send(Job::DiscordTest);
                                self.tab = Tab::Log;
                            }
                            if ui.button("Anmeldung zurücksetzen").on_hover_text("Löscht das gespeicherte Discord-Token").clicked() {
                                let _ = std::fs::remove_file(config::exe_dir().join("discord_token.json"));
                                *self.dc_cache.lock().unwrap() = DcCache::default();
                                self.log.info("Discord-Token gelöscht – beim nächsten Mal wird neu autorisiert");
                            }
                        });
                    });
                    ui.add_space(10.0);
                    ui.label(dim("Discord erlaubt diese Schnittstelle nur dem Besitzer der App und eingetragenen „App Testers“."));
                });
            });
    }

    // ---------- Einstellungen ----------

    fn settings_tab(&mut self, ctx: &egui::Context) {
        let state = self.update.lock().unwrap().clone();
        let dirty = self.dirty();
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BG).inner_margin(egui::Margin::symmetric(24, 18)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    ui.set_max_width(720.0);
                    ui.heading("Einstellungen");
                    ui.add_space(14.0);

                    card(ui, |ui| {
                        ui.label(RichText::new("Allgemein").family(semibold()).size(15.0));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let mut auto = self.autostart;
                            if toggle(ui, Id::new("autostart"), &mut auto).changed() {
                                match actions::set_autostart(auto) {
                                    Ok(()) => self.autostart = auto,
                                    Err(e) => self.log.error(format!("{e:#}")),
                                }
                            }
                            ui.label("Mit Windows starten");
                            ui.label(dim("– startet minimiert; nötig für Auslöser „Beim PC-Start“"));
                        });
                    });
                    ui.add_space(12.0);

                    card(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Updates").family(semibold()).size(15.0));
                            ui.label(dim(format!("installiert: Version {}", updater::CURRENT)));
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            toggle(ui, Id::new("auto_update"), &mut self.config.settings.auto_update_check);
                            ui.label("Beim Start automatisch nach Updates suchen");
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let busy = matches!(state, UpdateState::Checking | UpdateState::Installing);
                            if ui.add_enabled(!busy, egui::Button::new("Jetzt nach Updates suchen")).clicked() {
                                let _ = self.jobs.send(Job::CheckUpdate { manual: true });
                            }
                            match &state {
                                UpdateState::Idle => {}
                                UpdateState::Checking => {
                                    ui.spinner();
                                    ui.label(dim("Suche …"));
                                }
                                UpdateState::UpToDate => {
                                    ui.label(RichText::new("✓ Du hast die neueste Version.").color(OK));
                                }
                                UpdateState::Available(_) => {}
                                UpdateState::Installing => {
                                    ui.spinner();
                                    ui.label(dim("Lade und installiere …"));
                                }
                                UpdateState::Done => {
                                    ui.label(dim("Starte neu …"));
                                }
                                UpdateState::Error(e) => {
                                    ui.add(egui::Label::new(RichText::new(format!("⚠ {e}")).color(WARN)).wrap());
                                }
                            }
                        });

                        if let UpdateState::Available(r) = &state {
                            ui.add_space(10.0);
                            egui::Frame::default()
                                .fill(ACCENT.gamma_multiply(0.08))
                                .stroke(Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.5)))
                                .corner_radius(10)
                                .inner_margin(egui::Margin::same(14))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(RichText::new(format!("Version {} ist verfügbar", r.version)).family(semibold()).size(15.0).color(TEXT));
                                    if !r.notes.is_empty() {
                                        ui.add_space(4.0);
                                        egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                                            ui.label(dim(r.notes.clone()));
                                        });
                                    }
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add_enabled(!dirty, primary("Jetzt installieren & neu starten"))
                                            .on_disabled_hover_text("Erst Änderungen speichern oder verwerfen")
                                            .clicked()
                                        {
                                            let _ = self.jobs.send(Job::InstallUpdate(r.clone()));
                                        }
                                        if ui.link("Auf GitHub ansehen ↗").clicked() {
                                            let _ = actions::shell_open(&r.page, "", "");
                                        }
                                    });
                                });
                        }
                        ui.add_space(8.0);
                        ui.label(dim(format!(
                            "Quelle: github.com/{} · Downloads werden vor der Installation per SHA-256 geprüft.",
                            updater::REPO
                        )));
                    });
                });
            });
    }

    // ---------- Protokoll ----------

    fn log_tab(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BG).inner_margin(egui::Margin::symmetric(24, 18)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Protokoll");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Leeren").clicked() {
                            self.log.lines.lock().unwrap().clear();
                        }
                        if ui.button("Konfigurationsordner öffnen").clicked() {
                            let dir = self.cfg_path.parent().map(|p| p.display().to_string()).unwrap_or_default();
                            let _ = actions::shell_open(&dir, "", "");
                        }
                    });
                });
                ui.add_space(10.0);
                card(ui, |ui| {
                    egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink(false).show(ui, |ui| {
                        let lines = self.log.lines.lock().unwrap();
                        if lines.is_empty() {
                            ui.label(dim("Noch keine Einträge."));
                        }
                        for (t, line, err) in lines.iter() {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(t).monospace().color(TEXT_DIM));
                                ui.label(RichText::new(line).color(if *err { ERR } else { TEXT }));
                            });
                        }
                    });
                });
            });
    }

    fn close_dialog(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty() && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_close = true;
        }
        if !self.confirm_close {
            return;
        }
        ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, Id::new("modal_dim")))
            .rect_filled(ctx.screen_rect(), 0.0, Color32::from_black_alpha(140));
        egui::Window::new("Ungespeicherte Änderungen")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::same(22)))
            .show(ctx, |ui| {
                ui.label(RichText::new("Ungespeicherte Änderungen").family(semibold()).size(17.0));
                ui.add_space(4.0);
                ui.label(dim("Vor dem Beenden speichern? Nach dem Beenden sind keine Automationen mehr aktiv."));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let mut close = false;
                    if ui.add(primary("Speichern & beenden")).clicked() {
                        self.save();
                        close = true;
                    }
                    if ui.button("Verwerfen").clicked() {
                        close = true;
                    }
                    if ui.button("Abbrechen").clicked() {
                        self.confirm_close = false;
                    }
                    if close {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });
    }
}

fn step_badge(ui: &mut egui::Ui, n: usize, label: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), egui::Sense::hover());
        ui.painter().circle_filled(r.center(), 11.0, ACCENT.gamma_multiply(0.18));
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, n.to_string(), FontId::new(12.0, semibold()), ACCENT);
        ui.label(RichText::new(label).family(semibold()).color(TEXT_DIM));
    });
}

impl eframe::App for HotkeyApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::from(BG).to_array()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.start_minimized {
            self.start_minimized = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        if matches!(*self.update.lock().unwrap(), UpdateState::Done) {
            // neue Version läuft bereits an → diese Instanz beenden
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.handle_passthrough(ctx);
        self.handle_file_drop(ctx);
        self.handle_recording(ctx);
        self.top_bar(ctx);
        self.error_banner(ctx);
        match self.tab {
            Tab::Shortcuts => self.shortcuts_tab(ctx),
            Tab::Discord => self.discord_tab(ctx),
            Tab::Settings => self.settings_tab(ctx),
            Tab::Log => self.log_tab(ctx),
        }
        self.file_drop_overlay(ctx);
        self.close_dialog(ctx);
    }
}

/// egui-Tastenname → Schreibweise, die global-hotkey versteht.
fn key_name(key: Key) -> String {
    match key {
        Key::ArrowUp => "Up".into(),
        Key::ArrowDown => "Down".into(),
        Key::ArrowLeft => "Left".into(),
        Key::ArrowRight => "Right".into(),
        Key::Minus => "Minus".into(),
        Key::Equals | Key::Plus => "Equal".into(),
        Key::Comma => "Comma".into(),
        Key::Period => "Period".into(),
        Key::Semicolon => "Semicolon".into(),
        Key::Slash => "Slash".into(),
        Key::Backslash => "Backslash".into(),
        Key::Backtick => "Backquote".into(),
        Key::OpenBracket => "BracketLeft".into(),
        Key::CloseBracket => "BracketRight".into(),
        Key::Quote => "Quote".into(),
        other => other.name().to_string(),
    }
}
