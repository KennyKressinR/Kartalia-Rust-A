//! IA de Kartalia. Función pura: dado el estado de la batalla elige UNA acción
//! entre las que el motor declara legales. Nunca toca banderas del jugador humano
//! ni genera avisos: si algo no fuera legal simplemente no se considera.

use crate::cards::*;
use crate::game::*;

struct Tuning {
    /// Probabilidad de elegir al azar entre las acciones legales (error humano).
    mistake: f32,
    /// Ruido sumado a cada puntuación.
    noise: f32,
    /// Multiplicador del valor de las habilidades.
    skill_w: f32,
    /// ¿Usa Escudo/Comodín/Curación/Cambio de carta?
    tactics: bool,
}

fn tuning(d: Difficulty) -> Tuning {
    match d {
        Difficulty::Easy => Tuning { mistake: 0.30, noise: 14.0, skill_w: 0.5, tactics: false },
        Difficulty::Normal => Tuning { mistake: 0.10, noise: 8.0, skill_w: 0.8, tactics: false },
        Difficulty::Hard => Tuning { mistake: 0.02, noise: 3.0, skill_w: 1.0, tactics: true },
        Difficulty::Extreme | Difficulty::Nightmare => Tuning { mistake: 0.0, noise: 0.0, skill_w: 1.15, tactics: true },
    }
}

/// Daño esperado de un ataque normal (dado 1-6) contra el rival.
fn exp_attack(me: &Fighter, foe: &Fighter) -> f32 {
    let (bonus, immune) = affinity_bonus(me.card.aff, foe.card.aff, me.atk);
    if immune { return 0.0; }
    let mut per = 0.61 * me.atk as f32 + 1.7 + bonus as f32 * 0.8;
    if me.buff { per *= 1.25; }
    per *= 1.0 - foe.def_pct / 100.0;
    per -= match foe.card.passive { Passive::IronHide => 4.0, Passive::Bulwark if foe.hp_frac() >= 0.7 => per * 0.25, _ => 0.0 };
    let strikes = me.card.passive.strikes() as f32;
    let cap = me.card.passive.hit_cap().unwrap_or(1000) as f32;
    (per.min(cap)).max(1.0) * strikes
}

fn defenses(f: &Fighter) -> f32 { (f.barrier + f.shield_dice + f.aegis) as f32 + if f.shield { 20.0 } else { 0.0 } }

fn skill_value(b: &Battle, pk: usize, slot: usize, me: &Fighter, foe: &Fighter, atk: f32) -> f32 {
    let s = me.card.skill_at(slot);
    let pa_left = (b.p[pk].pa - me.card.skill_pa(slot)) as f32;
    let missing = (me.max_hp - me.hp) as f32;
    let miss_frac = missing / me.max_hp.max(1) as f32;
    let foe_max = foe.max_hp as f32;
    let foe_atk = foe.atk as f32;
    let can_attack_after = pa_left >= 1.0;
    match s {
        Skill::None => -1.0,
        Skill::Heal => { let a = me.card.amount(Skill::Heal, slot) as f32; if miss_frac > 0.3 { a.min(missing) * 1.3 } else { 0.0 } }
        Skill::Regen => if me.regen == 0 && miss_frac > 0.25 { me.card.amount(Skill::Regen, slot) as f32 * 2.4 } else { 0.0 },
        Skill::Shield => if !me.shield && foe_atk >= 30.0 { foe_atk * 0.35 } else { 0.0 },
        Skill::Barrier => if me.barrier == 0 && foe_atk >= 30.0 { 30.0 } else { 0.0 },
        Skill::ShieldDice => if me.shield_dice < 9 && foe_atk >= 30.0 { 14.0 } else { 0.0 },
        Skill::Aegis => if me.aegis == 0 { (me.max_hp as f32 * 0.3).clamp(40.0, 150.0) * 0.55 } else { 0.0 },
        Skill::Decoy => if !me.decoy { foe_atk * 0.5 } else { 0.0 },
        Skill::Buff => if !me.buff && can_attack_after { atk * 0.25 } else { 0.0 },
        Skill::Sacrifice => if me.hp_frac() > 0.5 && can_attack_after { atk * 0.35 - me.hp as f32 * 0.1 } else { 0.0 },
        Skill::VampStrike => if !me.vamp_next && can_attack_after && miss_frac > 0.15 { atk * 0.4 } else { 0.0 },
        Skill::Fire => if foe.fire == 0 { me.card.amount(Skill::Fire, slot) as f32 * 2.2 } else { 0.0 },
        Skill::Poison => if foe.poison == 0 { foe_max * 0.065 * 0.9 } else { 0.0 },
        Skill::Cut => if foe.bleed == 0 { foe_max * 0.06 * 0.9 } else { 0.0 },
        Skill::Stun => if !foe.stun { 12.0 } else { 0.0 },
        Skill::Freeze => if !foe.frozen && !foe.thaw_prot { 26.0 + foe_atk * 0.4 } else { 0.0 },
        Skill::Sleep => if !foe.asleep && !foe.sleep_cool && foe.card.skill != Skill::None { 8.0 } else { 0.0 },
        Skill::PaSurge => if b.p[pk].pa <= 2 { 16.0 } else { 0.0 },
        Skill::ArmorBreak => { let d = defenses(foe); if d > 0.0 { d * 0.6 } else { 0.0 } }
        Skill::Rally => if miss_frac > 0.18 { (me.max_hp as f32 * 0.15).min(50.0).min(missing) + 6.0 } else { 0.0 },
        Skill::Harvest => if me.hv == 0 { 6.0 } else { 0.0 },
        Skill::BloodPact => if me.hp_frac() > 0.7 && !b.p[pk].hand.is_empty() && !b.p[pk].rel_pend { 4.0 } else { 0.0 },
        Skill::SwapHp => if foe.hp as f32 > me.hp as f32 * 1.4 { (foe.hp - me.hp) as f32 * 0.8 } else { 0.0 },
        Skill::Double | Skill::Triple | Skill::Quad => {
            let (n, mul, cap) = match s { Skill::Double => (2.0, 0.8, 40.0), Skill::Triple => (3.0, 0.65, 30.0), _ => (4.0, 0.55, 24.0) };
            let per = (0.61 * me.atk as f32 * mul + 1.7).min(cap) * (1.0 - foe.def_pct / 100.0);
            (per * n - atk * 0.9).max(0.0)
        }
        // Solo cuando acaba la partida o la carta está a punto de caer
        Skill::LastCard => if me.hp as f32 >= foe.hp as f32 || (me.hp_frac() < 0.2 && foe.hp_frac() < 0.5) { if me.hp >= foe.hp { 400.0 } else { 40.0 } } else { -1.0 },
        Skill::Explosion => {
            let d = (me.hp + me.atk) as f32 * (1.0 - foe.def_pct / 100.0);
            if d.min(foe_max * 0.35) >= foe.hp as f32 { 400.0 } else if me.hp_frac() < 0.15 { 30.0 } else { -1.0 }
        }
    }
}

