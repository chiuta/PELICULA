// SPDX-License-Identifier: Apache-2.0
//! Identitatea TLS a proxy-ului: certificat + cheie privată, auto-semnate sau furnizate de utilizator.

use crate::der::{cert_info, civil_from_days, CertInfo};
use anyhow::{anyhow, bail, Context, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::ServerConfig;
use sha2::{Digest, Sha256};
use std::fmt;
use std::io::Write;
use std::net::IpAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const CERT_FILE: &str = "cert.pem";
const KEY_FILE: &str = "key.pem";
const DAY: i64 = 86_400;
/// Valabilitatea certificatului auto-semnat.
const VALIDITY_DAYS: i64 = 365;
/// Certificatul se regenerează dacă expiră în mai puțin de atâtea zile.
const RENEW_BEFORE_DAYS: i64 = 30;
/// Nume acoperite întotdeauna de certificatul auto-semnat.
const BASE_NAMES: [&str; 3] = ["localhost", "127.0.0.1", "::1"];

/// Lanțul de certificate (primul este cel al serverului) și cheia privată.
pub struct Identity {
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
}

impl Clone for Identity {
    fn clone(&self) -> Self {
        Identity { chain: self.chain.clone(), key: self.key.clone_key() }
    }
}

impl fmt::Debug for Identity {
    /// Cheia privată nu se afișează niciodată.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Identity").field("fingerprint_sha256", &self.fingerprint_sha256()).field("certificates", &self.chain.len()).finish_non_exhaustive()
    }
}

impl Identity {
    /// Încarcă `cert.pem`/`key.pem` din `dir` sau generează un certificat auto-semnat pentru
    /// localhost, 127.0.0.1, ::1 și `extra_names` (IP-uri sau nume DNS), valabil aproximativ un an.
    ///
    /// Certificatul se regenerează dacă lipsește, nu poate fi citit, expiră în mai puțin de 30 de zile
    /// sau nu acoperă un nume cerut. La regenerare se păstrează și numele din certificatul vechi.
    /// Atenție: regenerarea schimbă amprenta, deci privitorii trebuie să o verifice din nou.
    pub fn load_or_create(dir: &Path, extra_names: &[String]) -> Result<Identity> {
        std::fs::create_dir_all(dir).with_context(|| tr!("nu pot crea directorul {}", dir.display()).to_string())?;
        let (cert_path, key_path) = (dir.join(CERT_FILE), dir.join(KEY_FILE));
        let mut names = wanted_names(extra_names);
        let now = unix_now();
        if let Ok(identity) = Identity::from_pem_files(&cert_path, &key_path) {
            if let Ok(info) = cert_info(identity.leaf_der()) {
                if regeneration_reason(&info, &names, now).is_none() {
                    return Ok(identity);
                }
                merge_names(&mut names, info.dns_names.iter().cloned().chain(info.ips.iter().map(IpAddr::to_string)));
            }
        }
        let (cert_pem, key_pem) = generate_self_signed(&names, now)?;
        write_private(&key_path, key_pem.as_bytes())?;
        write_private(&cert_path, cert_pem.as_bytes())?;
        Identity::from_pem_files(&cert_path, &key_path).context(tr!("certificatul abia generat nu poate fi reîncărcat"))
    }

    /// Încarcă un certificat furnizat de utilizator (PEM; fișierul poate conține tot lanțul) și cheia lui.
    pub fn from_pem_files(cert: &Path, key: &Path) -> Result<Identity> {
        let cert_bytes = std::fs::read(cert).with_context(|| tr!("nu pot citi certificatul {}", cert.display()).to_string())?;
        let key_bytes = std::fs::read(key).with_context(|| tr!("nu pot citi cheia privată {}", key.display()).to_string())?;
        Identity::from_pem(&cert_bytes, &key_bytes).with_context(|| tr!("identitate TLS invalidă ({} / {})", cert.display(), key.display()).to_string())
    }

    /// Varianta din memorie a lui [`Identity::from_pem_files`].
    pub fn from_pem(cert_pem: &[u8], key_pem: &[u8]) -> Result<Identity> {
        let chain = CertificateDer::pem_slice_iter(cert_pem).collect::<Result<Vec<_>, _>>().map_err(|e| anyhow!("{}", tr!("certificat PEM invalid: {}", e)))?;
        if chain.is_empty() {
            bail!("{}", tr!("fișierul de certificat nu conține niciun certificat PEM"));
        }
        let key = PrivateKeyDer::from_pem_slice(key_pem).map_err(|e| anyhow!("{}", tr!("cheie privată PEM invalidă: {}", e)))?;
        let identity = Identity { chain, key };
        // Verifică de pe acum că perechea este utilizabilă (tip de cheie acceptat, cheia corespunde certificatului).
        identity.server_config()?;
        Ok(identity)
    }

