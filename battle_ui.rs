//! Pantalla de batalla: dibuja el estado de `Battle`, recoge toques y da ritmo a la IA.
//! Todo cambio de reglas pasa por `Battle::act`; aquí solo se anima y se muestra.

use crate::ai::{decide, pick_deploy};
use crate::cards::*;
use crate::game::*;
use crate::net::{Link, NetEvent};
use crate::store::Save;
use crate::ui::{aff_color, art_color, bar, button, font, paint_button, primary, secondary, skills_line, tile, Theme};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, Ui};
use std::time::Duration;

pub enum BattleExit { None, Home, Rematch, Abandon }

struct FloatText { pk: usize, text: String, kind: Fk, t0: f64, lane: usize }

struct NetState { link: Link, lost: Option<String>, desync: bool }

pub struct BattleView {
    pub battle: Battle,
    /// Mi índice de jugador (0 en solitario; 0 ó 1 en red).
    pub me: usize,
    net: Option<NetState>,
    diff: Difficulty,
    rng: Rng,
    floats: Vec<FloatText>,
    log: Vec<(String, Lk)>,
    dice: Option<(usize, u8, f64)>,
    shake: [(f64, bool); 2],
    ai_next: f64,
    started: bool,
    ai_turn_seen: u32,
    ai_actions: u32,
    info: Option<usize>,
    confirm_exit: bool,
    toast: Option<(String, f64)>,
}

impl BattleView {
    pub fn new(save: &Save, seed: u64) -> BattleView {
        let mut rng = Rng::new(seed ^ 0x5151_A3A3);
        let mine: Vec<Card> = save.deck.iter().filter_map(|n| save.cards.iter().find(|c| &c.name == n).cloned()).collect();
        let n = mine.len().max(3);
        let mut pool = save.cards.clone();
        rng.shuffle(&mut pool);
        let mut theirs: Vec<Card> = pool.into_iter().take(n).collect();
        while theirs.len() < n && !save.cards.is_empty() {
            theirs.push(save.cards[rng.below(save.cards.len() as u32) as usize].clone());
        }
        let diff = save.settings.difficulty;
        let mut battle = Battle::new(
            save.settings.rules.clone(),
            (save.settings.player.clone(), mine, Some(0)),
            (format!("IA · {}", diff.name()), theirs, None),
            seed,
        );
        battle.human = Some(0);
        battle.nightmare = diff == Difficulty::Nightmare;
        let mut bv = BattleView {
            battle, me: 0, net: None, diff, rng, floats: Vec::new(), log: Vec::new(), dice: None, shake: [(-10.0, false); 2],
            ai_next: 0.0, started: false, ai_turn_seen: 0, ai_actions: 0, info: None, confirm_exit: false, toast: None,
        };
        bv.log.push(("¡Comienza la batalla! Elige tu carta inicial.".to_string(), Lk::Sys));
        bv
    }

    /// Partida en red: los dos teléfonos construyen el mismo `Battle` (mismos mazos y semilla).
    pub fn new_net(me: usize, link: Link, names: [String; 2], decks: [Vec<Card>; 2], rules: Rules, seed: u64) -> BattleView {
        let [n0, n1] = names;
        let [d0, d1] = decks;
        let battle = Battle::new(rules, (n0, d0, Some(0)), (n1, d1, Some(0)), seed);
        let mut bv = BattleView {
            battle, me, net: Some(NetState { link, lost: None, desync: false }), diff: Difficulty::Normal, rng: Rng::new(seed ^ 0x77),
            floats: Vec::new(), log: Vec::new(), dice: None, shake: [(-10.0, false); 2], ai_next: 0.0, started: false, ai_turn_seen: 0, ai_actions: 0,
            info: None, confirm_exit: false, toast: None,
        };
        bv.log.push(("¡Comienza la partida en red! Elige tu carta inicial.".to_string(), Lk::Sys));
        bv
    }

    pub fn is_net(&self) -> bool { self.net.is_some() }
    fn foe(&self) -> usize { 1 - self.me }

    /// Abre o cierra la confirmación de abandono (botón «Atrás» de Android).
    pub fn toggle_exit(&mut self) {
        if self.battle.over { return; }
        self.info = None;
        self.confirm_exit = !self.confirm_exit;
    }

    fn toast(&mut self, m: impl Into<String>, now: f64) { self.toast = Some((m.into(), now + 1.8)); }

