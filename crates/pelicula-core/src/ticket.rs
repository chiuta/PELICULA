// SPDX-License-Identifier: Apache-2.0
//! Bilet de transfer direct: `pelicula ticket clip.mp4` deschide un port pe acest calculator și afișează un bilet
//! (`pelicula://adresă:port/jeton#amprentă`); pe celălalt calculator `pelicula fetch BILET` descarcă fișierul direct,
//! fără server intermediar și fără cont. Biletul e de unică folosință: după un transfer reușit (sau la expirare, sau
//! după 20 de jetoane greșite) portul se închide.
//!
//! Transferul este criptat (ChaCha20-Poly1305, bucăți de 64 KiB cu nonce numărat) cu o cheie derivată din secretul din
//! bilet, care nu trece niciodată prin rețea: cine ascultă rețeaua nu vede fișierul, dar cine are biletul îl poate
//! descărca. Limite, spuse deschis: NU traversează NAT și nu folosește relee; merge în aceeași rețea locală sau cu un
//! port deschis/redirecționat. Nu ascunde faptul că are loc un transfer. Integritatea e verificată: amprenta SHA-256 din bilet
//! trebuie să coincidă cu fișierul primit, altfel fișierul se șterge. Cine are biletul poate descărca fișierul o dată.

use crate::tr;
use anyhow::{anyhow, bail, Result};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAGIC: &str = "PELICULA1";
const MAX_BAD: u32 = 20;
const CHUNK: usize = 64 * 1024;

fn derive(label: &str, secret: &str) -> [u8; 32] {
    Sha256::digest(format!("pelicula-ticket-{label}:{secret}").as_bytes()).into()
}

fn nonce(n: u64) -> [u8; 12] {
    let mut b = [0u8; 12];
    b[4..].copy_from_slice(&n.to_be_bytes());
    b
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub addr: SocketAddr,
    /// Secretul din bilet (32 de octeți, hex): din el se derivă jetonul trimis și cheia de criptare, care nu se trimite.
    pub token: String,
    pub sha256: String,
}

impl Ticket {
    fn proof(&self) -> String {
        derive("jeton", &self.token).iter().map(|b| format!("{b:02x}")).collect()
    }
    fn cipher(&self) -> ChaCha20Poly1305 {
        ChaCha20Poly1305::new(Key::from_slice(&derive("cheie", &self.token)))
    }

    pub fn render(&self) -> String {
        format!("pelicula://{}/{}#{}", self.addr, self.token, self.sha256)
    }

    pub fn parse(s: &str) -> Result<Ticket> {
        let bad = || anyhow!("{}", tr!("bilet invalid; forma este pelicula://adresă:port/jeton#amprentă"));
        let rest = s.trim().strip_prefix("pelicula://").ok_or_else(bad)?;
        let (addr, rest) = rest.split_once('/').ok_or_else(bad)?;
        let (token, sha) = rest.split_once('#').ok_or_else(bad)?;
        let addr: SocketAddr = addr.parse().map_err(|_| bad())?;
        let hex = |x: &str, n: usize| x.len() == n && x.bytes().all(|b| b.is_ascii_hexdigit());
        if !hex(token, 64) || !hex(sha, 64) {
            return Err(bad());
        }
        Ok(Ticket { addr, token: token.to_ascii_lowercase(), sha256: sha.to_ascii_lowercase() })
    }
}

fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// Adresa acestui calculator în rețeaua locală (nu trimite pachete: doar alege ruta).
pub fn lan_ip() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then_some(ip)
}

pub struct Offer {
    listener: TcpListener,
    pub ticket: Ticket,
    file: PathBuf,
    size: u64,
}

/// Pregătește oferta: calculează amprenta, deschide portul (0 = oricare) și generează jetonul.
pub fn offer(file: &Path, host: Option<IpAddr>, port: u16) -> Result<Offer> {
    let (sha256, size) = crate::provenance::sha256_file(file)?;
    let host = host.or_else(lan_ip).unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let listener = TcpListener::bind(SocketAddr::new(if host.is_loopback() { host } else { IpAddr::V4(Ipv4Addr::UNSPECIFIED) }, port))?;
    let addr = SocketAddr::new(host, listener.local_addr()?.port());
    listener.set_nonblocking(true)?;
    Ok(Offer { listener, ticket: Ticket { addr, token: crate::random_hex(32), sha256 }, file: file.to_path_buf(), size })
}