    /// Amprenta SHA-256 a certificatului serverului (DER), ca hexazecimal cu majuscule separat prin „:”,
    /// pentru ca proprietarul să i-o poată citi unui privitor.
    pub fn fingerprint_sha256(&self) -> String {
        format_fingerprint(&Sha256::digest(self.leaf_der()))
    }

    /// Certificatul serverului, codificat DER.
    pub fn leaf_der(&self) -> &[u8] {
        self.chain[0].as_ref()
    }

    /// Configurația rustls de server: furnizorul criptografic `ring` ales explicit, TLS 1.2 și 1.3.
    pub(crate) fn server_config(&self) -> Result<Arc<ServerConfig>> {
        // `ring` este cerut explicit de proiect; rustls îl marchează ca depreciat doar fiindcă nu are algoritmi post-cuantici.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .context(tr!("versiunile TLS implicite nu sunt disponibile"))?
            .with_no_client_auth()
            .with_single_cert(self.chain.clone(), self.key.clone_key())
            .context(tr!("certificatul și cheia privată nu pot fi folosite împreună"))?;
        Ok(Arc::new(config))
    }
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Normalizează un nume: fără spații, fără parantezele pătrate ale adreselor IPv6, IP-uri în forma canonică, DNS cu litere mici.
fn normalize_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    let trimmed = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or(trimmed);
    if trimmed.is_empty() {
        return None;
    }
    Some(match trimmed.parse::<IpAddr>() {
        Ok(ip) => ip.to_string(),
        Err(_) => trimmed.trim_end_matches('.').to_ascii_lowercase(),
    })
}

