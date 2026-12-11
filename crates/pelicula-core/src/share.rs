// SPDX-License-Identifier: Apache-2.0
//! Partajare auto-găzduită: un mic server HTTP local care servește fiecare
//! fișier printr-un link cu jeton aleator, opțional cu parolă și termen de
//! expirare, și ține statistica vizionărilor (cine, când, cât timp).
//! Nimic nu este trimis către un serviciu terț.

use crate::config::{data_dir, write_atomic};
use crate::library::Kind;
use crate::random_hex;
use crate::tr;
use anyhow::{anyhow, bail, Result};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use base64::Engine;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, StatusCode};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Link {
    pub token: String,
    pub path: PathBuf,
    pub title: String,
    pub created: DateTime<Local>,
    #[serde(default)]
    pub expires: Option<DateTime<Local>>,
    #[serde(default)]
    pub password_hash: Option<String>,
    #[serde(default)]
    pub revoked: bool,
    /// Linkul se închide după atâtea vizionări (0 = nelimitat).
    #[serde(default)]
    pub max_views: u32,
    /// Pagina nu oferă descărcarea (nu poate împiedica salvarea de către un vizitator hotărât).
    #[serde(default)]
    pub no_download: bool,
    /// Mărimea fișierului la crearea linkului; dacă fișierul se schimbă, linkul nu mai servește nimic.
    #[serde(default)]
    pub size: u64,
}

/// Opțiunile unui link nou.
#[derive(Debug, Clone, Default)]
pub struct LinkOptions {
    pub title: String,
    /// 0 = fără termen.
    pub expires_hours: u32,
    /// Gol = fără parolă.
    pub password: String,
    pub max_views: u32,
    pub no_download: bool,
}

impl Link {
    pub fn is_active(&self) -> bool {
        !self.revoked && self.expires.map(|e| e > Local::now()).unwrap_or(true)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ViewEvent {
    pub token: String,
    pub view: String,
    pub at: DateTime<Local>,
    pub ip: String,
    pub agent: String,
    pub seconds: u32,
    /// Intervalele de câte 10 s din media care s-au redat (numărul intervalului), pentru curba de reținere.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub watched: Vec<u32>,
}

/// Lățimea unui interval al curbei de reținere, în secunde.
pub const BUCKET_SECS: u32 = 10;
/// Sub atâtea vizionări curba nu se afișează: cu 1–4 privitori ea ar arăta ce a făcut fiecare în parte.
pub const RETENTION_MIN_VIEWS: usize = 5;
const MAX_WATCHED: usize = 400;

/// Curba de reținere: pentru fiecare interval de 10 s, în câte vizionări a fost redat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Retention {
    /// Vizionările care au trimis măcar un interval redat.
    pub views: usize,
    pub counts: Vec<usize>,
}

/// O vizionare agregată (din evenimentele aceleiași sesiuni de vizionare).
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub view: String,
    pub at: DateTime<Local>,
    pub ip: String,
    pub agent: String,
    pub seconds: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub views: usize,
    pub visitors: usize,
    pub total_seconds: u64,
    pub last: Option<DateTime<Local>>,
}

/// Depozitul de linkuri și vizionări (fișiere în directorul de date, astfel
/// încât interfața grafică și linia de comandă văd aceleași date).
#[derive(Clone)]
pub struct Store {
    dir: PathBuf,
    log_ips: bool,
    /// Pentru miniatura („afișul”) clipurilor video.
    ffmpeg: Option<PathBuf>,
}

/// Peste această mărime jurnalul de vizionări este compactat la pornirea serverului.
const COMPACT_ABOVE: u64 = 4 * 1024 * 1024;

/// Limite de protecție ale serverului.
const MAX_CONCURRENT: usize = 48;
const MAX_AUTH_FAILS: u32 = 5;
const LOCKOUT: Duration = Duration::from_secs(60);
const MAX_ISSUED_VIEWS: usize = 20_000;
const MAX_BEACONS_PER_VIEW: u32 = 3_000;

#[derive(Default)]
struct Guard {
    /// Antete de autentificare deja verificate (Argon2 este scump intenționat).
    /// Adresele reale ale clienților, când cererile sosesc prin proxy-ul TLS.
    peers: Option<pelicula_tls::PeerMap>,
    auth_ok: Mutex<HashSet<(String, String)>>,
    /// Linkurile, recitite de pe disc doar când fișierul s-a schimbat (o redare face sute de cereri).
    links: Mutex<(Option<std::time::SystemTime>, Vec<Link>)>,
    /// Câte vizionări a avut fiecare link cu limită (inițializat din jurnal).
    view_counts: Mutex<HashMap<String, u32>>,
    /// Sesiunile de vizionare emise de server: (jetonul linkului, câte semnale au sosit).
    issued: Mutex<HashMap<String, (String, u32)>>,
    /// Încercări greșite de parolă pe adresă: (număr, blocat până la).
    fails: Mutex<HashMap<String, (u32, Instant)>>,
    active: AtomicUsize,
}

enum Auth {
    Ok,
    Denied,
    Locked,
}

impl Store {
    pub fn open_default() -> Store {
        let settings = crate::config::Settings::load();
        Store { dir: data_dir().join("share"), log_ips: settings.share_log_ips, ffmpeg: crate::ffmpeg::locate(&settings).ok() }
    }

    pub fn open(dir: &Path) -> Store {
        Store { dir: dir.to_path_buf(), log_ips: false, ffmpeg: None }
    }

    pub fn with_ffmpeg(mut self, ffmpeg: Option<PathBuf>) -> Store {
        self.ffmpeg = ffmpeg;
        self
    }

    /// Păstrează adresele IP reale în jurnal (altfel se păstrează doar un pseudonim).
    pub fn with_ip_logging(mut self, on: bool) -> Store {
        self.log_ips = on;
        self
    }

