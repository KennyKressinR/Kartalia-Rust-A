//! Motor de combate de Kartalia. Dominio puro y determinista (semilla propia):
//! sin interfaz, sin relojes y sin estado global. Cada acción indica QUIÉN actúa
//! (`pk`) y el motor valida contra el turno real, de modo que la IA y el jugador
//! nunca comparten banderas de "habilidad usada".

use crate::cards::*;

// ───────────────────────────── Utilidades ─────────────────────────────

/// Generador xorshift64* (suficiente para dados y mezclas, sin dependencias).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1) }
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x >> 12; x ^= x << 25; x ^= x >> 27;
        self.0 = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
    pub fn below(&mut self, n: u32) -> u32 { self.next_u32() % n.max(1) }
    pub fn chance(&mut self, p: f32) -> bool { (self.next_u32() as f32 / u32::MAX as f32) < p }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() { v.swap(i, self.below(i as u32 + 1) as usize); }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Difficulty { Easy, Normal, Hard, Extreme, Nightmare }

impl Difficulty {
    pub const ALL: [Difficulty; 5] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard, Difficulty::Extreme, Difficulty::Nightmare];
    pub fn name(self) -> &'static str {
        match self { Difficulty::Easy => "Fácil", Difficulty::Normal => "Normal", Difficulty::Hard => "Difícil", Difficulty::Extreme => "Extremo", Difficulty::Nightmare => "Pesadilla" }
    }
    pub fn id(self) -> &'static str {
        match self { Difficulty::Easy => "easy", Difficulty::Normal => "normal", Difficulty::Hard => "hard", Difficulty::Extreme => "extreme", Difficulty::Nightmare => "nightmare" }
    }
    pub fn from_id(s: &str) -> Difficulty { Difficulty::ALL.iter().copied().find(|d| d.id() == s).unwrap_or(Difficulty::Normal) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub pa_base: i32,
    pub pa_max: i32,
    pub swap_min: i32,
    pub deck_max: usize,
    pub joker_max: u8,
    pub heal_max: u8,
    pub heal_amount: i32,
    pub shield_max: u8,
}

impl Default for Rules {
    fn default() -> Self {
        Rules { pa_base: 4, pa_max: 10, swap_min: 2, deck_max: 10, joker_max: 3, heal_max: 3, heal_amount: 20, shield_max: 2 }
    }
}

// ───────────────────────────── Eventos hacia la UI ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lk { Sys, Dmg, Crit, Heal, Miss, Freeze }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fk { Dmg, Crit, Heal, Miss, Frozen }

#[derive(Clone, Debug)]
pub enum Ev {
    Log(String, Lk),
    Float(usize, String, Fk),
    Shake(usize, bool),
    Dice(usize, u8),
    Over,
}

// ───────────────────────────── Estado de combate ─────────────────────────────

#[derive(Clone, Debug, Default)]
pub struct Fighter {
    pub card: Card,
    pub hp: i32,
    pub max_hp: i32,
    pub atk: i32,
    pub def_pct: f32,
    pub shield: bool,
    pub shield_dice: i32,
    pub barrier: i32,
    pub barrier_t: i32,
    pub aegis: i32,
    pub aegis_max: i32,
    pub buff: bool,
    pub sacrifice: bool,
    pub stun: bool,
    pub frozen: bool,
    pub fire: i32,
    pub fire_per: i32,
    pub poison: i32,
    pub bleed: i32,
    pub bleed_base: i32,
    pub bleed_pct: i32,
    pub regen: i32,
    pub regen_per: i32,
    pub sac_regen: i32,
    pub asleep: bool,
    pub sleep_cool: bool,
    pub thaw_prot: bool,
    pub decoy: bool,
    pub surge_penalty: bool,
    pub armor_broken: bool,
    pub vamp_next: bool,
    pub joker_double: bool,
    pub used_skill2: bool,
    pub momentum: i32,
    pub swift_count: i32,
    pub rebirths: i32,
    pub res: i32,
    pub res_pa: bool,
    pub res_seq: u32,
    pub next_pa_bonus: i32,
    pub cursed_hit: Option<i32>,
    pub cursed_active: bool,
    pub hv: i32,
    pub rd: bool,
    pub ra: i32,
    pub swd: f32,
    pub swh: bool,
    pub uo: i32,
    pub ue: i32,
    pub mc: i32,
    pub mn: bool,
    pub sc: i32,
    pub rc: i32,
    pub dice_n: i32,
    pub fp_seq: u32,
    pub fp_n: i32,
    pub tk_seq: u32,
    pub tk_dmg: i32,
    pub th_seq: u32,
    pub th_dmg: i32,
    pub ls_seq: u32,
    pub ls_dmg: i32,
    pub imm_seq: u32,
    pub immo_done: bool,
}

impl Fighter {
    pub fn new(card: &Card) -> Fighter {
        let mut c = card.clone();
        normalize(&mut c);
        Fighter { hp: c.hp, max_hp: c.hp, atk: c.atk, def_pct: def_pct(&c), card: c, imm_seq: u32::MAX, ..Default::default() }
    }
    pub fn name(&self) -> &str { &self.card.name }
    pub fn passive(&self) -> Passive { self.card.passive }
    pub fn hp_frac(&self) -> f32 { self.hp as f32 / self.max_hp.max(1) as f32 }
    /// Limpia estados de combate (al volver a la mano, relevo o renacer).
    pub fn clear_status(&mut self) {
        self.shield = false; self.shield_dice = 0; self.barrier = 0; self.barrier_t = 0;
        self.buff = false; self.sacrifice = false; self.stun = false; self.frozen = false;
        self.fire = 0; self.fire_per = 0; self.poison = 0; self.bleed = 0; self.bleed_base = 0; self.bleed_pct = 0;
        self.regen = 0; self.regen_per = 0; self.sac_regen = 0; self.asleep = false;
        self.decoy = false; self.surge_penalty = false; self.armor_broken = false;
        self.vamp_next = false; self.joker_double = false; self.used_skill2 = false;
        self.momentum = 0; self.swift_count = 0; self.next_pa_bonus = 0;
        self.cursed_hit = None; self.cursed_active = false;
    }
}

#[derive(Clone, Debug, Default)]
pub struct Player {
    pub name: String,
    pub deck: Vec<Fighter>,
    pub hand: Vec<Fighter>,
    pub field: Option<Fighter>,
    pub pa: i32,
    pub pa_bonus: i32,
    pub used_skill: bool,
    pub turns_started: u32,
    pub next_card_buff: Option<i32>,
    pub guardian_pending: i32,
    pub guardian_ready: Option<i32>,
    pub pending_transform: Option<String>,
    pub rel_pend: bool,
    pub joker_used: u8,
    pub heal_used: u8,
    pub shield_used: u8,
    pub shield_on: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Attack,
    /// Habilidad de la casilla 0 ó 1.
    Skill(usize),
    Charge,
    Pass,
    Swap,
    Joker,
    Heal,
    Shield,
    /// Desplegar la carta `i` de la mano.
    Deploy(usize),
}

pub struct Battle {
    pub rules: Rules,
    pub p: [Player; 2],
    pub turn: usize,
    pub turn_num: u32,
    pub seq: u32,
    pub deploying: bool,
    pub over: bool,
    pub winner: Option<usize>,
    /// Jugador humano (contra IA); activa las restricciones del modo Pesadilla.
    pub human: Option<usize>,
    pub nightmare: bool,
    pub rng: Rng,
    events: Vec<Ev>,
}

fn luck(c: &Card) -> f32 {
    let t = ((c.hp as f32 - 500.0) / 500.0).clamp(0.0, 1.0);
    let lh = 0.30 * t * t * (3.0 - 2.0 * t);
    let lp = match c.passive { Passive::Gamble30 | Passive::Gamble20 => 0.25, Passive::RushCharge => 0.8, _ => 0.0 };
    1.0 - (1.0 - lh) * (1.0 - lp)
}

fn pc_defend(f: &Fighter, dmg: i32) -> i32 {
    let mut r = dmg;
    if f.def_pct > 0.0 && dmg > 0 { r = ((dmg as f32 * (1.0 - f.def_pct / 100.0)).round() as i32).max(1); }
    if f.rd && r > 0 { r = ((r as f32 * 0.5).floor() as i32).max(1); }
    if f.swd > 0.0 && r > 0 { r = ((r as f32 * (1.0 - f.swd / 100.0)).floor() as i32).max(1); }
    r
}

impl Battle {
    pub fn new(rules: Rules, a: (String, Vec<Card>, Option<usize>), b: (String, Vec<Card>, Option<usize>), seed: u64) -> Battle {
        let mut rng = Rng::new(seed);
        let pa_base = rules.pa_base;
        let mk = |(name, cards, starter): (String, Vec<Card>, Option<usize>), rng: &mut Rng| {
            let mut fs: Vec<Fighter> = cards.iter().map(Fighter::new).collect();
            let first = starter.filter(|&i| i < fs.len()).map(|i| fs.remove(i));
            rng.shuffle(&mut fs);
            if let Some(f) = first { fs.insert(0, f); }
            Player { name, deck: fs, pa: pa_base, ..Default::default() }
        };
        let pa = mk(a, &mut rng);
        let pb = mk(b, &mut rng);
        let mut bt = Battle {
            rules, p: [pa, pb], turn: 0, turn_num: 1, seq: 0, deploying: true, over: false, winner: None,
            human: None, nightmare: false, rng, events: Vec::new(),
        };
        bt.p[0].turns_started = 1;
        bt.deal_hand(0);
        bt.deal_hand(1);
        bt
    }