    // ── Lógica de ritmo (sin reglas) ──
    fn tick(&mut self, now: f64) {
        if !self.started { self.started = true; self.ai_next = now + 0.8; }
        if let Some(n) = self.net.as_mut() {
            let me = self.me;
            for ev in n.link.poll() {
                if n.desync { break; }
                match ev {
                    NetEvent::Act { pk, action, hash } => {
                        if pk == me { continue; } // el rival nunca puede actuar por mí
                        let applied = self.battle.act(pk, action).is_ok();
                        let same = matches!(action, Action::Deploy(_)) || self.battle.state_hash() == hash;
                        if !applied || !same { n.desync = true; }
                    }
                    NetEvent::Bye => { if !self.battle.over { n.lost = Some("Tu rival abandonó la partida".into()); } }
                    NetEvent::Lost(m) => { if !self.battle.over { n.lost = Some(m); } }
                    _ => {}
                }
            }
            return;
        }
        let ai = self.foe();
        if self.battle.over || now < self.ai_next { return; }
        if self.battle.deploying {
            if self.battle.must_deploy(ai) {
                let i = pick_deploy(&self.battle, ai, self.diff, &mut self.rng);
                let _ = self.battle.act(ai, Action::Deploy(i));
                self.ai_next = now + 0.6;
            }
            return;
        }
        if self.battle.turn == ai {
            // Defensa en profundidad: ningún turno de la IA puede alargarse sin límite.
            if self.ai_turn_seen != self.battle.turn_num { self.ai_turn_seen = self.battle.turn_num; self.ai_actions = 0; }
            self.ai_actions += 1;
            let a = if self.ai_actions > 60 { Action::Pass } else { decide(&self.battle, ai, self.diff, &mut self.rng) };
            if self.battle.act(ai, a).is_err() { let _ = self.battle.act(ai, Action::Pass); }
            self.ai_next = now + match a { Action::Pass | Action::Charge => 0.6, Action::Attack => 1.1, _ => 0.95 };
        }
    }

    fn drain(&mut self, now: f64) {
        for ev in self.battle.take_events() {
            match ev {
                Ev::Log(s, k) => { self.log.push((s, k)); if self.log.len() > 60 { self.log.remove(0); } }
                Ev::Float(pk, text, kind) => {
                    let lane = self.floats.iter().filter(|f| f.pk == pk && now - f.t0 < 0.6).count();
                    self.floats.push(FloatText { pk, text, kind, t0: now + lane as f64 * 0.18, lane });
                }
                Ev::Dice(pk, r) => self.dice = Some((pk, r, now)),
                Ev::Shake(pk, crit) => self.shake[pk] = (now, crit),
                Ev::Over => {}
            }
        }
        self.floats.retain(|f| now - f.t0 < 1.4);
    }

    fn human_act(&mut self, a: Action, now: f64) {
        match self.battle.act(self.me, a) {
            Ok(()) => {
                if let Some(n) = self.net.as_mut() {
                    // Los despliegues pueden ocurrir a la vez en los dos teléfonos: no se verifican por huella.
                    let h = if matches!(a, Action::Deploy(_)) { 0 } else { self.battle.state_hash() };
                    if let Err(e) = n.link.send_act(self.me, a, h) { n.lost = Some(format!("No se pudo enviar: {e}")); }
                } else if matches!(a, Action::Pass | Action::Charge) {
                    self.ai_next = self.ai_next.max(now + 0.8);
                }
            }
            Err(m) => self.toast(m, now),
        }
    }