    /// Identitatea vizitatorului în jurnal. Implicit un pseudonim: primele 6
    /// octeți din SHA-256(sare locală ‖ adresă) — deosebește vizitatorii fără
    /// a păstra adresa lor.
    pub fn visitor(&self, ip: &str) -> String {
        if self.log_ips {
            return ip.to_string();
        }
        use sha2::{Digest, Sha256};
        let salt_path = self.dir.join("sare");
        let salt = std::fs::read(&salt_path).ok().filter(|s| s.len() == 16).unwrap_or_else(|| {
            let mut s = vec![0u8; 16];
            let _ = getrandom::getrandom(&mut s);
            let _ = write_atomic(&salt_path, &s);
            s
        });
        let digest = Sha256::new().chain_update(&salt).chain_update(ip.as_bytes()).finalize();
        format!("v-{}", digest[..6].iter().map(|b| format!("{b:02x}")).collect::<String>())
    }

    fn links_path(&self) -> PathBuf {
        self.dir.join("links.json")
    }

    fn views_path(&self) -> PathBuf {
        self.dir.join("views.jsonl")
    }

    pub fn links(&self) -> Vec<Link> {
        std::fs::read_to_string(self.links_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn save_links(&self, links: &[Link]) -> Result<()> {
        // Un index stricat nu se suprascrie în tăcere: înainte de scriere se păstrează o copie.
        if let Ok(old) = std::fs::read_to_string(self.links_path()) {
            if !old.trim().is_empty() && serde_json::from_str::<Vec<Link>>(&old).is_err() {
                let _ = std::fs::write(self.links_path().with_extension(format!("json.corupt-{}", Local::now().format("%Y%m%d-%H%M%S"))), old);
            }
        }
        write_atomic(&self.links_path(), serde_json::to_string_pretty(links)?.as_bytes())
    }

    /// Creează un link pentru un fișier.
    pub fn create(&self, path: &Path, opts: &LinkOptions) -> Result<Link> {
        let (title, expires_hours, password) = (opts.title.as_str(), opts.expires_hours, opts.password.as_str());
        if !path.is_file() {
            bail!("{}", tr!("fișierul nu există: {}", path.display()));
        }
        if crate::crypto::is_encrypted(path) {
            bail!("{}", tr!("fișierul este criptat; decriptați-l înainte de a-l partaja"));
        }
        let password_hash = if password.is_empty() {
            None
        } else {
            let mut salt = [0u8; 16];
            getrandom::getrandom(&mut salt).map_err(|e| anyhow!("{e}"))?;
            let salt = SaltString::encode_b64(&salt).map_err(|e| anyhow!("{e}"))?;
            Some(argon2::Argon2::default().hash_password(password.as_bytes(), &salt).map_err(|e| anyhow!("{e}"))?.to_string())
        };
        let link = Link {
            token: random_hex(16),
            path: std::fs::canonicalize(path)?,
            title: if title.is_empty() { path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() } else { title.to_string() },
            created: Local::now(),
            expires: (expires_hours > 0).then(|| Local::now() + chrono::Duration::hours(expires_hours as i64)),
            password_hash,
            revoked: false,
            max_views: opts.max_views,
            no_download: opts.no_download,
            size: path.metadata()?.len(),
        };
        crate::config::with_lock(&self.links_path(), || {
            let mut links = self.links();
            links.push(link.clone());
            self.save_links(&links)
        })?;
        Ok(link)
    }

    pub fn revoke(&self, token_prefix: &str) -> Result<()> {
        if token_prefix.len() < 6 {
            bail!("{}", tr!("dați cel puțin primele 6 caractere ale jetonului"));
        }
        crate::config::with_lock(&self.links_path(), || {
            let mut links = self.links();
            let mut hit = false;
            for l in links.iter_mut().filter(|l| l.token.starts_with(token_prefix)) {
                l.revoked = true;
                hit = true;
            }
            if !hit {
                bail!("{}", tr!("nu există niciun link care începe cu „{}”", token_prefix));
            }
            self.save_links(&links)
        })?;
        let _ = std::fs::remove_file(self.dir.join(format!("afis-{token_prefix}.png")));
        Ok(())
    }

    /// Statisticile tuturor linkurilor dintr-o singură trecere prin jurnal.
    pub fn all_stats(&self) -> HashMap<String, Stats> {
        let text = std::fs::read_to_string(self.views_path()).unwrap_or_default();
        let mut views: HashMap<(String, String), (DateTime<Local>, String, u32)> = HashMap::new();
        for ev in text.lines().filter_map(|l| serde_json::from_str::<ViewEvent>(l).ok()) {
            let e = views.entry((ev.token, ev.view)).or_insert((ev.at, ev.ip, 0));
            e.2 = e.2.max(ev.seconds);
            e.0 = e.0.min(ev.at);
        }
        let mut visitors: HashMap<String, HashSet<String>> = HashMap::new();
        let mut out: HashMap<String, Stats> = HashMap::new();
        for ((token, _), (at, ip, seconds)) in views {
            let st = out.entry(token.clone()).or_default();
            st.views += 1;
            st.total_seconds += seconds as u64;
            st.last = Some(st.last.map_or(at, |l| l.max(at)));
            visitors.entry(token).or_default().insert(ip);
        }
        for (token, set) in visitors {
            if let Some(st) = out.get_mut(&token) {
                st.visitors = set.len();
            }
        }
        out
    }

    /// Compactează jurnalul: câte o linie pe vizionare (cu durata maximă), în loc de un șir de semnale.
    pub fn compact_log(&self, only_above: u64) -> Result<bool> {
        let path = self.views_path();
        if std::fs::metadata(&path).map(|m| m.len() <= only_above).unwrap_or(true) {
            return Ok(false);
        }
        crate::config::with_lock(&path, || {
            let text = std::fs::read_to_string(&path)?;
            let mut order: Vec<(String, String)> = Vec::new();
            let mut map: HashMap<(String, String), ViewEvent> = HashMap::new();
            for ev in text.lines().filter_map(|l| serde_json::from_str::<ViewEvent>(l).ok()) {
                let key = (ev.token.clone(), ev.view.clone());
                match map.get_mut(&key) {
                    Some(old) => {
                        old.seconds = old.seconds.max(ev.seconds);
                        old.at = old.at.min(ev.at);
                        for b in ev.watched {
                            if !old.watched.contains(&b) && old.watched.len() < MAX_WATCHED {
                                old.watched.push(b);
                            }
                        }
                    }
                    None => {
                        order.push(key.clone());
                        map.insert(key, ev);
                    }
                }
            }
            let mut out = String::new();
            for key in order {
                out.push_str(&serde_json::to_string(&map[&key])?);
                out.push('\n');
            }
            write_atomic(&path, out.as_bytes())?;
            Ok(true)
        })
    }

    pub fn get(&self, token: &str) -> Option<Link> {
        self.links().into_iter().find(|l| l.token == token)
    }

    pub fn record(&self, ev: &ViewEvent) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(self.views_path())?;
        writeln!(f, "{}", serde_json::to_string(ev)?)?;
        Ok(())
    }

    /// Vizionările unui link, agregate pe sesiune, cele mai noi primele.
    pub fn views(&self, token: &str) -> Vec<View> {
        let text = std::fs::read_to_string(self.views_path()).unwrap_or_default();
        let mut map: BTreeMap<String, View> = BTreeMap::new();
        for ev in text.lines().filter_map(|l| serde_json::from_str::<ViewEvent>(l).ok()).filter(|e| e.token == token) {
            let v =
                map.entry(ev.view.clone()).or_insert_with(|| View { view: ev.view.clone(), at: ev.at, ip: ev.ip.clone(), agent: ev.agent.clone(), seconds: 0 });
            v.seconds = v.seconds.max(ev.seconds);
            v.at = v.at.min(ev.at);
        }
        let mut v: Vec<View> = map.into_values().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.at));
        v
    }

    /// Curba de reținere a unui link; `None` sub `RETENTION_MIN_VIEWS` vizionări (ca să nu se vadă un singur privitor).
    pub fn retention(&self, token: &str) -> Option<Retention> {
        let text = std::fs::read_to_string(self.views_path()).unwrap_or_default();
        let events: Vec<ViewEvent> = text.lines().filter_map(|l| serde_json::from_str::<ViewEvent>(l).ok()).filter(|e| e.token == token).collect();
        retention_from(&events)
    }

    pub fn stats(&self, token: &str) -> Stats {
        let views = self.views(token);
        let visitors: HashSet<&str> = views.iter().map(|v| v.ip.as_str()).collect();
        Stats { views: views.len(), visitors: visitors.len(), total_seconds: views.iter().map(|v| v.seconds as u64).sum(), last: views.first().map(|v| v.at) }
    }
}

