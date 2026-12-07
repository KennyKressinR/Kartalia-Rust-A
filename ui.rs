//! Interfaz táctil de Kartalia (egui). Dibuja pantallas y recoge toques; toda la
//! lógica de reglas vive en `game.rs`/`cards.rs`. No hay HTML, WebView ni JS.

use crate::battle_ui::{BattleExit, BattleView};
use crate::cards::*;
use crate::game::*;
use crate::lan_ui::{LanExit, LanView};
use crate::store::{self, Save};
use eframe::egui::{self, vec2, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui};
use std::path::PathBuf;

// ───────────────────────────── Tema ─────────────────────────────

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Color32,
    pub panel: Color32,
    pub panel2: Color32,
    pub accent: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub good: Color32,
    pub bad: Color32,
    pub blue: Color32,
}

/// (nombre, fondo, panel, panel2, acento, texto, texto2)
const THEMES: [(&str, u32, u32, u32, u32, u32, u32); 7] = [
    ("Clásico", 0x0d0d1a, 0x15152b, 0x1e1e3b, 0xba7517, 0xf0f0ff, 0x9a9ac0),
    ("Océano", 0x07131f, 0x0c1d2e, 0x12293f, 0x1c8ea8, 0xe8f4ff, 0x7fa6c4),
    ("Bosque", 0x0a140d, 0x101f14, 0x172b1c, 0x4c9a2a, 0xeaf7ec, 0x84a98c),
    ("Carmesí", 0x150808, 0x200c0c, 0x2c1111, 0xc0392b, 0xfff0f0, 0xb08888),
    ("Violeta", 0x0e0a1a, 0x17102b, 0x211640, 0x8e44ad, 0xf3eeff, 0x9a8ac4),
    ("Medianoche", 0x0a0a0a, 0x131313, 0x1b1b1b, 0xc9a227, 0xf2f2f2, 0x9a9a9a),
    ("Claro", 0xf2efe8, 0xffffff, 0xe9e4d8, 0xa35f00, 0x1d1b16, 0x5a5648),
];

fn hex(c: u32) -> Color32 { Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8) }

pub fn theme(i: usize) -> Theme {
    let r = THEMES[i.min(THEMES.len() - 1)];
    Theme { bg: hex(r.1), panel: hex(r.2), panel2: hex(r.3), accent: hex(r.4), text: hex(r.5), text2: hex(r.6),
            good: Color32::from_rgb(76, 175, 80), bad: Color32::from_rgb(229, 57, 53), blue: Color32::from_rgb(66, 153, 245) }
}

pub fn aff_color(a: Aff) -> Color32 { let c = a.rgb(); Color32::from_rgb(c[0], c[1], c[2]) }

/// Color de la ilustración (emoji monocromo): el del elemento, o el del texto si no tiene.
pub fn art_color(a: Aff, t: &Theme) -> Color32 { if a == Aff::None { t.text } else { aff_color(a) } }

// ───────────────────────────── Widgets táctiles ─────────────────────────────

pub fn font(sz: f32) -> FontId { FontId::proportional(sz) }

/// Botón pintado a mano: rect redondeado + texto centrado.
pub fn button(ui: &mut Ui, label: &str, w: f32, h: f32, fill: Color32, fg: Color32, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    paint_button(ui, rect, &resp, label, fill, fg, enabled);
    resp
}

pub fn paint_button(ui: &Ui, rect: Rect, resp: &egui::Response, label: &str, fill: Color32, fg: Color32, enabled: bool) {
    let mut f = fill;
    if !enabled { f = fill.gamma_multiply(0.4); } else if resp.is_pointer_button_down_on() { f = fill.gamma_multiply(0.78); }
    ui.painter().rect_filled(rect, 12.0, f);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, font(16.0), if enabled { fg } else { fg.gamma_multiply(0.55) });
}

pub fn primary(ui: &mut Ui, t: &Theme, label: &str, enabled: bool) -> bool {
    let w = ui.available_width();
    button(ui, label, w, 54.0, t.accent, Color32::WHITE, enabled).clicked()
}

pub fn secondary(ui: &mut Ui, t: &Theme, label: &str) -> bool {
    let w = ui.available_width();
    button(ui, label, w, 48.0, t.panel2, t.text, true).clicked()
}

pub fn chip(ui: &mut Ui, t: &Theme, label: &str, selected: bool) -> bool {
    let g = ui.painter().layout_no_wrap(label.to_string(), font(15.0), t.text);
    let (rect, resp) = ui.allocate_exact_size(vec2((g.size().x + 26.0).max(48.0), 42.0), Sense::click());
    let fill = if selected { t.accent } else { t.panel2 };
    paint_button(ui, rect, &resp, label, fill, if selected { Color32::WHITE } else { t.text }, true);
    resp.clicked()
}

pub fn heading(ui: &mut Ui, t: &Theme, s: &str) { ui.label(RichText::new(s).size(26.0).strong().color(t.accent)); }
pub fn small(ui: &mut Ui, t: &Theme, s: &str) { ui.label(RichText::new(s).size(13.0).color(t.text2)); }
pub fn text(ui: &mut Ui, t: &Theme, s: &str, size: f32) { ui.label(RichText::new(s).size(size).color(t.text)); }

/// Fila superior con «‹ Volver» y el título. Devuelve `true` si se pulsó volver.
pub fn back_row(ui: &mut Ui, t: &Theme, title: &str) -> bool {
    let mut back = false;
    ui.horizontal(|ui| {
        if button(ui, "‹ Volver", 96.0, 42.0, t.panel2, t.text, true).clicked() { back = true; }
        ui.add_space(6.0);
        ui.label(RichText::new(title).size(22.0).strong().color(t.accent));
    });
    ui.add_space(6.0);
    back
}

