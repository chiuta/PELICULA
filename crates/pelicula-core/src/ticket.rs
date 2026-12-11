// SPDX-License-Identifier: Apache-2.0
//! Bilet de transfer direct: `pelicula ticket clip.mp4` deschide un port pe acest calculator și afișează un bilet
//! (`pelicula://adresă:port/jeton#amprentă`); pe celălalt calculator `pelicula fetch BILET` descarcă fișierul direct,
//! fără server intermediar și fără cont. Biletul e de unică folosință: după un transfer reușit (sau la expirare, sau
//! după 20 de jetoane greșite) portul se închide.
//!
//! Limite, spuse deschis: NU traversează NAT și nu folosește relee; merge în aceeași rețea locală sau cu un port
//! deschis/redirecționat. Transferul NU este criptat: cine poate asculta rețeaua vede fișierul (criptați-l mai întâi cu
//! `pelicula encrypt` dacă nu aveți încredere în rețea). Integritatea e verificată: amprenta SHA-256 din bilet
//! trebuie să coincidă cu fișierul primit, altfel fișierul se șterge. Cine are biletul poate descărca fișierul o dată.

use crate::tr;
use anyhow::{anyhow, bail, Result};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAGIC: &str = "PELICULA1";
const MAX_BAD: u32 = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub addr: SocketAddr,
    pub token: String,
    pub sha256: String,
}

impl Ticket {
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
        if !hex(token, 32) || !hex(sha, 64) {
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
    Ok(Offer { listener, ticket: Ticket { addr, token: crate::random_hex(16), sha256 }, file: file.to_path_buf(), size })
}

impl Offer {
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
            let ok = line.trim().strip_prefix(MAGIC).map(str::trim).is_some_and(|t| ct_eq(t, &self.ticket.token));
            if !ok {
                let _ = s.write_all(b"NO\n");
                bad += 1;
                continue;
            }
            let mut f = std::fs::File::open(&self.file)?;
            s.write_all(format!("OK {}\n", self.size).as_bytes())?;
            if std::io::copy(&mut f, &mut s).is_ok() && s.flush().is_ok() {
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
    s.write_all(format!("{MAGIC} {}\n", ticket.token).as_bytes())?;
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
        let mut buf = vec![0u8; 1 << 16];
        let mut got = 0u64;
        while got < size {
            let want = buf.len().min((size - got) as usize);
            let k = r.read(&mut buf[..want])?;
            if k == 0 {
                bail!("{}", tr!("transferul s-a întrerupt după {} din {} octeți", got, size));
            }
            f.write_all(&buf[..k])?;
            h.update(&buf[..k]);
            got += k as u64;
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
        let t = Ticket { addr: "192.168.1.5:4000".parse().unwrap(), token: "a".repeat(32), sha256: "b".repeat(64) };
        assert_eq!(Ticket::parse(&t.render()).unwrap(), t);
        assert_eq!(Ticket::parse(&format!("  {}  ", t.render().to_uppercase().replace("PELICULA://", "pelicula://"))).unwrap().addr, t.addr);
        for bad in [
            "",
            "http://x",
            "pelicula://1.2.3.4:5/abc#def",
            "pelicula://nu-adresa/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa#bbbb",
            "pelicula://1.2.3.4:5/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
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
        wrong.token = "0".repeat(32);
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