    // ── Acceso y registro ──
    pub fn take_events(&mut self) -> Vec<Ev> { std::mem::take(&mut self.events) }
    pub fn f(&self, pk: usize) -> Option<&Fighter> { self.p[pk].field.as_ref() }
    fn fm(&mut self, pk: usize) -> Option<&mut Fighter> { self.p[pk].field.as_mut() }
    fn log(&mut self, t: impl Into<String>, k: Lk) { self.events.push(Ev::Log(t.into(), k)); }
    fn float(&mut self, pk: usize, t: impl Into<String>, k: Fk) { self.events.push(Ev::Float(pk, t.into(), k)); }
    fn nm(&self, pk: usize) -> String { self.f(pk).map(|f| f.card.name.clone()).unwrap_or_default() }
    fn is_human(&self, pk: usize) -> bool { self.human == Some(pk) }
    fn nm_locked(&self, pk: usize) -> bool { self.nightmare && self.is_human(pk) }

    pub fn deal_hand(&mut self, pk: usize) {
        while self.p[pk].hand.len() < 3 && !self.p[pk].deck.is_empty() {
            let c = self.p[pk].deck.remove(0);
            self.p[pk].hand.push(c);
        }
    }

    fn needs_deploy(&self, pk: usize) -> bool {
        self.p[pk].field.is_none() && (!self.p[pk].hand.is_empty() || !self.p[pk].deck.is_empty())
    }
    fn refresh_deploy(&mut self) { self.deploying = self.needs_deploy(0) || self.needs_deploy(1); }

    /// ¿Debe desplegar este jugador ahora?
    pub fn must_deploy(&self, pk: usize) -> bool { self.deploying && self.p[pk].field.is_none() && !self.p[pk].hand.is_empty() }

