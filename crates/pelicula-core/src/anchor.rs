// SPDX-License-Identifier: Apache-2.0
//! Ancorare de timp externă: capătul lanțului (`seal`) se trimite, ca amprentă de 32 de octeți, la o autoritate de marcare
//! a timpului (RFC 3161). Răspunsul semnat de autoritate se păstrează lângă clip. Conținutul clipului nu pleacă nicăieri.
//!
//! Limite, spuse deschis: verificarea semnăturii autorității se face cu `openssl ts -verify` și cere certificatele ei
//! (`--ca`); fără ele se verifică doar că răspunsul e „Granted” și că amprenta din el este cea a lanțului, iar asta
//! NU autentifică autoritatea. Dovada arată că lanțul exista la ora din răspuns, nu cine a făcut clipul.

use crate::tr;
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const DEFAULT_TSA: &str = "https://freetsa.org/tsr";

pub fn reply_path(video: &Path) -> PathBuf {
    video.with_extension("ancora.tsr")
}
pub fn query_path(video: &Path) -> PathBuf {
    video.with_extension("ancora.tsq")
}

fn der_len(n: usize) -> Vec<u8> {
    if n < 128 {
        vec![n as u8]
    } else if n < 256 {
        vec![0x81, n as u8]
    } else {
        vec![0x82, (n >> 8) as u8, n as u8]
    }
}

fn tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut v = vec![tag];
    v.extend(der_len(body.len()));
    v.extend_from_slice(body);
    v
}

/// `TimeStampReq` DER pentru o amprentă SHA-256, cu nonce și cerere de certificate.
pub fn build_request(digest: &[u8; 32], nonce: u64) -> Vec<u8> {
    let sha256_oid = [0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
    let mut alg = sha256_oid.to_vec();
    alg.extend([0x05, 0x00]);
    let mut imprint = tlv(0x30, &alg);
    imprint.extend(tlv(0x04, digest));
    let mut n = nonce.to_be_bytes().to_vec();
    while n.len() > 1 && n[0] == 0 {
        n.remove(0);
    }
    if n[0] & 0x80 != 0 {
        n.insert(0, 0);
    }
    let mut body = tlv(0x02, &[1]);
    body.extend(tlv(0x30, &imprint));
    body.extend(tlv(0x02, &n));
    body.extend(tlv(0x01, &[0xff]));
    tlv(0x30, &body)
}

/// Capătul lanțului ca 32 de octeți.
fn head_of(video: &Path) -> Result<[u8; 32]> {
    let c: crate::chain::Chain = serde_json::from_slice(
        &std::fs::read(crate::chain::chain_path(video)).map_err(|_| anyhow!("{}", tr!("nu am găsit lanțul; sigilați mai întâi cu `pelicula seal`")))?,
    )?;
    let h = c.lant.last().ok_or_else(|| anyhow!("{}", tr!("lanțul este gol")))?;
    crate::provenance::unhex(h).and_then(|b| <[u8; 32]>::try_from(b).ok()).ok_or_else(|| anyhow!("{}", tr!("lanțul este stricat")))
}

/// Cere ora de la autoritate și păstrează cererea și răspunsul lângă clip.
pub fn anchor(video: &Path, tsa: &str) -> Result<PathBuf> {
    if !tsa.starts_with("https://") && !tsa.starts_with("http://127.0.0.1") && !tsa.starts_with("http://localhost") {
        bail!("{}", tr!("autoritatea de timp trebuie să fie o adresă https://"));
    }
    let head = head_of(video)?;
    let mut nb = [0u8; 8];
    getrandom::getrandom(&mut nb).map_err(|e| anyhow!("{}", tr!("nu pot genera nonce: {}", e)))?;
    let req = build_request(&head, u64::from_be_bytes(nb) >> 1);
    let resp = ureq::post(tsa)
        .set("Content-Type", "application/timestamp-query")
        .timeout(std::time::Duration::from_secs(30))
        .send_bytes(&req)
        .map_err(|e| anyhow!("{}", tr!("autoritatea de timp nu a răspuns: {}", e)))?;
    let mut body = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(resp.into_reader(), 1 << 20), &mut body)?;
    let text = openssl_text(&body)?;
    if !text.contains("Status: Granted") {
        bail!("{}", tr!("autoritatea de timp a refuzat cererea"));
    }
    if imprint_of(&text)? != head {
        bail!("{}", tr!("răspunsul autorității nu conține amprenta trimisă"));
    }
    crate::config::write_atomic(&query_path(video), &req)?;
    let p = reply_path(video);
    crate::config::write_atomic(&p, &body)?;
    crate::config::restrict(&p);
    Ok(p)
}