fn merge_names(names: &mut Vec<String>, more: impl IntoIterator<Item = String>) {
    for name in more {
        if let Some(name) = normalize_name(&name) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
}

/// Numele de bază plus cele cerute, normalizate și fără dubluri.
fn wanted_names(extra: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    merge_names(&mut names, BASE_NAMES.iter().map(|s| s.to_string()).chain(extra.iter().cloned()));
    names
}

/// Numele (deja normalizat) apare în subjectAltName? Potrivire exactă, fără metacaractere.
fn covers(info: &CertInfo, name: &str) -> bool {
    match name.parse::<IpAddr>() {
        Ok(ip) => info.ips.contains(&ip),
        Err(_) => info.dns_names.iter().any(|dns| dns.eq_ignore_ascii_case(name)),
    }
}

/// De ce trebuie regenerat certificatul (sau `None` dacă este încă bun).
fn regeneration_reason(info: &CertInfo, names: &[String], now_unix: i64) -> Option<String> {
    if info.not_after_unix - now_unix < RENEW_BEFORE_DAYS * DAY {
        return Some("certificatul expiră în mai puțin de 30 de zile".to_string());
    }
    names.iter().find(|name| !covers(info, name)).map(|name| format!("certificatul nu acoperă numele {name}"))
}

/// Generează (certificat PEM, cheie PEM) pentru numele date; valabil de ieri până peste aproximativ un an.
fn generate_self_signed(names: &[String], now_unix: i64) -> Result<(String, String)> {
    let today = now_unix.div_euclid(DAY);
    let date = |days: i64| {
        let (year, month, day) = civil_from_days(days);
        rcgen::date_time_ymd(year, month, day)
    };
    let mut params = rcgen::CertificateParams::new(names.to_vec()).map_err(|e| anyhow!("{}", tr!("nume nepotrivit pentru certificat: {}", e)))?;
    // O zi în urmă, pentru ceasuri ușor decalate ale privitorilor.
    params.not_before = date(today - 1);
    params.not_after = date(today + VALIDITY_DAYS + 1);
    let mut subject = rcgen::DistinguishedName::new();
    subject.push(rcgen::DnType::CommonName, "PELICULA");
    params.distinguished_name = subject;
    let key = rcgen::KeyPair::generate().map_err(|e| anyhow!("{}", tr!("nu pot genera cheia privată: {}", e)))?;
    let cert = params.self_signed(&key).map_err(|e| anyhow!("{}", tr!("nu pot semna certificatul: {}", e)))?;
    Ok((cert.pem(), key.serialize_pem()))
}

fn format_fingerprint(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}

/// Scrie într-un fișier temporar (mod 0600 pe Unix) din același director, apoi îl redenumește peste țintă.
fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    let file_name = path.file_name().and_then(|n| n.to_str()).ok_or_else(|| anyhow!("{}", tr!("cale fără nume de fișier: {}", path.display())))?;
    let tmp = path.with_file_name(format!(".{file_name}.{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = (|| -> std::io::Result<()> {
        let mut file = options.open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result.with_context(|| tr!("nu pot scrie {}", path.display()).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(days_left: i64, dns: &[&str], ips: &[&str]) -> CertInfo {
        CertInfo {
            not_after_unix: 1_000_000 + days_left * DAY,
            dns_names: dns.iter().map(|s| s.to_string()).collect(),
            ips: ips.iter().map(|s| s.parse().unwrap()).collect(),
        }
    }

    #[test]
    fn nume_normalizate_si_fara_dubluri() {
        let names = wanted_names(&[" Exemplu.RO. ".into(), "[::1]".into(), "192.168.1.20".into(), "".into(), "LOCALHOST".into(), "0:0:0:0:0:0:0:1".into()]);
        assert_eq!(names, vec!["localhost", "127.0.0.1", "::1", "exemplu.ro", "192.168.1.20"]);
    }

    #[test]
    fn motive_de_regenerare() {
        let names = wanted_names(&["nas.local".into(), "10.0.0.5".into()]);
        let good = info(200, &["localhost", "NAS.local"], &["127.0.0.1", "::1", "10.0.0.5"]);
        assert_eq!(regeneration_reason(&good, &names, 1_000_000), None);
        assert!(regeneration_reason(&info(29, &["localhost", "nas.local"], &["127.0.0.1", "::1", "10.0.0.5"]), &names, 1_000_000).unwrap().contains("expiră"));
        assert_eq!(regeneration_reason(&info(31, &["localhost", "nas.local"], &["127.0.0.1", "::1", "10.0.0.5"]), &names, 1_000_000), None);
        assert!(regeneration_reason(&info(200, &["localhost"], &["127.0.0.1", "::1", "10.0.0.5"]), &names, 1_000_000).unwrap().contains("nas.local"));
        assert!(regeneration_reason(&info(200, &["localhost", "nas.local"], &["127.0.0.1", "::1"]), &names, 1_000_000).unwrap().contains("10.0.0.5"));
        // Un IP nu este acoperit de un nume DNS cu același text.
        assert!(!covers(&info(1, &["10.0.0.5"], &[]), "10.0.0.5"));
    }

    #[test]
    fn amprenta_formatata() {
        assert_eq!(format_fingerprint(&[0x00, 0xab, 0x0f, 0xFF]), "00:AB:0F:FF");
        assert_eq!(format_fingerprint(&[]), "");
    }

    #[test]
    fn certificat_generat_cu_valabilitatea_asteptata() {
        let now = 20_796 * DAY + 12 * 3600; // 2026-12-09 12:00 UTC
        let names = wanted_names(&["192.0.2.44".into()]);
        let (cert_pem, key_pem) = generate_self_signed(&names, now).unwrap();
        let identity = Identity::from_pem(cert_pem.as_bytes(), key_pem.as_bytes()).unwrap();
        let parsed = cert_info(identity.leaf_der()).unwrap();
        assert_eq!(parsed.not_after_unix, (20_796 + 366) * DAY);
        assert_eq!(regeneration_reason(&parsed, &names, now), None);
        // Cu 30 de zile înainte de expirare trebuie reînnoit.
        assert!(regeneration_reason(&parsed, &names, parsed.not_after_unix - 30 * DAY + 1).is_some());
        assert!(!format!("{identity:?}").contains("PRIVATE"));
    }

    #[test]
    fn nume_invalid_este_refuzat_cu_eroare() {
        assert!(generate_self_signed(&["nume cu spații și ț".to_string()], 0).is_err());
    }

    #[test]
    fn pem_invalid_sau_nepotrivit() {
        let (cert_a, key_a) = generate_self_signed(&wanted_names(&[]), unix_now()).unwrap();
        let (_cert_b, key_b) = generate_self_signed(&wanted_names(&[]), unix_now()).unwrap();
        assert!(Identity::from_pem(cert_a.as_bytes(), key_a.as_bytes()).is_ok());
        assert!(Identity::from_pem(b"", key_a.as_bytes()).is_err());
        assert!(Identity::from_pem(cert_a.as_bytes(), b"gunoi").is_err());
        assert!(Identity::from_pem(key_a.as_bytes(), cert_a.as_bytes()).is_err());
        assert!(Identity::from_pem(cert_a.as_bytes(), key_b.as_bytes()).is_err(), "cheia altui certificat trebuie refuzată");
    }
}