/// Partea pură a curbei: unește intervalele redate ale fiecărei vizionări și le numără pe interval.
pub fn retention_from(events: &[ViewEvent]) -> Option<Retention> {
    let mut per_view: HashMap<&str, HashSet<u32>> = HashMap::new();
    for e in events {
        if !e.watched.is_empty() {
            per_view.entry(e.view.as_str()).or_default().extend(e.watched.iter().copied());
        }
    }
    if per_view.len() < RETENTION_MIN_VIEWS {
        return None;
    }
    let max = per_view.values().flatten().copied().max().unwrap_or(0) as usize;
    let mut counts = vec![0usize; max + 1];
    for set in per_view.values() {
        for &b in set {
            counts[b as usize] += 1;
        }
    }
    Some(Retention { views: per_view.len(), counts })
}

/// Adresa IP locală folosită pentru ieșirea în rețea (nu se trimite niciun pachet).
pub fn local_ip() -> Option<std::net::IpAddr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:9").ok()?;
    sock.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified())
}

pub struct Server {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
    pub port: u16,
    pub lan: bool,
    /// Proxy-ul TLS din față, când serverul este pornit cu HTTPS.
    front: Option<pelicula_tls::TlsFront>,
    /// Amprenta SHA-256 a certificatului, de citit vizitatorului la prima deschidere.
    pub fingerprint: Option<String>,
}

/// Certificatul autosemnat al acestei instalări (creat la prima folosire, în directorul de date).
pub fn tls_identity() -> Result<pelicula_tls::Identity> {
    let extra: Vec<String> = local_ip().map(|ip| ip.to_string()).into_iter().collect();
    pelicula_tls::Identity::load_or_create(&data_dir().join("tls"), &extra)
}

impl Server {
    /// Pornește serverul. `lan` = accesibil din rețeaua locală (altfel doar de pe acest calculator).
    pub fn start(store: Store, port: u16, lan: bool) -> Result<Server> {
        Self::start_with(store, port, lan, None)
    }

