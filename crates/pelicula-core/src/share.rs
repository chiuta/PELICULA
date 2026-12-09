// SPDX-License-Identifier: Apache-2.0
//! Partajare auto-găzduită: un mic server HTTP local care servește fiecare
//! fișier printr-un link cu jeton aleator, opțional cu parolă și termen de
//! expirare, și ține statistica vizionărilor (cine, când, cât timp).
//! Nimic nu este trimis către un serviciu terț.

use crate::config::{data_dir, write_atomic};
use crate::library::Kind;
use crate::random_hex;
use anyhow::{anyhow, bail, Result};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use base64::Engine;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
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
}

impl Store {
    pub fn open_default() -> Store {
        Store { dir: data_dir().join("share") }
    }

    pub fn open(dir: &Path) -> Store {
        Store { dir: dir.to_path_buf() }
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
        write_atomic(&self.links_path(), serde_json::to_string_pretty(links)?.as_bytes())
    }

    /// Creează un link. `expires_hours` = 0 înseamnă fără termen; parola goală = fără parolă.
    pub fn create(&self, path: &Path, title: &str, expires_hours: u32, password: &str) -> Result<Link> {
        if !path.is_file() {
            bail!("fișierul nu există: {}", path.display());
        }
        if crate::crypto::is_encrypted(path) {
            bail!("fișierul este criptat; decriptați-l înainte de a-l partaja");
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
        };
        let mut links = self.links();
        links.push(link.clone());
        self.save_links(&links)?;
        Ok(link)
    }

    pub fn revoke(&self, token_prefix: &str) -> Result<()> {
        let mut links = self.links();
        let mut hit = false;
        for l in links.iter_mut().filter(|l| l.token.starts_with(token_prefix)) {
            l.revoked = true;
            hit = true;
        }
        if !hit {
            bail!("nu există niciun link care începe cu „{token_prefix}”");
        }
        self.save_links(&links)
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

    pub fn stats(&self, token: &str) -> Stats {
        let views = self.views(token);
        let visitors: HashSet<&str> = views.iter().map(|v| v.ip.as_str()).collect();
        Stats { views: views.len(), visitors: visitors.len(), total_seconds: views.iter().map(|v| v.seconds as u64).sum(), last: views.first().map(|v| v.at) }
    }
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
}

impl Server {
    /// Pornește serverul. `lan` = accesibil din rețeaua locală (altfel doar de pe acest calculator).
    pub fn start(store: Store, port: u16, lan: bool) -> Result<Server> {
        let host = if lan { "0.0.0.0" } else { "127.0.0.1" };
        let server = tiny_http::Server::http((host, port)).map_err(|e| anyhow!("nu pot deschide portul {port}: {e}"))?;
        let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(port);
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let auth_ok: Arc<Mutex<HashSet<(String, String)>>> = Arc::new(Mutex::new(HashSet::new()));
        let handle = std::thread::spawn(move || {
            while !stop2.load(Ordering::Relaxed) {
                match server.recv_timeout(Duration::from_millis(200)) {
                    Ok(Some(req)) => {
                        let (store, auth_ok) = (store.clone(), auth_ok.clone());
                        std::thread::spawn(move || handle(req, &store, &auth_ok));
                    }
                    Ok(None) => {}
                    Err(_) => break,
                }
            }
        });
        Ok(Server { stop, handle: Some(handle), port, lan })
    }

    pub fn base_url(&self) -> String {
        let host = if self.lan { local_ip().map(|ip| ip.to_string()).unwrap_or_else(|| "127.0.0.1".into()) } else { "127.0.0.1".into() };
        format!("http://{host}:{}", self.port)
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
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

fn authorized(req: &Request, link: &Link, cache: &Mutex<HashSet<(String, String)>>) -> bool {
    let Some(hash) = &link.password_hash else { return true };
    let Some(value) = find_header(req, "Authorization") else { return false };
    let key = (link.token.clone(), value.clone());
    if cache.lock().map(|c| c.contains(&key)).unwrap_or(false) {
        return true;
    }
    let Some(b64) = value.strip_prefix("Basic ") else { return false };
    let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(b64.trim()) else { return false };
    let creds = String::from_utf8_lossy(&raw).into_owned();
    let password = creds.split_once(':').map(|(_, p)| p).unwrap_or("");
    let Ok(parsed) = PasswordHash::new(hash) else { return false };
    let ok = argon2::Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok();
    if ok {
        if let Ok(mut c) = cache.lock() {
            c.insert(key);
        }
    }
    ok
}

const STYLE: &str = "html,body{margin:0;background:#101418;color:#e8eaed;font-family:system-ui,sans-serif}\
main{max-width:1100px;margin:0 auto;padding:20px}h1{font-size:1.25rem;font-weight:600}\
video,img,audio{max-width:100%;max-height:80vh;display:block;margin:0 auto;background:#000;border-radius:8px}\
audio{width:100%;background:none}a{color:#8ab4f8}footer{margin-top:14px;font-size:.85rem;color:#9aa0a6}\
.embed{padding:0}.embed video,.embed img{max-height:100vh;border-radius:0}";

fn page(link: &Link, view: &str, embed: bool) -> String {
    let t = &link.token;
    let title = esc(&link.title);
    let has_vtt = link.path.with_extension("vtt").is_file();
    let media = match Kind::from_path(&link.path) {
        Kind::Image | Kind::Gif => format!("<img id=\"m\" src=\"/f/{t}\" alt=\"{title}\">"),
        Kind::Audio => format!("<audio id=\"m\" controls preload=\"metadata\" src=\"/f/{t}\"></audio>"),
        _ => format!(
            "<video id=\"m\" controls playsinline preload=\"metadata\" src=\"/f/{t}\">{}</video>",
            if has_vtt { format!("<track kind=\"subtitles\" src=\"/s/{t}\" default>") } else { String::new() }
        ),
    };
    let script = format!(
        "var m=document.getElementById('m'),s=0,last=0;\
function tick(){{var playing=m.tagName==='IMG'?!document.hidden:(!m.paused&&!m.ended);if(playing)s+=1;}}\
function send(){{if(s!==last){{last=s;var u='/b/{t}?v={view}&s='+s;\
if(navigator.sendBeacon)navigator.sendBeacon(u);else fetch(u,{{method:'POST',keepalive:true}});}}}}\
setInterval(tick,1000);setInterval(send,10000);addEventListener('pagehide',send);"
    );
    if embed {
        format!(
            "<!doctype html><html lang=\"ro\"><head><meta charset=\"utf-8\"><title>{title}</title><style>{STYLE}</style></head>\
<body class=\"embed\">{media}<script>{script}</script></body></html>"
        )
    } else {
        format!(
            "<!doctype html><html lang=\"ro\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<meta name=\"robots\" content=\"noindex\"><title>{title}</title><style>{STYLE}</style></head>\
<body><main><h1>{title}</h1>{media}<footer><a href=\"/f/{t}?dl=1\">Descarcă</a> · partajat cu PELICULA</footer></main>\
<script>{script}</script></body></html>"
        )
    }
}

fn serve_file(req: Request, path: &Path, download: bool) {
    let Ok(mut file) = File::open(path) else {
        let _ = req.respond(text(404, "Fișierul nu mai există."));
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
                    let _ = req.respond(text(500, "Eroare de citire."));
                    return;
                }
                headers.push(header("Content-Range", &format!("bytes {start}-{end}/{len}")));
                let _ = req.respond(Response::new(StatusCode(206), headers, file.take(n), Some(n as usize), None));
            }
            None => {
                let _ = req.respond(text(416, "Interval invalid.").with_header(header("Content-Range", &format!("bytes */{len}"))));
            }
        },
        None => {
            let _ = req.respond(Response::new(StatusCode(200), headers, file, Some(len as usize), None));
        }
    }
}