    // ── Validación ──
    /// Comprueba si `pk` puede ejecutar `a` ahora. Es la única fuente de verdad
    /// para habilitar botones, para la IA y para el propio `act`.
    pub fn legal(&self, pk: usize, a: Action) -> Result<(), &'static str> {
        if self.over { return Err("La partida terminó"); }
        if let Action::Deploy(i) = a {
            if !self.deploying || self.p[pk].field.is_some() { return Err("No puedes desplegar ahora"); }
            return if i < self.p[pk].hand.len() { Ok(()) } else { Err("Carta inválida") };
        }
        if self.deploying { return Err("Primero hay que desplegar una carta"); }
        if pk != self.turn { return Err("No es tu turno"); }
        let me = &self.p[pk];
        let Some(f) = me.field.as_ref() else { return Err("No tienes carta en campo") };
        if f.frozen { return Err("Tu carta está congelada"); }
        let foe = self.p[1 - pk].field.as_ref();
        match a {
            Action::Attack => {
                if foe.is_none() { return Err("No hay rival al que atacar"); }
                if f.card.passive == Passive::Swift {
                    if f.swift_count >= 2 { return Err("Veloz: máx. 2 ataques por turno"); }
                    if f.swift_count == 1 && me.pa < 1 { return Err("El 2.º ataque Veloz cuesta 1 PA"); }
                } else if me.pa < 1 { return Err("Sin PA para atacar"); }
                Ok(())
            }
            Action::Skill(slot) => {
                let s = f.card.skill_at(slot.min(1));
                if s == Skill::None { return Err("Sin habilidad"); }
                if self.nm_locked(pk) && matches!(s, Skill::Heal | Skill::Regen | Skill::Shield | Skill::Barrier | Skill::Sacrifice | Skill::VampStrike | Skill::SwapHp) {
                    return Err("PESADILLA: habilidades de curación desactivadas");
                }
                let cost = f.card.skill_pa(slot.min(1));
                if me.pa < cost { return Err("PA insuficientes"); }
                if slot == 0 && me.used_skill { return Err("Ya usaste tu habilidad este turno"); }
                if slot == 1 && f.used_skill2 { return Err("Ya usaste la habilidad 2 este turno"); }
                if matches!(s, Skill::Stun | Skill::Freeze | Skill::Sleep | Skill::Fire | Skill::Poison | Skill::Cut | Skill::ArmorBreak | Skill::SwapHp | Skill::Double | Skill::Triple | Skill::Quad | Skill::LastCard | Skill::Explosion) && foe.is_none() {
                    return Err("No hay rival");
                }
                Ok(())
            }
            Action::Charge => {
                if self.nm_locked(pk) { return Err("PESADILLA: la carga está desactivada"); }
                if me.pa < 1 { Err("Sin PA para cargar") } else { Ok(()) }
            }
            Action::Pass => Ok(()),
            Action::Swap => {
                if me.pa < self.rules.swap_min { return Err("PA insuficientes para cambiar"); }
                if me.hand.is_empty() { Err("No tienes cartas en mano") } else { Ok(()) }
            }
            Action::Joker => {
                if self.nm_locked(pk) { return Err("PESADILLA: el Comodín está desactivado"); }
                if me.joker_used >= self.rules.joker_max { Err("No quedan Comodines") } else { Ok(()) }
            }
            Action::Heal => {
                if self.nm_locked(pk) { return Err("PESADILLA: la curación está desactivada"); }
                if me.heal_used >= self.rules.heal_max { Err("No quedan curaciones") } else { Ok(()) }
            }
            Action::Shield => {
                if me.shield_used >= self.rules.shield_max { return Err("Ya usaste todos tus escudos"); }
                if me.shield_on { return Err("Ya tienes un escudo activo"); }
                if me.pa < 1 { Err("Necesitas al menos 1 PA") } else { Ok(()) }
            }
            Action::Deploy(_) => Ok(()),
        }
    }

    /// Ejecuta una acción del jugador `pk`. Devuelve el motivo si no era legal.
    pub fn act(&mut self, pk: usize, a: Action) -> Result<(), &'static str> {
        self.legal(pk, a)?;
        match a {
            Action::Deploy(i) => self.deploy(pk, i),
            Action::Attack => self.do_attack(pk),
            Action::Skill(slot) => self.do_skill(pk, slot.min(1)),
            Action::Charge => {
                self.add_bonus(pk, 4);
                self.add_bonus(1 - pk, 1);
                let n = self.nm(pk);
                self.log(format!("⚡ {n} carga: +4 PA acum., rival +1 PA acum."), Lk::Sys);
                self.float(pk, "⚡+4", Fk::Heal);
                self.p[pk].pa = 0;
                self.end_turn();
            }
            Action::Pass => {
                let n = self.p[pk].name.clone();
                self.log(format!("➡ {n} pasa el turno"), Lk::Sys);
                self.end_turn();
            }
            Action::Swap => self.do_swap(pk),
            Action::Joker => self.do_joker(pk),
            Action::Heal => self.do_heal_button(pk),
            Action::Shield => self.do_shield(pk),
        }
        Ok(())
    }

    fn add_bonus(&mut self, pk: usize, n: i32) { self.p[pk].pa_bonus += n; }

    // ── Dados ──
    fn roll_die(&mut self, pk: usize) -> u8 {
        let l = self.f(pk).map(|f| luck(&f.card)).unwrap_or(0.0);
        let mut r = (self.rng.below(6) + 1) as u8;
        if r >= 4 && l > 0.0 && self.rng.chance(l) { r = 1 + self.rng.below(3) as u8; }
        self.on_die(pk, r);
        self.events.push(Ev::Dice(pk, r));
        r
    }

    fn on_die(&mut self, pk: usize, r: u8) {
        let foe = 1 - pk;
        if let Some(o) = self.fm(foe) {
            if o.card.passive == Passive::Unlucky && r == 1 && o.ue < 6 { o.ue += 1; }
        }
        let seq = self.seq;
        let pa_max = self.rules.pa_max;
        let mut heal = 0;
        let mut pa_gain = 0;
        let mut msgs: Vec<String> = Vec::new();
        if let Some(c) = self.p[pk].field.as_mut() {
            c.dice_n += 0;
            match c.card.passive {
                Passive::Unlucky if r == 1 && c.uo < 6 => c.uo += 1,
                Passive::MistakeHeal if r == 1 => {
                    c.mc += 1;
                    if c.mc >= 5 { c.mc = 0; c.mn = true; heal = c.max_hp / 4; msgs.push(format!("💊 {} (Aprender del Error)", c.card.name)); }
                }
                Passive::SixHeal if r == 6 => {
                    c.sc += 1;
                    if c.sc >= 6 { c.sc = 0; heal = c.hp / 2; msgs.push(format!("🔥 {} (Racha de Seises)", c.card.name)); }
                }
                Passive::RushCharge if r >= 4 && c.rc < 3 => c.rc += 1,
                Passive::FailPa if r == 1 => {
                    if c.fp_seq != seq { c.fp_seq = seq; c.fp_n = 0; }
                    if c.fp_n < 3 { c.fp_n += 1; pa_gain += 1; }
                }
                Passive::PaBurst => {
                    c.dice_n += 1;
                    if c.dice_n >= 6 { c.dice_n = 0; pa_gain += 6; }
                }
                _ => {}
            }
        }
        if pa_gain > 0 {
            let p = &mut self.p[pk];
            p.pa = (p.pa + pa_gain).min(pa_max);
            self.float(pk, format!("⚡+{pa_gain}"), Fk::Heal);
        }
        if heal > 0 {
            let h = self.heal_fighter(pk, heal);
            if h > 0 { for m in msgs { self.log(format!("{m}: +{h} HP"), Lk::Heal); } }
        }
    }

    /// Curación común: respeta el modo Pesadilla del humano. Devuelve lo curado.
    fn heal_fighter(&mut self, pk: usize, n: i32) -> i32 {
        if self.nm_locked(pk) || n <= 0 { return 0; }
        let Some(f) = self.fm(pk) else { return 0 };
        let h = n.min(f.max_hp - f.hp).max(0);
        f.hp += h;
        if h > 0 { self.float(pk, format!("+{h}💚"), Fk::Heal); }
        h
    }

    // ── Daño ──
    /// Topes de daño: 25 % de los HP máx por golpe (35 % sacrificios) y 40 % acumulado por turno.
    fn cap_hit(&mut self, att: usize, def: usize, dmg: i32, pct: f32, abs: Option<i32>) -> i32 {
        let mut dmg = dmg;
        if let Some(k) = abs { dmg = dmg.min(k); }
        if self.f(att).map(|f| f.card.hp >= 1000).unwrap_or(false) && dmg > 10 { dmg = 10; }
        let seq = self.seq;
        let Some(d) = self.p[def].field.as_mut() else { return dmg };
        if dmg <= 0 || d.max_hp == 0 || (d.hp as f32) <= d.max_hp as f32 * 0.25 { return dmg; }
        let mut out = dmg.min((d.max_hp as f32 * pct).floor() as i32);
        if d.tk_seq != seq { d.tk_seq = seq; d.tk_dmg = 0; }
        out = out.min((d.max_hp as f32 * 0.40).floor() as i32 - d.tk_dmg).max(0);
        d.tk_dmg += out;
        let n = d.card.name.clone();
        if out < dmg { self.log(format!("🛡 Límite de daño: {n} recibe {out} (tope 25 % por golpe y 40 % por turno)"), Lk::Sys); }
        out
    }

    fn do_attack(&mut self, pk: usize) {
        let (swift, count, passive) = {
            let f = self.f(pk).unwrap();
            (f.card.passive == Passive::Swift, f.swift_count, f.card.passive)
        };
        if !swift || count == 1 { self.p[pk].pa -= 1; }
        if swift { if let Some(f) = self.fm(pk) { f.swift_count += 1; } }
        let strikes = passive.strikes();
        if strikes > 1 {
            let cap = passive.hit_cap();
            for i in 0..strikes {
                if self.f(1 - pk).is_none() || self.f(pk).is_none() { break; }
                if i > 0 { self.log(format!("⚔ Golpe {} de {}…", i + 1, strikes), Lk::Sys); }
                let roll = self.roll_die(pk);
                self.attack_hit(pk, roll, true, 0, 1.0, cap);
            }
        } else {
            let mut roll = self.roll_die(pk);
            if passive == Passive::Volatile && roll >= 2 { roll = (roll + 1).min(6); }
            self.attack_hit(pk, roll, false, 0, 1.0, None);
        }
    }

    /// Un golpe: dado » daño base » bonos » afinidad » defensas » topes » aplicar » muerte.
    fn attack_hit(&mut self, a: usize, roll: u8, chained: bool, bonus: i32, hit_mul: f32, abs_cap: Option<i32>) {
        let d = 1 - a;
        if self.f(a).is_none() || self.f(d).is_none() { return; }
        let an = self.nm(a);
        let dn = self.nm(d);
        let seq = self.seq;

        if !chained && self.f(d).unwrap().decoy {
            self.fm(d).unwrap().decoy = false;
            self.log(format!("🎩 ¡Señuelo! El ataque de {an} a {dn} fue evadido"), Lk::Miss);
            self.float(d, "🎩 EVADIDO", Fk::Miss);
            return;
        }
        if roll == 1 && self.f(a).unwrap().card.passive == Passive::Counter {
            let base = ((self.f(a).unwrap().atk as f32 * 0.2).floor() as i32).max(1);
            let ca = pc_defend(self.f(d).unwrap(), base).min(8);
            self.log(format!("🔁 Contraataque — {an} falla pero golpea por {ca}"), Lk::Dmg);
            self.fm(d).unwrap().hp = (self.f(d).unwrap().hp - ca).max(0);
            self.float(d, format!("-{ca}🔁"), Fk::Dmg);
            self.events.push(Ev::Shake(d, false));
            if self.f(d).unwrap().hp <= 0 { self.kill_card(d, Some(a), true); }
            return;
        }
        if roll == 1 {
            self.log(format!("🎲 1 — ¡FALLO! {an} no conectó"), Lk::Miss);
            self.float(d, "FALLO", Fk::Miss);
            return;
        }

        // Daño base y bonificaciones porcentuales en un solo cubo aditivo (tope +60 %)
        let mut bk = 0.0f32;
        let (apass, aatk, ahp, amax) = { let f = self.f(a).unwrap(); (f.card.passive, f.atk, f.hp, f.max_hp) };
        let (dhp, dmax) = { let f = self.f(d).unwrap(); (f.hp, f.max_hp) };
        let mut dmg = aatk;
        if apass == Passive::Berserker { bk += 0.35 * (1.0 - ahp as f32 / amax as f32); }
        if apass == Passive::LastStand && ahp as f32 / amax as f32 <= 0.3 { bk += 0.2; }
        if apass == Passive::Execution && dhp as f32 <= dmax as f32 * 0.25 { bk += 0.2; }
        if apass == Passive::Spiked {
            let f = self.f(a).unwrap();
            if f.shield || f.barrier > 0 || f.shield_dice > 0 { bk += 0.05; }
        }
        if apass == Passive::Momentum {
            let f = self.fm(a).unwrap();
            f.momentum += 1;
            dmg += ((f.momentum - 1) * 3).min(12);
        }
        match roll {
            2 => dmg = ((dmg as f32 * 0.15).floor() as i32).max(1),
            3 => dmg = ((dmg as f32 * 0.35).floor() as i32).max(1),
            5 => dmg = (dmg as f32 * 1.05).floor() as i32,
            6 => dmg = (dmg as f32 * 1.10).floor() as i32,
            _ => {}
        }
        {
            let f = self.fm(a).unwrap();
            if f.buff { bk += 0.25; f.buff = false; }
            if f.sacrifice { bk += 0.35; f.sacrifice = false; }
        }
        if bk > 0.0 { dmg = (dmg as f32 * (1.0 + bk.min(0.6))).floor() as i32; }
        let pb = self.passive_bonus(a);
        if pb != 0.0 { dmg = (dmg as f32 * (1.0 + pb)).floor() as i32; }
        if self.f(a).unwrap().joker_double {
            dmg *= 2;
            self.fm(a).unwrap().joker_double = false;
            self.log("✖ ¡Golpe doble del Comodín! Daño ×2", Lk::Crit);
        }
        dmg = (dmg as f32 * hit_mul).floor() as i32 + bonus;
        let crit = roll == 6;
        if crit { dmg += 10; }
        let vamp = std::mem::take(&mut self.fm(a).unwrap().vamp_next);

        // Afinidades
        let (aff_bonus, immune) = affinity_bonus(self.f(a).unwrap().card.aff, self.f(d).unwrap().card.aff, aatk);
        if immune {
            self.log("🛡 Inmune al elemento atacante: sin daño", Lk::Sys);
            self.float(d, "🛡 INMUNE", Fk::Heal);
            return;
        }
        if aff_bonus > 0 {
            dmg += aff_bonus;
            self.log(format!("¡Ventaja elemental! +{aff_bonus} de daño"), Lk::Crit);
            if apass == Passive::Resonance {
                let f = self.fm(a).unwrap();
                if f.res_seq != seq {
                    f.res_seq = seq; f.res += 1;
                    if f.res >= 3 { f.res = 0; f.res_pa = true; }
                }
            }
        }

        // Defensas del rival
        let pre = dmg;
        let dpass = self.f(d).unwrap().card.passive;
        if dpass == Passive::Bulwark && dhp as f32 / dmax as f32 >= 0.7 { dmg = ((dmg as f32 * 0.75).floor() as i32).max(1); }
        if dpass == Passive::IronHide { dmg = (dmg - 5).max(1); }
        if dpass == Passive::Immovable {
            let f = self.fm(d).unwrap();
            if f.imm_seq != seq { f.imm_seq = seq; dmg = (dmg - ((dmg as f32 * 0.1).floor() as i32).min(12)).max(1); }
        }
        if self.f(a).unwrap().armor_broken {
            dmg = ((dmg as f32 * 0.6).floor() as i32).max(1);
            self.fm(a).unwrap().armor_broken = false;
            self.log(format!("⚒ Armadura rota: {an} hace 40 % menos daño"), Lk::Sys);
        }
        dmg = dmg.max((pre as f32 * 0.4).ceil() as i32);

        {
            let df = self.fm(d).unwrap();
            if df.shield {
                dmg -= (((dmg as f32) / 2.0).ceil() as i32).min(60);
                df.shield = false;
                self.log(format!("🛡 Escudo — daño reducido a {dmg}"), Lk::Sys);
            } else if df.barrier > 0 {
                let abs = df.barrier.min(dmg);
                df.barrier -= abs; dmg -= abs;
                let left = df.barrier;
                self.log(format!("🔵 Barrera absorbe {abs} (queda {left})"), Lk::Sys);
                if dmg <= 0 { self.float(d, "🔵 BLOQ.", Fk::Heal); return; }
            } else if df.shield_dice > 0 {
                let abs = df.shield_dice.min(dmg);
                df.shield_dice -= abs; dmg -= abs;
                let left = df.shield_dice;
                self.log(format!("🎲 Escudo Dado absorbe {abs} (resta {left})"), Lk::Sys);
                if dmg <= 0 { self.float(d, "🎲 BLOQ.", Fk::Heal); return; }
            }
        }
        if self.f(d).unwrap().surge_penalty && dmg > 0 {
            let extra = (dmg as f32 * 0.5).floor() as i32;
            dmg += extra;
            self.fm(d).unwrap().surge_penalty = false;
            self.log(format!("⚡ ¡Contra PA Surge! +{extra} de daño extra"), Lk::Crit);
        }
        if dmg > 0 { dmg = pc_defend(self.f(d).unwrap(), dmg); }
        dmg = dmg.max(1);
        dmg = self.cap_hit(a, d, dmg, 0.25, abs_cap);

        // Acción de partida «Escudo»: 50 % anula el golpe; si falla, lo reduce a la mitad
        if self.p[d].shield_on && dmg > 0 {
            self.p[d].shield_on = false;
            if self.rng.chance(0.5) {
                self.log(format!("🛡 ¡Escudo! {dn} anula el golpe por completo ({dmg} » 0)"), Lk::Crit);
                self.float(d, "🛡 ANULADO", Fk::Heal);
                return;
            }
            let out = ((dmg as f32 / 2.0).round() as i32).max(1);
            self.log(format!("🛡 El escudo de {dn} reduce el golpe a la mitad ({dmg} » {out})"), Lk::Sys);
            self.float(d, "🛡 -50%", Fk::Heal);
            dmg = out;
        }
        // Égida: barra azul que absorbe antes que la vida
        if self.f(d).unwrap().aegis > 0 && dmg > 0 {
            let df = self.fm(d).unwrap();
            let ab = df.aegis.min(dmg);
            df.aegis -= ab; dmg -= ab;
            let broke = df.aegis <= 0;
            if broke { df.aegis = 0; }
            self.float(d, format!("🛡 -{ab}"), Fk::Heal);
            self.log(format!("🛡 La Égida de {dn} absorbe {ab}"), Lk::Sys);
            if broke { self.log(format!("💥 ¡La Égida de {dn} se rompió!"), Lk::Crit); }
        }

        self.fm(d).unwrap().hp = (self.f(d).unwrap().hp - dmg).max(0);
        self.events.push(Ev::Shake(d, crit));

        // Pasivas posteriores al golpe
        if dpass == Passive::Thorns && dmg > 0 {
            let f = self.fm(d).unwrap();
            if f.th_seq != seq { f.th_seq = seq; f.th_dmg = 0; }
            if f.th_dmg < 12 {
                let th = ((dmg as f32 * 0.25).floor() as i32).clamp(1, 8).min(12 - f.th_dmg).max(1);
                f.th_dmg += th;
                let af = self.fm(a).unwrap();
                af.hp = (af.hp - th).max(0);
                af.momentum = 0;
                self.float(a, format!("🌵-{th}"), Fk::Dmg);
                self.log(format!("🌵 Espinas: -{th} HP a {an}"), Lk::Dmg);
            }
        }
        if apass == Passive::Venomous && dmg > 0 {
            let df = self.fm(d).unwrap();
            df.poison = df.poison.max(2).min(3);
            self.log(format!("☠ {an} (Venenoso) envenena a {dn}"), Lk::Dmg);
        }
        if self.f(a).unwrap().hv == 1 && dmg > 0 {
            let want = dmg;
            let h = self.heal_fighter(a, want);
            if h > 0 { self.log(format!("🌿 {an} (Cosecha Vital) recupera {h} HP"), Lk::Heal); }
        }
        if apass == Passive::LifeSteal && dmg > 0 {
            let f = self.fm(a).unwrap();
            if f.ls_seq != seq { f.ls_seq = seq; f.ls_dmg = 0; }
            let ls = (((dmg as f32 * 0.2).floor() as i32).clamp(1, 12)).min(12 - f.ls_dmg).max(0);
            f.ls_dmg += ls;
            if ls > 0 { self.heal_fighter(a, ls); }
        }
        if vamp && dmg > 0 {
            let vh = ((dmg as f32 * 0.4).floor() as i32).clamp(1, 25);
            let h = self.heal_fighter(a, vh);
            self.log(format!("😈 ¡Golpe Vampiro! {an} absorbe {h} HP"), Lk::Heal);
        }
        if dmg > 0 { self.fm(d).unwrap().momentum = 0; }

        let txt = if crit { format!("⚡{dmg}!") } else if roll <= 3 { format!("~{dmg}") } else { format!("-{dmg}") };
        self.float(d, txt, if crit { Fk::Crit } else { Fk::Dmg });
        let label = match roll { 6 => "¡CRÍTICO!", 2 => "Golpe muy débil", 3 => "Golpe débil", _ => "Golpe" };
        self.log(format!("🎲 {roll} — {label}: {an} hace {dmg} a {dn}"), if crit { Lk::Crit } else { Lk::Dmg });

        if self.f(d).map(|f| f.hp <= 0).unwrap_or(false) { self.kill_card(d, Some(a), true); }
        if self.f(a).map(|f| f.hp <= 0).unwrap_or(false) && !self.over { self.kill_card(a, Some(d), true); }
    }

    /// Bono porcentual de daño por pasivas de dados y habilidades temporales.
    fn passive_bonus(&mut self, a: usize) -> f32 {
        let Some(f) = self.fm(a) else { return 0.0 };
        let mut b = match f.card.passive {
            Passive::Gamble30 => 0.3,
            Passive::Gamble20 => 0.2,
            Passive::RushCharge => { let mut x = 0.45; if f.rc >= 3 { x += 0.8; f.rc = 0; } x }
            Passive::Unlucky => 0.08 * f.uo as f32 + 0.06 * f.ue as f32,
            Passive::MistakeHeal if f.mn => { f.mn = false; 0.05 }
            _ => 0.0,
        };
        if f.hv > 0 { b += if f.hv == 1 { 1.0 } else { -0.5 }; }
        if f.ra > 0 { b += 0.5; }
        b
    }

    // ── Muerte y despliegue ──
    fn try_rebirth(&mut self, pk: usize) -> bool {
        let Some(f) = self.fm(pk) else { return false };
        let max = match f.card.passive { Passive::Rebirth3 => 3, Passive::Rebirth2 => 2, Passive::Rebirth => 1, _ => 0 };
        if max == 0 || f.rebirths >= max { return false; }
        f.rebirths += 1;
        let frac = if f.card.passive == Passive::Rebirth { 0.25 } else { 0.2 };
        f.hp = ((f.max_hp as f32 * frac).floor() as i32).max(1);
        f.clear_status();
        let (n, k) = (f.card.name.clone(), f.rebirths);
        self.float(pk, "✨ ¡RENACE!", Fk::Crit);
        self.log(format!("✨ ¡RENACIMIENTO! {n} revive ({k}/{max})"), Lk::Crit);
        true
    }

    /// Una carta muere: renacimiento, efectos de pasivas y reposición.
    fn kill_card(&mut self, pk: usize, killer: Option<usize>, allow_rebirth: bool) {
        if self.f(pk).is_none() { return; }
        if allow_rebirth && self.try_rebirth(pk) { return; }
        let (n, passive, immo, guardian, relay, cursed_amt, cursed_on) = {
            let f = self.f(pk).unwrap();
            (f.card.name.clone(), f.card.passive, f.card.amt.immo, f.card.amt.guardian, f.card.relay.clone(), f.card.amt.cursed, f.cursed_active)
        };
        self.log(format!("💀 {n} fue derrotada"), Lk::Sys);
        if let Some(k) = killer {
            if self.f(k).map(|f| f.card.passive == Passive::Vampiric).unwrap_or(false) {
                let v = (((self.f(k).unwrap().max_hp as f32) * 0.10).floor() as i32).clamp(1, 30);
                self.heal_fighter(k, v);
            }
            if passive == Passive::Cursed || cursed_on {
                if let Some(kf) = self.fm(k) { kf.cursed_hit = Some(cursed_amt); }
            }
        }
        if passive == Passive::Guardian { self.p[pk].guardian_ready = Some(guardian); }
        if passive == Passive::Transform && !relay.is_empty() { self.p[pk].pending_transform = Some(relay); }
        let mut boom_target = None;
        if passive == Passive::Immolation && !self.f(pk).unwrap().immo_done {
            self.fm(pk).unwrap().immo_done = true;
            if let Some(of) = self.f(1 - pk) {
                let dmg = pc_defend(of, immo);
                boom_target = Some(dmg);
            }
        }
        self.p[pk].field = None;
        if let Some(dmg) = boom_target {
            let foe = 1 - pk;
            self.log(format!("💥 ¡{n} explota al morir! {dmg} de daño"), Lk::Crit);
            self.float(foe, format!("-{dmg}💥"), Fk::Crit);
            if let Some(of) = self.fm(foe) { of.hp = (of.hp - dmg).max(0); }
            if self.f(foe).map(|f| f.hp <= 0).unwrap_or(false) { self.kill_card(foe, Some(pk), true); }
        }
        self.after_death(pk);
    }

    fn after_death(&mut self, pk: usize) {
        if let Some(amount) = self.p[pk].guardian_ready.take() {
            let bonus = amount.min(30 - self.p[pk].guardian_pending).clamp(0, 30);
            self.p[pk].guardian_pending += bonus;
            let n = self.p[pk].name.clone();
            self.log(format!("🛡 ¡Guardián! La próxima carta de {n} entrará con +{bonus} HP"), Lk::Heal);
        }
        let other = 1 - pk;
        if let Some(of) = self.fm(other) {
            if let Some(amt) = of.cursed_hit.take() {
                let dot = amt.min(8);
                of.fire = 3;
                of.fire_per = of.fire_per.max(dot);
                let on = of.card.name.clone();
                self.log(format!("💜 ¡Maldición! {on} recibe {dot} de daño por turno ×3"), Lk::Dmg);
            }
        }
        if self.p[pk].field.is_none() {
            if let Some(name) = self.p[pk].pending_transform.take() {
                if let Some(i) = self.p[pk].hand.iter().position(|c| c.card.name == name) {
                    let mut f = self.p[pk].hand.remove(i);
                    f.hp = f.max_hp;
                    f.clear_status();
                    let fname = f.card.name.clone();
                    self.p[pk].field = Some(f);
                    self.float(pk, "🐛 ¡TRANSFORMA!", Fk::Crit);
                    self.log(format!("🐛 ¡TRANSFORMACIÓN! se despliega {fname}"), Lk::Crit);
                    self.refresh_deploy();
                    return;
                }
            }
        }
        self.refresh_deploy();
        let o = &self.p[pk];
        if o.field.is_none() && o.hand.is_empty() && o.deck.is_empty() { self.finish(); return; }
        if self.p[pk].hand.is_empty() && !self.p[pk].deck.is_empty() { self.deal_hand(pk); }
    }

    fn lost(&self, pk: usize) -> bool {
        let p = &self.p[pk];
        p.field.is_none() && p.hand.is_empty() && p.deck.is_empty()
    }

    fn finish(&mut self) {
        if self.over { return; }
        self.over = true;
        self.deploying = false;
        self.winner = match (self.lost(0), self.lost(1)) { (true, false) => Some(1), (false, true) => Some(0), _ => None };
        self.events.push(Ev::Over);
    }

    fn deploy(&mut self, pk: usize, i: usize) {
        let mut f = self.p[pk].hand.remove(i);
        let n = self.p[pk].name.clone();
        self.log(format!("✨ {n} despliega: {}", f.card.name), Lk::Sys);
        if let Some(amt) = self.p[pk].next_card_buff.take() {
            f.atk += amt;
            f.next_pa_bonus = 2;
            self.log(format!("💀 ¡Carta Final activa! {} gana +{amt} ATK y +2 PA en su primer turno", f.card.name), Lk::Crit);
        }
        if std::mem::take(&mut self.p[pk].rel_pend) {
            f.rd = true;
            f.ra = if self.turn == pk { 2 } else { 1 };
            self.log(format!("💉 ¡Pacto de Relevo! {} entra con 50 % de defensa y +50 % de daño", f.card.name), Lk::Crit);
        }
        let gp = std::mem::take(&mut self.p[pk].guardian_pending);
        if gp > 0 {
            f.max_hp += gp;
            f.hp = (f.hp + gp).min(f.max_hp);
            self.log(format!("🛡 ¡Guardián! {} entra con +{gp} HP adicionales", f.card.name), Lk::Heal);
        }
        if f.card.passive == Passive::Guardian { self.p[pk].guardian_ready = Some(f.card.amt.guardian); }
        if f.card.passive == Passive::Cursed { f.cursed_active = true; }
        self.p[pk].field = Some(f);
        self.refresh_deploy();
    }

    // ── Acciones ──
    fn do_swap(&mut self, pk: usize) {
        let mut r = self.p[pk].field.take().unwrap();
        r.clear_status();
        r.shield = false;
        let n = self.p[pk].name.clone();
        self.p[pk].hand.insert(0, r);
        self.p[pk].pa = 0;
        self.deploying = true;
        self.log(format!("🔄 {n} devuelve su carta a la mano"), Lk::Sys);
    }

    fn do_joker(&mut self, pk: usize) {
        self.p[pk].joker_used += 1;
        let (used, max) = (self.p[pk].joker_used, self.rules.joker_max);
        match self.rng.below(3) {
            0 => {
                self.fm(pk).unwrap().joker_double = true;
                self.log(format!("🃏 Comodín: ¡próximo golpe ×2! ({used}/{max})"), Lk::Crit);
            }
            1 => {
                self.add_bonus(pk, 6);
                self.float(pk, "🃏+6⚡", Fk::Heal);
                self.log(format!("🃏 Comodín: +6 PA acumulados para el próximo turno ({used}/{max})"), Lk::Sys);
            }
            _ => {
                let h = self.heal_fighter(pk, 30);
                self.log(format!("🃏 Comodín: recuperas {h} HP ({used}/{max})"), Lk::Heal);
            }
        }
    }

    fn do_heal_button(&mut self, pk: usize) {
        self.p[pk].heal_used += 1;
        let amt = self.rules.heal_amount;
        let h = self.heal_fighter(pk, amt);
        let left = self.rules.heal_max - self.p[pk].heal_used;
        let n = self.nm(pk);
        self.log(format!("💚 Curación — {n} recupera {h} HP · quedan {left}"), Lk::Heal);
    }

    fn do_shield(&mut self, pk: usize) {
        self.p[pk].pa -= 1;
        self.p[pk].shield_used += 1;
        self.p[pk].shield_on = true;
        let n = self.p[pk].name.clone();
        self.log(format!("🛡 {n} activa un Escudo: 50 % de anular el próximo golpe (si falla, lo reduce a la mitad)"), Lk::Sys);
        self.float(pk, "🛡 ESCUDO", Fk::Heal);
    }

    fn do_skill(&mut self, pk: usize, slot: usize) {
        let skill = self.f(pk).unwrap().card.skill_at(slot);
        let cost = self.f(pk).unwrap().card.skill_pa(slot);
        let foe = 1 - pk;
        // Escudo Mágico del rival bloquea habilidades defensivas y de estado
        let shield_types = [Skill::Heal, Skill::Regen, Skill::Shield, Skill::Barrier, Skill::Freeze, Skill::Sleep, Skill::Fire, Skill::Poison, Skill::Stun, Skill::Cut];
        let spell = self.f(foe).map(|f| f.card.passive == Passive::SpellShield).unwrap_or(false) && !self.p[foe].used_skill;
        self.p[pk].pa -= cost;
        if slot == 0 { self.p[pk].used_skill = true; } else { self.fm(pk).unwrap().used_skill2 = true; }
        if spell && shield_types.contains(&skill) {
            self.p[foe].used_skill = true;
            let fnm = self.nm(foe);
            self.log(format!("🔮 {fnm} bloqueó tu habilidad con Escudo Mágico"), Lk::Sys);
            return;
        }
        self.execute_skill(pk, skill, slot);
    }

    fn execute_skill(&mut self, pk: usize, skill: Skill, slot: usize) {
        let foe = 1 - pk;
        let n = self.nm(pk);
        let fnm = self.nm(foe);
        let pa_max = self.rules.pa_max;
        match skill {
            Skill::Heal => {
                let amt = self.f(pk).unwrap().card.amount(Skill::Heal, slot).clamp(10, 50);
                let h = self.heal_fighter(pk, amt);
                self.log(format!("💚 {n} usa Curación — +{h} HP"), Lk::Heal);
            }
            Skill::Regen => {
                let amt = self.f(pk).unwrap().card.amount(Skill::Regen, slot).clamp(10, 40);
                let f = self.fm(pk).unwrap();
                f.regen = 3; f.regen_per = amt;
                self.float(pk, "🌿 Regen×3", Fk::Heal);
                self.log(format!("🌿 {n} activa Regeneración — {amt} HP × 3 turnos"), Lk::Heal);
            }
            Skill::Shield => {
                self.fm(pk).unwrap().shield = true;
                self.float(pk, "🛡 ESCUDO", Fk::Heal);
                self.log(format!("🛡 {n} activa Escudo — próximo golpe −50 %"), Lk::Heal);
            }
            Skill::Barrier => {
                let f = self.fm(pk).unwrap();
                f.barrier = 50; f.barrier_t = 2;
                self.float(pk, "🔵+50", Fk::Heal);
                self.log(format!("🔵 {n} activa Barrera — +50 de absorción"), Lk::Heal);
            }
            Skill::Buff => {
                self.fm(pk).unwrap().buff = true;
                self.float(pk, "💪 FURIA", Fk::Heal);
                self.log(format!("💪 {n} activa Furia — próximo ataque +25 %"), Lk::Crit);
            }
            Skill::Stun => {
                if let Some(o) = self.fm(foe) { o.stun = true; }
                self.float(foe, "⚡ ATURDIDO", Fk::Dmg);
                self.log(format!("⚡ {n} aturde a {fnm} — pierde 2 PA el próximo turno"), Lk::Sys);
            }
            Skill::Freeze => {
                if self.f(foe).unwrap().thaw_prot {
                    self.log(format!("❄ {fnm} acaba de descongelarse y resiste el control"), Lk::Sys);
                    self.float(foe, "🛡 RESISTE", Fk::Heal);
                } else {
                    self.fm(foe).unwrap().frozen = true;
                    self.float(foe, "❄ CONGELADO", Fk::Frozen);
                    self.log(format!("❄ {n} CONGELA a {fnm} — turno saltado, vuelve con +2 PA"), Lk::Freeze);
                }
            }
            Skill::Sleep => {
                if self.f(foe).unwrap().sleep_cool {
                    self.log(format!("😴 {fnm} acaba de despertar y resiste el Sueño"), Lk::Sys);
                    self.float(foe, "🛡 RESISTE", Fk::Heal);
                } else {
                    self.fm(foe).unwrap().asleep = true;
                    self.float(foe, "😴 DORMIDO", Fk::Frozen);
                    self.log(format!("😴 {n} usa Sueño — {fnm} no podrá usar habilidades su próximo turno"), Lk::Sys);
                }
            }
            Skill::PaSurge => {
                let amt = self.f(pk).unwrap().card.amount(Skill::PaSurge, slot).clamp(2, 5);
                let gained = amt.min(5).min(pa_max - self.p[pk].pa).max(0);
                self.p[pk].pa += gained;
                self.fm(pk).unwrap().surge_penalty = true;
                self.float(pk, format!("+{gained}⚡"), Fk::Heal);
                self.log(format!("⚡ {n} usa PA Surge — +{gained} PA ⚠ (próximo golpe recibido +50 %)"), Lk::Sys);
            }
            Skill::Sacrifice => {
                let f = self.fm(pk).unwrap();
                let lost = ((f.hp as f32 * 0.25).floor() as i32).max(1);
                f.hp = (f.hp - lost).max(1);
                f.sacrifice = true; f.sac_regen = 3;
                self.float(pk, format!("-{lost}💉"), Fk::Dmg);
                self.log(format!("💉 {n}: -{lost} HP, próximo golpe +35 %, regenera 4 HP ×3"), Lk::Crit);
            }
            Skill::VampStrike => {
                self.fm(pk).unwrap().vamp_next = true;
                self.log(format!("😈 {n} prepara Golpe Vampiro"), Lk::Heal);
            }
            Skill::Aegis => {
                let f = self.fm(pk).unwrap();
                let amt = ((f.max_hp as f32 * 0.3).round() as i32).clamp(40, 150);
                f.aegis = amt; f.aegis_max = amt;
                self.float(pk, format!("🛡 +{amt}"), Fk::Heal);
                self.log(format!("🛡 {n} invoca Égida: barra de escudo de {amt}"), Lk::Heal);
            }
            Skill::SwapHp => {
                let (m, t) = (self.f(pk).unwrap().hp, self.f(foe).unwrap().hp);
                let df = ((t - m).abs() as f32 / 3.0).min(50.0);
                let (mm, tm) = (self.f(pk).unwrap().max_hp, self.f(foe).unwrap().max_hp);
                self.fm(pk).unwrap().hp = t.min(mm).max(1);
                let o = self.fm(foe).unwrap();
                o.hp = m.min(tm).max(1); o.swd = df; o.swh = true;
                self.log(format!("🔁 {n} intercambia su vida con {fnm}: {m} ↔ {t} HP — el rival gana {df:.1} % de defensa"), Lk::Crit);
            }
            Skill::Harvest => {
                self.fm(pk).unwrap().hv = 3;
                self.float(pk, "🌿 COSECHA", Fk::Heal);
                self.log(format!("🌿 {n} usa Cosecha Vital — 2 turnos al 50 %, el 3.º ×2 y se cura el daño"), Lk::Heal);
            }
            Skill::BloodPact => {
                let f = self.fm(pk).unwrap();
                let lost = (f.hp - 1).min((f.hp as f32 * 0.5).floor() as i32).max(0);
                f.hp -= lost;
                self.p[pk].rel_pend = true;
                self.float(pk, format!("-{lost} HP"), Fk::Dmg);
                self.log(format!("💉 {n} sacrifica {lost} HP — la próxima carta entra reforzada"), Lk::Heal);
            }
            Skill::Decoy => {
                self.fm(pk).unwrap().decoy = true;
                self.float(pk, "🎩 SEÑUELO", Fk::Heal);
                self.log(format!("🎩 {n} activa Señuelo — el próximo ataque físico del rival fallará"), Lk::Heal);
            }
            Skill::ArmorBreak => {
                let o = self.fm(foe).unwrap();
                o.shield = false; o.shield_dice = 0; o.barrier = 0; o.armor_broken = true;
                self.float(foe, "⚒ ARMADURA ROTA", Fk::Dmg);
                self.log(format!("⚒ {n} rompe las defensas de {fnm}"), Lk::Crit);
            }
            Skill::Rally => {
                let f = self.fm(pk).unwrap();
                let h = ((f.max_hp as f32 * 0.15).floor() as i32).min(50);
                self.heal_fighter(pk, h);
                self.p[pk].pa = (self.p[pk].pa + 1).min(pa_max);
                self.log(format!("📣 {n} se refortalece: +{h} HP y +1 PA"), Lk::Heal);
            }
            Skill::Cut => {
                let o = self.fm(foe).unwrap();
                o.bleed = 3; o.bleed_base = o.max_hp; o.bleed_pct = 2;
                let tick = (o.max_hp * 2 / 100).max(1);
                self.float(foe, "✂ SANGRADO", Fk::Dmg);
                self.log(format!("✂ {n} aplica Corte — {tick} HP por 3 turnos"), Lk::Dmg);
            }
            Skill::Poison => {
                let own_persist = self.f(pk).unwrap().card.passive == Passive::PersistPoison;
                let o = self.fm(foe).unwrap();
                let was = o.poison > 0;
                o.poison = (o.poison + 3).min(3);
                if was && own_persist { o.poison = 4; }
                self.float(foe, "☠ VENENO", Fk::Dmg);
                self.log(format!("☠ {n} envenena a {fnm}"), Lk::Dmg);
            }
            Skill::ShieldDice => {
                let roll = self.roll_die(pk);
                let f = self.fm(pk).unwrap();
                let sh = (roll as i32 * 3).min(18);
                f.shield_dice = (f.shield_dice + sh).min(18);
                let acc = f.shield_dice;
                self.float(pk, format!("🛡+{sh}"), Fk::Heal);
                self.log(format!("🎲 {roll} » Escudo Dado: +{sh} (acum. {acc})"), Lk::Heal);
            }
            Skill::Fire => {
                let amt = self.f(pk).unwrap().card.amount(Skill::Fire, slot).clamp(10, 50);
                let roll = self.roll_die(pk);
                if roll == 1 {
                    self.log("🎲 1 — ¡Fuego falla!", Lk::Miss);
                    self.float(foe, "FALLA", Fk::Miss);
                } else {
                    let mul = if roll == 6 { 1.5 } else if roll == 2 { 0.5 } else { 1.0 };
                    let o = self.fm(foe).unwrap();
                    o.fire = 3; o.fire_per = amt;
                    let d0 = pc_defend(self.f(foe).unwrap(), (amt as f32 * mul).floor() as i32);
                    self.fm(foe).unwrap().hp = (self.f(foe).unwrap().hp - d0).max(0);
                    self.float(foe, format!("🔥-{d0}"), Fk::Crit);
                    self.events.push(Ev::Shake(foe, false));
                    self.log(format!("🎲 {roll} — 🔥 {n}: {d0} de daño inicial + {amt}/t ×3"), Lk::Crit);
                    if self.f(foe).unwrap().hp <= 0 { self.kill_card(foe, Some(pk), true); }
                }
            }
            Skill::Double | Skill::Triple | Skill::Quad => {
                let (hits, mul, cap) = match skill { Skill::Double => (2, 0.80, 40), Skill::Triple => (3, 0.65, 30), _ => (4, 0.55, 24) };
                for i in 0..hits {
                    if self.f(foe).is_none() || self.f(pk).is_none() { break; }
                    if i > 0 { self.log(format!("⚔ Golpe {} de {hits}…", i + 1), Lk::Sys); }
                    let roll = self.roll_die(pk);
                    self.attack_hit(pk, roll, true, 0, mul, Some(cap));
                }
            }
            Skill::LastCard => {
                let lc = 20;
                let dmg0 = self.f(pk).unwrap().hp.max(0);
                self.float(pk, "💀 SACRIFICIO", Fk::Dmg);
                self.log(format!("💀 {n} se sacrifica — hace {dmg0} de daño y la siguiente carta gana +{lc} ATK y +2 PA"), Lk::Crit);
                let mut dealt = 0;
                if dmg0 > 0 && self.f(foe).is_some() {
                    let mut d = dmg0;
                    let o = self.fm(foe).unwrap();
                    if o.shield { d /= 2; o.shield = false; }
                    else if o.barrier > 0 { let a = o.barrier.min(d); o.barrier -= a; d -= a; }
                    else if o.shield_dice > 0 { let a = o.shield_dice.min(d); o.shield_dice -= a; d -= a; }
                    if o.card.passive == Passive::IronHide { d = (d - 10).max(1); }
                    d = pc_defend(self.f(foe).unwrap(), d);
                    d = self.cap_hit(pk, foe, d, 0.35, None);
                    self.fm(foe).unwrap().hp = (self.f(foe).unwrap().hp - d).max(0);
                    self.float(foe, format!("-{d}💀"), Fk::Crit);
                    self.events.push(Ev::Shake(foe, true));
                    dealt = d;
                }
                self.log(format!("💀 Carta Final golpea a {fnm} por {dealt}"), Lk::Dmg);
                self.p[pk].next_card_buff = Some(lc);
                self.self_destruct(pk, foe);
            }
            Skill::Explosion => {
                let (hp, atk) = { let f = self.f(pk).unwrap(); (f.hp, f.atk) };
                let base = pc_defend(self.f(foe).unwrap(), hp + atk);
                let d = self.cap_hit(pk, foe, base, 0.35, None);
                self.log(format!("💥 ¡{n} EXPLOTA! Hace {d} de daño y muere"), Lk::Crit);
                self.float(pk, "💥 BOOM!", Fk::Crit);
                self.float(foe, format!("-{d}💥"), Fk::Crit);
                self.events.push(Ev::Shake(foe, true));
                self.fm(foe).unwrap().hp = (self.f(foe).unwrap().hp - d).max(0);
                self.self_destruct(pk, foe);
            }
            Skill::None => {}
        }
    }

    /// La carta propia muere (sin renacer) y, si el rival cae, se resuelve después.
    fn self_destruct(&mut self, pk: usize, foe: usize) {
        if let Some(f) = self.fm(pk) { f.hp = 0; }
        self.kill_card(pk, None, false);
        if !self.over && self.f(foe).map(|f| f.hp <= 0).unwrap_or(false) { self.kill_card(foe, Some(pk), true); }
    }

    // ── Turnos ──
    pub fn end_turn(&mut self) {
        if self.over { return; }
        let cur = self.turn;
        let nk = 1 - cur;
        self.seq += 1;
        if let Some(f) = self.fm(cur) {
            f.thaw_prot = false;
            if f.asleep { f.asleep = false; f.sleep_cool = true; } else { f.sleep_cool = false; }
            if f.hv > 0 { f.hv -= 1; }
            if f.ra > 0 { f.ra -= 1; }
        }
        for side in 0..2 {
            for h in self.p[side].hand.iter_mut() {
                h.aegis = 0; h.aegis_max = 0; h.rd = false; h.ra = 0; h.hv = 0; h.swd = 0.0; h.swh = false;
            }
        }
        if let Some(nf) = self.fm(nk) {
            if nf.swh {
                let h = 20.min(nf.max_hp - nf.hp).max(0);
                if h > 0 { nf.hp += h; let n = nf.card.name.clone(); self.float(nk, format!("💚+{h}"), Fk::Heal); self.log(format!("💚 {n} recupera {h} HP (Intercambio Vital)"), Lk::Heal); }
            }
        }
        self.start_turn(nk, false);
    }

    fn start_turn(&mut self, pk: usize, resumed: bool) {
        let pa_max = self.rules.pa_max;
        self.turn = pk;
        self.turn_num += 1;
        let no_skill;
        {
            let p = &mut self.p[pk];
            let f_used2 = p.field.as_ref().map(|f| f.used_skill2).unwrap_or(false);
            no_skill = !p.used_skill && !f_used2;
            p.turns_started += 1;
            if let Some(f) = p.field.as_mut() {
                if f.barrier_t > 0 { f.barrier_t -= 1; if f.barrier_t <= 0 && f.barrier > 0 { f.barrier = 0; } }
            }
            p.used_skill = false;
            if let Some(f) = p.field.as_mut() {
                f.used_skill2 = false;
                if f.asleep { p.used_skill = true; f.used_skill2 = true; }
            }
        }
        let first = self.p[pk].turns_started <= 1;
        let mut bonus = self.p[pk].pa_bonus;
        if let Some(f) = self.fm(pk) { if f.res_pa { f.res_pa = false; bonus += 1; } }
        let base = self.p[pk].pa;
        let mut pa = if resumed { (base + 2 + bonus).max(1) } else if first { base + bonus } else { base + 2 + if no_skill { 1 } else { 0 } + bonus };
        let mut stunned = false;
        if let Some(f) = self.fm(pk) {
            if f.stun { stunned = true; f.stun = false; }
            pa += f.next_pa_bonus;
            f.next_pa_bonus = 0;
        }
        if stunned { pa = (pa - 2).max(1); let n = self.nm(pk); self.log(format!("⚡ {n} aturdido: −2 PA este turno"), Lk::Sys); }
        self.p[pk].pa = pa.min(pa_max);
        self.p[pk].pa_bonus = 0;
        let (pn, pap) = (self.p[pk].name.clone(), self.p[pk].pa);
        self.log(format!("▶ {pn} — {pap} PA"), Lk::Sys);

        // Pasivas de inicio de turno
        let mut res_heal = false;
        if let Some(f) = self.fm(pk) {
            if f.card.passive == Passive::Resilience && f.hp_frac() < 0.5 { res_heal = true; }
            if f.card.passive == Passive::Energize && no_skill && !resumed { /* se aplica abajo */ }
            if f.card.passive == Passive::Swift { f.swift_count = 0; }
        }
        if res_heal {
            let h = self.heal_fighter(pk, 5);
            if h > 0 { let n = self.nm(pk); self.log(format!("🔄 {n} (Resiliencia): +{h} HP"), Lk::Heal); }
        }
        let energize = self.f(pk).map(|f| f.card.passive == Passive::Energize).unwrap_or(false);
        if energize && no_skill && self.p[pk].pa < pa_max {
            self.p[pk].pa += 1;
            let n = self.nm(pk);
            self.log(format!("⚡ {n} (Energizar): +1 PA extra"), Lk::Sys);
        }
        let skipped = self.apply_dots(pk);
        if skipped && !resumed && !self.over {
            let other = 1 - pk;
            self.log(format!("▶ {} retoma el turno", self.p[other].name), Lk::Sys);
            self.start_turn(other, true);
        }
    }

    /// Efectos por turno (fuego, veneno, regeneración, sangrado). Devuelve `true` si el turno se salta (congelado).
    fn apply_dots(&mut self, pk: usize) -> bool {
        if self.f(pk).is_none() { return false; }
        if self.f(pk).unwrap().frozen {
            let f = self.fm(pk).unwrap();
            f.frozen = false; f.thaw_prot = true;
            let n = f.card.name.clone();
            self.add_bonus(pk, 2);
            self.float(pk, "❄ TURNO SALTEADO", Fk::Frozen);
            self.log(format!("❄ {n} estaba congelada — turno saltado. Vuelve con +2 PA acum."), Lk::Freeze);
            return true;
        }
        let n = self.nm(pk);
        let mut budget = ((self.f(pk).unwrap().max_hp as f32 * 0.08).floor() as i32).max(1);
        let mut took = false;
        // (tipo, daño)
        let fire = self.f(pk).unwrap().fire;
        if fire > 0 {
            let d = self.f(pk).unwrap().fire_per.max(1).min(budget);
            budget -= d; took = true;
            let f = self.fm(pk).unwrap();
            f.hp = (f.hp - d).max(0); f.fire -= 1;
            let left = f.fire;
            self.float(pk, format!("-{d}🔥"), Fk::Crit);
            self.log(format!("🔥 {n} quemada: -{d} HP ({left} turnos restantes)"), Lk::Dmg);
            if self.dot_death(pk, "quemadura") { return false; }
        }
        let poison = self.f(pk).unwrap().poison;
        if poison > 0 {
            let stage = (4 - poison).max(1) as usize;
            let pct = [0.0, 0.015, 0.02, 0.03][stage.min(3)];
            let d = (((self.f(pk).unwrap().max_hp as f32 * pct).round() as i32).max(1)).min(budget);
            budget -= d; took = true;
            let f = self.fm(pk).unwrap();
            f.hp = (f.hp - d).max(0); f.poison -= 1;
            let left = f.poison;
            self.float(pk, format!("-{d}☠"), Fk::Dmg);
            self.log(format!("☠ {n} envenenada: -{d} HP ({left} turnos restantes)"), Lk::Dmg);
            if self.dot_death(pk, "veneno") { return false; }
        }
        if self.f(pk).unwrap().regen > 0 {
            let rpt = self.f(pk).unwrap().regen_per.max(1);
            if self.nm_locked(pk) { self.fm(pk).unwrap().regen = 0; }
            else {
                let h = self.heal_fighter(pk, rpt);
                self.fm(pk).unwrap().regen -= 1;
                if h > 0 { self.log(format!("💛 {n} regenera: +{h} HP"), Lk::Heal); }
            }
        }
        if self.f(pk).unwrap().bleed > 0 {
            let (base, pct) = { let f = self.f(pk).unwrap(); (if f.bleed_base > 0 { f.bleed_base } else { f.max_hp }, f.bleed_pct.max(1)) };
            let d = (((base as f32 * pct as f32 / 100.0).round() as i32).max(1)).min(budget);
            took = true;
            let f = self.fm(pk).unwrap();
            f.hp = (f.hp - d).max(0); f.bleed -= 1;
            let left = f.bleed;
            self.float(pk, format!("-{d}💉"), Fk::Crit);
            self.log(format!("💉 {n} sangra: -{d} HP ({left} turnos restantes)"), Lk::Dmg);
            if self.dot_death(pk, "sangrado") { return false; }
        }
        if self.f(pk).unwrap().sac_regen > 0 {
            if self.nm_locked(pk) { self.fm(pk).unwrap().sac_regen = 0; }
            else {
                let h = self.heal_fighter(pk, 4);
                self.fm(pk).unwrap().sac_regen -= 1;
                if h > 0 { self.log(format!("💉 {n} recupera: +{h} HP"), Lk::Heal); }
            }
        }
        if took { if let Some(f) = self.fm(pk) { f.momentum = 0; } }
        false
    }

    fn dot_death(&mut self, pk: usize, cause: &str) -> bool {
        if self.f(pk).map(|f| f.hp > 0).unwrap_or(true) { return false; }
        let n = self.nm(pk);
        if !self.try_rebirth(pk) { self.log(format!("💀 {n} muere por {cause}"), Lk::Sys); self.kill_card(pk, None, false); }
        true
    }
}


