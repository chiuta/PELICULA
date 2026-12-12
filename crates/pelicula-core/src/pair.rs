// SPDX-License-Identifier: Apache-2.0
//! Împerechere cu telefonul: calculatorul arată un cod QR cu o adresă de rețea locală, iar telefonul (din browser,
//! fără aplicații) trimite înregistrări sau capturi direct în folderul PELICULA. Adresa conține un jeton aleator
//! de 128 de biți, sesiunea expiră singură și are o limită de octeți. Transportul este HTTP simplu în rețeaua
//! locală: folosiți-o doar pe o rețea de încredere (nu pe Wi-Fi public).

use crate::config::Settings;
use crate::tr;
use anyhow::{anyhow, Result};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};

const ALLOWED: &[&str] = &["mp4", "m4v", "mov", "webm", "mkv", "avi", "png", "jpg", "jpeg", "gif", "webp", "wav", "mp3", "m4a", "ogg", "opus"];

pub struct Pair {
    pub url: String,
    pub token: String,
    stop: Arc<AtomicBool>,
    received: Arc<Mutex<Vec<PathBuf>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// Nume sigur: fără căi, fără caractere speciale, cu extensie permisă; `None` dacă extensia nu e acceptată.
pub fn safe_name(raw: &str) -> Option<(String, String)> {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let (stem, ext) = base.rsplit_once('.')?;
    let ext = ext.to_ascii_lowercase();
    if !ALLOWED.contains(&ext.as_str()) {
        return None;
    }
    let stem: String = stem.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(40).collect();
    let stem = stem.trim_matches('_');
    Some((if stem.is_empty() { "fisier".into() } else { stem.to_string() }, ext))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                if let Some(v) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    out.push(v);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Comparație în timp constant: un client din rețea nu poate deduce jetonul după cât de repede primește „404”.
fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// Text ca literal JavaScript între ghilimele duble; `</` și separatorii de linie Unicode nu pot închide scriptul.
fn js_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()).replace("</", "<\\/").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")
}