    // ── Entrada por fotograma ──
    pub fn show(&mut self, ui: &mut Ui, t: &Theme, now: f64) -> BattleExit {
        self.tick(now);
        self.drain(now);
        let mut exit = BattleExit::None;
        let net_msg = self.net.as_ref().and_then(|n| if n.desync { Some(("Partida desincronizada", "Los dos teléfonos dejaron de coincidir (¿versiones distintas de la app?). Vuelvan a crear la sala.".to_string())) } else if self.battle.over { None } else { n.lost.clone().map(|m| ("Conexión perdida", m)) });
        if let Some((title, msg)) = net_msg { return self.show_net_msg(ui, t, title, &msg); }
        if self.battle.over { exit = self.show_result(ui, t); }
        else if self.confirm_exit { exit = self.show_confirm(ui, t); }
        else if let Some(pk) = self.info { self.show_info(ui, t, pk); }
        else if self.battle.must_deploy(self.me) { self.show_deploy(ui, t, now); }
        else { self.show_main(ui, t, now); }
        self.drain(now);
        if let Some((m, until)) = self.toast.clone() {
            if now < until {
                let full = ui.ctx().content_rect();
                let p = ui.painter();
                let g = p.layout_no_wrap(m, font(15.0), Color32::WHITE);
                let r = Rect::from_center_size(pos2(full.center().x, full.bottom() - 250.0), g.size() + vec2(28.0, 20.0));
                p.rect_filled(r, 14.0, Color32::from_rgba_unmultiplied(20, 20, 30, 240));
                p.rect_stroke(r, 14.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
                p.galley(r.min + vec2(14.0, 10.0), g, Color32::WHITE);
            } else { self.toast = None; }
        }
        let busy = !self.floats.is_empty() || (!self.battle.over && (self.battle.turn == self.foe() || self.battle.deploying))
            || self.toast.is_some() || self.dice.map(|d| now - d.2 < 1.2).unwrap_or(false)
            || (self.battle.turn == self.me && self.battle.p[self.me].pa == 0);
        if busy { ui.ctx().request_repaint_after(Duration::from_millis(33)); }
        exit
    }

    // ── Pantalla principal de batalla ──
    fn show_main(&mut self, ui: &mut Ui, t: &Theme, now: f64) {
        let area = ui.available_rect_before_wrap();
        ui.allocate_rect(area, Sense::hover());
        let gap = 6.0;
        let top_h = 40.0;
        let info_h = 26.0;
        let log_h = 66.0;
        let btn_h = 58.0;
        let act_h = 3.0 * btn_h + 2.0 * gap;
        let fixed = top_h + 2.0 * info_h + log_h + act_h + gap * 6.0;
        let card_h = ((area.height() - fixed) / 2.0).clamp(104.0, 200.0);
        let mut y = area.top();
        let w = area.width();
        let x = area.left();

        // Barra superior
        let r_exit = Rect::from_min_size(pos2(x, y), vec2(96.0, top_h));
        let resp = ui.interact(r_exit, ui.scope_id().with("exit"), Sense::click());
        paint_button(ui, r_exit, &resp, "☰ Salir", t.panel2, t.text, true);
        if resp.clicked() { self.confirm_exit = true; }
        let my_turn = self.battle.turn == self.me;
        let turn_txt = if my_turn { format!("Turno {} · ¡Tu turno!", self.battle.turn_num) } else { format!("Turno {} · Turno {}…", self.battle.turn_num, if self.net.is_some() { "de tu rival" } else { "de la IA" }) };
        ui.painter().text(pos2(x + w - 4.0, y + top_h / 2.0), Align2::RIGHT_CENTER, turn_txt, font(15.0), if my_turn { t.accent } else { t.text2 });
        y += top_h + gap;

        // Rival
        self.player_row(ui, t, Rect::from_min_size(pos2(x, y), vec2(w, info_h)), self.foe());
        y += info_h + gap;
        let opp_rect = Rect::from_min_size(pos2(x, y), vec2(w, card_h));
        self.fighter_card(ui, t, opp_rect, self.foe(), now);
        y += card_h + gap;

        // Registro + dado
        let log_rect = Rect::from_min_size(pos2(x, y), vec2(w, log_h));
        self.log_panel(ui, t, log_rect, now);
        y += log_h + gap;

        // Jugador
        let my_rect = Rect::from_min_size(pos2(x, y), vec2(w, card_h));
        self.fighter_card(ui, t, my_rect, self.me, now);
        y += card_h + gap;
        self.player_row(ui, t, Rect::from_min_size(pos2(x, y), vec2(w, info_h)), self.me);
        y += info_h + gap;

        self.action_grid(ui, t, Rect::from_min_size(pos2(x, y), vec2(w, act_h)), btn_h, gap, now);
        self.draw_floats(ui, opp_rect, my_rect, now);
    }

    fn player_row(&self, ui: &Ui, t: &Theme, rect: Rect, pk: usize) {
        let p = &self.battle.p[pk];
        let mut s = format!("{}   ⚡ {} PA   🃏 mano {} · mazo {}", p.name, p.pa, p.hand.len(), p.deck.len());
        if p.shield_on { s += "   🛡 escudo activo"; }
        ui.painter().text(pos2(rect.left() + 4.0, rect.center().y), Align2::LEFT_CENTER, s, font(14.0), if pk == self.battle.turn { t.accent } else { t.text2 });
    }

    fn fighter_card(&mut self, ui: &mut Ui, t: &Theme, rect: Rect, pk: usize, now: f64) {
        let (t0, crit) = self.shake[pk];
        let dt = now - t0;
        let dx = if dt >= 0.0 && dt < 0.35 { (dt * 70.0).sin() as f32 * 7.0 * (1.0 - (dt / 0.35) as f32) * if crit { 1.6 } else { 1.0 } } else { 0.0 };
        let rect = rect.translate(vec2(dx, 0.0));
        let resp = ui.interact(rect, ui.scope_id().with(("fc", pk)), Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, 14.0, t.panel);
        match self.battle.f(pk) {
            None => { p.text(rect.center(), Align2::CENTER_CENTER, "Sin carta en campo", font(16.0), t.text2); }
            Some(f) => {
                let hit = dt >= 0.0 && dt < 0.25;
                if hit { p.rect_filled(rect, 14.0, Color32::from_rgba_unmultiplied(255, 60, 60, 40)); }
                p.rect_stroke(rect, 14.0, Stroke::new(2.5, aff_color(f.card.aff)), StrokeKind::Inside);
                let art = (rect.height() * 0.40).min(60.0);
                p.text(pos2(rect.left() + art * 0.8 + 8.0, rect.top() + rect.height() * 0.34), Align2::CENTER_CENTER, &f.card.art, font(art), art_color(f.card.aff, t));
                let x0 = rect.left() + art * 1.6 + 14.0;
                p.text(pos2(x0, rect.top() + 18.0), Align2::LEFT_CENTER, &f.card.name, font(18.0), t.text);
                p.text(pos2(x0, rect.top() + 40.0), Align2::LEFT_CENTER, format!("{} {}   ⚔ {}   🛡 {:.0} %", f.card.aff.icon(), f.card.aff.name(), f.atk, f.def_pct), font(13.0), t.text2);
                p.text(pos2(x0, rect.top() + 60.0), Align2::LEFT_CENTER, skills_line(&f.card), font(14.0), t.text);
                let st = status_text(f);
                if !st.is_empty() { p.text(pos2(rect.left() + 12.0, rect.bottom() - 50.0), Align2::LEFT_CENTER, st, font(14.0), t.text); }
                if f.aegis > 0 {
                    let r = Rect::from_min_size(pos2(rect.left() + 10.0, rect.bottom() - 38.0), vec2(rect.width() - 20.0, 8.0));
                    bar(ui, r, f.aegis as f32 / f.aegis_max.max(1) as f32, t.blue, t.panel2);
                    ui.painter().text(pos2(r.right(), r.top() - 9.0), Align2::RIGHT_CENTER, format!("🛡 {}", f.aegis), font(11.0), t.blue);
                }
                let r = Rect::from_min_size(pos2(rect.left() + 10.0, rect.bottom() - 26.0), vec2(rect.width() - 20.0, 16.0));
                let fr = f.hp_frac();
                let col = if fr > 0.5 { t.good } else if fr > 0.25 { Color32::from_rgb(240, 180, 40) } else { t.bad };
                bar(ui, r, fr, col, t.panel2);
                ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("{} / {}", f.hp, f.max_hp), font(12.0), Color32::WHITE);
            }
        }
        if resp.clicked() && self.battle.f(pk).is_some() { self.info = Some(pk); }
    }