/// Casilla rectangular de ancho completo con fondo; el contenido se pinta aparte.
pub fn tile(ui: &mut Ui, h: f32, fill: Color32) -> (Rect, egui::Response) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let f = if resp.is_pointer_button_down_on() { fill.gamma_multiply(0.82) } else { fill };
    ui.painter().rect_filled(rect, 12.0, f);
    (rect, resp)
}

pub fn bar(ui: &Ui, rect: Rect, frac: f32, fill: Color32, back: Color32) {
    ui.painter().rect_filled(rect, 4.0, back);
    let mut r = rect;
    r.set_width((rect.width() * frac.clamp(0.0, 1.0)).max(0.0));
    if frac > 0.0 { ui.painter().rect_filled(r, 4.0, fill); }
}

pub fn skills_line(c: &Card) -> String {
    let mut s = String::new();
    for sk in [c.skill, c.skill2] { if sk != Skill::None { s += sk.icon(); s.push(' '); } }
    if c.passive != Passive::None { s += "· "; s += c.passive.icon(); }
    if s.is_empty() { s = String::from("—"); }
    s
}

// ───────────────────────────── Estado de la app ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen { Home, Cards, Editor, Setup, Battle, Settings, Help, About, Lan }

#[derive(Clone, Copy, PartialEq, Eq)]
enum OskTarget { CardName, PlayerName, Ip }

struct Osk { target: OskTarget, text: String, shift: bool, max: usize }

#[derive(Clone, Copy, PartialEq, Eq)]
enum Picker { Skill(usize), Passive, Art, Relay }

struct Editor { idx: Option<usize>, card: Card, confirm_delete: bool }

const ARTS: [&str; 40] = [
    "🐉", "🐲", "🐍", "🐋", "🐯", "🐘", "🐗", "🐢", "🐺", "🕷", "🐻", "🌵", "🗿", "⚙", "🌙", "😈", "💀", "⚡", "🔥", "💧",
    "🌀", "❄", "☀", "🌑", "🌿", "🗡", "🛡", "💣", "🔮", "🏰", "🍀", "🎩", "🔨", "✨", "🌊", "🍃", "🌟", "🗻", "☠", "🔬",
];

pub struct App {
    pub save: Save,
    dir: Option<PathBuf>,
    screen: Screen,
    toast: Option<(String, f64)>,
    editor: Editor,
    osk: Option<Osk>,
    picker: Option<Picker>,
    battle: Option<BattleView>,
    lan: Option<LanView>,
    help_tab: usize,
    seed: u64,
    zoom_applied: f32,
}

