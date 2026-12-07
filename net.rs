//! Multijugador por red local (mismo Wi-Fi o punto de acceso del teléfono).
//!
//! Modelo: *lockstep determinista*. Los dos teléfonos construyen el mismo `Battle`
//! (mismos mazos, misma semilla) y solo intercambian ACCIONES; cada acción viaja con la
//! huella del estado resultante, así cualquier desincronización se detecta al momento.
//! Sin dependencias: `std::net` + hilos + canales.

use crate::cards::Card;
use crate::game::{Action, Rules};
use crate::store::{card_line, parse_card};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const DISCOVERY_PORT: u16 = 47890;
pub const GAME_PORT: u16 = 47891;
const MAGIC: &str = "KARTALIA1";
const PROTO: &str = "1";
const MAX_LINE: usize = 4096;
const MAX_CARDS: usize = 30;

/// Llama a esto para despertar la interfaz cuando llega algo por la red.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

#[derive(Debug, Clone, PartialEq)]
pub enum NetEvent {
    Hello { name: String, cards: Vec<Card> },
    Start { seed: u64, rules: Rules },
    Act { pk: usize, action: Action, hash: u64 },
    Bye,
    Lost(String),
}

// ───────────────────────────── Protocolo ─────────────────────────────

fn clean(s: &str) -> String { s.replace(['|', '\n', '\r'], " ").chars().take(16).collect() }

pub fn hello_lines(name: &str, cards: &[Card]) -> Vec<String> {
    let mut v = vec![format!("HELLO|{PROTO}|{}|{}", clean(name), cards.len())];
    for c in cards { v.push(format!("CARD|{}", card_line(c).trim_start_matches("card="))); }
    v
}

pub fn start_line(seed: u64, r: &Rules) -> String {
    format!("START|{seed}|{}|{}|{}|{}|{}|{}|{}|{}", r.pa_base, r.pa_max, r.swap_min, r.deck_max, r.joker_max, r.heal_max, r.heal_amount, r.shield_max)
}

pub fn act_line(pk: usize, a: Action, hash: u64) -> String { format!("ACT|{pk}|{}|{hash:x}", a.code()) }

type Pending = Option<(String, usize, Vec<Card>)>;

/// Interpreta una línea. `Ok(None)` = línea parcial (p. ej. una carta del mazo).
pub fn parse_line(line: &str, pending: &mut Pending) -> Result<Option<NetEvent>, String> {
    let mut it = line.splitn(2, '|');
    let kind = it.next().unwrap_or("");
    let rest = it.next().unwrap_or("");
    match kind {
        "HELLO" => {
            let f: Vec<&str> = rest.split('|').collect();
            if f.len() < 3 || f[0] != PROTO { return Err("Versión de juego distinta: actualiza los dos teléfonos".into()); }
            let n: usize = f[2].parse().map_err(|_| "HELLO inválido".to_string())?;
            if n > MAX_CARDS { return Err("Mazo demasiado grande".into()); }
            let name = clean(f[1]);
            if n == 0 { return Ok(Some(NetEvent::Hello { name, cards: Vec::new() })); }
            *pending = Some((name, n, Vec::new()));
            Ok(None)
        }
        "CARD" => {
            let Some((name, n, mut cards)) = pending.take() else { return Err("Carta fuera de lugar".into()) };
            cards.push(parse_card(rest).ok_or_else(|| "Carta inválida".to_string())?);
            if cards.len() >= n { return Ok(Some(NetEvent::Hello { name, cards })); }
            *pending = Some((name, n, cards));
            Ok(None)
        }
        "START" => {
            let f: Vec<&str> = rest.split('|').collect();
            if f.len() < 9 { return Err("START inválido".into()); }
            let seed: u64 = f[0].parse().map_err(|_| "Semilla inválida".to_string())?;
            let n = |i: usize, lo: i32, hi: i32| f[i].parse::<i32>().map(|v| v.clamp(lo, hi)).map_err(|_| "Reglas inválidas".to_string());
            let pa_base = n(1, 1, 10)?;
            let rules = Rules {
                pa_base, pa_max: n(2, 4, 20)?.max(pa_base), swap_min: n(3, 1, 10)?, deck_max: n(4, 3, 20)? as usize,
                joker_max: n(5, 0, 9)? as u8, heal_max: n(6, 0, 9)? as u8, heal_amount: n(7, 5, 60)?, shield_max: n(8, 0, 9)? as u8,
            };
            Ok(Some(NetEvent::Start { seed, rules }))
        }
        "ACT" => {
            let f: Vec<&str> = rest.split('|').collect();
            if f.len() < 3 { return Err("ACT inválido".into()); }
            let pk = match f[0] { "0" => 0, "1" => 1, _ => return Err("Jugador inválido".into()) };
            let action = Action::from_code(f[1]).ok_or_else(|| "Acción inválida".to_string())?;
            let hash = u64::from_str_radix(f[2], 16).map_err(|_| "Huella inválida".to_string())?;
            Ok(Some(NetEvent::Act { pk, action, hash }))
        }
        "BYE" => Ok(Some(NetEvent::Bye)),
        _ => Err("Mensaje desconocido".into()),
    }
}

