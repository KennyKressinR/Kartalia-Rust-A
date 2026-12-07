//! Catálogo de Kartalia: habilidades, pasivas, afinidades y reglas de balance.
//! Dominio puro: no depende de la interfaz ni de Android.

// ───────────────────────────── Habilidades ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Skill {
    None, Shield, Heal, Regen, Buff, Fire, Poison, Barrier, Stun, Double, Triple, Quad,
    PaSurge, Sacrifice, Freeze, Sleep, ShieldDice, VampStrike, LastCard, Explosion,
    ArmorBreak, Rally, Decoy, Cut, Harvest, BloodPact, SwapHp, Aegis,
}

/// (variante, id, nombre, icono, PC de construcción, PA base, descripción)
type SkillRow = (Skill, &'static str, &'static str, &'static str, i32, i32, &'static str);

const SKILLS: [SkillRow; 28] = [
    (Skill::None, "none", "Sin habilidad", "—", 0, 0, "—"),
    (Skill::Shield, "shield", "Escudo", "🛡", 7, 2, "Bloquea la mitad del próximo golpe recibido."),
    (Skill::Heal, "heal", "Curación", "💚", 8, 2, "Recuperas 10–50 HP (más curación = más PA)."),
    (Skill::Regen, "regen", "Regenerar", "💛", 8, 3, "Curas HP al inicio de cada turno durante 3 turnos."),
    (Skill::Buff, "buff", "Furia", "💪", 7, 1, "Tu próximo ataque pega 25 % más fuerte."),
    (Skill::Fire, "fire", "Fuego", "🔥", 8, 3, "Tiras dado: quema al rival 3 turnos (10–50 por turno)."),
    (Skill::Poison, "poison", "Veneno", "☠", 8, 2, "Veneno 1,5 %, 2 % y 3 % de los HP máx del rival, 3 turnos."),
    (Skill::Barrier, "barrier", "Barrera", "🔵", 7, 3, "Absorbe 50 de daño durante 2 turnos."),
    (Skill::Stun, "stun", "Parálisis", "⚡", 8, 2, "El rival pierde 2 PA el próximo turno (nunca baja de 1)."),
    (Skill::Double, "double", "Doble Golpe", "⚔", 11, 2, "Dos golpes al 80 % (máx. 40 por golpe)."),
    (Skill::Triple, "triple", "Triple Golpe", "⚔", 14, 3, "Tres golpes al 65 % (máx. 30 por golpe)."),
    (Skill::Quad, "quad", "Golpe Cuádruple", "💥", 17, 4, "Cuatro golpes al 55 % (máx. 24 por golpe)."),
    (Skill::PaSurge, "pasurge", "PA Surge", "⚡", 5, 2, "Ganas 2–5 PA ahora; el próximo golpe recibido hace +50 %."),
    (Skill::Sacrifice, "sacrifice", "Sacrificio", "💉", 9, 3, "Pierdes 25 % de tu HP: próximo golpe +35 % y regeneras 4 HP ×3."),
    (Skill::Freeze, "freeze", "Congelar", "❄", 10, 4, "El rival pierde su turno y vuelve con +2 PA. No encadenable."),
    (Skill::Sleep, "sleep", "Sueño", "😴", 8, 3, "El rival no puede usar habilidades su próximo turno."),
    (Skill::ShieldDice, "shielddice", "Escudo Dado", "🎲", 6, 2, "Escudo absorbente = dado × 3 (máx. 18)."),
    (Skill::VampStrike, "vampstrike", "Golpe Vampiro", "😈", 9, 2, "Tu próximo ataque cura 40 % del daño (máx. 25)."),
    (Skill::LastCard, "lastcard", "Carta Final", "💀", 12, 4, "Te sacrificas: daño = tu HP actual. La siguiente carta gana +20 ATK y +2 PA."),
    (Skill::Explosion, "explosion", "Explosión", "💥", 16, 3, "Mueres: daño = HP + ATK (máx. 35 % de los HP máx del rival)."),
    (Skill::ArmorBreak, "armorbreak", "Rompe-Armadura", "⚒", 7, 3, "Anula escudos y barreras del rival; su próximo ataque hace −40 %."),
    (Skill::Rally, "rally", "Refortalecer", "📣", 8, 3, "Curas 15 % de tus HP máx (máx. 50) y ganas +1 PA."),
    (Skill::Decoy, "decoy", "Señuelo", "🎩", 6, 2, "El próximo ataque físico del rival falla automáticamente."),
    (Skill::Cut, "cut", "Corte", "✂", 8, 2, "Sangrado: 2 % de los HP máx del rival por turno, 3 turnos."),
    (Skill::Harvest, "harvest", "Cosecha Vital", "🌿", 12, 2, "2 turnos tus ataques hacen −50 %; el 3.º ×2 y te curas el daño."),
    (Skill::BloodPact, "bloodpact", "Pacto de Relevo", "💉", 8, 2, "Pierdes 50 % de HP: la próxima carta entra con 50 % de defensa y +50 % de daño."),
    (Skill::SwapHp, "swaphp", "Intercambio Vital", "♻", 12, 3, "Intercambias tu vida con la del rival; él gana defensa y cura 20 HP/turno."),
    (Skill::Aegis, "aegis", "Égida", "🛡", 10, 3, "Barra de escudo azul = 30 % de tu vida (40–150) que recibe el daño primero."),
];