fn now_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(12345)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, dir: Option<PathBuf>) -> App {
        let save = dir.as_ref().map(|d| store::load(d)).unwrap_or_default();
        cc.egui_ctx.set_zoom_factor(save.settings.zoom);
        let zoom = save.settings.zoom;
        App {
            save, dir, screen: Screen::Home, toast: None,
            editor: Editor { idx: None, card: Card::blank(), confirm_delete: false },
            osk: None, picker: None, battle: None, lan: None, help_tab: 0, seed: now_seed(), zoom_applied: zoom,
        }
    }

    fn persist(&mut self, now: f64) {
        if let Some(dir) = self.dir.clone() {
            if let Err(e) = store::save(&dir, &self.save) { self.toast(format!("No se pudo guardar: {e}"), now); }
        }
    }

    fn toast(&mut self, msg: impl Into<String>, now: f64) { self.toast = Some((msg.into(), now + 2.2)); }

    /// Punto de entrada por fotograma.
    pub fn ui_root(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        if (self.zoom_applied - self.save.settings.zoom).abs() > f32::EPSILON {
            ctx.set_zoom_factor(self.save.settings.zoom);
            self.zoom_applied = self.save.settings.zoom;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::BrowserBack)) { self.go_back(); }
        let t = theme(self.save.settings.theme);
        ctx.global_style_mut(|s| {
            s.spacing.item_spacing = vec2(8.0, 8.0);
            s.spacing.interact_size = vec2(44.0, 44.0);
            s.spacing.slider_width = 190.0;
            s.visuals.override_text_color = Some(t.text);
            s.visuals.widgets.inactive.bg_fill = t.panel2;
            s.visuals.selection.bg_fill = t.accent;
        });
        let full = ctx.content_rect();
        ui.painter().rect_filled(full, 0.0, t.bg);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(t.bg).inner_margin(egui::Margin::same(10))).show(ui, |ui| {
            if self.osk.is_some() { self.show_osk(ui, &t, now); return; }
            match self.screen {
                Screen::Home => self.show_home(ui, &t),
                Screen::Cards => self.show_cards(ui, &t),
                Screen::Editor => self.show_editor(ui, &t, now),
                Screen::Setup => self.show_setup(ui, &t, now),
                Screen::Battle => self.show_battle(ui, &t, now),
                Screen::Settings => self.show_settings(ui, &t, now),
                Screen::Help => self.show_help(ui, &t),
                Screen::About => self.show_about(ui, &t),
                Screen::Lan => self.show_lan(ui, &t, now),
            }
        });
        if let Some((msg, until)) = self.toast.clone() {
            if now < until {
                let p = ui.painter();
                let g = p.layout_no_wrap(msg, font(15.0), Color32::WHITE);
                let sz = g.size() + vec2(28.0, 20.0);
                let rect = Rect::from_center_size(Pos2::new(full.center().x, full.bottom() - 110.0), sz);
                p.rect_filled(rect, 14.0, Color32::from_rgba_unmultiplied(20, 20, 30, 235));
                p.rect_stroke(rect, 14.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
                p.galley(rect.min + vec2(14.0, 10.0), g, Color32::WHITE);
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            } else { self.toast = None; }
        }
    }

    /// Botón «Atrás» de Android: vuelve a la pantalla anterior en lugar de cerrar la app.
    fn go_back(&mut self) {
        if self.osk.take().is_some() { return; }
        if self.picker.take().is_some() { return; }
        match self.screen {
            Screen::Home => {}
            Screen::Editor => self.screen = Screen::Cards,
            Screen::Battle => { if let Some(bv) = self.battle.as_mut() { bv.toggle_exit(); } }
            _ => self.screen = Screen::Home,
        }
    }

    fn show_lan(&mut self, ui: &mut Ui, t: &Theme, now: f64) {
        let mut lv = self.lan.take().unwrap_or_else(LanView::new);
        let exit = lv.show(ui, t, &self.save, now);
        if lv.want_ip {
            lv.want_ip = false;
            self.osk = Some(Osk { target: OskTarget::Ip, text: lv.ip_text.clone(), shift: false, max: 21 });
        }
        match exit {
            LanExit::None => self.lan = Some(lv),
            LanExit::Back => self.screen = Screen::Home,
            LanExit::Battle(bv) => { self.battle = Some(bv); self.screen = Screen::Battle; }
        }
    }

    // ── Inicio ──
    fn show_home(&mut self, ui: &mut Ui, t: &Theme) {
        ui.vertical_centered(|ui| {
            ui.add_space(36.0);
            ui.label(RichText::new("KARTALIA").size(46.0).strong().color(t.accent));
            ui.label(RichText::new("Juego de cartas por turnos").size(16.0).color(t.text2));
            ui.add_space(6.0);
            let s = &self.save.stats;
            ui.label(RichText::new(format!("🏆 {} victorias · {} derrotas · {} empates", s.wins, s.losses, s.draws)).size(13.0).color(t.text2));
            ui.add_space(22.0);
        });
        if primary(ui, t, "⚔  Jugar contra la IA", true) { self.screen = Screen::Setup; }
        if primary(ui, t, "🌐  Multijugador (Wi-Fi)", true) { self.lan = Some(LanView::new()); self.screen = Screen::Lan; }
        if secondary(ui, t, &format!("🃏  Mis cartas ({})", self.save.cards.len())) { self.screen = Screen::Cards; }
        if secondary(ui, t, "📖  Reglas y catálogo") { self.screen = Screen::Help; }
        if secondary(ui, t, "⚙  Ajustes") { self.screen = Screen::Settings; }
        if secondary(ui, t, "ℹ  Acerca de") { self.screen = Screen::About; }
        ui.add_space(18.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("☆Creado por KennyKressinR☆").size(14.0).color(t.text2));
            ui.label(RichText::new(format!("v{} · Rust nativo", env!("CARGO_PKG_VERSION"))).size(12.0).color(t.text2));
        });
    }

    // ── Colección ──
    fn show_cards(&mut self, ui: &mut Ui, t: &Theme) {
        if back_row(ui, t, "Mis cartas") { self.screen = Screen::Home; return; }
        if primary(ui, t, "➕  Nueva carta", true) {
            self.editor = Editor { idx: None, card: Card::blank(), confirm_delete: false };
            self.screen = Screen::Editor;
            return;
        }
        let mut open: Option<usize> = None;
        let mut restore = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (i, c) in self.save.cards.iter().enumerate() {
                let (rect, resp) = tile(ui, 74.0, t.panel);
                let p = ui.painter();
                p.rect_stroke(rect, 12.0, Stroke::new(2.0, aff_color(c.aff)), StrokeKind::Inside);
                p.text(rect.left_center() + vec2(34.0, 0.0), Align2::CENTER_CENTER, &c.art, font(36.0), art_color(c.aff, t));
                p.text(rect.left_top() + vec2(72.0, 14.0), Align2::LEFT_CENTER, &c.name, font(17.0), t.text);
                p.text(rect.left_top() + vec2(72.0, 38.0), Align2::LEFT_CENTER, format!("❤ {}   ⚔ {}   {} {}", c.hp, c.atk, c.aff.icon(), skills_line(c)), font(13.0), t.text2);
                let in_deck = self.save.deck.contains(&c.name);
                if in_deck { p.text(rect.right_top() + vec2(-14.0, 14.0), Align2::RIGHT_CENTER, "✔ mazo", font(12.0), t.good); }
                p.text(rect.right_bottom() + vec2(-14.0, -14.0), Align2::RIGHT_CENTER, "›", font(24.0), t.text2);
                if resp.clicked() { open = Some(i); }
            }
            ui.add_space(6.0);
            if secondary(ui, t, "↺  Restaurar cartas iniciales que falten") { restore = true; }
        });
        if let Some(i) = open {
            self.editor = Editor { idx: Some(i), card: self.save.cards[i].clone(), confirm_delete: false };
            self.screen = Screen::Editor;
        }
        if restore {
            let have: Vec<String> = self.save.cards.iter().map(|c| c.name.clone()).collect();
            let mut added = 0;
            for c in starter_cards() { if !have.contains(&c.name) { self.save.cards.push(c); added += 1; } }
            let now = ui.ctx().input(|i| i.time);
            self.persist(now);
            self.toast(if added > 0 { format!("Se restauraron {added} cartas") } else { "No faltaba ninguna carta inicial".to_string() }, now);
        }
    }

    // ── Editor de carta ──
    fn show_editor(&mut self, ui: &mut Ui, t: &Theme, now: f64) {
        if let Some(p) = self.picker { self.show_picker(ui, t, p); return; }
        let mut card = self.editor.card.clone();
        let editing = self.editor.idx.is_some();
        let mut save_it = false;
        let mut cancel = false;
        let mut want_delete = false;
        let mut open_picker: Option<Picker> = None;
        let mut open_name = false;
        let mut confirm_delete = self.editor.confirm_delete;
        let mut do_delete = false;

        if back_row(ui, t, if editing { "Editar carta" } else { "Nueva carta" }) { cancel = true; }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // Nombre y arte
            let (rect, resp) = tile(ui, 64.0, t.panel);
            ui.painter().text(rect.left_top() + vec2(14.0, 16.0), Align2::LEFT_CENTER, "Nombre", font(12.0), t.text2);
            ui.painter().text(rect.left_top() + vec2(14.0, 42.0), Align2::LEFT_CENTER, &card.name, font(20.0), t.text);
            ui.painter().text(rect.right_center() + vec2(-14.0, 0.0), Align2::RIGHT_CENTER, "✏", font(22.0), t.text2);
            if resp.clicked() { open_name = true; }
            let (rect, resp) = tile(ui, 64.0, t.panel);
            ui.painter().text(rect.left_center() + vec2(32.0, 0.0), Align2::CENTER_CENTER, &card.art, font(34.0), t.text);
            ui.painter().text(rect.left_center() + vec2(70.0, 0.0), Align2::LEFT_CENTER, "Ilustración (toca para cambiar)", font(15.0), t.text2);
            if resp.clicked() { open_picker = Some(Picker::Art); }

            small(ui, t, "Elemento");
            ui.horizontal_wrapped(|ui| {
                for a in Aff::ALL {
                    if chip(ui, t, &format!("{} {}", a.icon(), a.name()), card.aff == a) { card.aff = a; }
                }
            });

            // Estadísticas
            let cap = atk_cap(card.skill, card.skill2, card.passive);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                text(ui, t, "❤ Vida", 16.0);
                let r = ui.add(egui::Slider::new(&mut card.hp, HP_MIN..=HP_MAX).step_by(5.0));
                if r.changed() { normalize(&mut card); }
            });
            ui.horizontal(|ui| {
                text(ui, t, "⚔ Ataque", 16.0);
                let r = ui.add(egui::Slider::new(&mut card.atk, ATK_MIN..=cap));
                if r.changed() { normalize(&mut card); }
            });
            let used = pts(card.hp, card.atk) / 7.0 + (card.skill.pc() + card.skill2.pc() + card.passive.pc()) as f32;
            let pl = pool(card.skill, card.skill2, card.passive);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
            bar(ui, rect, used / 100.0, if used > 100.0 { t.bad } else { t.accent }, t.panel2);
            small(ui, t, &format!("PC usados {:.0}/100 · Puntos {:.0}/{} · Defensa extra {:.2} %", used, pts(card.hp, card.atk), pl, def_pct(&card)));

            // Habilidades
            ui.add_space(6.0);
            for slot in 0..2 {
                let sk = card.skill_at(slot);
                let (rect, resp) = tile(ui, 64.0, t.panel);
                ui.painter().text(rect.left_top() + vec2(14.0, 16.0), Align2::LEFT_CENTER, format!("Habilidad {}", slot + 1), font(12.0), t.text2);
                let label = if sk == Skill::None { String::from("— Ninguna —") } else { format!("{} {}  ·  {} PA  ·  {} PC", sk.icon(), sk.name(), card.skill_pa(slot), sk.pc()) };
                ui.painter().text(rect.left_top() + vec2(14.0, 42.0), Align2::LEFT_CENTER, label, font(17.0), t.text);
                ui.painter().text(rect.right_center() + vec2(-14.0, 0.0), Align2::RIGHT_CENTER, "›", font(24.0), t.text2);
                if resp.clicked() { open_picker = Some(Picker::Skill(slot)); }
                if let Some((lo, hi, _)) = sk.configurable() {
                    let (label, v) = match sk {
                        Skill::Heal => ("Curación", &mut card.amt.heal[slot]),
                        Skill::Regen => ("HP por turno", &mut card.amt.regen[slot]),
                        Skill::Fire => ("Daño por turno", &mut card.amt.fire[slot]),
                        _ => ("PA ganados", &mut card.amt.pasurge[slot]),
                    };
                    ui.horizontal(|ui| {
                        text(ui, t, label, 15.0);
                        let step = if sk == Skill::PaSurge { 1.0 } else { 5.0 };
                        ui.add(egui::Slider::new(v, lo..=hi).step_by(step));
                    });
                }
            }
            // Pasiva
            let (rect, resp) = tile(ui, 64.0, t.panel);
            ui.painter().text(rect.left_top() + vec2(14.0, 16.0), Align2::LEFT_CENTER, "Pasiva", font(12.0), t.text2);
            let pl_txt = if card.passive == Passive::None { String::from("— Ninguna —") } else { format!("{} {}  ·  {} PC", card.passive.icon(), card.passive.name(), card.passive.pc()) };
            ui.painter().text(rect.left_top() + vec2(14.0, 42.0), Align2::LEFT_CENTER, pl_txt, font(17.0), t.text);
            ui.painter().text(rect.right_center() + vec2(-14.0, 0.0), Align2::RIGHT_CENTER, "›", font(24.0), t.text2);
            if resp.clicked() { open_picker = Some(Picker::Passive); }
            if card.passive != Passive::None { small(ui, t, card.passive.desc()); }
            match card.passive {
                Passive::Guardian => { ui.horizontal(|ui| { text(ui, t, "HP extra", 15.0); ui.add(egui::Slider::new(&mut card.amt.guardian, 10..=30).step_by(5.0)); }); }
                Passive::Cursed => { ui.horizontal(|ui| { text(ui, t, "Daño/turno", 15.0); ui.add(egui::Slider::new(&mut card.amt.cursed, 3..=8)); }); }
                Passive::Immolation => { ui.horizontal(|ui| { text(ui, t, "Daño", 15.0); ui.add(egui::Slider::new(&mut card.amt.immo, 10..=50).step_by(5.0)); }); }
                Passive::Transform => {
                    let (rect, resp) = tile(ui, 56.0, t.panel);
                    let r = if card.relay.is_empty() { String::from("— elegir carta de relevo —") } else { card.relay.clone() };
                    ui.painter().text(rect.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, format!("🐛 Relevo: {r}"), font(16.0), t.text);
                    if resp.clicked() { open_picker = Some(Picker::Relay); }
                }
                _ => {}
            }
            normalize(&mut card);

            ui.add_space(10.0);
            if primary(ui, t, "✔  Guardar carta", true) { save_it = true; }
            if editing {
                if confirm_delete {
                    let w = ui.available_width();
                    if button(ui, "Sí, eliminar definitivamente", w, 48.0, t.bad, Color32::WHITE, true).clicked() { do_delete = true; }
                    if secondary(ui, t, "No, conservarla") { confirm_delete = false; }
                } else {
                    let w = ui.available_width();
                    if button(ui, "🗑  Eliminar", w, 48.0, t.bad.gamma_multiply(0.7), Color32::WHITE, true).clicked() { want_delete = true; }
                }
            }
            ui.add_space(30.0);
        });

        if want_delete { confirm_delete = true; }
        self.editor.confirm_delete = confirm_delete;
        self.editor.card = card.clone();
        if open_name { self.osk = Some(Osk { target: OskTarget::CardName, text: card.name.clone(), shift: true, max: 24 }); }
        if let Some(p) = open_picker { self.picker = Some(p); }
        if cancel { self.screen = Screen::Cards; return; }
        if do_delete {
            if let Some(i) = self.editor.idx {
                let name = self.save.cards[i].name.clone();
                self.save.cards.remove(i);
                self.save.deck.retain(|n| n != &name);
                self.persist(now);
                self.toast("Carta eliminada", now);
            }
            self.screen = Screen::Cards;
            return;
        }
        if save_it {
            let mut c = card;
            normalize(&mut c);
            let old_name = self.editor.idx.map(|i| self.save.cards[i].name.clone());
            let mut name = c.name.clone();
            let mut n = 2;
            while self.save.cards.iter().enumerate().any(|(i, o)| o.name == name && Some(i) != self.editor.idx) {
                name = format!("{} {}", c.name.chars().take(20).collect::<String>(), n);
                n += 1;
            }
            c.name = name.clone();
            match self.editor.idx {
                Some(i) => {
                    self.save.cards[i] = c;
                    if let Some(o) = old_name { for d in self.save.deck.iter_mut() { if *d == o { *d = name.clone(); } } }
                }
                None => self.save.cards.push(c),
            }
            self.persist(now);
            self.toast("Carta guardada", now);
            self.screen = Screen::Cards;
        }
    }

    /// Selector a pantalla completa (habilidad, pasiva, arte o carta de relevo).
    fn show_picker(&mut self, ui: &mut Ui, t: &Theme, p: Picker) {
        let title = match p { Picker::Skill(s) => format!("Habilidad {}", s + 1), Picker::Passive => "Pasiva".into(), Picker::Art => "Ilustración".into(), Picker::Relay => "Carta de relevo".into() };
        if back_row(ui, t, &title) { self.picker = None; return; }
        let mut card = self.editor.card.clone();
        let mut chosen = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match p {
            Picker::Art => {
                ui.horizontal_wrapped(|ui| {
                    for a in ARTS {
                        let (rect, resp) = ui.allocate_exact_size(vec2(58.0, 58.0), Sense::click());
                        let sel = card.art == a;
                        ui.painter().rect_filled(rect, 12.0, if sel { t.accent } else { t.panel2 });
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, a, font(30.0), t.text);
                        if resp.clicked() { card.art = a.to_string(); chosen = true; }
                    }
                });
            }
            Picker::Skill(slot) => {
                for s in Skill::ALL {
                    let other = card.skill_at(1 - slot);
                    let blocked = (s != Skill::None && s == other) || (s.is_multi() && card.passive.is_multi());
                    let (rect, resp) = tile(ui, 78.0, if card.skill_at(slot) == s { t.panel2 } else { t.panel });
                    let col = if blocked { t.text2.gamma_multiply(0.5) } else { t.text };
                    let title = if s == Skill::None { String::from("— Ninguna —") } else { format!("{} {}   ·  {} PA · {} PC", s.icon(), s.name(), s.base_pa(), s.pc()) };
                    ui.painter().text(rect.left_top() + vec2(14.0, 18.0), Align2::LEFT_CENTER, title, font(16.0), col);
                    let g = ui.painter().layout(s.desc().to_string(), font(12.5), col.gamma_multiply(0.8), rect.width() - 28.0);
                    ui.painter().galley(rect.left_top() + vec2(14.0, 36.0), g, col);
                    if resp.clicked() && !blocked { if slot == 0 { card.skill = s; } else { card.skill2 = s; } chosen = true; }
                }
            }
            Picker::Passive => {
                for ps in Passive::ALL {
                    let blocked = ps.is_multi() && (card.skill.is_multi() || card.skill2.is_multi());
                    let (rect, resp) = tile(ui, 78.0, if card.passive == ps { t.panel2 } else { t.panel });
                    let col = if blocked { t.text2.gamma_multiply(0.5) } else { t.text };
                    let title = if ps == Passive::None { String::from("— Ninguna —") } else { format!("{} {}   ·  {} PC", ps.icon(), ps.name(), ps.pc()) };
                    ui.painter().text(rect.left_top() + vec2(14.0, 18.0), Align2::LEFT_CENTER, title, font(16.0), col);
                    let g = ui.painter().layout(ps.desc().to_string(), font(12.5), col.gamma_multiply(0.8), rect.width() - 28.0);
                    ui.painter().galley(rect.left_top() + vec2(14.0, 36.0), g, col);
                    if resp.clicked() && !blocked { card.passive = ps; chosen = true; }
                }
            }
            Picker::Relay => {
                let (rect, resp) = tile(ui, 52.0, t.panel);
                ui.painter().text(rect.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, "— Ninguna —", font(16.0), t.text);
                if resp.clicked() { card.relay.clear(); chosen = true; }
                for c in self.save.cards.iter().filter(|c| c.name != card.name) {
                    let (rect, resp) = tile(ui, 52.0, if card.relay == c.name { t.panel2 } else { t.panel });
                    ui.painter().text(rect.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, format!("{}  {}", c.art, c.name), font(16.0), t.text);
                    if resp.clicked() { card.relay = c.name.clone(); chosen = true; }
                }
            }
        });
        if chosen { normalize(&mut card); self.editor.card = card; self.picker = None; }
    }

    // ── Teclado en pantalla (sin depender del teclado del sistema) ──
    fn show_osk(&mut self, ui: &mut Ui, t: &Theme, now: f64) {
        let Some(mut osk) = self.osk.take() else { return };
        let title = match osk.target { OskTarget::CardName => "Nombre de la carta", OskTarget::PlayerName => "Tu nombre", OskTarget::Ip => "IP del anfitrión (ej. 192.168.1.20)" };
        let mut done = false;
        let mut cancel = false;
        ui.label(RichText::new(title).size(20.0).strong().color(t.accent));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::hover());
        ui.painter().rect_filled(rect, 12.0, t.panel);
        ui.painter().rect_stroke(rect, 12.0, Stroke::new(2.0, t.accent), StrokeKind::Inside);
        let shown = format!("{}|", osk.text);
        ui.painter().text(rect.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, shown, font(22.0), t.text);
        small(ui, t, &format!("{}/{} caracteres", osk.text.chars().count(), osk.max));
        let avail = ui.available_size();
        ui.add_space((avail.y - 436.0).max(0.0));
        let rows: [&str; 5] = ["1234567890", "qwertyuiop", "asdfghjklñ", "zxcvbnm-á", "éíóúü¿?¡.:"];
        let kw = (ui.available_width() - 9.0 * 5.0) / 10.0;
        for row in rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                for ch in row.chars() {
                    let c = if osk.shift { ch.to_uppercase().next().unwrap_or(ch) } else { ch };
                    let r = button(ui, &c.to_string(), kw, 48.0, t.panel2, t.text, true);
                    if r.clicked() && osk.text.chars().count() < osk.max { osk.text.push(c); if osk.shift && osk.text.chars().count() >= 1 { osk.shift = false; } }
                }
            });
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let w = ui.available_width();
            if button(ui, if osk.shift { "⬆ ABC" } else { "⬆ abc" }, w * 0.22, 50.0, if osk.shift { t.accent } else { t.panel2 }, t.text, true).clicked() { osk.shift = !osk.shift; }
            if button(ui, "espacio", w * 0.44, 50.0, t.panel2, t.text, true).clicked() && osk.text.chars().count() < osk.max { osk.text.push(' '); }
            if button(ui, "⬅", w * 0.28, 50.0, t.panel2, t.text, true).clicked() { osk.text.pop(); }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let w = (ui.available_width() - 8.0) / 2.0;
            if button(ui, "Cancelar", w, 52.0, t.panel2, t.text, true).clicked() { cancel = true; }
            if button(ui, "✔ Aceptar", w, 52.0, t.accent, Color32::WHITE, !osk.text.trim().is_empty()).clicked() { done = true; }
        });
        if cancel { return; }
        if done {
            let txt = osk.text.trim().to_string();
            match osk.target {
                OskTarget::CardName => { self.editor.card.name = txt; normalize(&mut self.editor.card); }
                OskTarget::PlayerName => { self.save.settings.player = txt.chars().take(16).collect(); self.persist(now); }
                OskTarget::Ip => { if let Some(l) = self.lan.as_mut() { l.ip_text = txt; l.connect_requested = true; } }
            }
            return;
        }
        self.osk = Some(osk);
    }

    // ── Preparar partida ──
    fn show_setup(&mut self, ui: &mut Ui, t: &Theme, now: f64) {
        if back_row(ui, t, "Contra la IA") { self.screen = Screen::Home; return; }
        let max = self.save.settings.rules.deck_max;
        small(ui, t, "Dificultad");
        ui.horizontal_wrapped(|ui| {
            for d in Difficulty::ALL {
                if chip(ui, t, d.name(), self.save.settings.difficulty == d) { self.save.settings.difficulty = d; }
            }
        });
        if self.save.settings.difficulty == Difficulty::Nightmare {
            ui.label(RichText::new("☠ Pesadilla: sin curaciones, cargas ni comodines para ti.").size(13.0).color(t.bad));
        }
        small(ui, t, &format!("Tu mazo: {}/{} cartas (mín. 3). La 1.ª que marques será tu carta inicial.", self.save.deck.len(), max));
        let mut toggled: Option<String> = None;
        let mut start = false;
        let can_start = self.save.deck.len() >= 3;
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - 70.0).show(ui, |ui| {
            for c in self.save.cards.iter() {
                let pos = self.save.deck.iter().position(|n| n == &c.name);
                let (rect, resp) = tile(ui, 66.0, if pos.is_some() { t.panel2 } else { t.panel });
                let p = ui.painter();
                if pos.is_some() { p.rect_stroke(rect, 12.0, Stroke::new(2.0, t.accent), StrokeKind::Inside); }
                p.text(rect.left_center() + vec2(30.0, 0.0), Align2::CENTER_CENTER, &c.art, font(30.0), art_color(c.aff, t));
                p.text(rect.left_top() + vec2(62.0, 22.0), Align2::LEFT_CENTER, &c.name, font(16.0), t.text);
                p.text(rect.left_top() + vec2(62.0, 45.0), Align2::LEFT_CENTER, format!("❤ {}  ⚔ {}  {}", c.hp, c.atk, skills_line(c)), font(12.5), t.text2);
                let mark = match pos { Some(i) => format!("#{}", i + 1), None => String::from("➕") };
                p.text(rect.right_center() + vec2(-16.0, 0.0), Align2::RIGHT_CENTER, mark, font(20.0), if pos.is_some() { t.accent } else { t.text2 });
                if resp.clicked() { toggled = Some(c.name.clone()); }
            }
        });
        if primary(ui, t, if can_start { "⚔  Comenzar batalla" } else { "Elige al menos 3 cartas" }, can_start) { start = true; }
        if let Some(n) = toggled {
            if let Some(i) = self.save.deck.iter().position(|x| x == &n) { self.save.deck.remove(i); }
            else if self.save.deck.len() < max { self.save.deck.push(n); }
            else { self.toast(format!("El mazo admite máximo {max} cartas"), now); }
            self.persist(now);
        }
        if start {
            self.persist(now);
            self.seed = self.seed.wrapping_add(now_seed());
            self.battle = Some(BattleView::new(&self.save, self.seed));
            self.screen = Screen::Battle;
        }
    }

    fn show_battle(&mut self, ui: &mut Ui, t: &Theme, now: f64) {
        let Some(mut bv) = self.battle.take() else { self.screen = Screen::Home; return; };
        let exit = bv.show(ui, t, now);
        match exit {
            BattleExit::None => { self.battle = Some(bv); }
            BattleExit::Home => { self.record(&bv, now); self.screen = Screen::Home; }
            BattleExit::Rematch => {
                self.record(&bv, now);
                self.seed = self.seed.wrapping_add(now_seed());
                self.battle = Some(BattleView::new(&self.save, self.seed));
            }
            BattleExit::Abandon => {
                self.save.stats.losses += 1;
                self.persist(now);
                self.screen = Screen::Home;
            }
        }
    }

    fn record(&mut self, bv: &BattleView, now: f64) {
        if !bv.battle.over { return; }
        match bv.battle.winner {
            Some(w) if w == bv.me => self.save.stats.wins += 1,
            Some(_) => self.save.stats.losses += 1,
            None => self.save.stats.draws += 1,
        }
        self.persist(now);
    }

    // ── Ajustes ──
    fn show_settings(&mut self, ui: &mut Ui, t: &Theme, now: f64) {
        if back_row(ui, t, "Ajustes") { self.screen = Screen::Home; return; }
        let mut changed = false;
        let mut name_edit = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let (rect, resp) = tile(ui, 64.0, t.panel);
            ui.painter().text(rect.left_top() + vec2(14.0, 16.0), Align2::LEFT_CENTER, "Tu nombre", font(12.0), t.text2);
            ui.painter().text(rect.left_top() + vec2(14.0, 42.0), Align2::LEFT_CENTER, &self.save.settings.player, font(20.0), t.text);
            ui.painter().text(rect.right_center() + vec2(-14.0, 0.0), Align2::RIGHT_CENTER, "✏", font(22.0), t.text2);
            if resp.clicked() { name_edit = true; }

            small(ui, t, "Tamaño de la interfaz");
            ui.horizontal_wrapped(|ui| {
                for z in [0.8f32, 0.9, 1.0, 1.1, 1.25, 1.5] {
                    if chip(ui, t, &format!("{:.0} %", z * 100.0), (self.save.settings.zoom - z).abs() < 0.01) { self.save.settings.zoom = z; changed = true; }
                }
            });
            small(ui, t, "Tema");
            ui.horizontal_wrapped(|ui| {
                for (i, th) in THEMES.iter().enumerate() {
                    if chip(ui, t, th.0, self.save.settings.theme == i) { self.save.settings.theme = i; changed = true; }
                }
            });
            ui.add_space(6.0);
            text(ui, t, "Reglas de partida", 18.0);
            let r = &mut self.save.settings.rules;
            changed |= stepper(ui, t, "PA iniciales", &mut r.pa_base, 1, 10);
            changed |= stepper(ui, t, "PA máximos", &mut r.pa_max, 4, 20);
            changed |= stepper(ui, t, "PA para cambiar de carta", &mut r.swap_min, 1, 10);
            let mut dm = r.deck_max as i32;
            changed |= stepper(ui, t, "Cartas máx. por mazo", &mut dm, 3, 20);
            r.deck_max = dm as usize;
            let mut jm = r.joker_max as i32; changed |= stepper(ui, t, "Comodines por partida", &mut jm, 0, 9); r.joker_max = jm as u8;
            let mut hm = r.heal_max as i32; changed |= stepper(ui, t, "Curaciones por partida", &mut hm, 0, 9); r.heal_max = hm as u8;
            changed |= stepper(ui, t, "HP por curación", &mut r.heal_amount, 5, 60);
            let mut sm = r.shield_max as i32; changed |= stepper(ui, t, "Escudos por partida", &mut sm, 0, 9); r.shield_max = sm as u8;
            if r.pa_base > r.pa_max { r.pa_base = r.pa_max; }
            ui.add_space(6.0);
            if secondary(ui, t, "↺  Restablecer reglas") { self.save.settings.rules = Rules::default(); changed = true; }
            if secondary(ui, t, "🗑  Borrar estadísticas") { self.save.stats = Default::default(); changed = true; }
            ui.add_space(24.0);
        });
        if name_edit { self.osk = Some(Osk { target: OskTarget::PlayerName, text: self.save.settings.player.clone(), shift: true, max: 16 }); }
        if changed {
            let max = self.save.settings.rules.deck_max;
            self.save.deck.truncate(max);
            self.persist(now);
        }
    }

    // ── Reglas y catálogo ──
    fn show_help(&mut self, ui: &mut Ui, t: &Theme) {
        if back_row(ui, t, "Reglas y catálogo") { self.screen = Screen::Home; return; }
        ui.horizontal_wrapped(|ui| {
            for (i, n) in ["Reglas", "Habilidades", "Pasivas", "Elementos"].iter().enumerate() {
                if chip(ui, t, n, self.help_tab == i) { self.help_tab = i; }
            }
        });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.help_tab {
            0 => {
                for (h, b) in RULES_TEXT {
                    ui.label(RichText::new(*h).size(17.0).strong().color(t.accent));
                    ui.label(RichText::new(*b).size(14.0).color(t.text));
                    ui.add_space(6.0);
                }
            }
            1 => for s in Skill::ALL.iter().skip(1) { entry(ui, t, &format!("{} {}", s.icon(), s.name()), &format!("{} PA · {} PC", s.base_pa(), s.pc()), s.desc()); },
            2 => for p in Passive::ALL.iter().skip(1) { entry(ui, t, &format!("{} {}", p.icon(), p.name()), &format!("{} PC", p.pc()), p.desc()); },
            _ => {
                ui.label(RichText::new("Cada elemento gana +15 % de ataque (Acero vs Roca +20 %) contra el que domina. Roca es inmune a Eléctrico y Viento es inmune a Veneno.").size(14.0).color(t.text));
                ui.add_space(6.0);
                for a in Aff::ALL.iter().skip(1) {
                    let strong: Vec<String> = Aff::ALL.iter().skip(1).filter(|&&o| affinity_bonus(*a, o, 100).0 > 0).map(|o| format!("{} {}", o.icon(), o.name())).collect();
                    entry(ui, t, &format!("{} {}", a.icon(), a.name()), "", &if strong.is_empty() { String::from("Sin ventajas ofensivas.") } else { format!("Ventaja contra: {}", strong.join(", ")) });
                }
            }
        });
    }

    fn show_about(&mut self, ui: &mut Ui, t: &Theme) {
        if back_row(ui, t, "Acerca de") { self.screen = Screen::Home; return; }
        ui.vertical_centered(|ui| {
            ui.add_space(30.0);
            ui.label(RichText::new("KARTALIA").size(40.0).strong().color(t.accent));
            ui.label(RichText::new(format!("Versión {}", env!("CARGO_PKG_VERSION"))).size(15.0).color(t.text2));
            ui.add_space(14.0);
            ui.label(RichText::new("☆Creado por KennyKressinR☆").size(18.0).color(t.text));
            ui.add_space(14.0);
            ui.label(RichText::new("Aplicación 100 % nativa en Rust (egui/eframe sobre Android NativeActivity). Sin HTML, sin WebView y sin Chromium.").size(14.0).color(t.text2));
        });
    }
}