// ───────────────────────────── Conexión ─────────────────────────────

pub struct Link {
    writer: TcpStream,
    rx: Receiver<NetEvent>,
    pub peer: SocketAddr,
}

fn spawn_reader(stream: TcpStream, tx: Sender<NetEvent>, waker: Waker) {
    std::thread::spawn(move || {
        let mut rd = BufReader::new(stream);
        let mut pending: Pending = None;
        let send = |e: NetEvent, w: &Waker| -> bool { let ok = tx.send(e).is_ok(); w(); ok };
        loop {
            let mut line = String::new();
            let n = match rd.by_ref().take(MAX_LINE as u64 + 1).read_line(&mut line) {
                Ok(n) => n,
                Err(e) => { send(NetEvent::Lost(format!("Error de red: {e}")), &waker); return; }
            };
            if n == 0 { send(NetEvent::Lost("El rival se desconectó".into()), &waker); return; }
            if line.len() > MAX_LINE { send(NetEvent::Lost("Mensaje demasiado largo".into()), &waker); return; }
            match parse_line(line.trim_end_matches(['\r', '\n']), &mut pending) {
                Ok(Some(ev)) => {
                    let bye = ev == NetEvent::Bye;
                    if !send(ev, &waker) || bye { return; }
                }
                Ok(None) => {}
                Err(m) => { send(NetEvent::Lost(m), &waker); return; }
            }
        }
    });
}

impl Link {
    fn from_stream(stream: TcpStream, waker: Waker) -> io::Result<Link> {
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(Duration::from_secs(3)))?;
        let peer = stream.peer_addr()?;
        let (tx, rx) = mpsc::channel();
        spawn_reader(stream.try_clone()?, tx, waker);
        Ok(Link { writer: stream, rx, peer })
    }

    pub fn connect(addr: SocketAddr, waker: Waker) -> io::Result<Link> {
        let s = TcpStream::connect_timeout(&addr, Duration::from_secs(4))?;
        Link::from_stream(s, waker)
    }

    pub fn send_line(&mut self, line: &str) -> io::Result<()> {
        self.writer.write_all(line.as_bytes())?;
        self.writer.write_all(b"\n")?;
        self.writer.flush()
    }

    pub fn send_hello(&mut self, name: &str, cards: &[Card]) -> io::Result<()> {
        for l in hello_lines(name, cards) { self.send_line(&l)?; }
        Ok(())
    }
    pub fn send_start(&mut self, seed: u64, r: &Rules) -> io::Result<()> { self.send_line(&start_line(seed, r)) }
    pub fn send_act(&mut self, pk: usize, a: Action, hash: u64) -> io::Result<()> { self.send_line(&act_line(pk, a, hash)) }
    pub fn send_bye(&mut self) { let _ = self.send_line("BYE"); let _ = self.writer.shutdown(std::net::Shutdown::Both); }

    /// Todo lo recibido hasta ahora (sin bloquear).
    pub fn poll(&self) -> Vec<NetEvent> { self.rx.try_iter().collect() }

    /// Espera un evento (para pruebas y pasos de saludo).
    pub fn recv_timeout(&self, d: Duration) -> Option<NetEvent> { self.rx.recv_timeout(d).ok() }
}