impl Skill {
    pub const ALL: [Skill; 28] = [
        Skill::None, Skill::Shield, Skill::Heal, Skill::Regen, Skill::Buff, Skill::Fire,
        Skill::Poison, Skill::Barrier, Skill::Stun, Skill::Double, Skill::Triple, Skill::Quad,
        Skill::PaSurge, Skill::Sacrifice, Skill::Freeze, Skill::Sleep, Skill::ShieldDice,
        Skill::VampStrike, Skill::LastCard, Skill::Explosion, Skill::ArmorBreak, Skill::Rally,
        Skill::Decoy, Skill::Cut, Skill::Harvest, Skill::BloodPact, Skill::SwapHp, Skill::Aegis,
    ];
    fn row(self) -> &'static SkillRow {
        SKILLS.iter().find(|r| r.0 == self).unwrap_or(&SKILLS[0])
    }
    pub fn id(self) -> &'static str { self.row().1 }
    pub fn name(self) -> &'static str { self.row().2 }
    pub fn icon(self) -> &'static str { self.row().3 }
    /// Puntos de Combate (PC) que consume al construir la carta.
    pub fn pc(self) -> i32 { self.row().4 }
    pub fn base_pa(self) -> i32 { self.row().5 }
    pub fn desc(self) -> &'static str { self.row().6 }
    pub fn from_id(id: &str) -> Skill {
        SKILLS.iter().find(|r| r.1 == id).map(|r| r.0).unwrap_or(Skill::None)
    }
    pub fn is_multi(self) -> bool { matches!(self, Skill::Double | Skill::Triple | Skill::Quad) }
    /// Una habilidad con cantidad configurable (curación, regeneración, fuego, PA Surge).
    pub fn configurable(self) -> Option<(i32, i32, i32)> {
        match self {
            Skill::Heal => Some((10, 50, 30)),
            Skill::Regen => Some((10, 40, 10)),
            Skill::Fire => Some((10, 50, 20)),
            Skill::PaSurge => Some((2, 5, 2)),
            _ => None,
        }
    }
}

// ─────────────────────────────── Pasivas ───────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Passive {
    None, Thorns, LastStand, PersistPoison, Resonance, Immovable, Execution, IronHide,
    LifeSteal, Momentum, Resilience, Venomous, Berserker, SpellShield, Rebirth, Rebirth2,
    Rebirth3, Energize, Counter, Bulwark, Vampiric, Swift, Spiked, Volatile, Transform,
    Guardian, Cursed, DoubleStrike, TripleStrike, QuadStrike, Immolation, FailPa, Gamble30,
    Gamble20, RushCharge, Unlucky, MistakeHeal, SixHeal, PaBurst,
}

type PassRow = (Passive, &'static str, &'static str, &'static str, i32, &'static str);