fn stepper(ui: &mut Ui, t: &Theme, label: &str, v: &mut i32, lo: i32, hi: i32) -> bool {
    let mut ch = false;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    ui.painter().rect_filled(rect, 12.0, t.panel);
    ui.painter().text(rect.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, label, font(15.0), t.text);
    let minus = Rect::from_center_size(rect.right_center() + vec2(-120.0, 0.0), vec2(44.0, 40.0));
    let plus = Rect::from_center_size(rect.right_center() + vec2(-30.0, 0.0), vec2(44.0, 40.0));
    let r1 = ui.interact(minus, ui.scope_id().with((label, "m")), Sense::click());
    let r2 = ui.interact(plus, ui.scope_id().with((label, "p")), Sense::click());
    paint_button(ui, minus, &r1, "−", t.panel2, t.text, *v > lo);
    paint_button(ui, plus, &r2, "+", t.panel2, t.text, *v < hi);
    ui.painter().text(rect.right_center() + vec2(-75.0, 0.0), Align2::CENTER_CENTER, v.to_string(), font(17.0), t.accent);
    if r1.clicked() && *v > lo { *v -= 1; ch = true; }
    if r2.clicked() && *v < hi { *v += 1; ch = true; }
    ch
}

fn entry(ui: &mut Ui, t: &Theme, title: &str, meta: &str, desc: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(16.0).strong().color(t.text));
        if !meta.is_empty() { ui.label(RichText::new(meta).size(12.0).color(t.accent)); }
    });
    ui.label(RichText::new(desc).size(13.5).color(t.text2));
    ui.add_space(6.0);
}

