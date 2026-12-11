// SPDX-License-Identifier: Apache-2.0
//! Releu minimal pentru bilete (`pelicula relay`): un server TCP pe o mașină cu adresă accesibilă (un VPS, un port
//! redirecționat) care împerechează cel care oferă fișierul cu cel care îl descarcă, când niciunul nu poate primi
//! conexiuni (NAT). Ambii se conectează la releu în afară, iar releul copiază octeții între ei.
//!
//! Ce vede releul: adresele celor doi, identificatorul de împerechere (derivat din secretul biletului, nu secretul) și
//! octeți criptați cap-la-cap (ChaCha20-Poly1305; cheia nu trece prin releu). Poate însă să refuze serviciul, să
//! consume singura descărcare a unui bilet (ar primi doar text criptat) sau să vadă mărimea fișierului. Nu păstrează
//! nimic pe disc. Limite: 256 de oferte în așteptare, 20 de minute de așteptare, 64 de transferuri simultane.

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

type Waiting = Arc<Mutex<HashMap<String, (TcpStream, Instant)>>>;

fn valid_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn pipe(mut a: TcpStream, mut b: TcpStream, live: Arc<AtomicUsize>) {
    let (mut a2, mut b2) = match (a.try_clone(), b.try_clone()) {
        (Ok(x), Ok(y)) => (x, y),
        _ => {
            live.fetch_sub(1, Ordering::SeqCst);
            return;
        }
    };
    let t = std::thread::spawn(move || {
        let _ = std::io::copy(&mut a2, &mut b2);
        let _ = b2.shutdown(Shutdown::Write);
    });
    let _ = std::io::copy(&mut b, &mut a);
    let _ = a.shutdown(Shutdown::Write);
    let _ = t.join();
    live.fetch_sub(1, Ordering::SeqCst);
}

/// Rulează releul până când `stop` devine adevărat (sau pentru totdeauna, fără `stop`).
pub fn run(listener: TcpListener, stop: Option<Arc<AtomicBool>>) -> Result<()> {
    listener.set_nonblocking(true)?;
    let waiting: Waiting = Arc::new(Mutex::new(HashMap::new()));
    let live = Arc::new(AtomicUsize::new(0));
    loop {
        if stop.as_ref().is_some_and(|s| s.load(Ordering::SeqCst)) {
            return Ok(());
        }
        let (mut s, _) = match listener.accept() {
            Ok(x) => x,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(30));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let (waiting, live) = (waiting.clone(), live.clone());
        std::thread::spawn(move || {
            let _ = s.set_nonblocking(false);
            let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
            let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
            let mut line = String::new();
            // Linie de salut mărginită: „RELAY <id> OFFER|FETCH”.
            // Octet cu octet, ca să nu consumăm nimic din ce urmează după linia de salut.
            let mut b = [0u8; 1];
            while line.len() < 80 {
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
            let id = id.to_ascii_lowercase();
            match role {
                "OFFER" => {
                    let mut w = waiting.lock().unwrap();
                    w.retain(|_, (_, t)| t.elapsed() < WAIT);
                    if w.len() >= MAX_WAITING || w.contains_key(&id) {
                        drop(w);
                        let _ = s.write_all(b"NO\n");
                        return;
                    }
                    let _ = s.set_read_timeout(None);
                    w.insert(id, (s, Instant::now()));
                }
                "FETCH" => {
                    let offer = waiting.lock().unwrap().remove(&id);
                    let Some((mut o, t)) = offer else {
                        let _ = s.write_all(b"NO\n");
                        return;
                    };
                    if t.elapsed() >= WAIT || live.load(Ordering::SeqCst) >= MAX_PAIRS || o.write_all(b"PAIRED\n").is_err() {
                        let _ = s.write_all(b"NO\n");
                        return;
                    }
                    let _ = s.set_read_timeout(None);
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
}