impl Drop for Link {
    fn drop(&mut self) { let _ = self.writer.shutdown(std::net::Shutdown::Both); }
}

// ───────────────────────────── Anfitrión ─────────────────────────────

/// IPs locales candidatas (sin enviar ningún paquete). Con punto de acceso activo y datos móviles,
/// la ruta por defecto sale por los datos, así que se prueban también las redes locales típicas.
pub fn local_ips() -> Vec<Ipv4Addr> {
    let mut v: Vec<Ipv4Addr> = Vec::new();
    for target in ["192.168.43.1:80", "192.168.1.1:80", "192.168.0.1:80", "172.20.10.1:80", "10.0.0.1:80", "8.8.8.8:80"] {
        if let Ok(s) = UdpSocket::bind("0.0.0.0:0") {
            if s.connect(target).is_ok() {
                if let Ok(SocketAddr::V4(a)) = s.local_addr() {
                    let ip = *a.ip();
                    if !ip.is_unspecified() && !ip.is_loopback() && !v.contains(&ip) { v.push(ip); }
                }
            }
        }
    }
    v
}

pub struct Host {
    pub port: u16,
    pub ips: Vec<Ipv4Addr>,
    stop: Arc<AtomicBool>,
    rx: Receiver<Link>,
}

impl Host {
    /// Abre la sala. `port` = 0 elige uno libre (pruebas); si no, usa `GAME_PORT` o el siguiente libre.
    pub fn start(name: &str, port: u16, waker: Waker) -> io::Result<Host> {
        let listener = if port == 0 {
            TcpListener::bind("0.0.0.0:0")?
        } else {
            let mut found = None;
            for p in port..port.saturating_add(9) {
                if let Ok(l) = TcpListener::bind(("0.0.0.0", p)) { found = Some(l); break; }
            }
            found.ok_or_else(|| io::Error::new(io::ErrorKind::AddrInUse, "No hay puertos libres"))?
        };
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let ips = local_ips();
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();

        let st = stop.clone();
        std::thread::spawn(move || {
            while !st.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((s, _)) => {
                        let _ = s.set_nonblocking(false);
                        if let Ok(link) = Link::from_stream(s, waker.clone()) { let _ = tx.send(link); waker(); }
                        return;
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(80)),
                    Err(_) => return,
                }
            }
        });

        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            let _ = sock.set_broadcast(true);
            let msg = format!("{MAGIC}|{}|{port}", clean(name));
            let st = stop.clone();
            let mut targets: Vec<SocketAddr> = vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), DISCOVERY_PORT)];
            for ip in &ips { let o = ip.octets(); targets.push(SocketAddr::new(IpAddr::V4(Ipv4Addr::new(o[0], o[1], o[2], 255)), DISCOVERY_PORT)); }
            std::thread::spawn(move || {
                while !st.load(Ordering::Relaxed) {
                    for t in &targets { let _ = sock.send_to(msg.as_bytes(), t); }
                    std::thread::sleep(Duration::from_millis(900));
                }
            });
        }
        Ok(Host { port, ips, stop, rx })
    }

    /// ¿Ya se conectó alguien?
    pub fn poll(&self) -> Option<Link> { self.rx.try_recv().ok() }
}

impl Drop for Host { fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); } }

// ───────────────────────────── Búsqueda de salas ─────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct Room { pub name: String, pub addr: SocketAddr }

pub fn parse_announce(msg: &str, from: IpAddr) -> Option<Room> {
    let f: Vec<&str> = msg.split('|').collect();
    if f.len() < 3 || f[0] != MAGIC { return None; }
    let port: u16 = f[2].parse().ok()?;
    Some(Room { name: clean(f[1]), addr: SocketAddr::new(from, port) })
}

