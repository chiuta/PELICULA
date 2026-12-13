// SPDX-License-Identifier: Apache-2.0
//! Releu minimal pentru bilete (`pelicula relay`): un server TCP pe o mașină cu adresă accesibilă (un VPS, un port
//! redirecționat) care împerechează cel care oferă fișierul cu cel care îl descarcă, când niciunul nu poate primi
//! conexiuni (NAT). Ambii se conectează la releu în afară, iar releul copiază octeții între ei.
//!
//! Ce vede releul: adresele celor doi, identificatorul de împerechere (derivat din secretul biletului, nu secretul) și
//! octeți criptați cap-la-cap (ChaCha20-Poly1305; cheia nu trece prin releu). Poate însă să refuze serviciul, să
//! consume singura descărcare a unui bilet (ar primi doar text criptat) sau să vadă mărimea fișierului. Nu păstrează
//! nimic pe disc. Limite: 256 de oferte în așteptare (cel mult 8 per adresă), 20 de minute de așteptare, 64 de transferuri simultane, salut în cel mult 10 secunde, transfer închis după 2 minute fără octeți.

use anyhow::Result;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_WAITING: usize = 256;
const MAX_PAIRS: usize = 64;
const WAIT: Duration = Duration::from_secs(20 * 60);
/// Salutul trebuie primit întreg în acest timp (altfel un client care trimite un octet la 9 secunde ține un fir ~12 minute).
const HELLO: Duration = Duration::from_secs(10);
/// Fire de salut simultane, în total.
const MAX_HELLO: usize = 256;
/// Oferte în așteptare de la aceeași adresă.
const MAX_PER_IP: usize = 8;
/// Un transfer fără niciun octet atâta timp este închis (altfel 64 de perechi create de un singur client blochează releul).
const IDLE: Duration = Duration::from_secs(120);

type Waiting = Arc<Mutex<HashMap<String, (TcpStream, Instant, std::net::IpAddr)>>>;