    fn log_panel(&self, ui: &Ui, t: &Theme, rect: Rect, now: f64) {
        ui.painter().rect_filled(rect, 12.0, t.panel);
        let clip = ui.painter_at(rect.shrink(2.0));
        let p = ui.painter();
        let mut y = rect.bottom() - 6.0;
        for (i, (s, k)) in self.log.iter().rev().enumerate() {
            let col = log_color(*k, t).gamma_multiply((1.0 - i as f32 * 0.3).max(0.35));
            let g = clip.layout(s.clone(), font(13.0), col, rect.width() - 84.0);
            y -= g.size().y;
            if y < rect.top() - 2.0 { break; }
            clip.galley(pos2(rect.left() + 10.0, y), g, col);
            y -= 3.0;
        }
        if let Some((pk, r, t0)) = self.dice {
            let age = now - t0;
            if age < 1.6 {
                let c = pos2(rect.right() - 34.0, rect.center().y);
                let wob = if age < 0.35 { ((age * 40.0).sin() as f32) * 3.0 } else { 0.0 };
                let col = match r { 1 => t.bad, 6 => Color32::from_rgb(240, 190, 40), _ => t.panel2 };
                p.rect_filled(Rect::from_center_size(c + vec2(wob, 0.0), vec2(48.0, 48.0)), 10.0, col);
                p.text(c + vec2(wob, 0.0), Align2::CENTER_CENTER, r.to_string(), font(28.0), Color32::WHITE);
                p.text(c + vec2(0.0, 33.0), Align2::CENTER_CENTER, if pk == self.me { "tú" } else if self.net.is_some() { "rival" } else { "IA" }, font(10.0), t.text2);
            }
        }
    }

