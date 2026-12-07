//! Pantalla del multijugador en red local: crear sala, buscar salas cercanas o conectar por IP.
//! Al conectar, los teléfonos intercambian nombre y mazo, el anfitrión elige la semilla y
//! ambos arrancan el mismo `Battle` (ver `net.rs`).

use crate::battle_ui::BattleView;
use crate::cards::Card;
use crate::game::Rules;
use crate::net::*;
use crate::store::Save;
use crate::ui::{back_row, button, font, secondary, small, text, tile, Theme};
use eframe::egui::{self, vec2, Align2, Color32, RichText, Ui};
use std::net::SocketAddr;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

enum Stage {
    Menu,
    Hosting(Host),
    Searching(Result<Browser, String>),
    Connecting { rx: Receiver<std::io::Result<Link>>, addr: SocketAddr },
    Handshake { link: Link, host_side: bool, peer: Option<(String, Vec<Card>)>, start: Option<(u64, Rules)>, since: f64 },
}

pub enum LanExit { None, Back, Battle(BattleView) }

enum Cmd { None, Back, Host, Search, EnterIp, Cancel, Join(SocketAddr) }

pub struct LanView {
    stage: Stage,
    pub ip_text: String,
    /// La app abre el teclado en pantalla para escribir la IP.
    pub want_ip: bool,
    /// La app avisa que ya se escribió la IP.
    pub connect_requested: bool,
    error: Option<String>,
}

fn now_seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(4242)
}

impl LanView {
    pub fn new() -> LanView {
        LanView { stage: Stage::Menu, ip_text: String::new(), want_ip: false, connect_requested: false, error: None }
    }

    fn start_connect(&mut self, addr: SocketAddr, waker: &Waker) {
        let (tx, rx) = mpsc::channel();
        let w = waker.clone();
        std::thread::spawn(move || {
            let r = Link::connect(addr, w.clone());
            let _ = tx.send(r);
            w();
        });
        self.error = None;
        self.stage = Stage::Connecting { rx, addr };
    }