const PASSIVES: [PassRow; 39] = [
    (Passive::None, "none", "Sin pasiva", "—", 0, "—"),
    (Passive::Thorns, "thorns", "Espinas", "🌵", 5, "Devuelve 25 % del daño recibido al atacante (máx. 8, tope 12 por turno)."),
    (Passive::LastStand, "laststand", "Último Aliento", "💢", 7, "Con 30 % de HP o menos, tu daño sube 20 %."),
    (Passive::PersistPoison, "persistpoison", "Veneno Persistente", "🔬", 7, "Reaplicar Veneno prolonga el estado hasta 4 turnos."),
    (Passive::Resonance, "resonance", "Resonancia Elemental", "🔔", 7, "3 ventajas elementales reales = +1 PA en tu próximo turno."),
    (Passive::Immovable, "immovable", "Inamovible", "🗿", 7, "El 1.er golpe de cada turno rival se reduce 10 % (máx. 12)."),
    (Passive::Execution, "execution", "Ejecución", "🗡", 8, "Si el rival tiene 25 % de HP o menos, tus ataques hacen +20 %."),
    (Passive::IronHide, "ironhide", "Piel de Hierro", "🐘", 7, "Los ataques que recibes se reducen en 5 (mínimo 1)."),
    (Passive::LifeSteal, "lifesteal", "Robo de Vida", "💉", 8, "Cada ataque te cura 20 % del daño (máx. 12 HP por turno)."),
    (Passive::Momentum, "momentum", "Ímpetu", "⚡", 7, "+3 de daño por ataque consecutivo (máx. +12)."),
    (Passive::Resilience, "resilience", "Resiliencia", "🔄", 6, "Al inicio de tu turno, con menos de 50 % HP regeneras 5 HP."),
    (Passive::Venomous, "venomous", "Venenoso", "☠", 8, "Cada ataque envenena al rival 2 turnos."),
    (Passive::Berserker, "berserker", "Berserker", "🔨", 9, "+0,35 % de daño por cada 1 % de HP perdido (máx. +35 %)."),
    (Passive::SpellShield, "spellshield", "Escudo Mágico", "🔮", 10, "La primera habilidad defensiva/de estado que te usen cada turno no tiene efecto."),
    (Passive::Rebirth, "rebirth", "Renacimiento", "✨", 12, "Una vez por batalla, al morir vuelves con 25 % de HP."),
    (Passive::Rebirth2, "rebirth2", "Renacimiento II", "✨", 18, "Revives hasta 2 veces con 20 % de HP."),
    (Passive::Rebirth3, "rebirth3", "Renacimiento III", "✨", 24, "Revives hasta 3 veces con 20 % de HP."),
    (Passive::Energize, "energize", "Energizar", "🔋", 6, "Si no usaste habilidad el turno anterior, +1 PA extra."),
    (Passive::Counter, "counter", "Contraataque", "🔁", 6, "Si tu dado falla (1), contraatacas con 20 % de tu ATK (máx. 8)."),
    (Passive::Bulwark, "bulwark", "Baluarte", "🏰", 8, "Con 70 % de HP o más recibes 25 % menos de daño."),
    (Passive::Vampiric, "vampiric", "Vampírico", "😈", 8, "Al eliminar una carta rival recuperas 10 % de tus HP máx (máx. 30)."),
    (Passive::Swift, "swift", "Veloz", "💨", 14, "1.er ataque del turno cuesta 0 PA, el 2.º cuesta 1 (máx. 2 por turno)."),
    (Passive::Spiked, "spiked", "Acorazado", "🐗", 7, "Escudos y barreras activas te dan +5 % de daño."),
    (Passive::Volatile, "volatile", "Volátil", "💣", 7, "Tu dado sube +1 (máx. 6) si sale entre 2 y 5."),
    (Passive::Transform, "transform", "Transformación", "🐛", 10, "Al morir se despliega una carta de relevo elegida de tu mano."),
    (Passive::Guardian, "guardian", "Guardián", "🛡", 8, "Al morir, la siguiente carta entra con HP extra (10–30)."),
    (Passive::Cursed, "cursed", "Maldito", "💜", 8, "Al morir, quien te mató sufre 3–8 de daño por turno ×3."),
    (Passive::DoubleStrike, "doublestrike", "Doble Golpe (pasiva)", "⚔", 22, "Atacar = 2 golpes (máx. 45 por golpe)."),
    (Passive::TripleStrike, "triplestrike", "Triple Golpe (pasiva)", "⚔", 32, "Atacar = 3 golpes (máx. 35 por golpe)."),
    (Passive::QuadStrike, "quadstrike", "Cuádruple Golpe (pasiva)", "⚔", 42, "Atacar = 4 golpes (máx. 28 por golpe)."),
    (Passive::Immolation, "immolation", "Inmolación", "💥", 8, "Al morir, explota e inflige 10–50 de daño al enemigo."),
    (Passive::FailPa, "failpa", "Fallo Útil", "🔻", 7, "Cada 1 que sacas te da 1 PA (máx. 3 por turno)."),
    (Passive::Gamble30, "gamble30", "Apostador", "🎲", 4, "−25 % de suerte en los dados y +30 % de daño."),
    (Passive::Gamble20, "gamble20", "Tahúr", "🃏", 3, "−25 % de suerte en los dados y +20 % de daño."),
    (Passive::RushCharge, "rushcharge", "Todo o Nada", "🎰", 4, "−80 % de suerte, +45 % de daño; 3 aciertos cargan un golpe de +80 %."),
    (Passive::Unlucky, "unlucky", "Suerte del Desafortunado", "🍀", 12, "Cada 1 (tuyo o del rival) da una carga: +8 % / +6 % de daño (máx. 6)."),
    (Passive::MistakeHeal, "mistakeheal", "Aprender del Error", "💊", 6, "5 fallos: curas 25 % de tus HP y el siguiente ataque +5 %."),
    (Passive::SixHeal, "sixheal", "Racha de Seises", "🔥", 5, "6 seises: curas 50 % de tu HP actual."),
    (Passive::PaBurst, "paburst", "Dinamo", "🔋", 22, "Cada 6 dados lanzados ganas +6 PA."),
];