pub struct Browser {
    rooms: Arc<Mutex<Vec<(Room, Instant)>>>,
    stop: Arc<AtomicBool>,
}

impl Browser {
    pub fn start(waker: Waker) -> io::Result<Browser> {
        let sock = UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT))?;
        sock.set_read_timeout(Some(Duration::from_millis(300)))?;
        let rooms: Arc<Mutex<Vec<(Room, Instant)>>> = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (r2, s2) = (rooms.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut buf = [0u8; 256];
            while !s2.load(Ordering::Relaxed) {
                if let Ok((n, from)) = sock.recv_from(&mut buf) {
                    if let Some(room) = std::str::from_utf8(&buf[..n]).ok().and_then(|m| parse_announce(m, from.ip())) {
                        if let Ok(mut v) = r2.lock() {
                            v.retain(|(r, _)| r.addr != room.addr);
                            v.push((room, Instant::now()));
                        }
                        waker();
                    }
                } else if let Ok(mut v) = r2.lock() {
                    let before = v.len();
                    v.retain(|(_, t)| t.elapsed() < Duration::from_secs(4));
                    if v.len() != before { waker(); }
                }
            }
        });
        Ok(Browser { rooms, stop })
    }

    pub fn rooms(&self) -> Vec<Room> {
        self.rooms.lock().map(|v| v.iter().filter(|(_, t)| t.elapsed() < Duration::from_secs(4)).map(|(r, _)| r.clone()).collect()).unwrap_or_default()
    }
}

impl Drop for Browser { fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); } }

