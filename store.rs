//! Persistencia mínima en un archivo de texto (`kartalia.txt`) dentro del
//! almacenamiento interno de la app. Sin dependencias y tolerante a errores:
//! las líneas desconocidas se ignoran y los valores inválidos se normalizan.

use crate::cards::*;
use crate::game::{Difficulty, Rules};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub zoom: f32,
    pub theme: usize,
    pub difficulty: Difficulty,
    pub player: String,
    pub rules: Rules,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { zoom: 1.0, theme: 0, difficulty: Difficulty::Normal, player: String::from("Jugador"), rules: Rules::default() }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Save {
    pub cards: Vec<Card>,
    /// Nombres de las cartas del mazo elegido para jugar contra la IA.
    pub deck: Vec<String>,
    pub settings: Settings,
    pub stats: Stats,
}

impl Default for Save {
    fn default() -> Self {
        let cards = starter_cards();
        let deck = cards.iter().take(6).map(|c| c.name.clone()).collect();
        Save { cards, deck, settings: Settings::default(), stats: Stats::default() }
    }
}

const FILE: &str = "kartalia.txt";

pub fn path_in(dir: &Path) -> PathBuf { dir.join(FILE) }

pub fn card_line(c: &Card) -> String {
    format!(
        "card={}|{}|{}|{}|{}|{}|{}|{}|{},{}|{},{}|{},{}|{},{}|{}|{}|{}|{}",
        c.name, c.art, c.hp, c.atk, c.skill.id(), c.skill2.id(), c.passive.id(), c.aff.id(),
        c.amt.heal[0], c.amt.heal[1], c.amt.regen[0], c.amt.regen[1], c.amt.fire[0], c.amt.fire[1],
        c.amt.pasurge[0], c.amt.pasurge[1], c.amt.guardian, c.amt.cursed, c.amt.immo, c.relay
    )
}

fn pair(s: &str, def: i32) -> [i32; 2] {
    let mut it = s.split(',').map(|x| x.trim().parse::<i32>().unwrap_or(def));
    [it.next().unwrap_or(def), it.next().unwrap_or(def)]
}

pub fn parse_card(v: &str) -> Option<Card> {
    let f: Vec<&str> = v.split('|').collect();
    if f.len() < 8 { return None; }
    let num = |i: usize, d: i32| f.get(i).and_then(|x| x.trim().parse::<i32>().ok()).unwrap_or(d);
    let mut c = Card::blank();
    c.name = f[0].to_string();
    c.art = f[1].to_string();
    c.hp = num(2, 300);
    c.atk = num(3, 50);
    c.skill = Skill::from_id(f[4]);
    c.skill2 = Skill::from_id(f[5]);
    c.passive = Passive::from_id(f[6]);
    c.aff = Aff::from_id(f[7]);
    let d = Amounts::default();
    c.amt.heal = pair(f.get(8).copied().unwrap_or(""), d.heal[0]);
    c.amt.regen = pair(f.get(9).copied().unwrap_or(""), d.regen[0]);
    c.amt.fire = pair(f.get(10).copied().unwrap_or(""), d.fire[0]);
    c.amt.pasurge = pair(f.get(11).copied().unwrap_or(""), d.pasurge[0]);
    c.amt.guardian = num(12, d.guardian);
    c.amt.cursed = num(13, d.cursed);
    c.amt.immo = num(14, d.immo);
    c.relay = f.get(15).map(|s| s.to_string()).unwrap_or_default();
    normalize(&mut c);
    Some(c)
}

pub fn serialize(s: &Save) -> String {
    let st = &s.settings;
    let r = &st.rules;
    let mut out = String::from("# Kartalia — datos guardados (no editar a mano mientras la app está abierta)\n");
    out += &format!("zoom={:.2}\ntheme={}\ndiff={}\nplayer={}\n", st.zoom, st.theme, st.difficulty.id(), st.player.replace('\n', " "));
    out += &format!(
        "pa_base={}\npa_max={}\nswap_min={}\ndeck_max={}\njoker_max={}\nheal_max={}\nheal_amount={}\nshield_max={}\n",
        r.pa_base, r.pa_max, r.swap_min, r.deck_max, r.joker_max, r.heal_max, r.heal_amount, r.shield_max
    );
    out += &format!("wins={}\nlosses={}\ndraws={}\n", s.stats.wins, s.stats.losses, s.stats.draws);
    out += &format!("deck={}\n", s.deck.join(";"));
    for c in &s.cards { out += &card_line(c); out.push('\n'); }
    out
}