fn valid_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Copiază un sens; o pauză de citire nu închide nimic cât timp celălalt sens (sau acesta) a mișcat octeți recent.
fn pump(from: &mut TcpStream, to: &mut TcpStream, last: &std::sync::atomic::AtomicU64, t0: Instant) {
    let mut buf = [0u8; 16 * 1024];
    loop {
        match from.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                last.store(t0.elapsed().as_secs(), Ordering::SeqCst);
                if to.write_all(&buf[..n]).is_err() {
                    break;
                }
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                if t0.elapsed().as_secs().saturating_sub(last.load(Ordering::SeqCst)) >= IDLE.as_secs() {
                    let _ = to.shutdown(Shutdown::Both);
                    let _ = from.shutdown(Shutdown::Both);
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = to.shutdown(Shutdown::Write);
}

fn pipe(a: TcpStream, b: TcpStream, live: Arc<AtomicUsize>) {
    let (mut a2, mut b2) = match (a.try_clone(), b.try_clone()) {
        (Ok(x), Ok(y)) => (x, y),
        _ => {
            live.fetch_sub(1, Ordering::SeqCst);
            return;
        }
    };
    let (mut a, mut b) = (a, b);
    for x in [&a, &b, &a2, &b2] {
        let _ = x.set_read_timeout(Some(Duration::from_secs(5)));
    }
    let t0 = Instant::now();
    let last = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let l2 = last.clone();
    let t = std::thread::spawn(move || pump(&mut a2, &mut b2, &l2, t0));
    pump(&mut b, &mut a, &last, t0);
    let _ = t.join();
    live.fetch_sub(1, Ordering::SeqCst);
}

/// Rulează releul până când `stop` devine adevărat (sau pentru totdeauna, fără `stop`).
pub fn run(listener: TcpListener, stop: Option<Arc<AtomicBool>>) -> Result<()> {
    listener.set_nonblocking(true)?;
    let waiting: Waiting = Arc::new(Mutex::new(HashMap::new()));
    let live = Arc::new(AtomicUsize::new(0));
    let hello = Arc::new(AtomicUsize::new(0));
    loop {
        if stop.as_ref().is_some_and(|s| s.load(Ordering::SeqCst)) {
            return Ok(());
        }
        let (mut s, peer) = match listener.accept() {
            Ok(x) => x,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(30));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        if hello.fetch_add(1, Ordering::SeqCst) >= MAX_HELLO {
            hello.fetch_sub(1, Ordering::SeqCst);
            continue; // conexiunea se închide singură; nu pornim încă un fir
        }
        let (waiting, live, hello) = (waiting.clone(), live.clone(), hello.clone());
        let ip = peer.ip();
        std::thread::spawn(move || {
            let started = Instant::now();
            struct Dec(Arc<AtomicUsize>);
            impl Drop for Dec {
                fn drop(&mut self) {
                    self.0.fetch_sub(1, Ordering::SeqCst);
                }
            }
            let _dec = Dec(hello);
            let _ = s.set_nonblocking(false);
            let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
            let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
            let mut line = String::new();
            // Linie de salut mărginită: „RELAY <id> OFFER|FETCH”.
            // Octet cu octet, ca să nu consumăm nimic din ce urmează după linia de salut.
            let mut b = [0u8; 1];
            while line.len() < 80 && started.elapsed() < HELLO {
                match s.read(&mut b) {
                    Ok(1) if b[0] == b'\n' => break,
                    Ok(1) => line.push(b[0] as char),
                    _ => return,
                }
            }
            let mut it = line.split_whitespace();
            let (Some("RELAY"), Some(id), Some(role)) = (it.next(), it.next(), it.next()) else {
                let _ = s.write_all(b"NO\n");
                return;
            };
            if !valid_id(id) {
                let _ = s.write_all(b"NO\n");
                return;
            }
            if started.elapsed() >= HELLO {
                return;
            }
            let id = id.to_ascii_lowercase();
            match role {
                "OFFER" => {
                    let mut w = waiting.lock().unwrap_or_else(|e| e.into_inner());
                    w.retain(|_, (_, t, _)| t.elapsed() < WAIT);
                    if w.len() >= MAX_WAITING || w.contains_key(&id) || w.values().filter(|(_, _, i)| *i == ip).count() >= MAX_PER_IP {
                        drop(w);
                        let _ = s.write_all(b"NO\n");
                        return;
                    }
                    let _ = s.set_read_timeout(None);
                    w.insert(id, (s, Instant::now(), ip));
                }
                "FETCH" => {
                    let offer = waiting.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                    let Some((mut o, t, _)) = offer else {
                        let _ = s.write_all(b"NO\n");
                        return;
                    };
                    if t.elapsed() >= WAIT || live.load(Ordering::SeqCst) >= MAX_PAIRS || o.write_all(b"PAIRED\n").is_err() {
                        let _ = s.write_all(b"NO\n");
                        return;
                    }
                    live.fetch_add(1, Ordering::SeqCst);
                    pipe(o, s, live);
                }
                _ => {
                    let _ = s.write_all(b"NO\n");
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};

    #[test]
    fn poisoned_waiting_map_stays_usable() {
        let w: Waiting = Arc::new(Mutex::new(HashMap::new()));
        let w2 = w.clone();
        let _ = std::thread::spawn(move || {
            let _g = w2.lock().unwrap();
            panic!("otrăvește mutexul");
        })
        .join();
        assert!(w.lock().is_err());
        assert!(w.lock().unwrap_or_else(|e| e.into_inner()).is_empty());
    }

    #[test]
    fn pairs_offer_and_fetch_and_refuses_unknown_ids() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let st = stop.clone();
        let h = std::thread::spawn(move || run(l, Some(st)).unwrap());
        let id = "ab".repeat(16);

        // descărcare fără ofertă: refuzat
        let mut f = TcpStream::connect(addr).unwrap();
        f.write_all(format!("RELAY {id} FETCH\n").as_bytes()).unwrap();
        let mut buf = String::new();
        f.read_to_string(&mut buf).unwrap();
        assert_eq!(buf, "NO\n");
        // id invalid
        let mut f = TcpStream::connect(addr).unwrap();
        f.write_all(b"RELAY zz OFFER\n").unwrap();
        let mut buf = String::new();
        f.read_to_string(&mut buf).unwrap();
        assert_eq!(buf, "NO\n");

        let mut o = TcpStream::connect(addr).unwrap();
        o.write_all(format!("RELAY {id} OFFER\n").as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let mut f = TcpStream::connect(addr).unwrap();
        f.write_all(format!("RELAY {id} FETCH\n").as_bytes()).unwrap();
        let mut r = BufReader::new(o.try_clone().unwrap());
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        assert_eq!(line, "PAIRED\n");
        o.write_all(b"salut de la ofertant").unwrap();
        o.shutdown(Shutdown::Write).unwrap();
        let mut got = String::new();
        f.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        f.read_to_string(&mut got).unwrap();
        assert_eq!(got, "salut de la ofertant");
        stop.store(true, Ordering::SeqCst);
        h.join().unwrap();
    }

    #[test]
    fn one_address_cannot_fill_the_waiting_room() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let st = stop.clone();
        let h = std::thread::spawn(move || run(l, Some(st)).unwrap());
        let mut held = Vec::new();
        for i in 0..MAX_PER_IP {
            let mut o = TcpStream::connect(addr).unwrap();
            o.write_all(format!("RELAY {:032x} OFFER\n", i + 1).as_bytes()).unwrap();
            held.push(o);
            std::thread::sleep(Duration::from_millis(30));
        }
        // fiecare ofertă se înregistrează într-un fir propriu: pe un sistem lent, a opta poate întârzia
        std::thread::sleep(Duration::from_millis(1500));
        let mut extra = TcpStream::connect(addr).unwrap();
        extra.write_all(format!("RELAY {:032x} OFFER\n", 999).as_bytes()).unwrap();
        extra.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        // o linie, nu până la EOF: răspunsul contează, iar închiderea conexiunii depinde de sistem
        let mut buf = String::new();
        std::io::BufReader::new(&extra).read_line(&mut buf).unwrap();
        assert_eq!(buf, "NO\n", "a noua ofertă de la aceeași adresă trebuie refuzată");
        stop.store(true, Ordering::SeqCst);
        h.join().unwrap();
    }
}