    fn action_grid(&mut self, ui: &mut Ui, t: &Theme, rect: Rect, bh: f32, gap: f32, now: f64) {
        let me = self.battle.f(self.me).cloned();
        let b = &self.battle;
        let r = &b.rules;
        let p = &b.p[self.me];
        let mut specs: Vec<(Action, String, String, Color32)> = Vec::new();
        specs.push((Action::Attack, "⚔ Atacar".into(), "1 PA".into(), t.bad.gamma_multiply(0.8)));
        for slot in 0..2 {
            let (name, sub) = match &me {
                Some(f) if f.card.skill_at(slot) != Skill::None => {
                    let s = f.card.skill_at(slot);
                    (format!("{} {}", s.icon(), fit(s.name(), 11)), format!("{} PA", f.card.skill_pa(slot)))
                }
                _ => ("—".to_string(), "sin habilidad".to_string()),
            };
            specs.push((Action::Skill(slot), name, sub, t.blue.gamma_multiply(0.75)));
        }
        specs.push((Action::Swap, "🔄 Cambiar".into(), format!("{} PA", r.swap_min), t.panel2));
        specs.push((Action::Shield, "🛡 Escudo".into(), format!("1 PA · {}", r.shield_max.saturating_sub(p.shield_used)), t.panel2));
        specs.push((Action::Joker, "🃏 Comodín".into(), format!("gratis · {}", r.joker_max.saturating_sub(p.joker_used)), t.panel2));
        specs.push((Action::Heal, "💚 Curar".into(), format!("gratis · {}", r.heal_max.saturating_sub(p.heal_used)), t.panel2));
        specs.push((Action::Charge, "⚡ Cargar".into(), "+4 PA acum.".into(), Color32::from_rgb(160, 110, 30)));
        let pulse = b.turn == self.me && p.pa == 0;
        let pass_fill = if pulse && ((now * 4.0).sin() > 0.0) { t.good } else { t.good.gamma_multiply(0.55) };
        specs.push((Action::Pass, "➡ Pasar".into(), "terminar turno".into(), pass_fill));
        let bw = (rect.width() - 2.0 * gap) / 3.0;
        let mut pressed: Option<Action> = None;
        for (i, (act, name, sub, fill)) in specs.iter().enumerate() {
            let (col, row) = (i % 3, i / 3);
            let br = Rect::from_min_size(pos2(rect.left() + col as f32 * (bw + gap), rect.top() + row as f32 * (bh + gap)), vec2(bw, bh));
            let resp = ui.interact(br, ui.scope_id().with(("act", i)), Sense::click());
            let ok = self.battle.legal(self.me, *act).is_ok();
            paint_button(ui, br, &resp, "", *fill, Color32::WHITE, ok);
            let tc = if ok { Color32::WHITE } else { Color32::from_white_alpha(120) };
            ui.painter().text(br.center() + vec2(0.0, -9.0), Align2::CENTER_CENTER, name, font(14.5), tc);
            ui.painter().text(br.center() + vec2(0.0, 11.0), Align2::CENTER_CENTER, sub, font(11.5), tc.gamma_multiply(0.8));
            if resp.clicked() { pressed = Some(*act); }
        }
        if let Some(a) = pressed { self.human_act(a, now); }
    }