impl Passive {
    pub const ALL: [Passive; 39] = [
        Passive::None, Passive::Thorns, Passive::LastStand, Passive::PersistPoison,
        Passive::Resonance, Passive::Immovable, Passive::Execution, Passive::IronHide,
        Passive::LifeSteal, Passive::Momentum, Passive::Resilience, Passive::Venomous,
        Passive::Berserker, Passive::SpellShield, Passive::Rebirth, Passive::Rebirth2,
        Passive::Rebirth3, Passive::Energize, Passive::Counter, Passive::Bulwark,
        Passive::Vampiric, Passive::Swift, Passive::Spiked, Passive::Volatile,
        Passive::Transform, Passive::Guardian, Passive::Cursed, Passive::DoubleStrike,
        Passive::TripleStrike, Passive::QuadStrike, Passive::Immolation, Passive::FailPa,
        Passive::Gamble30, Passive::Gamble20, Passive::RushCharge, Passive::Unlucky,
        Passive::MistakeHeal, Passive::SixHeal, Passive::PaBurst,
    ];
    fn row(self) -> &'static PassRow {
        PASSIVES.iter().find(|r| r.0 == self).unwrap_or(&PASSIVES[0])
    }
    pub fn id(self) -> &'static str { self.row().1 }
    pub fn name(self) -> &'static str { self.row().2 }
    pub fn icon(self) -> &'static str { self.row().3 }
    pub fn pc(self) -> i32 { self.row().4 }
    pub fn desc(self) -> &'static str { self.row().5 }
    pub fn from_id(id: &str) -> Passive {
        PASSIVES.iter().find(|r| r.1 == id).map(|r| r.0).unwrap_or(Passive::None)
    }
    pub fn is_multi(self) -> bool {
        matches!(self, Passive::DoubleStrike | Passive::TripleStrike | Passive::QuadStrike)
    }
    /// Cantidad de golpes por ataque normal (1 si no es multigolpe).
    pub fn strikes(self) -> u32 {
        match self { Passive::DoubleStrike => 2, Passive::TripleStrike => 3, Passive::QuadStrike => 4, _ => 1 }
    }
    /// Máximo de daño por golpe de las pasivas multigolpe.
    pub fn hit_cap(self) -> Option<i32> {
        match self { Passive::DoubleStrike => Some(45), Passive::TripleStrike => Some(35), Passive::QuadStrike => Some(28), _ => None }
    }
}