const RULES_TEXT: &[(&str, &str)] = &[
    ("Objetivo", "Derrota todas las cartas del rival (campo, mano y mazo). Cada jugador tiene 1 carta en campo y 3 en mano."),
    ("Puntos de Acción (PA)", "Empiezas con 4 PA. Al empezar cada turno (menos el primero) ganas +2 PA, y +1 extra si no usaste habilidad en tu turno anterior. El máximo son 10 PA. Atacar cuesta 1 PA."),
    ("Dado y daño", "Cada ataque tira un dado: 1 falla, 2 pega 15 %, 3 pega 35 %, 4 pega 100 %, 5 pega 105 % y 6 es crítico (110 % + 10). El daño pasa por escudos, defensa por PC libre y los topes de 25 % por golpe y 40 % por turno."),
    ("Acciones", "Atacar · Habilidades 1 y 2 (una por turno cada una) · Cambiar carta (cuesta PA y deja tus PA en 0) · Escudo (1 PA: 50 % de anular el próximo golpe) · Comodín y Curación (gratis, limitados) · Cargar (pierdes tus PA y ganas +4 acumulados) · Pasar."),
    ("Balance (PC)", "Cada carta tiene 100 PC: Vida y Ataque consumen puntos, y habilidades y pasiva también. Los PC sin gastar dan hasta 8 % de defensa. Las habilidades de multigolpe limitan el ataque máximo."),
    ("Muerte y relevo", "Cuando tu carta cae eliges otra de tu mano. Guardián, Transformación, Maldito, Inmolación y Renacimiento se activan en ese momento."),
];

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ui_root(ui);
    }
}