fn card_score(c: &Fighter, foe: Option<&Fighter>) -> f32 {
    let mut s = c.hp as f32 * 0.6 + c.atk as f32 * 2.0 + (c.card.skill.pc() + c.card.skill2.pc() + c.card.passive.pc()) as f32 * 1.5;
    if let Some(f) = foe {
        let (adv, imm) = affinity_bonus(c.card.aff, f.card.aff, c.atk);
        if adv > 0 { s += 40.0; }
        if imm { s -= 70.0; }
        let (adv2, imm2) = affinity_bonus(f.card.aff, c.card.aff, f.atk);
        if adv2 > 0 { s -= 30.0; }
        if imm2 { s += 30.0; }
    }
    s * c.hp_frac().max(0.15)
}

/// Qué carta de la mano desplegar.
pub fn pick_deploy(b: &Battle, pk: usize, d: Difficulty, rng: &mut Rng) -> usize {
    let hand = &b.p[pk].hand;
    if hand.len() <= 1 { return 0; }
    if d == Difficulty::Easy && rng.chance(0.5) { return rng.below(hand.len() as u32) as usize; }
    let foe = b.f(1 - pk);
    let mut best = (0usize, f32::MIN);
    for (i, c) in hand.iter().enumerate() {
        let sc = card_score(c, foe);
        if sc > best.1 { best = (i, sc); }
    }
    best.0
}