// ───────────────────────────── Afinidades ──────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Aff { None, Water, Fire, Plant, Rock, Electric, Wind, Poison, Iron, Light, Dark }

impl Aff {
    pub const ALL: [Aff; 11] = [
        Aff::None, Aff::Water, Aff::Fire, Aff::Plant, Aff::Rock, Aff::Electric,
        Aff::Wind, Aff::Poison, Aff::Iron, Aff::Light, Aff::Dark,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Aff::None => "none", Aff::Water => "water", Aff::Fire => "fire", Aff::Plant => "plant",
            Aff::Rock => "rock", Aff::Electric => "electric", Aff::Wind => "wind", Aff::Poison => "poison",
            Aff::Iron => "iron", Aff::Light => "light", Aff::Dark => "dark",
        }
    }
    pub fn from_id(id: &str) -> Aff { Aff::ALL.iter().copied().find(|a| a.id() == id).unwrap_or(Aff::None) }
    pub fn name(self) -> &'static str {
        match self {
            Aff::None => "Ninguna", Aff::Water => "Agua", Aff::Fire => "Fuego", Aff::Plant => "Planta",
            Aff::Rock => "Roca", Aff::Electric => "Eléctrico", Aff::Wind => "Viento", Aff::Poison => "Veneno",
            Aff::Iron => "Acero", Aff::Light => "Luz", Aff::Dark => "Oscuridad",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Aff::None => "—", Aff::Water => "💧", Aff::Fire => "🔥", Aff::Plant => "🌿", Aff::Rock => "🗻",
            Aff::Electric => "⚡", Aff::Wind => "🌀", Aff::Poison => "☠", Aff::Iron => "⚙", Aff::Light => "☀", Aff::Dark => "🌑",
        }
    }
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Aff::None => [136, 136, 136], Aff::Water => [58, 180, 242], Aff::Fire => [224, 90, 26],
            Aff::Plant => [76, 175, 80], Aff::Rock => [158, 124, 74], Aff::Electric => [245, 211, 0],
            Aff::Wind => [128, 222, 234], Aff::Poison => [171, 71, 188], Aff::Iron => [144, 164, 174],
            Aff::Light => [255, 241, 118], Aff::Dark => [124, 77, 255],
        }
    }
    fn strong_vs(self, o: Aff) -> bool {
        matches!((self, o),
            (Aff::Water, Aff::Fire) | (Aff::Fire, Aff::Plant) | (Aff::Plant, Aff::Rock)
            | (Aff::Electric, Aff::Water) | (Aff::Wind, Aff::Electric) | (Aff::Poison, Aff::Plant)
            | (Aff::Iron, Aff::Rock) | (Aff::Light, Aff::Dark) | (Aff::Dark, Aff::Light))
    }
    fn immune_to(self, attacker: Aff) -> bool {
        matches!((self, attacker), (Aff::Rock, Aff::Electric) | (Aff::Wind, Aff::Poison))
    }
}

/// Resultado de la ventaja elemental: (bono de daño, ¿inmune?, ¿hubo ventaja?)
pub fn affinity_bonus(att: Aff, def: Aff, atk: i32) -> (i32, bool) {
    if att == Aff::None || def == Aff::None { return (0, false); }
    if def.immune_to(att) { return (0, true); }
    if att.strong_vs(def) {
        let pct = if att == Aff::Iron && def == Aff::Rock { 0.20 } else { 0.15 };
        return (((atk as f32 * pct).floor() as i32).max(1), false);
    }
    (0, false)
}