    /// Ca `start`, dar cu HTTPS când se dă un certificat: serverul HTTP ascultă doar
    /// pe bucla locală, iar în față stă un proxy TLS care îi trece conexiunile.
    pub fn start_with(store: Store, port: u16, lan: bool, tls: Option<&pelicula_tls::Identity>) -> Result<Server> {
        let host = if lan { "0.0.0.0" } else { "127.0.0.1" };
        let inner = if tls.is_some() { ("127.0.0.1", 0) } else { (host, port) };
        let server = tiny_http::Server::http(inner).map_err(|e| anyhow!("{}", tr!("nu pot deschide portul {}: {}", port, e)))?;
        let inner_port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(port);
        let (front, public_port, fingerprint) = match tls {
            Some(identity) => {
                let listen: std::net::SocketAddr = format!("{host}:{port}").parse()?;
                let backend: std::net::SocketAddr = format!("127.0.0.1:{inner_port}").parse()?;
                let front = pelicula_tls::TlsFront::start(listen, backend, identity)
                    .map_err(|e| anyhow!("{}", tr!("nu pot deschide portul {} pentru HTTPS: {}", port, e)))?;
                let public = front.local_addr().port();
                (Some(front), public, Some(identity.fingerprint_sha256()))
            }
            None => (None, inner_port, None),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        // Prin proxy, serverul vede doar bucla locală: adresa reală vine din tabela proxy-ului.
        let guard = Arc::new(Guard { peers: front.as_ref().map(|f| f.peer_map()), ..Default::default() });
        let _ = store.compact_log(COMPACT_ABOVE);
        let handle = std::thread::spawn(move || {
            while !stop2.load(Ordering::Relaxed) {
                match server.recv_timeout(Duration::from_millis(200)) {
                    Ok(Some(req)) => {
                        // Plafon de cereri simultane: fiecare transfer ține un fir.
                        if guard.active.fetch_add(1, Ordering::SeqCst) >= MAX_CONCURRENT {
                            guard.active.fetch_sub(1, Ordering::SeqCst);
                            {
                                let msg = m(&req, "srv_busy");
                                let _ = req.respond(text(503, &msg));
                            }
                            continue;
                        }
                        let (store, guard) = (store.clone(), guard.clone());
                        std::thread::spawn(move || {
                            handle(req, &store, &guard);
                            guard.active.fetch_sub(1, Ordering::SeqCst);
                        });
                    }
                    Ok(None) => {}
                    Err(_) => break,
                }
            }
        });
        Ok(Server { stop, handle: Some(handle), port: public_port, lan, front, fingerprint })
    }

    pub fn base_url(&self) -> String {
        let host = if self.lan { local_ip().map(|ip| ip.to_string()).unwrap_or_else(|| "127.0.0.1".into()) } else { "127.0.0.1".into() };
        format!("{}://{host}:{}", if self.front.is_some() { "https" } else { "http" }, self.port)
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(front) = self.front.take() {
            front.stop();
        }
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn link_url(base: &str, token: &str) -> String {
    format!("{base}/v/{token}")
}

/// Cod HTML de încorporare (iframe) pentru un link.
pub fn embed_code(base: &str, token: &str) -> String {
    format!("<iframe src=\"{base}/e/{token}\" width=\"960\" height=\"540\" frameborder=\"0\" allowfullscreen></iframe>")
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("antet ASCII valid")
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "m4a" => "audio/mp4",
        "opus" | "ogg" => "audio/ogg",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "vtt" => "text/vtt; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Mesaj scurt în limba vizitatorului (după `Accept-Language`).
fn m(req: &Request, key: &'static str) -> String {
    crate::i18n::t(page_lang(&find_header(req, "Accept-Language").unwrap_or_default()), key).to_string()
}

fn text(status: u16, body: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body).with_status_code(status).with_header(header("Content-Type", "text/plain; charset=utf-8"))
}

fn html(body: String) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body)
        .with_header(header("Content-Type", "text/html; charset=utf-8"))
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header("Referrer-Policy", "no-referrer"))
        .with_header(header(
            "Content-Security-Policy",
            "default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'",
        ))
}

/// Analizează antetul `Range` pentru un fișier de lungime `len`.
pub fn parse_range(value: &str, len: u64) -> Option<(u64, u64)> {
    let spec = value.trim().strip_prefix("bytes=")?;
    if spec.contains(',') || len == 0 {
        return None;
    }
    let (a, b) = spec.split_once('-')?;
    let (start, end) = if a.is_empty() {
        let n: u64 = b.parse().ok()?;
        if n == 0 {
            return None;
        }
        (len.saturating_sub(n), len - 1)
    } else {
        let start: u64 = a.parse().ok()?;
        let end = if b.is_empty() { len - 1 } else { b.parse::<u64>().ok()?.min(len - 1) };
        (start, end)
    };
    (start <= end && start < len).then_some((start, end))
}

fn find_header(req: &Request, name: &'static str) -> Option<String> {
    req.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_string())
}

/// Cheia de frânare pentru o adresă: IPv6 pe prefixul /64, IPv4 întreagă.
fn rate_key(ip: &str) -> String {
    match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
        _ => ip.to_string(),
    }
}

fn authorized(req: &Request, link: &Link, guard: &Guard, ip: &str) -> Auth {
    let Some(hash) = &link.password_hash else { return Auth::Ok };
    let Some(value) = find_header(req, "Authorization") else { return Auth::Denied };
    let key = (link.token.clone(), value.clone());
    if guard.auth_ok.lock().map(|c| c.contains(&key)).unwrap_or(false) {
        return Auth::Ok;
    }
    // Frână la ghicirea parolei: după câteva greșeli adresa așteaptă un minut. Încercarea se numără ÎNAINTE de verificare
    // (sub același lacăt), altfel o rafală de cereri paralele ar trece toate de verificarea contorului și ar ghici
    // parola în bloc, plus ar consuma procesorul cu Argon2. Adresele IPv6 se grupează pe prefixul /64, iar tabela e
    // mărginită, ca rotirea adreselor să nu ocolească frâna sau să umple memoria.
    let now = Instant::now();
    let ip = &rate_key(ip);
    if let Ok(mut fails) = guard.fails.lock() {
        fails.retain(|_, (_, until)| *until > now);
        if fails.len() >= 50_000 {
            return Auth::Locked;
        }
        if fails.get(ip.as_str()).map(|(n, _)| *n >= MAX_AUTH_FAILS).unwrap_or(false) {
            return Auth::Locked;
        }
        let e = fails.entry(ip.to_string()).or_insert((0, now));
        e.0 += 1;
        e.1 = now + LOCKOUT;
    }
    let ok = value
        .strip_prefix("Basic ")
        .and_then(|b64| base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok())
        .map(|raw| {
            let creds = String::from_utf8_lossy(&raw).into_owned();
            let password = creds.split_once(':').map(|(_, p)| p).unwrap_or("");
            PasswordHash::new(hash).map(|parsed| argon2::Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok()).unwrap_or(false)
        })
        .unwrap_or(false);
    if ok {
        if let Ok(mut c) = guard.auth_ok.lock() {
            if c.len() > 10_000 {
                c.clear();
            }
            c.insert(key);
        }
        if let Ok(mut fails) = guard.fails.lock() {
            fails.remove(ip);
        }
        Auth::Ok
    } else {
        Auth::Denied
    }
}

const STYLE: &str = "html,body{margin:0;background:#101418;color:#e8eaed;font-family:system-ui,sans-serif}\
main{max-width:1100px;margin:0 auto;padding:20px}h1{font-size:1.25rem;font-weight:600}\
video,img,audio{max-width:100%;max-height:80vh;display:block;margin:0 auto;background:#000;border-radius:8px}\
audio{width:100%;background:none}a{color:#8ab4f8}footer{margin-top:14px;font-size:.85rem;color:#9aa0a6}\
.embed{padding:0}.embed video,.embed img{max-height:100vh;border-radius:0}";