fn openssl_text(tsr: &[u8]) -> Result<String> {
    let tmp = crate::PrivateDir::new("anchor")?;
    let f = tmp.path().join("r.tsr");
    std::fs::write(&f, tsr)?;
    let o = Command::new("openssl")
        .args(["ts", "-reply", "-in"])
        .arg(&f)
        .arg("-text")
        .stdin(Stdio::null())
        .output()
        .map_err(|_| anyhow!("{}", tr!("verificarea cere `openssl`, care nu este instalat")))?;
    if !o.status.success() {
        bail!("{}", tr!("răspunsul autorității de timp nu poate fi citit"));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Amprenta din răspunsul `openssl ts -reply -text` (blocul „Message data”).
pub fn imprint_of(text: &str) -> Result<[u8; 32]> {
    let mut bytes = Vec::new();
    let mut on = false;
    for l in text.lines() {
        if l.trim_start().starts_with("Message data:") {
            on = true;
            continue;
        }
        if on {
            let Some((_, rest)) = l.split_once(" - ") else { break };
            let hex: String = rest.chars().take(47).map(|c| if c == '-' { ' ' } else { c }).collect();
            for t in hex.split_whitespace() {
                if let Ok(b) = u8::from_str_radix(t, 16) {
                    bytes.push(b);
                }
            }
        }
    }
    <[u8; 32]>::try_from(bytes).map_err(|_| anyhow!("{}", tr!("nu găsesc amprenta în răspunsul autorității")))
}

#[derive(Debug)]
pub struct Checked {
    /// Ora din răspuns, ca text.
    pub time: String,
    /// Some(true) dacă semnătura autorității a fost verificată cu certificatele date.
    pub signature: Option<bool>,
}

/// Verifică ancora: amprenta din răspuns = capătul lanțului de acum, iar cu `ca` și semnătura autorității.
pub fn check(video: &Path, ca: Option<&Path>) -> Result<Checked> {
    let tsr = std::fs::read(reply_path(video)).map_err(|_| anyhow!("{}", tr!("nu am găsit ancora; creați-o cu `pelicula anchor`")))?;
    let text = openssl_text(&tsr)?;
    if !text.contains("Status: Granted") {
        bail!("{}", tr!("răspunsul păstrat nu e „Granted”"));
    }
    if imprint_of(&text)? != head_of(video)? {
        bail!("{}", tr!("ancora nu corespunde lanțului de acum (clipul sau lanțul s-au schimbat)"));
    }
    let time = text.lines().find_map(|l| l.strip_prefix("Time stamp: ")).unwrap_or("?").trim().to_string();
    let signature = match ca {
        None => None,
        Some(ca) => {
            let ok = Command::new("openssl")
                .args(["ts", "-verify", "-in"])
                .arg(reply_path(video))
                .arg("-queryfile")
                .arg(query_path(video))
                .arg("-CAfile")
                .arg(ca)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            Some(ok)
        }
    };
    Ok(Checked { time, signature })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_is_valid_der_for_openssl() {
        let d = [7u8; 32];
        let req = build_request(&d, 0x8123_4567_89ab_cdef >> 1);
        let tmp = std::env::temp_dir().join(format!("pel-tsq-{}", std::process::id()));
        std::fs::write(&tmp, &req).unwrap();
        let Ok(o) = Command::new("openssl").args(["ts", "-query", "-in"]).arg(&tmp).arg("-text").output() else { return };
        let _ = std::fs::remove_file(&tmp);
        let t = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success(), "{t}");
        assert!(t.contains("sha256") && t.contains("07 07 07 07"), "{t}");
        assert!(t.contains("Certificate required: yes"));
    }

    #[test]
    fn imprint_is_read_from_openssl_text() {
        let mut t = String::from("Status: Granted\nMessage data:\n");
        for i in 0..2u8 {
            t.push_str(&format!("    {:04x} - ", i * 16));
            let b: Vec<String> = (0..16).map(|k| format!("{:02x}", i * 16 + k)).collect();
            t.push_str(&format!("{}-{}   ................\n", b[..8].join(" "), b[8..].join(" ")));
        }
        t.push_str("Policy OID: x\n");
        let d = imprint_of(&t).unwrap();
        assert_eq!(d[0], 0);
        assert_eq!(d[31], 31);
    }
}