    fn draw_floats(&self, ui: &Ui, opp: Rect, me: Rect, now: f64) {
        for f in &self.floats {
            let age = (now - f.t0) as f32;
            if age < 0.0 { continue; }
            let base = if f.pk == self.foe() { opp } else { me };
            let col = float_color(f.kind);
            let a = (1.0 - age / 1.4).clamp(0.0, 1.0);
            let size = if f.kind == Fk::Crit { 30.0 } else { 24.0 };
            let off = vec2(((f.lane % 3) as f32 - 1.0) * 46.0, -age * 46.0 - 6.0);
            let pos = base.center() + off;
            ui.painter().text(pos + vec2(1.5, 1.5), Align2::CENTER_CENTER, &f.text, font(size), Color32::from_black_alpha((a * 200.0) as u8));
            ui.painter().text(pos, Align2::CENTER_CENTER, &f.text, font(size), col.gamma_multiply(a));
        }
    }

    // ── Elegir carta a desplegar ──
    fn show_deploy(&mut self, ui: &mut Ui, t: &Theme, now: f64) {
        let swap = self.battle.f(self.me).is_none() && self.battle.turn_num > 1;
        ui.label(RichText::new(if swap { "Elige la carta de relevo" } else { "Elige tu carta" }).size(24.0).strong().color(t.accent));
        if let Some(f) = self.battle.f(self.foe()) {
            ui.label(RichText::new(format!("Rival en campo: {} {} {} · ❤ {}/{} · ⚔ {}", f.card.art, f.card.name, f.card.aff.icon(), f.hp, f.max_hp, f.atk)).size(14.0).color(t.text2));
        }
        let hand: Vec<Fighter> = self.battle.p[self.me].hand.clone();
        let mut pick: Option<usize> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (i, f) in hand.iter().enumerate() {
                let (rect, resp) = tile(ui, 92.0, t.panel);
                let p = ui.painter();
                p.rect_stroke(rect, 12.0, Stroke::new(2.0, aff_color(f.card.aff)), StrokeKind::Inside);
                p.text(rect.left_center() + vec2(34.0, 0.0), Align2::CENTER_CENTER, &f.card.art, font(40.0), art_color(f.card.aff, t));
                p.text(rect.left_top() + vec2(76.0, 20.0), Align2::LEFT_CENTER, format!("{}  {}", f.card.name, f.card.aff.icon()), font(18.0), t.text);
                p.text(rect.left_top() + vec2(76.0, 44.0), Align2::LEFT_CENTER, format!("❤ {}/{}   ⚔ {}", f.hp, f.max_hp, f.atk), font(14.0), t.text2);
                p.text(rect.left_top() + vec2(76.0, 68.0), Align2::LEFT_CENTER, skills_line(&f.card), font(14.0), t.text);
                if resp.clicked() { pick = Some(i); }
            }
        });
        if let Some(i) = pick { self.human_act(Action::Deploy(i), now); }
    }

    // ── Ficha detallada de una carta ──
    fn show_info(&mut self, ui: &mut Ui, t: &Theme, pk: usize) {
        let Some(f) = self.battle.f(pk).cloned() else { self.info = None; return; };
        if button(ui, "‹ Cerrar", 100.0, 42.0, t.panel2, t.text, true).clicked() { self.info = None; return; }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new(format!("{}  {}", f.card.art, f.card.name)).size(26.0).strong().color(t.accent));
            ui.label(RichText::new(format!("{} {} · ❤ {}/{} · ⚔ {} · defensa extra {:.2} %", f.card.aff.icon(), f.card.aff.name(), f.hp, f.max_hp, f.atk, f.def_pct)).size(14.5).color(t.text));
            let st = status_text(&f);
            if !st.is_empty() { ui.label(RichText::new(format!("Estados: {st}")).size(14.5).color(t.text)); }
            if f.aegis > 0 { ui.label(RichText::new(format!("🛡 Égida: {}/{}", f.aegis, f.aegis_max)).size(14.5).color(t.blue)); }
            ui.add_space(8.0);
            for slot in 0..2 {
                let s = f.card.skill_at(slot);
                if s == Skill::None { continue; }
                ui.label(RichText::new(format!("{} {}  ·  {} PA", s.icon(), s.name(), f.card.skill_pa(slot))).size(16.0).strong().color(t.text));
                ui.label(RichText::new(s.desc()).size(13.5).color(t.text2));
                ui.add_space(4.0);
            }
            if f.card.passive != Passive::None {
                ui.label(RichText::new(format!("{} {}", f.card.passive.icon(), f.card.passive.name())).size(16.0).strong().color(t.text));
                ui.label(RichText::new(f.card.passive.desc()).size(13.5).color(t.text2));
            }
        });
    }

    fn show_net_msg(&mut self, ui: &mut Ui, t: &Theme, title: &str, msg: &str) -> BattleExit {
        let mut exit = BattleExit::None;
        ui.add_space(70.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(title).size(28.0).strong().color(t.bad));
            ui.add_space(6.0);
            ui.label(RichText::new(msg).size(15.0).color(t.text2));
        });
        ui.add_space(24.0);
        if primary(ui, t, "Volver al inicio", true) { exit = BattleExit::Home; }
        exit
    }

    fn show_confirm(&mut self, ui: &mut Ui, t: &Theme) -> BattleExit {
        let mut exit = BattleExit::None;
        ui.add_space(60.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("¿Abandonar la partida?").size(26.0).strong().color(t.accent));
            ui.label(RichText::new("Contará como derrota.").size(15.0).color(t.text2));
        });
        ui.add_space(20.0);
        if primary(ui, t, "Seguir jugando", true) { self.confirm_exit = false; }
        let w = ui.available_width();
        if button(ui, "Abandonar", w, 52.0, t.bad, Color32::WHITE, true).clicked() {
            if let Some(n) = self.net.as_mut() { n.link.send_bye(); }
            exit = BattleExit::Abandon;
        }
        exit
    }

    fn show_result(&mut self, ui: &mut Ui, t: &Theme) -> BattleExit {
        let mut exit = BattleExit::None;
        let (title, col, sub) = match self.battle.winner {
            Some(w) if w == self.me => ("¡VICTORIA!", Color32::from_rgb(240, 190, 40), "Derrotaste a todas las cartas rivales."),
            Some(_) => ("DERROTA", t.bad, "Te quedaste sin cartas."),
            None => ("EMPATE", t.text2, "Ambos jugadores se quedaron sin cartas."),
        };
        ui.add_space(70.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(title).size(44.0).strong().color(col));
            ui.label(RichText::new(sub).size(15.0).color(t.text2));
            ui.label(RichText::new(if self.net.is_some() { format!("Duración: {} turnos · Partida en red", self.battle.turn_num) } else { format!("Duración: {} turnos · Dificultad: {}", self.battle.turn_num, self.diff.name()) }).size(14.0).color(t.text2));
        });
        ui.add_space(30.0);
        if self.net.is_none() && primary(ui, t, "⚔  Revancha", true) { exit = BattleExit::Rematch; }
        if secondary(ui, t, "Inicio") { exit = BattleExit::Home; }
        exit
    }
}