/// Limba paginii, după preferința vizitatorului (`Accept-Language`).
pub(crate) fn page_lang(accept: &str) -> &'static str {
    // Se respectă valorile q (cele cu q=0 sunt excluse); la egalitate, ordinea din antet.
    let mut prefs: Vec<(f32, usize, String)> = Vec::new();
    for (i, part) in accept.split(',').take(32).enumerate() {
        let mut it = part.split(';');
        let code = it.next().unwrap_or("").trim().to_ascii_lowercase();
        let q = it.find_map(|p| p.trim().strip_prefix("q=").map(|v| v.trim().parse::<f32>().unwrap_or(0.0))).unwrap_or(1.0);
        if q > 0.0 && !code.is_empty() {
            prefs.push((q, i, code));
        }
    }
    prefs.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
    for (_, _, code) in prefs {
        if let Some((c, _)) = crate::i18n::LANGS.iter().find(|(c, _)| code == *c || code.starts_with(&format!("{c}-"))) {
            return c;
        }
    }
    "ro"
}

fn page(link: &Link, view: &str, embed: bool, lang: &'static str) -> String {
    let t = &link.token;
    let title = esc(&link.title);
    let tr = |k: &'static str| crate::i18n::t(lang, k);
    let dir = if crate::i18n::is_rtl(lang) { "rtl" } else { "ltr" };
    // La linkurile cu număr limitat de vizionări, fișierul se servește doar sesiunilor emise.
    let q = if link.max_views > 0 { format!("?v={view}") } else { String::new() };
    let has_vtt = link.path.with_extension("vtt").is_file();
    let kind = Kind::from_path(&link.path);
    let media = match kind {
        Kind::Image | Kind::Gif => format!("<img id=\"m\" src=\"/f/{t}{q}\" alt=\"{title}\">"),
        Kind::Audio => format!("<audio id=\"m\" controls preload=\"metadata\" src=\"/f/{t}{q}\"></audio>"),
        _ => format!(
            "<video id=\"m\" controls playsinline preload=\"metadata\" poster=\"/p/{t}{q}\" src=\"/f/{t}{q}\">{}</video>",
            if has_vtt { format!("<track kind=\"subtitles\" src=\"/s/{t}{q}\" default>") } else { String::new() }
        ),
    };
    let playable = !matches!(kind, Kind::Image | Kind::Gif);
    let speed = if playable && !embed {
        format!(
            "<label>{} <select id=\"sp\"><option>0.5</option><option>0.75</option><option selected>1</option><option>1.25</option><option>1.5</option><option>2</option></select></label> · ",
            tr("speed")
        )
    } else {
        String::new()
    };
    let download = if link.no_download { String::new() } else { format!("<a href=\"/f/{t}?dl=1{}\">{}</a> · ", q.replace('?', "&"), tr("download")) };
    let script = format!(
        "var m=document.getElementById('m'),s=0,last=0,sp=document.getElementById('sp');\
if(sp)sp.onchange=function(){{m.playbackRate=parseFloat(sp.value);}};\
var w={{}},wn=0;\
function tick(){{var playing=m.tagName==='IMG'?!document.hidden:(!m.paused&&!m.ended);if(playing){{s+=1;if(m.tagName!=='IMG'&&wn<{MAX_WATCHED}){{var b=Math.floor(m.currentTime/{BUCKET_SECS});if(!w[b]){{w[b]=1;wn+=1;}}}}}}}}\
function send(){{if(s!==last){{last=s;var u='/b/{t}?v={view}&s='+s+'&w='+Object.keys(w).join('.');\
if(navigator.sendBeacon)navigator.sendBeacon(u);else fetch(u,{{method:'POST',keepalive:true}});}}}}\
setInterval(tick,1000);setInterval(send,10000);addEventListener('pagehide',send);"
    );
    if embed {
        format!(
            "<!doctype html><html lang=\"{lang}\" dir=\"{dir}\"><head><meta charset=\"utf-8\"><title>{title}</title><style>{STYLE}</style></head>\
<body class=\"embed\">{media}<script>{script}</script></body></html>"
        )
    } else {
        format!(
            "<!doctype html><html lang=\"{lang}\" dir=\"{dir}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<meta name=\"robots\" content=\"noindex\"><title>{title}</title><style>{STYLE}</style></head>\
<body><main><h1>{title}</h1>{media}<footer>{speed}{download}{} PELICULA</footer></main>\
<script>{script}</script></body></html>",
            tr("shared_with")
        )
    }
}

fn serve_file(req: Request, path: &Path, download: bool) {
    let Ok(mut file) = File::open(path) else {
        {
            let msg = m(&req, "srv_file_gone");
            let _ = req.respond(text(404, &msg));
        }
        return;
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut headers = vec![
        header("Content-Type", mime(path)),
        header("Accept-Ranges", "bytes"),
        header("X-Content-Type-Options", "nosniff"),
        header("Cache-Control", "private, no-store"),
    ];
    if download {
        let name: String = path
            .file_name()
            .map(|n| n.to_string_lossy().chars().filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c)).collect())
            .unwrap_or_else(|| "fisier".into());
        headers.push(header("Content-Disposition", &format!("attachment; filename=\"{name}\"")));
    }
    match find_header(&req, "Range") {
        Some(r) => match parse_range(&r, len) {
            Some((start, end)) => {
                let n = end - start + 1;
                if file.seek(SeekFrom::Start(start)).is_err() {
                    {
                        let msg = m(&req, "srv_read_err");
                        let _ = req.respond(text(500, &msg));
                    }
                    return;
                }
                headers.push(header("Content-Range", &format!("bytes {start}-{end}/{len}")));
                let _ = req.respond(Response::new(StatusCode(206), headers, file.take(n), Some(n as usize), None));
            }
            None => {
                let msg = m(&req, "srv_range");
                let _ = req.respond(text(416, &msg).with_header(header("Content-Range", &format!("bytes */{len}"))));
            }
        },
        None => {
            let _ = req.respond(Response::new(StatusCode(200), headers, file, Some(len as usize), None));
        }
    }
}

fn cached_link(store: &Store, guard: &Guard, token: &str) -> Option<Link> {
    let stamp = std::fs::metadata(store.links_path()).and_then(|m| m.modified()).ok();
    let mut cache = guard.links.lock().ok()?;
    if cache.0 != stamp || stamp.is_none() {
        *cache = (stamp, store.links());
    }
    cache.1.iter().find(|l| l.token == token).cloned()
}