impl Offer {
    fn send(&self, f: &mut std::fs::File, s: &mut TcpStream) -> Result<()> {
        let c = self.ticket.cipher();
        let mut buf = vec![0u8; CHUNK];
        let mut i = 0u64;
        loop {
            let mut k = 0;
            while k < CHUNK {
                let n = f.read(&mut buf[k..])?;
                if n == 0 {
                    break;
                }
                k += n;
            }
            if k == 0 {
                return Ok(());
            }
            let ct = c.encrypt(Nonce::from_slice(&nonce(i)), &buf[..k]).map_err(|_| anyhow!("cifrare"))?;
            s.write_all(&(ct.len() as u32).to_be_bytes())?;
            s.write_all(&ct)?;
            i += 1;
        }
    }

    /// Așteaptă un descărcător cu jetonul bun, cel mult `wait`. `Ok(true)` = transfer reușit.
    pub fn serve(self, wait: Duration) -> Result<bool> {
        let end = Instant::now() + wait;
        let mut bad = 0;
        while Instant::now() < end && bad < MAX_BAD {
            let (mut s, _) = match self.listener.accept() {
                Ok(x) => x,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            s.set_nonblocking(false)?;
            s.set_read_timeout(Some(Duration::from_secs(5)))?;
            s.set_write_timeout(Some(Duration::from_secs(30)))?;
            let mut line = String::new();
            // Linia de salut e mărginită: nu citim mai mult de 128 de octeți.
            if BufReader::new((&s).take(128)).read_line(&mut line).is_err() {
                bad += 1;
                continue;
            }
            let ok = line.trim().strip_prefix(MAGIC).map(str::trim).is_some_and(|t| ct_eq(t, &self.ticket.proof()));
            if !ok {
                let _ = s.write_all(b"NO\n");
                bad += 1;
                continue;
            }
            let mut f = std::fs::File::open(&self.file)?;
            s.write_all(format!("OK {}\n", self.size).as_bytes())?;
            if self.send(&mut f, &mut s).is_ok() && s.flush().is_ok() {
                // Jetonul se consumă numai la transfer încheiat; un client căzut la jumătate poate relua.
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Descarcă în `dest` (dosar sau cale de fișier). Nu suprascrie; verifică amprenta; șterge fișierul parțial/greșit.
pub fn fetch(ticket: &Ticket, dest: &Path, name: &str) -> Result<PathBuf> {
    let out = if dest.is_dir() { dest.join(name) } else { dest.to_path_buf() };
    if out.exists() {
        bail!("{}", tr!("{} există deja", out.display()));
    }
    let mut s =
        TcpStream::connect_timeout(&ticket.addr, Duration::from_secs(10)).map_err(|e| anyhow!("{}", tr!("nu mă pot conecta la {}: {}", ticket.addr, e)))?;
    s.set_read_timeout(Some(Duration::from_secs(30)))?;
    s.write_all(format!("{MAGIC} {}\n", ticket.proof()).as_bytes())?;
    let mut r = BufReader::new(s);
    let mut head = String::new();
    r.by_ref().take(64).read_line(&mut head)?;
    let size: u64 = head
        .trim()
        .strip_prefix("OK ")
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| anyhow!("{}", tr!("oferta a refuzat biletul (jeton greșit sau deja folosit)")))?;
    let tmp = out.with_extension("parțial");
    let res = (|| -> Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        let mut h = Sha256::new();
        let c = ticket.cipher();
        let mut got = 0u64;
        let mut i = 0u64;
        while got < size {
            let mut len = [0u8; 4];
            r.read_exact(&mut len).map_err(|_| anyhow!("{}", tr!("transferul s-a întrerupt după {} din {} octeți", got, size)))?;
            let len = u32::from_be_bytes(len) as usize;
            if !(16..=CHUNK + 16).contains(&len) {
                bail!("{}", tr!("transferul s-a întrerupt după {} din {} octeți", got, size));
            }
            let mut ct = vec![0u8; len];
            r.read_exact(&mut ct).map_err(|_| anyhow!("{}", tr!("transferul s-a întrerupt după {} din {} octeți", got, size)))?;
            let pt = c
                .decrypt(Nonce::from_slice(&nonce(i)), ct.as_slice())
                .map_err(|_| anyhow!("{}", tr!("amprenta fișierului primit nu corespunde biletului; fișierul a fost șters")))?;
            if got + pt.len() as u64 > size {
                bail!("{}", tr!("amprenta fișierului primit nu corespunde biletului; fișierul a fost șters"));
            }
            f.write_all(&pt)?;
            h.update(&pt);
            got += pt.len() as u64;
            i += 1;
        }
        f.sync_all()?;
        let sha: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if !ct_eq(&sha, &ticket.sha256) {
            bail!("{}", tr!("amprenta fișierului primit nu corespunde biletului; fișierul a fost șters"));
        }
        Ok(())
    })();
    match res {
        Ok(()) => {
            std::fs::rename(&tmp, &out)?;
            crate::config::restrict(&out);
            Ok(out)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(body: &[u8]) -> (crate::PrivateDir, PathBuf) {
        let d = crate::PrivateDir::new("ticket").unwrap();
        let p = d.path().join("c.mp4");
        std::fs::write(&p, body).unwrap();
        (d, p)
    }

    #[test]
    fn ticket_text_round_trips_and_rejects_garbage() {
        let t = Ticket { addr: "192.168.1.5:4000".parse().unwrap(), token: "a".repeat(64), sha256: "b".repeat(64) };
        assert_eq!(Ticket::parse(&t.render()).unwrap(), t);
        assert_eq!(Ticket::parse(&format!("  {}  ", t.render().to_uppercase().replace("PELICULA://", "pelicula://"))).unwrap().addr, t.addr);
        for bad in [
            "",
            "http://x",
            "pelicula://1.2.3.4:5/abc#def",
            "pelicula://nu-adresa/aaaa#bbbb",
            "pelicula://1.2.3.4:5/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ] {
            assert!(Ticket::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn transfer_works_once_with_the_right_token_and_verifies_the_hash() {
        let body: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let (d, p) = setup(&body);
        let o = offer(&p, Some(IpAddr::V4(Ipv4Addr::LOCALHOST)), 0).unwrap();
        let t = o.ticket.clone();
        let h = std::thread::spawn(move || o.serve(Duration::from_secs(15)).unwrap());
        // jeton greșit: refuzat, oferta rămâne deschisă
        let mut wrong = t.clone();
        wrong.token = "0".repeat(64);
        let dest = d.path().join("primit");
        std::fs::create_dir(&dest).unwrap();
        assert!(fetch(&wrong, &dest, "x.mp4").is_err());
        assert!(!dest.join("x.mp4").exists());
        let got = fetch(&t, &dest, "c.mp4").unwrap();
        assert_eq!(std::fs::read(&got).unwrap(), body);
        assert!(h.join().unwrap(), "oferta raportează transfer reușit");
        // nu suprascrie
        assert!(fetch(&t, &dest, "c.mp4").is_err());
        // oferta s-a închis: a doua descărcare nu se poate
        assert!(fetch(&t, &dest, "al-doilea.mp4").is_err());
    }

    #[test]
    fn the_wire_carries_no_plaintext_and_a_tampered_chunk_is_rejected() {
        let marker = b"TEXT-SECRET-IN-CLEAR-0123456789";
        let body: Vec<u8> = marker.iter().cycle().take(200_000).copied().collect();
        let (_d, p) = setup(&body);
        let o = offer(&p, Some(IpAddr::V4(Ipv4Addr::LOCALHOST)), 0).unwrap();
        let t = o.ticket.clone();
        let h = std::thread::spawn(move || o.serve(Duration::from_secs(10)).unwrap());
        let mut s = TcpStream::connect(t.addr).unwrap();
        s.write_all(format!("{MAGIC} {}\n", t.proof()).as_bytes()).unwrap();
        let mut wire = Vec::new();
        s.read_to_end(&mut wire).unwrap();
        assert!(h.join().unwrap());
        assert!(wire.starts_with(b"OK 200000\n"));
        assert!(!wire.windows(marker.len()).any(|w| w == marker), "text în clar pe fir");
        assert!(!t.token.is_empty() && !wire.windows(64).any(|w| w == t.token.as_bytes()), "secretul nu circulă");
        // un octet schimbat în datele criptate se respinge
        let head = wire.iter().position(|b| *b == b'\n').unwrap() + 1;
        let mut bad = wire[head..].to_vec();
        bad[10] ^= 1;
        let c = t.cipher();
        let len = u32::from_be_bytes(bad[..4].try_into().unwrap()) as usize;
        assert!(c.decrypt(Nonce::from_slice(&nonce(0)), &bad[4..4 + len]).is_err());
    }

    #[test]
    fn wrong_hash_in_ticket_deletes_the_download_and_expiry_closes_the_offer() {
        let (d, p) = setup(b"continut");
        let o = offer(&p, Some(IpAddr::V4(Ipv4Addr::LOCALHOST)), 0).unwrap();
        let mut t = o.ticket.clone();
        t.sha256 = "0".repeat(64);
        let h = std::thread::spawn(move || o.serve(Duration::from_secs(10)).unwrap());
        let dest = d.path().join("p");
        std::fs::create_dir(&dest).unwrap();
        assert!(fetch(&t, &dest, "c.mp4").is_err());
        assert!(std::fs::read_dir(&dest).unwrap().next().is_none(), "nici fișier, nici parțial");
        let _ = h.join();
        let o2 = offer(&p, Some(IpAddr::V4(Ipv4Addr::LOCALHOST)), 0).unwrap();
        assert!(!o2.serve(Duration::from_millis(200)).unwrap());
    }
}