// ───────────────────────────── Carta (plantilla) ─────────────────────────────

/// Cantidades configurables por carta, [casilla 1, casilla 2].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Amounts {
    pub heal: [i32; 2],
    pub regen: [i32; 2],
    pub fire: [i32; 2],
    pub pasurge: [i32; 2],
    pub guardian: i32,
    pub cursed: i32,
    pub immo: i32,
}

impl Default for Amounts {
    fn default() -> Self {
        Amounts { heal: [30, 30], regen: [10, 10], fire: [20, 20], pasurge: [2, 2], guardian: 20, cursed: 5, immo: 30 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub name: String,
    pub art: String,
    pub hp: i32,
    pub atk: i32,
    pub skill: Skill,
    pub skill2: Skill,
    pub passive: Passive,
    pub aff: Aff,
    pub amt: Amounts,
    /// Para la pasiva Transformación: nombre de la carta de relevo.
    pub relay: String,
}

impl Card {
    pub fn blank() -> Card {
        let mut c = Card {
            name: String::from("Nueva carta"), art: String::from("🐉"), hp: 300, atk: 50,
            skill: Skill::None, skill2: Skill::None, passive: Passive::None, aff: Aff::None,
            amt: Amounts::default(), relay: String::new(),
        };
        normalize(&mut c);
        c
    }
    pub fn skill_at(&self, slot: usize) -> Skill { if slot == 0 { self.skill } else { self.skill2 } }
    /// Coste en PA de la habilidad de la casilla (0 ó 1), con cantidades configurables.
    pub fn skill_pa(&self, slot: usize) -> i32 {
        let s = self.skill_at(slot);
        let Some((lo, hi, def)) = s.configurable() else { return s.base_pa(); };
        let raw = match s {
            Skill::Heal => self.amt.heal[slot], Skill::Regen => self.amt.regen[slot],
            Skill::Fire => self.amt.fire[slot], _ => self.amt.pasurge[slot],
        };
        let v = if raw == 0 { def } else { raw }.clamp(lo, hi) as f32;
        let (pmin, pmax) = match s { Skill::Heal => (1.0, 3.0), Skill::Regen => (2.0, 6.0), Skill::Fire => (2.0, 4.0), _ => (2.0, 3.0) };
        if s == Skill::Regen {
            return if v <= 20.0 { (2.0 + (v - 10.0) / 10.0 * 2.0).round() as i32 } else { (4.0 + (v - 20.0) / 20.0 * 2.0).round() as i32 };
        }
        ((pmin + (v - lo as f32) / (hi - lo) as f32 * (pmax - pmin)).round() as i32).max(1)
    }
    pub fn amount(&self, s: Skill, slot: usize) -> i32 {
        match s {
            Skill::Heal => self.amt.heal[slot], Skill::Regen => self.amt.regen[slot],
            Skill::Fire => self.amt.fire[slot], Skill::PaSurge => self.amt.pasurge[slot], _ => 0,
        }
    }
}

// ───────────────────────────── Balance (PC) ─────────────────────────────

pub const MIN_POOL: i32 = 170;
pub const HP_MIN: i32 = 150;
pub const HP_MAX: i32 = 1000;
pub const ATK_MIN: i32 = 10;

/// HP efectivo para el cálculo de puntos: por encima de 600 cuesta 5 veces más.
pub fn eff(h: i32) -> f32 { if h > 600 { 600.0 + (h - 600) as f32 / 5.0 } else { h as f32 } }
pub fn pts(h: i32, a: i32) -> f32 { eff(h) + 2.0 * a as f32 }

/// Reserva de puntos disponible según el PC gastado en habilidades y pasiva.
pub fn pool(s1: Skill, s2: Skill, p: Passive) -> i32 {
    let used = s1.pc() + s2.pc() + p.pc();
    (((100 - used) * 7).div_euclid(10) * 10).max(MIN_POOL)
}

/// ATK máximo permitido por las habilidades/pasivas de multigolpe.
pub fn atk_cap(s1: Skill, s2: Skill, p: Passive) -> i32 {
    let mut c = 100;
    for s in [s1, s2] {
        c = c.min(match s { Skill::Double => 80, Skill::Triple => 55, Skill::Quad => 40, _ => 100 });
    }
    c.min(match p { Passive::DoubleStrike => 70, Passive::TripleStrike => 50, Passive::QuadStrike => 35, _ => 100 })
}

pub fn hp_max_for(atk: i32, pool: i32) -> i32 {
    let e = pool as f32 - 2.0 * atk.max(ATK_MIN) as f32;
    let h = if e <= 600.0 { e } else { 600.0 + (e - 600.0) * 5.0 };
    (((h / 5.0 + 1e-6).floor() as i32) * 5).clamp(HP_MIN, HP_MAX)
}

pub fn atk_max_for(hp: i32, pool: i32, cap: i32) -> i32 {
    (((pool as f32 - eff(hp.max(HP_MIN))) / 2.0 + 1e-6).floor() as i32).clamp(ATK_MIN, cap.max(ATK_MIN))
}

/// Defensa (%) por PC sin gastar: 0,25 % por PC libre, máximo 8 %.
pub fn def_pct(c: &Card) -> f32 {
    let used = pts(c.hp, c.atk) / 7.0 + (c.skill.pc() + c.skill2.pc() + c.passive.pc()) as f32;
    let free = (100.0 - used).max(0.0);
    ((free + 1e-6).floor() * 0.25).min(8.0)
}

/// Aplica todas las reglas de balance a una carta (se usa al guardar o cargar).
pub fn normalize(c: &mut Card) {
    if c.passive.is_multi() {
        if c.skill.is_multi() { c.skill = Skill::None; }
        if c.skill2.is_multi() { c.skill2 = Skill::None; }
    }
    if c.skill == c.skill2 && c.skill != Skill::None { c.skill2 = Skill::None; }
    let cap = atk_cap(c.skill, c.skill2, c.passive);
    let p = pool(c.skill, c.skill2, c.passive);
    let mut hp = c.hp.clamp(HP_MIN, HP_MAX);
    let mut atk = c.atk.clamp(ATK_MIN, cap);
    if pts(hp, atk) > p as f32 {
        hp = hp.min(hp_max_for(atk, p));
        if pts(hp, atk) > p as f32 { atk = atk_max_for(hp, p, cap); }
    }
    c.hp = hp;
    c.atk = atk;
    let snap = |v: i32, lo: i32, hi: i32| (((v as f32 / 5.0).round() as i32) * 5).clamp(lo, hi);
    for i in 0..2 {
        c.amt.heal[i] = snap(c.amt.heal[i], 10, 50);
        c.amt.regen[i] = snap(c.amt.regen[i], 10, 40);
        c.amt.fire[i] = snap(c.amt.fire[i], 10, 50);
        c.amt.pasurge[i] = c.amt.pasurge[i].clamp(2, 5);
    }
    c.amt.guardian = c.amt.guardian.clamp(10, 30);
    c.amt.cursed = c.amt.cursed.clamp(3, 8);
    c.amt.immo = c.amt.immo.clamp(10, 50);
    c.name = c.name.replace(['|', ';', '\n', '\r'], " ").trim().chars().take(24).collect();
    if c.name.is_empty() { c.name = String::from("Carta"); }
    c.art = c.art.replace(['|', ';', '\n', '\r'], "").trim().chars().take(4).collect();
    if c.art.is_empty() { c.art = String::from("🐉"); }
    c.relay = c.relay.replace(['|', ';', '\n', '\r'], " ").trim().to_string();
}

/// Cartas iniciales para poder jugar desde el primer arranque.
pub fn starter_cards() -> Vec<Card> {
    #[allow(clippy::too_many_arguments)]
    fn mk(name: &str, art: &str, hp: i32, atk: i32, s1: Skill, s2: Skill, p: Passive, aff: Aff) -> Card {
        let mut c = Card::blank();
        c.name = name.into(); c.art = art.into(); c.hp = hp; c.atk = atk;
        c.skill = s1; c.skill2 = s2; c.passive = p; c.aff = aff;
        normalize(&mut c);
        c
    }
    vec![
        mk("Draco de Brasa", "🐲", 380, 60, Skill::Fire, Skill::Buff, Passive::Berserker, Aff::Fire),
        mk("Marea Viva", "🐋", 420, 55, Skill::Heal, Skill::Shield, Passive::Bulwark, Aff::Water),
        mk("Espina Verde", "🌵", 400, 50, Skill::Poison, Skill::Regen, Passive::Thorns, Aff::Plant),
        mk("Coloso de Roca", "🗿", 520, 40, Skill::Barrier, Skill::Rally, Passive::IronHide, Aff::Rock),
        mk("Rayo Veloz", "⚡", 300, 70, Skill::Stun, Skill::Double, Passive::Swift, Aff::Electric),
        mk("Sombra Eterna", "🌙", 340, 65, Skill::Sleep, Skill::VampStrike, Passive::LifeSteal, Aff::Dark),
        mk("Paladín Solar", "🐯", 450, 50, Skill::Aegis, Skill::Heal, Passive::Rebirth, Aff::Light),
        mk("Golem de Acero", "⚙", 480, 45, Skill::ArmorBreak, Skill::Shield, Passive::Immovable, Aff::Iron),
        mk("Tormenta Gris", "🌀", 360, 60, Skill::Freeze, Skill::Cut, Passive::Momentum, Aff::Wind),
        mk("Bestia Venenosa", "🐍", 330, 62, Skill::Poison, Skill::Decoy, Passive::Venomous, Aff::Poison),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_y_normalizacion_respetan_el_balance() {
        let mut c = Card::blank();
        c.hp = 1000; c.atk = 100; c.skill = Skill::Quad; c.passive = Passive::Rebirth3;
        normalize(&mut c);
        assert!(pts(c.hp, c.atk) <= pool(c.skill, c.skill2, c.passive) as f32);
        assert!(c.atk <= atk_cap(c.skill, c.skill2, c.passive));
        assert!(c.hp >= HP_MIN && c.atk >= ATK_MIN);
    }

    #[test]
    fn multigolpe_no_combina_habilidad_y_pasiva() {
        let mut c = Card::blank();
        c.skill = Skill::Double; c.skill2 = Skill::Triple; c.passive = Passive::QuadStrike;
        normalize(&mut c);
        assert!(!c.skill.is_multi() && !c.skill2.is_multi());
    }

    #[test]
    fn coste_pa_configurable() {
        let mut c = Card::blank();
        c.skill = Skill::Heal;
        c.amt.heal[0] = 10; assert_eq!(c.skill_pa(0), 1);
        c.amt.heal[0] = 50; assert_eq!(c.skill_pa(0), 3);
        c.skill = Skill::Regen; c.amt.regen[0] = 10; assert_eq!(c.skill_pa(0), 2);
        c.amt.regen[0] = 40; assert_eq!(c.skill_pa(0), 6);
    }

    #[test]
    fn afinidades() {
        assert_eq!(affinity_bonus(Aff::Water, Aff::Fire, 60), (9, false));
        assert_eq!(affinity_bonus(Aff::Iron, Aff::Rock, 50), (10, false));
        assert_eq!(affinity_bonus(Aff::Electric, Aff::Rock, 50), (0, true));
        assert_eq!(affinity_bonus(Aff::None, Aff::Rock, 50), (0, false));
    }

    #[test]
    fn cartas_iniciales_son_validas() {
        for c in starter_cards() {
            let p = pool(c.skill, c.skill2, c.passive) as f32;
            assert!(pts(c.hp, c.atk) <= p, "{} excede el pool", c.name);
        }
    }

    #[test]
    fn ids_ida_y_vuelta() {
        for s in Skill::ALL { assert_eq!(Skill::from_id(s.id()), s); }
        for p in Passive::ALL { assert_eq!(Passive::from_id(p.id()), p); }
        for a in Aff::ALL { assert_eq!(Aff::from_id(a.id()), a); }
    }
}

impl Default for Card {
    fn default() -> Self { Card::blank() }
}