fn handle(req: Request, store: &Store, cache: &Mutex<HashSet<(String, String)>>) {
    let url = req.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let mut seg = path.trim_start_matches('/').splitn(2, '/');
    let (route, token) = (seg.next().unwrap_or(""), seg.next().unwrap_or(""));
    if route.is_empty() && token.is_empty() {
        let _ = req.respond(text(200, "PELICULA — server de partajare. Deschideți un link primit."));
        return;
    }
    let valid_token = token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit());
    if !valid_token || !matches!(route, "v" | "e" | "f" | "s" | "b") {
        let _ = req.respond(text(404, "Pagină inexistentă."));
        return;
    }
    let Some(link) = store.get(token) else {
        let _ = req.respond(text(404, "Link inexistent."));
        return;
    };
    if !link.is_active() {
        let _ = req.respond(text(410, "Acest link a expirat sau a fost retras."));
        return;
    }
    if !authorized(&req, &link, cache) {
        let _ = req.respond(text(401, "Este nevoie de parolă.").with_header(header("WWW-Authenticate", "Basic realm=\"PELICULA\", charset=\"UTF-8\"")));
        return;
    }
    let ip = req.remote_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let agent: String = find_header(&req, "User-Agent").unwrap_or_default().chars().take(200).collect();
    match (route, req.method()) {
        ("v" | "e", Method::Get) => {
            let view = random_hex(8);
            let _ = store.record(&ViewEvent { token: link.token.clone(), view: view.clone(), at: Local::now(), ip, agent, seconds: 0 });
            let _ = req.respond(html(page(&link, &view, route == "e")));
        }
        ("f", Method::Get | Method::Head) => serve_file(req, &link.path, query.split('&').any(|q| q == "dl=1")),
        ("s", Method::Get) => serve_file(req, &link.path.with_extension("vtt"), false),
        ("b", Method::Post) => {
            let mut view = "";
            let mut seconds = 0u32;
            for kv in query.split('&') {
                match kv.split_once('=') {
                    Some(("v", v)) => view = v,
                    Some(("s", s)) => seconds = s.parse().unwrap_or(0).min(86_400),
                    _ => {}
                }
            }
            if view.len() == 16 && view.bytes().all(|b| b.is_ascii_hexdigit()) {
                let _ = store.record(&ViewEvent { token: link.token.clone(), view: view.to_string(), at: Local::now(), ip, agent, seconds });
            }
            let _ = req.respond(Response::empty(204));
        }
        _ => {
            let _ = req.respond(text(405, "Metodă nepermisă."));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn end_to_end_share_password_expiry_and_stats() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("clip <1>.mp4");
        let data: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&file, &data).unwrap();
        let store = Store::open(&dir.path().join("share"));
        let open = store.create(&file, "Titlu <b>îndrăzneț</b>", 0, "").unwrap();
        let locked = store.create(&file, "", 1, "taină").unwrap();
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
        ureq::post(&format!("{base}/b/{}?v={view}&s=25", open.token)).call().unwrap();
        let st = store.stats(&open.token);
        assert_eq!((st.views, st.visitors, st.total_seconds), (1, 1, 40));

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

        store.revoke(&open.token[..8]).unwrap();
        assert_eq!(code(ureq::get(&link_url(&base, &open.token)).call()), 410);
        assert_eq!(code(ureq::get(&format!("{base}/v/{}", "0".repeat(32))).call()), 404);
        assert_eq!(code(ureq::get(&format!("{base}/f/../../etc/passwd")).call()), 404);
        server.stop();
    }
}