/// «192.168.1.20» o «192.168.1.20:47891» → dirección de socket.
pub fn parse_addr(s: &str) -> Option<SocketAddr> {
    let s = s.trim();
    if let Ok(a) = s.parse::<SocketAddr>() { return Some(a); }
    s.parse::<Ipv4Addr>().ok().map(|ip| SocketAddr::new(IpAddr::V4(ip), GAME_PORT))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{decide, pick_deploy};
    use crate::cards::starter_cards;
    use crate::game::{Battle, Difficulty, Rng};

    fn waker() -> Waker { Arc::new(|| {}) }

    #[test]
    fn protocolo_ida_y_vuelta() {
        let cards: Vec<Card> = starter_cards().into_iter().take(4).collect();
        let mut pending: Pending = None;
        let mut got = None;
        for l in hello_lines("Ana|x", &cards) { if let Some(e) = parse_line(&l, &mut pending).unwrap() { got = Some(e); } }
        match got { Some(NetEvent::Hello { name, cards: c }) => { assert_eq!(name, "Ana x"); assert_eq!(c, cards); } o => panic!("{o:?}") }
        let r = Rules { pa_base: 5, ..Rules::default() };
        assert_eq!(parse_line(&start_line(99, &r), &mut None).unwrap(), Some(NetEvent::Start { seed: 99, rules: r }));
        assert_eq!(parse_line(&act_line(1, Action::Skill(1), 0xabc), &mut None).unwrap(), Some(NetEvent::Act { pk: 1, action: Action::Skill(1), hash: 0xabc }));
        assert!(parse_line("ACT|7|A|1", &mut None).is_err());
        assert!(parse_line("HELLO|0|x|3", &mut None).is_err());
        assert!(parse_line("CARD|x", &mut None).is_err());
        assert!(parse_line("BASURA", &mut None).is_err());
    }

    #[test]
    fn anuncio_y_direcciones() {
        let from: IpAddr = "192.168.1.7".parse().unwrap();
        assert_eq!(parse_announce("KARTALIA1|Sala de Kenny|47891", from), Some(Room { name: "Sala de Kenny".into(), addr: "192.168.1.7:47891".parse().unwrap() }));
        assert_eq!(parse_announce("OTRA|x|1", from), None);
        assert_eq!(parse_addr("10.0.0.5").unwrap().port(), GAME_PORT);
        assert_eq!(parse_addr("10.0.0.5:5000").unwrap().port(), 5000);
        assert!(parse_addr("hola").is_none());
    }

    /// Dos «teléfonos» por TCP real: saludo, semilla, y una partida entera por lockstep con verificación de huella.
    #[test]
    fn partida_en_red_sincronizada_de_principio_a_fin() {
        let host = Host::start("Anfitrión", 0, waker()).unwrap();
        let addr: SocketAddr = format!("127.0.0.1:{}", host.port).parse().unwrap();
        let mut guest = Link::connect(addr, waker()).unwrap();
        let mut hl = loop { if let Some(l) = host.poll() { break l; } std::thread::sleep(Duration::from_millis(10)); };

        let deck_h: Vec<Card> = starter_cards().into_iter().take(5).collect();
        let deck_g: Vec<Card> = starter_cards().into_iter().skip(3).take(5).collect();
        hl.send_hello("Host", &deck_h).unwrap();
        guest.send_hello("Guest", &deck_g).unwrap();
        let t = Duration::from_secs(3);
        let (Some(NetEvent::Hello { cards: g_sees, .. }), Some(NetEvent::Hello { cards: h_sees, .. })) = (guest.recv_timeout(t), hl.recv_timeout(t)) else { panic!("saludo") };
        assert_eq!(g_sees, deck_h);
        assert_eq!(h_sees, deck_g);
        let rules = Rules::default();
        hl.send_start(1234, &rules).unwrap();
        let Some(NetEvent::Start { seed, rules: rg }) = guest.recv_timeout(t) else { panic!("start") };
        assert_eq!((seed, &rg), (1234, &rules));

        let mk = |d0: &[Card], d1: &[Card]| Battle::new(rules.clone(), ("Host".into(), d0.to_vec(), Some(0)), ("Guest".into(), d1.to_vec(), Some(0)), seed);
        let mut bh = mk(&deck_h, &h_sees); // anfitrión = jugador 0 (ve el mazo del invitado por la red)
        let mut bg = mk(&g_sees, &deck_g); // invitado: mismos mazos en el mismo orden
        let mut links = [hl, guest];
        let mut rng = Rng::new(5);
        let mut steps = 0;
        while !(bh.over && bg.over) && steps < 3000 {
            steps += 1;
            // quién debe actuar: despliegues pendientes o el jugador del turno
            let (actor, action) = {
                let b = &bh;
                if let Some(pk) = (0..2).find(|&pk| b.must_deploy(pk)) { (pk, Action::Deploy(pick_deploy(b, pk, Difficulty::Hard, &mut rng))) }
                else { (b.turn, decide(b, b.turn, Difficulty::Hard, &mut rng)) }
            };
            let (own, other) = if actor == 0 { (&mut bh, &mut bg) } else { (&mut bg, &mut bh) };
            own.act(actor, action).unwrap();
            let h = own.state_hash();
            links[actor].send_act(actor, action, h).unwrap();
            let Some(NetEvent::Act { pk, action: a2, hash }) = links[1 - actor].recv_timeout(t) else { panic!("se perdió una acción") };
            assert_eq!((pk, a2, hash), (actor, action, h));
            other.act(pk, a2).unwrap();
            assert_eq!(other.state_hash(), hash, "desincronizados en el paso {steps}");
            own.take_events(); other.take_events();
        }
        assert!(bh.over && bg.over, "la partida en red no terminó");
        assert_eq!(bh.winner, bg.winner);
        links[0].send_bye();
        assert!(matches!(links[1].recv_timeout(t), Some(NetEvent::Bye) | Some(NetEvent::Lost(_))));
    }

    #[test]
    fn mensaje_gigante_corta_la_conexion() {
        let host = Host::start("X", 0, waker()).unwrap();
        let addr: SocketAddr = format!("127.0.0.1:{}", host.port).parse().unwrap();
        let mut s = TcpStream::connect(addr).unwrap();
        let hl = loop { if let Some(l) = host.poll() { break l; } std::thread::sleep(Duration::from_millis(10)); };
        let _ = s.write_all(&vec![b'a'; 9000]);
        assert!(matches!(hl.recv_timeout(Duration::from_secs(3)), Some(NetEvent::Lost(_))));
    }
}