fn fit(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}

fn status_text(f: &Fighter) -> String {
    let mut v: Vec<String> = Vec::new();
    if f.shield { v.push("🛡".into()); }
    if f.barrier > 0 { v.push(format!("🔵{}", f.barrier)); }
    if f.shield_dice > 0 { v.push(format!("🎲{}", f.shield_dice)); }
    if f.buff { v.push("💪".into()); }
    if f.sacrifice { v.push("💉".into()); }
    if f.vamp_next { v.push("😈".into()); }
    if f.decoy { v.push("🎩".into()); }
    if f.hv > 0 { v.push(format!("🌿{}", f.hv)); }
    if f.fire > 0 { v.push(format!("🔥{}", f.fire)); }
    if f.poison > 0 { v.push(format!("☠{}", f.poison)); }
    if f.bleed > 0 { v.push(format!("✂{}", f.bleed)); }
    if f.regen > 0 { v.push(format!("💛{}", f.regen)); }
    if f.frozen { v.push("❄".into()); }
    if f.stun { v.push("⚡".into()); }
    if f.asleep { v.push("😴".into()); }
    if f.armor_broken { v.push("⚒".into()); }
    if f.surge_penalty { v.push("⚠".into()); }
    v.join(" ")
}

fn log_color(k: Lk, t: &Theme) -> Color32 {
    match k {
        Lk::Sys => t.text2,
        Lk::Dmg => Color32::from_rgb(255, 140, 140),
        Lk::Crit => Color32::from_rgb(255, 205, 80),
        Lk::Heal => Color32::from_rgb(120, 230, 140),
        Lk::Miss => Color32::from_rgb(190, 190, 200),
        Lk::Freeze => Color32::from_rgb(130, 215, 255),
    }
}