pub fn parse(text: &str) -> Save {
    let mut s = Save { cards: Vec::new(), deck: Vec::new(), settings: Settings::default(), stats: Stats::default() };
    let mut got_cards = false;
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let n = |d: i32| v.trim().parse::<i32>().unwrap_or(d);
        let r = &mut s.settings.rules;
        match k.trim() {
            "zoom" => s.settings.zoom = v.trim().parse::<f32>().unwrap_or(1.0).clamp(0.7, 1.6),
            "theme" => s.settings.theme = n(0).max(0) as usize,
            "diff" => s.settings.difficulty = Difficulty::from_id(v.trim()),
            "player" => { let p = v.trim(); if !p.is_empty() { s.settings.player = p.chars().take(16).collect(); } }
            "pa_base" => r.pa_base = n(4).clamp(1, 10),
            "pa_max" => r.pa_max = n(10).clamp(4, 20),
            "swap_min" => r.swap_min = n(2).clamp(1, 10),
            "deck_max" => r.deck_max = n(10).clamp(3, 20) as usize,
            "joker_max" => r.joker_max = n(3).clamp(0, 9) as u8,
            "heal_max" => r.heal_max = n(3).clamp(0, 9) as u8,
            "heal_amount" => r.heal_amount = n(20).clamp(5, 60),
            "shield_max" => r.shield_max = n(2).clamp(0, 9) as u8,
            "wins" => s.stats.wins = n(0).max(0) as u32,
            "losses" => s.stats.losses = n(0).max(0) as u32,
            "draws" => s.stats.draws = n(0).max(0) as u32,
            "deck" => s.deck = v.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
            "card" => if let Some(c) = parse_card(v) { s.cards.push(c); got_cards = true; },
            _ => {}
        }
    }
    if s.settings.rules.pa_base > s.settings.rules.pa_max { s.settings.rules.pa_base = s.settings.rules.pa_max; }
    if !got_cards { s.cards = starter_cards(); }
    let names: Vec<String> = s.cards.iter().map(|c| c.name.clone()).collect();
    s.deck.retain(|n| names.contains(n));
    s.deck.dedup();
    let max = s.settings.rules.deck_max;
    s.deck.truncate(max);
    if s.deck.is_empty() { s.deck = names.into_iter().take(6.min(max)).collect(); }
    s
}

pub fn load(dir: &Path) -> Save {
    match fs::read_to_string(path_in(dir)) {
        Ok(t) => parse(&t),
        Err(_) => Save::default(),
    }
}

/// Guardado atómico: escribe a un temporal y renombra, para no corromper el archivo.
pub fn save(dir: &Path, s: &Save) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join("kartalia.tmp");
    fs::write(&tmp, serialize(s))?;
    fs::rename(&tmp, path_in(dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        let mut s = Save::default();
        s.settings.zoom = 1.25;
        s.settings.theme = 3;
        s.settings.difficulty = Difficulty::Extreme;
        s.settings.rules.pa_max = 12;
        s.stats.wins = 7;
        let mut c = Card::blank();
        c.name = "Prueba ñandú".into();
        c.skill = Skill::Fire; c.amt.fire[0] = 35;
        c.passive = Passive::Guardian; c.amt.guardian = 25;
        normalize(&mut c);
        s.cards.push(c.clone());
        let t = serialize(&s);
        let p = parse(&t);
        assert_eq!(p.settings, s.settings);
        assert_eq!(p.stats, s.stats);
        assert_eq!(p.cards.len(), s.cards.len());
        assert_eq!(p.cards.last().unwrap(), &c);
        assert_eq!(p.deck, s.deck);
    }

    #[test]
    fn basura_no_rompe_la_carga() {
        let p = parse("zoom=abc\ncard=x|y\n???\ndeck=zzz\nwins=-5\n");
        assert!(!p.cards.is_empty());
        assert!(!p.deck.is_empty());
        assert_eq!(p.stats.wins, 0);
        assert!((0.7..=1.6).contains(&p.settings.zoom));
    }

    #[test]
    fn guardar_y_cargar_en_disco() {
        let dir = std::env::temp_dir().join(format!("kartalia_test_{}", std::process::id()));
        let mut s = Save::default();
        s.settings.player = "Kenny".into();
        save(&dir, &s).unwrap();
        assert_eq!(load(&dir).settings.player, "Kenny");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