/// Elige la siguiente acción de la IA `pk`. Siempre devuelve una acción legal
/// (o `Pass`, que siempre lo es durante el propio turno).
pub fn decide(b: &Battle, pk: usize, d: Difficulty, rng: &mut Rng) -> Action {
    if b.over { return Action::Pass; }
    if b.must_deploy(pk) { return Action::Deploy(pick_deploy(b, pk, d, rng)); }
    let t = tuning(d);
    let (Some(me), Some(foe)) = (b.f(pk), b.f(1 - pk)) else { return Action::Pass };
    let pa = b.p[pk].pa;
    let atk = exp_attack(me, foe);

    let mut cands: Vec<(Action, f32)> = Vec::with_capacity(10);
    let mut push = |a: Action, v: f32| { if b.legal(pk, a).is_ok() { cands.push((a, v)); } };

    // Ataque: siempre es la base; el golpe mortal pesa mucho
    let lethal = atk * 1.0 >= foe.hp as f32 * 0.9;
    push(Action::Attack, atk + if lethal { 150.0 } else { 0.0 } + 1.0);

    for slot in 0..2 {
        let s = me.card.skill_at(slot);
        if s == Skill::None { continue; }
        let v = skill_value(b, pk, slot, me, foe, atk);
        if v > 0.0 {
            // Una habilidad cuesta PA que ya no se gastan en atacar
            let cost = me.card.skill_pa(slot) as f32;
            push(Action::Skill(slot), v * t.skill_w - cost * 2.0 + 6.0 + if v >= 400.0 { 300.0 } else { 0.0 });
        }
    }

    if t.tactics {
        let missing = (me.max_hp - me.hp) as f32;
        push(Action::Heal, if missing >= b.rules.heal_amount as f32 { b.rules.heal_amount as f32 * 1.1 } else { 0.0 });
        push(Action::Joker, 10.0);
        push(Action::Shield, if foe.atk >= 40 && !b.p[pk].shield_on { 12.0 + foe.atk as f32 * 0.2 } else { 0.0 });
        // Cambiar de carta si la actual está muy mal parada y hay una mucho mejor
        if me.hp_frac() < 0.35 || exp_attack(me, foe) < 8.0 {
            if let Some(best) = b.p[pk].hand.iter().map(|c| card_score(c, Some(foe))).reduce(f32::max) {
                let cur = card_score(me, Some(foe));
                if best > cur + 40.0 { push(Action::Swap, (best - cur) * 0.5); }
            }
        }
        if pa == 1 && atk < 12.0 { push(Action::Charge, 9.0); }
    }
    push(Action::Pass, 0.5);

    if cands.is_empty() { return Action::Pass; }
    if t.mistake > 0.0 && rng.chance(t.mistake) {
        return cands[rng.below(cands.len() as u32) as usize].0;
    }
    let mut best = (Action::Pass, f32::MIN);
    for (a, v) in &cands {
        let n = if t.noise > 0.0 { (rng.next_u32() as f32 / u32::MAX as f32 - 0.5) * t.noise } else { 0.0 };
        if v + n > best.1 { best = (*a, v + n); }
    }
    // Sin PA lo único útil es pasar
    if pa < 1 && matches!(best.0, Action::Attack) { return Action::Pass; }
    best.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deck(n: usize, off: usize) -> Vec<Card> { starter_cards().into_iter().cycle().skip(off).take(n).collect() }

    fn play_ai_vs_ai(seed: u64, da: Difficulty, db: Difficulty) -> Battle {
        let mut b = Battle::new(Rules::default(), ("IA-A".into(), deck(6, 0), None), ("IA-B".into(), deck(6, 3), None), seed);
        let mut rng = Rng::new(seed + 99);
        let mut steps = 0;
        while !b.over && steps < 6000 {
            steps += 1;
            for pk in 0..2 {
                if b.must_deploy(pk) {
                    let a = decide(&b, pk, if pk == 0 { da } else { db }, &mut rng);
                    b.act(pk, a).expect("el despliegue de la IA debe ser legal");
                }
            }
            if b.over { break; }
            let t = b.turn;
            let a = decide(&b, t, if t == 0 { da } else { db }, &mut rng);
            assert!(b.legal(t, a).is_ok(), "la IA eligió una acción ilegal {a:?}");
            b.act(t, a).unwrap();
            b.take_events();
        }
        b
    }

    #[test]
    fn la_ia_siempre_juega_acciones_legales_y_termina() {
        let mut finished = 0;
        for seed in 0..40u64 {
            let da = Difficulty::ALL[(seed % 5) as usize];
            let db = Difficulty::ALL[((seed / 5) % 5) as usize];
            let b = play_ai_vs_ai(seed, da, db);
            if b.over { finished += 1; }
        }
        assert!(finished >= 30, "demasiadas partidas sin terminar: {finished}/40");
    }

    /// Regresión: tras usar el humano una habilidad (Égida), la IA debe poder actuar en su turno.
    #[test]
    fn la_ia_actua_tras_la_habilidad_del_humano() {
        let mut b = Battle::new(Rules::default(), ("Tú".into(), deck(5, 0), None), ("IA".into(), deck(5, 2), None), 4);
        b.human = Some(0);
        for pk in 0..2 { b.act(pk, Action::Deploy(0)).unwrap(); }
        let mut rng = Rng::new(1);
        // El humano usa una habilidad y pasa
        let skill_slot = (0..2).find(|&s| b.legal(0, Action::Skill(s)).is_ok());
        if let Some(s) = skill_slot { b.act(0, Action::Skill(s)).unwrap(); }
        b.act(0, Action::Pass).unwrap();
        assert_eq!(b.turn, 1);
        let a = decide(&b, 1, Difficulty::Extreme, &mut rng);
        assert_ne!(a, Action::Pass, "la IA tenía PA y acciones útiles; no debe pasar");
        assert!(b.legal(1, a).is_ok());
        b.act(1, a).unwrap();
    }

    #[test]
    fn despliegue_elige_una_carta_valida() {
        let b = Battle::new(Rules::default(), ("A".into(), deck(5, 0), None), ("B".into(), deck(5, 1), None), 2);
        let mut rng = Rng::new(3);
        for d in Difficulty::ALL {
            let i = pick_deploy(&b, 1, d, &mut rng);
            assert!(i < b.p[1].hand.len());
        }
    }
}