fn float_color(k: Fk) -> Color32 {
    match k {
        Fk::Dmg => Color32::from_rgb(255, 105, 105),
        Fk::Crit => Color32::from_rgb(255, 200, 60),
        Fk::Heal => Color32::from_rgb(110, 235, 135),
        Fk::Miss => Color32::from_rgb(200, 200, 210),
        Fk::Frozen => Color32::from_rgb(130, 215, 255),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simula el ritmo real (IA con retardos, despliegues, cambios de carta) sin dibujar nada.
    #[test]
    fn partida_completa_contra_ia_con_ritmo() {
        let mut save = Save::default();
        for (n, diff) in Difficulty::ALL.iter().enumerate() {
            save.settings.difficulty = *diff;
            for seed in 0..4u64 {
                let mut bv = BattleView::new(&save, seed * 31 + n as u64);
                let mut now = 0.0;
                let mut guard = 0;
                while !bv.battle.over && guard < 40000 {
                    guard += 1;
                    now += 0.1;
                    bv.tick(now);
                    bv.drain(now);
                    if bv.battle.over { break; }
                    if bv.battle.must_deploy(bv.me) {
                        bv.human_act(Action::Deploy(0), now);
                    } else if !bv.battle.deploying && bv.battle.turn == bv.me {
                        let low = bv.battle.f(bv.me).map(|f| f.hp_frac() < 0.3).unwrap_or(false);
                        let a = if low && bv.battle.legal(bv.me, Action::Swap).is_ok() { Action::Swap }
                            else if bv.battle.legal(bv.me, Action::Skill(0)).is_ok() && guard % 3 == 0 { Action::Skill(0) }
                            else if bv.battle.legal(bv.me, Action::Attack).is_ok() { Action::Attack }
                            else { Action::Pass };
                        bv.human_act(a, now);
                    }
                }
                assert!(bv.battle.over, "no terminó: dificultad {} semilla {} (turno {})", diff.name(), seed, bv.battle.turn_num);
                assert!(bv.log.len() > 3);
            }
        }
    }

    /// Dos pantallas de batalla conectadas por TCP real juegan una partida entera con el ritmo real.
    #[test]
    fn partida_en_red_entre_dos_vistas() {
        for seed in 0..8u64 { red_una_partida(seed); }
    }

    fn red_una_partida(seed: u64) {
        use crate::net::{Host, Link};
        use std::sync::Arc;
        use std::time::Duration;
        let waker: crate::net::Waker = Arc::new(|| {});
        let host = Host::start("A", 0, waker.clone()).unwrap();
        let addr = format!("127.0.0.1:{}", host.port).parse().unwrap();
        let lg = Link::connect(addr, waker).unwrap();
        let lh = loop { if let Some(l) = host.poll() { break l; } std::thread::sleep(Duration::from_millis(5)); };
        let save = Save::default();
        let n = save.cards.len();
        let d0: Vec<Card> = (0..5).map(|i| save.cards[(i + seed as usize) % n].clone()).collect();
        let d1: Vec<Card> = (0..5).map(|i| save.cards[(i * 2 + seed as usize + 3) % n].clone()).collect();
        let rules = Rules::default();
        let mut v0 = BattleView::new_net(0, lh, ["Ana".into(), "Beto".into()], [d0.clone(), d1.clone()], rules.clone(), 77 + seed);
        let mut v1 = BattleView::new_net(1, lg, ["Ana".into(), "Beto".into()], [d0, d1], rules, 77 + seed);
        let mut now = 0.0;
        let mut guard = 0;
        while !(v0.battle.over && v1.battle.over) && guard < 6000 {
            guard += 1;
            now += 0.05;
            for v in [&mut v0, &mut v1] {
                v.tick(now);
                v.drain(now);
                let me = v.me;
                if v.battle.over { continue; }
                let a = if v.battle.must_deploy(me) { Some(Action::Deploy(0)) }
                    else if !v.battle.deploying && v.battle.turn == me {
                        Some(if v.battle.legal(me, Action::Skill(0)).is_ok() && guard % 4 == 0 { Action::Skill(0) }
                            else if v.battle.legal(me, Action::Attack).is_ok() { Action::Attack } else { Action::Pass })
                    } else { None };
                if let Some(a) = a { v.human_act(a, now); }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(v0.battle.over && v1.battle.over, "la partida en red {seed} no terminó");
        assert_eq!(v0.battle.winner, v1.battle.winner);
        assert_eq!(v0.battle.state_hash(), v1.battle.state_hash());
        assert!(v0.net.as_ref().map(|n| !n.desync && n.lost.is_none()).unwrap());
        assert!(v1.net.as_ref().map(|n| !n.desync && n.lost.is_none()).unwrap());
    }
}