impl Action {
    /// Código corto de red/guardado: A, S0, S1, C, P, W, J, H, E, D<n>.
    pub fn code(self) -> String {
        match self {
            Action::Attack => "A".into(),
            Action::Skill(n) => format!("S{}", n.min(1)),
            Action::Charge => "C".into(),
            Action::Pass => "P".into(),
            Action::Swap => "W".into(),
            Action::Joker => "J".into(),
            Action::Heal => "H".into(),
            Action::Shield => "E".into(),
            Action::Deploy(i) => format!("D{i}"),
        }
    }

    pub fn from_code(s: &str) -> Option<Action> {
        Some(match s {
            "A" => Action::Attack,
            "S0" => Action::Skill(0),
            "S1" => Action::Skill(1),
            "C" => Action::Charge,
            "P" => Action::Pass,
            "W" => Action::Swap,
            "J" => Action::Joker,
            "H" => Action::Heal,
            "E" => Action::Shield,
            _ => return s.strip_prefix('D').and_then(|n| n.parse::<usize>().ok()).filter(|&n| n < 64).map(Action::Deploy),
        })
    }
}

impl Battle {
    /// Huella (FNV-1a) del estado relevante. En el modo en red cada acción viaja con la
    /// huella resultante: si los dos teléfonos difieren, se detecta al instante.
    pub fn state_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |v: i64| { for b in v.to_le_bytes() { h ^= b as u64; h = h.wrapping_mul(0x0000_0100_0000_01b3); } };
        mix(self.turn as i64); mix(self.turn_num as i64); mix(self.seq as i64);
        mix(self.deploying as i64); mix(self.over as i64); mix(self.winner.map(|w| w as i64).unwrap_or(-1));
        mix(self.rng.0 as i64);
        for p in &self.p {
            mix(p.pa as i64); mix(p.pa_bonus as i64); mix(p.used_skill as i64);
            mix(p.hand.len() as i64); mix(p.deck.len() as i64);
            mix(p.joker_used as i64); mix(p.heal_used as i64); mix(p.shield_used as i64); mix(p.shield_on as i64);
            match &p.field {
                None => mix(-1),
                Some(f) => {
                    for v in [f.hp, f.max_hp, f.atk, f.aegis, f.barrier, f.shield_dice, f.fire, f.poison, f.bleed, f.regen, f.rebirths] { mix(v as i64); }
                    for b in [f.shield, f.buff, f.frozen, f.stun, f.asleep, f.decoy, f.used_skill2] { mix(b as i64); }
                }
            }
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deck(n: usize) -> Vec<Card> { starter_cards().into_iter().cycle().take(n).collect() }

    fn deploy_all(b: &mut Battle) {
        for pk in 0..2 { if b.must_deploy(pk) { b.act(pk, Action::Deploy(0)).unwrap(); } }
    }

    fn new_battle(seed: u64) -> Battle {
        let mut b = Battle::new(Rules::default(), ("A".into(), deck(5), None), ("B".into(), deck(5), None), seed);
        deploy_all(&mut b);
        b
    }

    #[test]
    fn el_motor_es_determinista() {
        let run = |seed| {
            let mut b = new_battle(seed);
            for _ in 0..6 { let t = b.turn; let _ = b.act(t, Action::Attack); let _ = b.act(t, Action::Pass); }
            (b.p[0].field.as_ref().map(|f| f.hp), b.p[1].field.as_ref().map(|f| f.hp), b.turn_num)
        };
        assert_eq!(run(7), run(7));
    }

    #[test]
    fn solo_actua_el_jugador_del_turno() {
        let mut b = new_battle(1);
        assert_eq!(b.turn, 0);
        assert_eq!(b.act(1, Action::Attack), Err("No es tu turno"));
        assert_eq!(b.act(1, Action::Skill(0)), Err("No es tu turno"));
    }

    /// Regresión del bug «ya usaste esta habilidad» en turnos de la IA:
    /// las banderas de habilidad usada son por jugador y se limpian al empezar SU turno.
    #[test]
    fn habilidad_usada_no_se_arrastra_entre_jugadores() {
        let mut b = new_battle(3);
        b.p[0].pa = 10;
        b.fm(0).unwrap().card.skill = Skill::Aegis;
        b.fm(0).unwrap().card.skill2 = Skill::None;
        b.act(0, Action::Skill(0)).unwrap();
        assert!(b.p[0].used_skill && b.f(0).unwrap().aegis > 0);
        assert_eq!(b.act(0, Action::Skill(0)), Err("Ya usaste tu habilidad este turno"));
        b.act(0, Action::Pass).unwrap();
        assert_eq!(b.turn, 1);
        assert!(!b.p[1].used_skill, "la bandera del rival no debe heredar la del jugador");
        b.p[1].pa = 10;
        b.fm(1).unwrap().card.skill = Skill::Shield;
        assert_eq!(b.legal(1, Action::Skill(0)), Ok(()));
        b.act(1, Action::Skill(0)).unwrap();
        assert!(b.p[1].used_skill);
        b.act(1, Action::Pass).unwrap();
        assert!(!b.p[0].used_skill, "al volver a su turno se limpia");
        assert_eq!(b.legal(0, Action::Skill(0)), Ok(()));
    }

    #[test]
    fn economia_de_pa() {
        let mut b = new_battle(5);
        assert_eq!(b.p[0].pa, 4);
        b.act(0, Action::Pass).unwrap();
        assert_eq!(b.p[1].pa, 4, "el primer turno de cada jugador no suma +2");
        b.act(1, Action::Pass).unwrap();
        assert_eq!(b.p[0].pa, 4 + 2 + 1, "sin habilidad usada: +2 +1");
    }

    #[test]
    fn carga_da_pa_acumulados() {
        let mut b = new_battle(9);
        b.act(0, Action::Charge).unwrap();
        assert_eq!(b.p[0].pa_bonus, 4);
        assert_eq!(b.turn, 1);
        assert_eq!(b.p[1].pa, 4 + 1, "primer turno del rival: base + 1 acumulado");
    }

    #[test]
    fn partidas_aleatorias_terminan_sin_paniquear() {
        for seed in 0..60u64 {
            let mut b = Battle::new(Rules::default(), ("A".into(), deck(6), None), ("B".into(), deck(6), None), seed);
            let mut r = Rng::new(seed ^ 0xABCD);
            let mut guard = 0;
            while !b.over && guard < 20000 {
                guard += 1;
                for pk in 0..2 { if b.must_deploy(pk) { let n = b.p[pk].hand.len() as u32; b.act(pk, Action::Deploy(r.below(n) as usize)).unwrap(); } }
                if b.over { break; }
                let t = b.turn;
                let acts = [Action::Attack, Action::Attack, Action::Attack, Action::Attack, Action::Skill(0), Action::Skill(1), Action::Joker, Action::Heal, Action::Shield, Action::Swap, Action::Charge, Action::Pass];
                let a = acts[r.below(acts.len() as u32) as usize];
                if b.act(t, a).is_err() && b.act(t, Action::Attack).is_err() { let _ = b.act(t, Action::Pass); }
                b.take_events();
            }
            assert!(b.over, "la partida {seed} no terminó (turno {})", b.turn_num);
        }
    }

    #[test]
    fn congelar_salta_el_turno_del_rival() {
        let mut b = new_battle(11);
        b.p[0].pa = 10;
        b.fm(0).unwrap().card.skill = Skill::Freeze;
        b.fm(1).unwrap().thaw_prot = false;
        b.act(0, Action::Skill(0)).unwrap();
        b.act(0, Action::Pass).unwrap();
        assert_eq!(b.turn, 0, "el turno vuelve a quien congeló");
        assert!(b.f(1).unwrap().thaw_prot);
        assert_eq!(b.p[1].pa_bonus, 2);
    }

    #[test]
    fn codigos_de_accion_ida_y_vuelta_y_huella_estable() {
        for a in [Action::Attack, Action::Skill(0), Action::Skill(1), Action::Charge, Action::Pass, Action::Swap, Action::Joker, Action::Heal, Action::Shield, Action::Deploy(2)] {
            assert_eq!(Action::from_code(&a.code()), Some(a));
        }
        assert_eq!(Action::from_code("Z9"), None);
        assert_eq!(Action::from_code("D999"), None);
        let (mut a, mut b) = (new_battle(21), new_battle(21));
        assert_eq!(a.state_hash(), b.state_hash());
        for _ in 0..8 { let t = a.turn; let _ = a.act(t, Action::Attack); let _ = b.act(t, Action::Attack); let _ = a.act(t, Action::Pass); let _ = b.act(t, Action::Pass); }
        assert_eq!(a.state_hash(), b.state_hash());
        let h = a.state_hash();
        let t = a.turn; a.act(t, Action::Attack).ok();
        assert_ne!(a.state_hash(), h, "la huella debe cambiar al cambiar el estado");
    }
}