    /// Avanza la máquina de estados con lo que llegó por la red.
    fn step(&mut self, waker: &Waker, name: &str, cards: &[Card], rules: &Rules, now: f64, exit: &mut LanExit) {
        match std::mem::replace(&mut self.stage, Stage::Menu) {
            Stage::Hosting(host) => match host.poll() {
                Some(mut link) => {
                    if link.send_hello(name, cards).is_ok() {
                        self.stage = Stage::Handshake { link, host_side: true, peer: None, start: None, since: now };
                    } else { self.error = Some("No se pudo saludar al rival".into()); }
                }
                None => self.stage = Stage::Hosting(host),
            },
            Stage::Connecting { rx, addr } => match rx.try_recv() {
                Ok(Ok(mut link)) => {
                    if link.send_hello(name, cards).is_ok() {
                        self.stage = Stage::Handshake { link, host_side: false, peer: None, start: None, since: now };
                    } else { self.error = Some("No se pudo saludar al anfitrión".into()); }
                }
                Ok(Err(e)) => self.error = Some(format!("No se pudo conectar a {addr}: {e}")),
                Err(TryRecvError::Empty) => self.stage = Stage::Connecting { rx, addr },
                Err(TryRecvError::Disconnected) => self.error = Some("La conexión se interrumpió".into()),
            },
            Stage::Handshake { link, host_side, mut peer, mut start, since } => {
                let mut failed: Option<String> = None;
                for ev in link.poll() {
                    match ev {
                        NetEvent::Hello { name, cards } => peer = Some((name, cards)),
                        NetEvent::Start { seed, rules } => start = Some((seed, rules)),
                        NetEvent::Lost(m) => failed = Some(m),
                        NetEvent::Bye => failed = Some("El rival canceló".into()),
                        NetEvent::Act { .. } => {}
                    }
                }
                if let Some(m) = failed { self.error = Some(m); return; }
                if now - since > 12.0 { self.error = Some("El rival no respondió a tiempo".into()); return; }
                if host_side {
                    if let Some((pname, pcards)) = peer.clone() {
                        let mut link = link;
                        if pcards.len() < 3 {
                            link.send_bye();
                            self.error = Some("El rival tiene menos de 3 cartas en su mazo".into());
                            return;
                        }
                        let seed = now_seed();
                        if link.send_start(seed, rules).is_err() { self.error = Some("No se pudo iniciar la partida".into()); return; }
                        let mut mine = cards.to_vec();
                        let mut theirs = pcards;
                        mine.truncate(rules.deck_max);
                        theirs.truncate(rules.deck_max);
                        *exit = LanExit::Battle(BattleView::new_net(0, link, [name.to_string(), pname], [mine, theirs], rules.clone(), seed));
                        return;
                    }
                } else if let (Some((pname, pcards)), Some((seed, r))) = (peer.clone(), start.clone()) {
                    let mut mine = cards.to_vec();
                    let mut theirs = pcards;
                    mine.truncate(r.deck_max);
                    theirs.truncate(r.deck_max);
                    *exit = LanExit::Battle(BattleView::new_net(1, link, [pname, name.to_string()], [theirs, mine], r, seed));
                    return;
                }
                self.stage = Stage::Handshake { link, host_side, peer, start, since };
            }
            other => { self.stage = other; let _ = waker; }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, t: &Theme, save: &Save, now: f64) -> LanExit {
        let ctx = ui.ctx().clone();
        let waker: Waker = { let c = ctx.clone(); Arc::new(move || c.request_repaint()) };
        let cards: Vec<Card> = save.deck.iter().filter_map(|n| save.cards.iter().find(|c| &c.name == n).cloned()).collect();
        let name = save.settings.player.clone();
        let mut exit = LanExit::None;

        self.step(&waker, &name, &cards, &save.settings.rules, now, &mut exit);
        if !matches!(exit, LanExit::None) { return exit; }
        if self.connect_requested {
            self.connect_requested = false;
            match parse_addr(&self.ip_text) {
                Some(a) => self.start_connect(a, &waker),
                None => self.error = Some("IP inválida. Ejemplo: 192.168.1.20".into()),
            }
        }
        ctx.request_repaint_after(Duration::from_millis(400));

        let mut cmd = Cmd::None;
        if back_row(ui, t, "Multijugador Wi-Fi") { cmd = Cmd::Back; }
        if let Some(e) = &self.error { ui.label(RichText::new(format!("⚠ {e}")).size(14.0).color(t.bad)); }
        let deck_ok = cards.len() >= 3;

        match &self.stage {
            Stage::Menu => {
                small(ui, t, "Los dos teléfonos deben estar en el mismo Wi-Fi (o uno compartiendo su punto de acceso).");
                small(ui, t, &format!("Se juega con tu mazo de «Contra la IA»: {} cartas (mínimo 3). Cada partida usa las reglas del anfitrión.", cards.len()));
                ui.add_space(8.0);
                if !deck_ok { ui.label(RichText::new("Arma tu mazo primero (Jugar contra la IA, elegir cartas).").size(14.0).color(t.bad)); }
                let w = ui.available_width();
                if button(ui, "🏠  Crear sala (anfitrión)", w, 56.0, t.accent, Color32::WHITE, deck_ok).clicked() { cmd = Cmd::Host; }
                if button(ui, "🔎  Buscar salas cercanas", w, 52.0, t.panel2, t.text, deck_ok).clicked() { cmd = Cmd::Search; }
                if button(ui, "⌨  Conectar por IP", w, 52.0, t.panel2, t.text, deck_ok).clicked() { cmd = Cmd::EnterIp; }
            }
            Stage::Hosting(h) => {
                text(ui, t, "Sala abierta. Esperando a un rival…", 18.0);
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 14.0, t.panel);
                let main = h.ips.first().map(|i| format!("{i}:{}", h.port)).unwrap_or_else(|| "(no se detectó la IP)".into());
                ui.painter().text(rect.center() + vec2(0.0, -14.0), Align2::CENTER_CENTER, main, font(26.0), t.accent);
                ui.painter().text(rect.center() + vec2(0.0, 20.0), Align2::CENTER_CENTER, "Tu rival puede buscarte o escribir esta IP", font(13.0), t.text2);
                if h.ips.len() > 1 {
                    let others: Vec<String> = h.ips.iter().skip(1).map(|i| i.to_string()).collect();
                    small(ui, t, &format!("Otras IP de este teléfono: {}", others.join(" · ")));
                }
                small(ui, t, "Si no te encuentra solo, dile esa IP y que use «Conectar por IP».");
                if secondary(ui, t, "Cancelar") { cmd = Cmd::Cancel; }
            }
            Stage::Searching(res) => match res {
                Err(e) => {
                    ui.label(RichText::new(format!("No se pudo buscar salas: {e}")).size(14.0).color(t.bad));
                    small(ui, t, "Usa «Conectar por IP» en su lugar.");
                    if secondary(ui, t, "Volver") { cmd = Cmd::Cancel; }
                }
                Ok(b) => {
                    text(ui, t, "Buscando salas en tu red…", 18.0);
                    let rooms = b.rooms();
                    if rooms.is_empty() { small(ui, t, "Aún no aparece ninguna. El anfitrión debe tener la sala abierta."); }
                    for r in rooms {
                        let (rect, resp) = tile(ui, 66.0, t.panel);
                        ui.painter().text(rect.left_top() + vec2(16.0, 22.0), Align2::LEFT_CENTER, format!("🏠  {}", r.name), font(18.0), t.text);
                        ui.painter().text(rect.left_top() + vec2(16.0, 47.0), Align2::LEFT_CENTER, r.addr.to_string(), font(13.0), t.text2);
                        ui.painter().text(rect.right_center() + vec2(-16.0, 0.0), Align2::RIGHT_CENTER, "Unirse ›", font(16.0), t.accent);
                        if resp.clicked() { cmd = Cmd::Join(r.addr); }
                    }
                    if secondary(ui, t, "Cancelar") { cmd = Cmd::Cancel; }
                }
            },
            Stage::Connecting { addr, .. } => {
                text(ui, t, &format!("Conectando con {addr}…"), 18.0);
                if secondary(ui, t, "Cancelar") { cmd = Cmd::Cancel; }
            }
            Stage::Handshake { .. } => {
                text(ui, t, "Conectado. Intercambiando mazos…", 18.0);
                if secondary(ui, t, "Cancelar") { cmd = Cmd::Cancel; }
            }
        }

        match cmd {
            Cmd::None => {}
            Cmd::Back => { self.stage = Stage::Menu; return LanExit::Back; }
            Cmd::Cancel => { self.error = None; self.stage = Stage::Menu; }
            Cmd::Host => {
                self.error = None;
                match Host::start(&format!("{name}"), GAME_PORT, waker.clone()) {
                    Ok(h) => self.stage = Stage::Hosting(h),
                    Err(e) => self.error = Some(format!("No se pudo abrir la sala: {e}")),
                }
            }
            Cmd::Search => {
                self.error = None;
                self.stage = Stage::Searching(Browser::start(waker.clone()).map_err(|e| e.to_string()));
            }
            Cmd::EnterIp => { self.want_ip = true; }
            Cmd::Join(addr) => self.start_connect(addr, &waker),
        }
        LanExit::None
    }
}