/// Rezervă exclusiv fișierul `.part` al unei destinații noi (permisiuni 0600 încă de la creare); două încărcări simultane
/// cu același nume primesc destinații diferite, nu își scriu una peste alta.
fn reserve(settings: &Settings, stem: &str, ext: &str) -> Result<(PathBuf, PathBuf, std::fs::File)> {
    for k in 0..64 {
        let prefix = if k == 0 { format!("telefon_{stem}") } else { format!("telefon_{stem}_{k}") };
        let dst = settings.new_output_path(&prefix, ext)?;
        let part = dst.with_extension(format!("{ext}.part"));
        // Destinația finală poate exista deja de la o încărcare încheiată (numele .part dispare la redenumire).
        if dst.exists() {
            continue;
        }
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        match o.open(&part) {
            Ok(f) => return Ok((dst, part, f)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(anyhow!("{}", tr!("nu pot găsi un nume liber pentru fișier")))
}

fn hdr(n: &str, v: &str) -> Header {
    Header::from_bytes(n.as_bytes(), v.as_bytes()).expect("antet valid")
}

fn plain(code: u16, msg: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(msg).with_status_code(code).with_header(hdr("Content-Type", "text/plain; charset=utf-8"))
}

fn page(lang: &str, token: &str) -> String {
    let t = |k: &'static str| crate::i18n::t(lang, k);
    let (title, pick, done) = (html_escape(t("pair_title")), html_escape(t("pair_pick")), js_string(t("pair_done")));
    let tok = js_string(token);
    format!(
        "<!doctype html><html lang=\"{lang}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>PELICULA</title>\
<style>body{{font:18px system-ui;margin:0;padding:24px;background:#0b0b12;color:#eee}}h1{{font-size:22px}}label{{display:block;padding:18px;border-radius:14px;background:#e5484d;color:#fff;text-align:center;font-weight:600}}input{{display:none}}li{{margin:8px 0}}progress{{width:100%}}</style>\
<h1>{title}</h1><label>{pick}<input id=\"f\" type=\"file\" multiple accept=\"video/*,image/*,audio/*\"></label><ul id=\"l\"></ul>\
<script>const T={tok},D={done};document.getElementById('f').onchange=e=>{{for(const f of e.target.files){{const li=document.createElement('li');li.textContent=f.name+' ';const p=document.createElement('progress');p.max=1;p.value=0;li.append(p);document.getElementById('l').append(li);const x=new XMLHttpRequest();x.open('POST','/u/'+encodeURIComponent(T)+'?name='+encodeURIComponent(f.name));x.upload.onprogress=ev=>{{if(ev.lengthComputable)p.value=ev.loaded/ev.total}};x.onload=()=>{{li.textContent=f.name+' — '+(x.status==200?D:x.responseText)}};x.onerror=()=>{{li.textContent=f.name+' — ✗'}};x.send(f)}}}}</script></html>"
    )
}

impl Pair {
    /// Pornește sesiunea. `lan = false` ascultă doar pe 127.0.0.1 (pentru teste). `port = 0` = port ales de sistem.
    pub fn start(settings: &Settings, lan: bool, port: u16, minutes: u32, max_mib: u64) -> Result<Pair> {
        let bind = if lan { "0.0.0.0" } else { "127.0.0.1" };
        let server = Server::http(format!("{bind}:{port}")).map_err(|e| anyhow!("{}", tr!("nu pot deschide portul {}: {}", port, e)))?;
        let real_port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(port);
        let host = if lan { crate::share::local_ip().map(|ip| ip.to_string()).unwrap_or_else(|| "127.0.0.1".into()) } else { "127.0.0.1".into() };
        let token = crate::random_hex(16);
        let url = format!("http://{host}:{real_port}/p/{token}");
        let stop = Arc::new(AtomicBool::new(false));
        let received = Arc::new(Mutex::new(Vec::new()));
        let quota = Arc::new(AtomicU64::new(max_mib.saturating_mul(1024 * 1024)));
        let deadline = Instant::now() + Duration::from_secs(u64::from(minutes.max(1)) * 60);
        let (st, rc, tk, se) = (stop.clone(), received.clone(), token.clone(), settings.clone());
        let thread = std::thread::spawn(move || {
            let active = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            while !st.load(Ordering::SeqCst) && Instant::now() < deadline {
                let Ok(Some(req)) = server.recv_timeout(Duration::from_millis(200)) else { continue };
                if active.load(Ordering::SeqCst) >= 4 {
                    let _ = req.respond(plain(503, "busy"));
                    continue;
                }
                let (rc, tk, se, q, a, st2) = (rc.clone(), tk.clone(), se.clone(), quota.clone(), active.clone(), st.clone());
                a.fetch_add(1, Ordering::SeqCst);
                std::thread::spawn(move || {
                    handle(req, &tk, &se, &q, &rc, &st2, deadline);
                    a.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        Ok(Pair { url, token, stop, received, thread: Some(thread) })
    }

    pub fn received(&self) -> Vec<PathBuf> {
        self.received.lock().map(|r| r.clone()).unwrap_or_default()
    }

    pub fn finished(&self) -> bool {
        self.thread.as_ref().is_none_or(|t| t.is_finished())
    }

    pub fn stop(mut self) -> Vec<PathBuf> {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.received()
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Ca `io::copy`, dar se oprește (cu eroare) când sesiunea a expirat sau a fost oprită: un telefon care trimite un octet
/// pe minut nu poate ține un fir și un fișier parțial după încheierea sesiunii.
fn copy_until(r: &mut impl std::io::Read, w: &mut impl std::io::Write, stop: &AtomicBool, deadline: Instant) -> std::io::Result<u64> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        if stop.load(Ordering::SeqCst) || Instant::now() >= deadline {
            return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "sesiune încheiată"));
        }
        let n = match r.read(&mut buf) {
            Ok(0) => return Ok(total),
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        w.write_all(&buf[..n])?;
        total += n as u64;
    }
}

fn handle(mut req: Request, token: &str, settings: &Settings, quota: &AtomicU64, received: &Mutex<Vec<PathBuf>>, stop: &AtomicBool, deadline: Instant) {
    let url = req.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let mut seg = path.trim_start_matches('/').splitn(2, '/');
    let (route, tok) = (seg.next().unwrap_or(""), seg.next().unwrap_or(""));
    if !ct_eq(tok, token) {
        let _ = req.respond(plain(404, "not found"));
        return;
    }
    match (route, req.method().clone()) {
        ("p", Method::Get) => {
            let accept = req.headers().iter().find(|h| h.field.equiv("Accept-Language")).map(|h| h.value.to_string()).unwrap_or_default();
            let lang = crate::share::page_lang(&accept);
            let _ = req.respond(
                Response::from_string(page(lang, token))
                    .with_header(hdr("Content-Type", "text/html; charset=utf-8"))
                    .with_header(hdr("Cache-Control", "no-store"))
                    .with_header(hdr("X-Content-Type-Options", "nosniff"))
                    .with_header(hdr("Referrer-Policy", "no-referrer"))
                    .with_header(hdr(
                        "Content-Security-Policy",
                        "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'",
                    )),
            );
        }
        ("u", Method::Post) => {
            let name = query.split('&').find_map(|kv| kv.strip_prefix("name=")).map(percent_decode).unwrap_or_default();
            let Some((stem, ext)) = safe_name(&name) else {
                let _ = req.respond(plain(415, "extension not allowed"));
                return;
            };
            let declared = req.body_length().unwrap_or(0) as u64;
            // Scădere atomică: două încărcări simultane nu pot depăși împreună limita.
            if declared == 0 || !take_quota(quota, declared) {
                let _ = req.respond(plain(413, "too large"));
                return;
            }
            let Ok((dst, part, mut file)) = reserve(settings, &stem, &ext) else {
                quota.fetch_add(declared, Ordering::SeqCst);
                let _ = req.respond(plain(500, "cannot save"));
                return;
            };
            let ok = copy_until(&mut req.as_reader().take(declared), &mut file, stop, deadline).and_then(|n| file.sync_all().map(|()| n));
            drop(file);
            match ok {
                // `hard_link` nu suprascrie niciodată un fișier existent (spre deosebire de `rename`).
                Ok(n) if n == declared && std::fs::hard_link(&part, &dst).is_ok() => {
                    let _ = std::fs::remove_file(&part);
                    crate::config::restrict(&dst);
                    if let Ok(mut r) = received.lock() {
                        r.push(dst);
                    }
                    let _ = req.respond(plain(200, "ok"));
                }
                _ => {
                    let _ = std::fs::remove_file(&part);
                    quota.fetch_add(declared, Ordering::SeqCst);
                    let _ = req.respond(plain(400, "upload failed"));
                }
            }
        }
        _ => {
            let _ = req.respond(plain(405, "method not allowed"));
        }
    }
}

/// Scade `n` din cota rămasă, atomic; `false` dacă nu mai rămâne destul (bucla compare-exchange merge pe orice versiune de Rust).
fn take_quota(quota: &std::sync::atomic::AtomicU64, n: u64) -> bool {
    let mut cur = quota.load(Ordering::SeqCst);
    loop {
        let Some(next) = cur.checked_sub(n) else { return false };
        match quota.compare_exchange(cur, next, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return true,
            Err(seen) => cur = seen,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpStream;

    fn http(addr: &str, req: &[u8]) -> String {
        let mut s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(req).unwrap();
        let mut out = Vec::new();
        let _ = s.read_to_end(&mut out);
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn names_are_sanitized_and_extensions_whitelisted() {
        assert_eq!(safe_name("../../etc/pass wd.MP4"), Some(("pass_wd".into(), "mp4".into())));
        assert_eq!(safe_name("C:\\x\\clip final (1).mov"), Some(("clip_final__1".into(), "mov".into())));
        assert_eq!(safe_name("virus.exe"), None);
        assert_eq!(safe_name("noext"), None);
        assert_eq!(safe_name("....png").map(|n| n.1), Some("png".into()));
        assert_eq!(percent_decode("a%20b%2Fc+d"), "a b/c d");
        assert_eq!(percent_decode("ș%"), "ș%", "fără panică la UTF-8 sau % la capăt");
        assert_eq!(percent_decode("%é9"), "%é9");
    }

    #[test]
    fn page_strings_cannot_break_out_of_html_or_script() {
        assert_eq!(html_escape("<b>\"x\"&'"), "&lt;b&gt;&quot;x&quot;&amp;&#39;");
        let j = js_string("a'b\"c</script>\u{2028}");
        assert!(!j.contains("</script>") && !j.contains('\u{2028}') && j.starts_with('"') && j.ends_with('"'));
        assert!(ct_eq("abc", "abc") && !ct_eq("abc", "abd") && !ct_eq("abc", "abcd") && !ct_eq("", "a"));
    }

    #[test]
    fn concurrent_uploads_cannot_exceed_quota_nor_share_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings { output_dir: dir.path().to_path_buf(), ..Settings::default() };
        let p = Pair::start(&s, false, 0, 5, 1).unwrap();
        let addr = p.url.trim_start_matches("http://").split('/').next().unwrap().to_string();
        let tok = p.token.clone();
        let send = |name: &'static str, byte: u8, len: usize| {
            let (addr, tok) = (addr.clone(), tok.clone());
            std::thread::spawn(move || {
                let mut r = format!("POST /u/{tok}?name={name} HTTP/1.1\r\nHost: x\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n").into_bytes();
                r.extend(std::iter::repeat_n(byte, len));
                http(&addr, &r)
            })
        };
        // 4 × 700 KiB față de o limită de 1 MiB: cel mult una trece.
        let res: Vec<String> = (0..4).map(|i| send("big.mp4", i as u8, 700 * 1024)).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect();
        assert!(res.iter().filter(|r| r.starts_with("HTTP/1.1 200")).count() <= 1, "limita nu poate fi depășită: {res:?}");
        // același nume, aceeași secundă: fișiere diferite, conținut intact
        let res: Vec<String> = (0..3).map(|i| send("same.mp4", 10 + i as u8, 50)).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect();
        let got = p.stop();
        let ok = res.iter().filter(|r| r.starts_with("HTTP/1.1 200")).count();
        assert!(ok >= 1);
        let uniq: std::collections::HashSet<_> = got.iter().collect();
        assert_eq!(uniq.len(), got.len(), "două încărcări au primit aceeași destinație");
        for f in got.iter().filter(|f| f.to_string_lossy().contains("same")) {
            let b = std::fs::read(f).unwrap();
            assert_eq!(b.len(), 50);
            assert!(b.iter().all(|x| *x == b[0]), "conținut amestecat");
        }
        assert!(std::fs::read_dir(dir.path()).unwrap().flatten().all(|e| e.path().extension().is_none_or(|x| x != "part")), "fără resturi .part");
    }

    #[test]
    fn upload_flow_enforces_token_extension_and_quota() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings { output_dir: dir.path().to_path_buf(), ..Settings::default() };
        let p = Pair::start(&s, false, 0, 5, 1).unwrap();
        let addr = p.url.trim_start_matches("http://").split('/').next().unwrap().to_string();
        let tok = p.token.clone();
        let body = vec![7u8; 1000];
        let post = |t: &str, name: &str, body: &[u8]| {
            let mut r = format!("POST /u/{t}?name={name} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
            r.extend_from_slice(body);
            http(&addr, &r)
        };
        assert!(http(&addr, format!("GET /p/{tok} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes()).contains("<input id=\"f\""));
        assert!(post("0".repeat(32).as_str(), "a.mp4", &body).starts_with("HTTP/1.1 404"));
        assert!(post(&tok, "evil.exe", &body).starts_with("HTTP/1.1 415"));
        assert!(post(&tok, "ok%20clip.mp4", &body).starts_with("HTTP/1.1 200"));
        assert!(post(&tok, "big.mp4", &vec![1u8; 2 * 1024 * 1024]).starts_with("HTTP/1.1 413"), "peste limita de 1 MiB");
        let got = p.stop();
        assert_eq!(got.len(), 1);
        assert_eq!(std::fs::read(&got[0]).unwrap(), body);
        assert!(got[0].file_name().unwrap().to_string_lossy().starts_with("telefon_ok_clip"));
    }
}