fn handle(req: Request, store: &Store, guard: &Guard) {
    let url = req.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let mut seg = path.trim_start_matches('/').splitn(2, '/');
    let (route, token) = (seg.next().unwrap_or(""), seg.next().unwrap_or(""));
    if route.is_empty() && token.is_empty() {
        {
            let msg = m(&req, "srv_root");
            let _ = req.respond(text(200, &msg));
        }
        return;
    }
    let valid_token = token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit());
    if !valid_token || !matches!(route, "v" | "e" | "f" | "s" | "b" | "p") {
        {
            let msg = m(&req, "srv_notfound");
            let _ = req.respond(text(404, &msg));
        }
        return;
    }
    let Some(link) = cached_link(store, guard, token) else {
        {
            let msg = m(&req, "srv_notfound");
            let _ = req.respond(text(404, &msg));
        }
        return;
    };
    if !link.is_active() {
        {
            let msg = m(&req, "srv_expired");
            let _ = req.respond(text(410, &msg));
        }
        return;
    }
    // Dacă fișierul a fost înlocuit de când s-a creat linkul, nu se servește altceva sub același link.
    if link.size > 0 && link.path.metadata().map(|m| m.len() != link.size).unwrap_or(true) {
        {
            let msg = m(&req, "srv_unavailable");
            let _ = req.respond(text(410, &msg));
        }
        return;
    }
    let real_ip = req
        .remote_addr()
        .map(|a| match &guard.peers {
            Some(peers) if a.ip().is_loopback() => peers.lookup(a.port()).unwrap_or(a.ip()).to_string(),
            _ => a.ip().to_string(),
        })
        .unwrap_or_default();
    match authorized(&req, &link, guard, &real_ip) {
        Auth::Ok => {}
        Auth::Locked => {
            {
                let msg = m(&req, "srv_ratelimit");
                let _ = req.respond(text(429, &msg).with_header(header("Retry-After", "60")));
            }
            return;
        }
        Auth::Denied => {
            {
                let msg = m(&req, "srv_password");
                let _ = req.respond(text(401, &msg).with_header(header("WWW-Authenticate", "Basic realm=\"PELICULA\", charset=\"UTF-8\"")));
            }
            return;
        }
    }
    let ip = store.visitor(&real_ip);
    let agent: String = find_header(&req, "User-Agent").unwrap_or_default().chars().take(200).collect();
    match (route, req.method()) {
        ("v" | "e", Method::Get) => {
            if link.max_views > 0 {
                let mut counts = match guard.view_counts.lock() {
                    Ok(c) => c,
                    Err(_) => return,
                };
                let n = counts.entry(link.token.clone()).or_insert_with(|| store.views(&link.token).len() as u32);
                if *n >= link.max_views {
                    drop(counts);
                    {
                        let msg = m(&req, "srv_views");
                        let _ = req.respond(text(410, &msg));
                    }
                    return;
                }
                *n += 1;
            }
            let view = random_hex(8);
            if let Ok(mut issued) = guard.issued.lock() {
                if issued.len() >= MAX_ISSUED_VIEWS {
                    issued.clear();
                }
                issued.insert(view.clone(), (link.token.clone(), 0));
            }
            let _ = store.record(&ViewEvent { token: link.token.clone(), view: view.clone(), at: Local::now(), ip, agent, seconds: 0, watched: Vec::new() });
            let lang = page_lang(&find_header(&req, "Accept-Language").unwrap_or_default());
            let _ = req.respond(html(page(&link, &view, route == "e", lang)));
        }
        ("f" | "s" | "p", Method::Get | Method::Head) => {
            if link.max_views > 0 {
                // Fișierul unui link cu vizionări limitate se dă doar unei sesiuni emise pentru el.
                let v = query.split('&').find_map(|kv| kv.strip_prefix("v=")).unwrap_or("");
                let ok = guard.issued.lock().map(|i| i.get(v).map(|(tok, _)| *tok == link.token).unwrap_or(false)).unwrap_or(false);
                if !ok {
                    {
                        let msg = m(&req, "srv_open_link");
                        let _ = req.respond(text(403, &msg));
                    }
                    return;
                }
            }
            match route {
                "f" => serve_file(req, &link.path, !link.no_download && query.split('&').any(|q| q == "dl=1")),
                "s" => serve_file(req, &link.path.with_extension("vtt"), false),
                _ => {
                    let poster = store.dir.join(format!("afis-{}.png", link.token));
                    if !poster.is_file() && Kind::from_path(&link.path) == Kind::Video {
                        if let Some(ff) = &store.ffmpeg {
                            let _ = crate::post::thumbnail(ff, &link.path, &poster, 960);
                        }
                    }
                    if poster.is_file() {
                        serve_file(req, &poster, false);
                    } else {
                        {
                            let msg = m(&req, "srv_notfound");
                            let _ = req.respond(text(404, &msg));
                        }
                    }
                }
            }
        }
        ("b", Method::Post) => {
            let mut view = "";
            let mut seconds = 0u32;
            let mut watched: Vec<u32> = Vec::new();
            for kv in query.split('&') {
                match kv.split_once('=') {
                    Some(("v", v)) => view = v,
                    Some(("s", s)) => seconds = s.parse().unwrap_or(0).min(86_400),
                    Some(("w", w)) => watched = w.split('.').filter_map(|b| b.parse::<u32>().ok()).filter(|b| *b < 100_000).take(MAX_WATCHED).collect(),
                    _ => {}
                }
            }
            // Se acceptă doar semnale pentru sesiuni emise de acest server, pentru
            // acest link, și doar un număr limitat: jurnalul nu poate fi umflat sau falsificat din afară.
            let accepted = guard
                .issued
                .lock()
                .ok()
                .and_then(|mut issued| {
                    let entry = issued.get_mut(view)?;
                    (entry.0 == link.token && entry.1 < MAX_BEACONS_PER_VIEW).then(|| entry.1 += 1)
                })
                .is_some();
            if accepted {
                let _ = store.record(&ViewEvent { token: link.token.clone(), view: view.to_string(), at: Local::now(), ip, agent, seconds, watched });
            }
            let _ = req.respond(Response::empty(204));
        }
        _ => {
            let msg = m(&req, "srv_method");
            let _ = req.respond(text(405, &msg));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retention_hides_small_audiences_and_counts_buckets_once_per_view() {
        let ev = |view: &str, w: &[u32]| ViewEvent {
            token: "t".into(),
            view: view.into(),
            at: Local::now(),
            ip: "v-1".into(),
            agent: String::new(),
            seconds: 1,
            watched: w.to_vec(),
        };
        let mut v: Vec<ViewEvent> = (0..4).map(|i| ev(&format!("v{i}"), &[0, 1, 2])).collect();
        assert!(retention_from(&v).is_none(), "4 vizionări: sub prag");
        v.push(ev("v4", &[0, 1]));
        v.push(ev("v4", &[1, 3])); // aceeași vizionare, semnal nou: se unește, nu se dublează
        v.push(ev("v5", &[])); // fără intervale: nu se numără
        let r = retention_from(&v).unwrap();
        assert_eq!(r.views, 5);
        assert_eq!(r.counts, vec![5, 5, 4, 1]);
    }

    #[test]
    fn ranges() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_range("bytes=900-", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=0-5000", 1000), Some((0, 999)));
        assert_eq!(parse_range("bytes=1000-", 1000), None);
        assert_eq!(parse_range("bytes=5-2", 1000), None);
        assert_eq!(parse_range("bytes=0-1,5-6", 1000), None);
        assert_eq!(parse_range("items=0-1", 1000), None);
    }

    #[test]
    fn corrupt_links_index_is_backed_up_not_silently_overwritten() {
        // Regresie (audit): `links.json` stricat era înlocuit la următoarea creare, fără nicio copie.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.mp4");
        std::fs::write(&file, b"x").unwrap();
        let store = Store::open(&dir.path().join("share"));
        store.create(&file, &LinkOptions::default()).unwrap();
        std::fs::write(store.links_path(), "{ stricat").unwrap();
        store.create(&file, &LinkOptions::default()).unwrap();
        let backups: Vec<_> =
            std::fs::read_dir(dir.path().join("share")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains("corupt")).collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(std::fs::read_to_string(backups[0].path()).unwrap(), "{ stricat");
    }

    #[test]
    fn end_to_end_share_password_expiry_and_stats() {
        let dir = tempfile::tempdir().unwrap();
        // `<` și `>` nu sunt permise în nume de fișier pe Windows
        let file = dir.path().join(if cfg!(windows) { "clip (1).mp4" } else { "clip <1>.mp4" });
        let data: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&file, &data).unwrap();
        let store = Store::open(&dir.path().join("share"));
        let open = store.create(&file, &LinkOptions { title: "Titlu <b>îndrăzneț</b>".into(), ..Default::default() }).unwrap();
        let locked = store.create(&file, &LinkOptions { expires_hours: 1, password: "taină".into(), ..Default::default() }).unwrap();
        let limited = store.create(&file, &LinkOptions { max_views: 1, no_download: true, ..Default::default() }).unwrap();
        let server = Server::start(store.clone(), 0, false).unwrap();
        let base = server.base_url();

        let page = ureq::get(&link_url(&base, &open.token)).call().unwrap().into_string().unwrap();
        assert!(page.contains("&lt;b&gt;îndrăzneț&lt;/b&gt;") && !page.contains("<b>"));
        let view = page.split("?v=").nth(1).unwrap()[..16].to_string();

        let resp = ureq::get(&format!("{base}/f/{}", open.token)).set("Range", "bytes=10-19").call().unwrap();
        assert_eq!(resp.status(), 206);
        assert_eq!(resp.header("Content-Range"), Some("bytes 10-19/5000"));
        let mut body = Vec::new();
        resp.into_reader().read_to_end(&mut body).unwrap();
        assert_eq!(body, &data[10..20]);

        ureq::post(&format!("{base}/b/{}?v={view}&s=40", open.token)).call().unwrap();
        ureq::post(&format!("{base}/b/{}?v={view}&s=25&w=0.1.2.99999999.x", open.token)).call().unwrap();
        // un singur privitor: curba nu se afișează
        assert!(store.retention(&open.token).is_none());
        // Un semnal pentru o sesiune pe care serverul nu a emis-o este ignorat.
        ureq::post(&format!("{base}/b/{}?v={}&s=9999", open.token, "ab".repeat(8))).call().unwrap();
        let st = store.stats(&open.token);
        assert_eq!((st.views, st.visitors, st.total_seconds), (1, 1, 40));
        let who = &store.views(&open.token)[0].ip;
        assert!(who.starts_with("v-") && !who.contains("127.0.0.1"), "adresa nu se păstrează implicit: {who}");
        assert_eq!(store.clone().with_ip_logging(true).visitor("10.0.0.7"), "10.0.0.7");
        assert_eq!(store.visitor("10.0.0.7"), store.visitor("10.0.0.7"));
        assert_ne!(store.visitor("10.0.0.7"), store.visitor("10.0.0.8"));

        let code = |r: Result<ureq::Response, ureq::Error>| match r {
            Ok(r) => r.status(),
            Err(ureq::Error::Status(c, _)) => c,
            Err(e) => panic!("{e}"),
        };
        let f = format!("{base}/f/{}", locked.token);
        assert_eq!(code(ureq::get(&f).call()), 401);
        let bad = base64::engine::general_purpose::STANDARD.encode("x:gresit");
        assert_eq!(code(ureq::get(&f).set("Authorization", &format!("Basic {bad}")).call()), 401);
        let good = base64::engine::general_purpose::STANDARD.encode("oricine:taină");
        assert_eq!(code(ureq::get(&f).set("Authorization", &format!("Basic {good}")).call()), 200);
        // Reușita a șters contorul; după alte cinci parole greșite adresa este blocată temporar.
        for i in 0..5 {
            let b = base64::engine::general_purpose::STANDARD.encode(format!("x:ghicit{i}"));
            assert_eq!(code(ureq::get(&f).set("Authorization", &format!("Basic {b}")).call()), 401);
        }
        let b = base64::engine::general_purpose::STANDARD.encode("x:inca-una");
        assert_eq!(code(ureq::get(&f).set("Authorization", &format!("Basic {b}")).call()), 429);

        // Erorile serverului respectă limba vizitatorului, inclusiv valorile q din Accept-Language.
        let err_body = |lang: &str| match ureq::get(&format!("{base}/v/{}", "0".repeat(32))).set("Accept-Language", lang).call() {
            Err(ureq::Error::Status(404, r)) => r.into_string().unwrap(),
            other => panic!("{other:?}"),
        };
        assert_eq!(err_body("de-DE,de;q=0.9"), "Seite nicht gefunden.");
        assert_eq!(err_body("fr;q=0.2, es;q=0.9"), "Página no encontrada.");
        assert_eq!(err_body("de;q=0, ru"), "Страница не найдена.");
        assert_eq!(err_body("xx"), "Pagină inexistentă.");
        assert_eq!(page_lang(&"a,".repeat(5000)), "ro");

        // Regresie (audit): un `Content-Length` uriaș, fără corp, oprea tot procesul prin alocare eșuată.
        {
            use std::io::{Read, Write};
            let addr = base.trim_start_matches("http://").to_string();
            for len in ["99999999999", "18446744073709551615", "5000000000"] {
                let mut s = std::net::TcpStream::connect(&addr).unwrap();
                s.set_read_timeout(Some(Duration::from_millis(800))).unwrap();
                write!(s, "POST /v/x HTTP/1.1\r\nHost: x\r\nContent-Length: {len}\r\n\r\n").unwrap();
                let mut sink = [0u8; 64];
                let _ = s.read(&mut sink);
                drop(s);
                std::thread::sleep(Duration::from_millis(150));
                assert_eq!(code(ureq::get(&format!("{base}/f/{}", open.token)).call()), 200, "serverul trebuie să trăiască după Content-Length={len}");
            }
        }

        // Vizionări limitate: fișierul nu se dă fără sesiune, a doua deschidere este refuzată,
        // pagina nu oferă descărcarea și respectă limba vizitatorului.
        assert_eq!(code(ureq::get(&format!("{base}/f/{}", limited.token)).call()), 403);
        let lp = ureq::get(&link_url(&base, &limited.token)).set("Accept-Language", "hu-HU,hu;q=0.9").call().unwrap().into_string().unwrap();
        assert!(lp.contains("lang=\"hu\"") && lp.contains("Sebesség") && !lp.contains("dl=1"), "{lp}");
        let lv = lp.split("?v=").nth(1).unwrap()[..16].to_string();
        assert_eq!(code(ureq::get(&format!("{base}/f/{}?v={lv}", limited.token)).call()), 200);
        assert_eq!(code(ureq::get(&format!("{base}/f/{}?v={view}", limited.token)).call()), 403, "sesiunea altui link nu este acceptată");
        assert_eq!(code(ureq::get(&link_url(&base, &limited.token)).call()), 410);

        let all = store.all_stats();
        assert_eq!(all[&open.token], store.stats(&open.token));
        assert!(store.compact_log(0).unwrap());
        assert_eq!(store.all_stats()[&open.token], all[&open.token], "compactarea păstrează statisticile");

        // Dacă fișierul se schimbă după partajare, linkul nu servește noul conținut.
        std::fs::write(&file, b"alt continut").unwrap();
        assert_eq!(code(ureq::get(&format!("{base}/f/{}", open.token)).call()), 410);
        std::fs::write(&file, &data).unwrap();

        store.revoke(&open.token[..8]).unwrap();
        assert!(store.revoke("ab").is_err());
        assert_eq!(code(ureq::get(&link_url(&base, &open.token)).call()), 410);
        assert_eq!(code(ureq::get(&format!("{base}/v/{}", "0".repeat(32))).call()), 404);
        assert_eq!(code(ureq::get(&format!("{base}/f/../../etc/passwd")).call()), 404);
        server.stop();
    }

    #[test]
    #[allow(deprecated)]
    fn https_front_serves_links_and_sees_the_real_client_address() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("clip.mp4");
        std::fs::write(&file, vec![7u8; 4096]).unwrap();
        let store = Store::open(&dir.path().join("share")).with_ip_logging(true);
        let link = store.create(&file, &LinkOptions::default()).unwrap();
        let identity = pelicula_tls::Identity::load_or_create(&dir.path().join("tls"), &[]).unwrap();
        let server = Server::start_with(store.clone(), 0, false, Some(&identity)).unwrap();
        let base = server.base_url();
        assert!(base.starts_with("https://127.0.0.1:"));
        assert_eq!(server.fingerprint.as_deref(), Some(identity.fingerprint_sha256().as_str()));

        // Client care are încredere doar în certificatul acestei instalări.
        let mut roots = rustls::RootCertStore::empty();
        roots.add(rustls::pki_types::CertificateDer::from(identity.leaf_der().to_vec())).unwrap();
        let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
        let cfg = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let agent = ureq::AgentBuilder::new().tls_config(std::sync::Arc::new(cfg)).build();
        let page = agent.get(&link_url(&base, &link.token)).call().unwrap().into_string().unwrap();
        assert!(page.contains("<video"));
        let resp = agent.get(&format!("{base}/f/{}", link.token)).set("Range", "bytes=0-9").call().unwrap();
        assert_eq!(resp.status(), 206);
        // Adresa din jurnal este cea a clientului, nu a proxy-ului (aici ambele sunt bucla locală,
        // dar trecerea prin tabela proxy-ului este cea verificată în pelicula-tls).
        assert_eq!(store.views(&link.token)[0].ip, "127.0.0.1");
        // Fără TLS pe portul HTTPS nu se obține nimic.
        assert!(ureq::get(&base.replace("https://", "http://")).call().is_err());
        server.stop();
    }

    #[test]
    fn rate_limit_key_groups_ipv6_by_prefix() {
        assert_eq!(rate_key("203.0.113.9"), "203.0.113.9");
        assert_eq!(rate_key("2001:db8:1:2:aaaa:bbbb:cccc:dddd"), rate_key("2001:db8:1:2:1::1"));
        assert_ne!(rate_key("2001:db8:1:2::1"), rate_key("2001:db8:1:3::1"));
    }
}
