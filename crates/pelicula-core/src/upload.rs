// SPDX-License-Identifier: Apache-2.0
//! Încărcare pe infrastructura proprie a utilizatorului: WebDAV (de exemplu
//! Nextcloud) sau un punct HTTP personalizat (multipart/form-data).

use crate::config::{CustomUploader, WebDav};
use crate::random_hex;
use crate::tr;
use anyhow::{anyhow, bail, Result};
use base64::Engine;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

fn file_name(path: &Path) -> Result<String> {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| anyhow!("{}", tr!("cale fără nume de fișier")))
}

/// Codificare procentuală a unui segment de cale URL.
pub fn encode_segment(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn require_http(url: &str) -> Result<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        bail!("{}", tr!("adresa trebuie să înceapă cu https:// (sau http://)"));
    }
    Ok(())
}

fn is_loopback_url(url: &str) -> bool {
    let host = url.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("");
    let host = host.rsplit_once('@').map(|(_, h)| h).unwrap_or(host);
    let name = if let Some(v6) = host.strip_prefix('[') { v6.split(']').next().unwrap_or("") } else { host.split(':').next().unwrap_or("") };
    name == "localhost" || name.parse::<std::net::IpAddr>().map(|ip| ip.is_loopback()).unwrap_or(false)
}

/// Încarcă prin WebDAV (PUT) și întoarce adresa fișierului.
pub fn webdav_put(cfg: &WebDav, path: &Path) -> Result<String> {
    require_http(&cfg.url)?;
    if !cfg.user.is_empty() && cfg.url.starts_with("http://") && !is_loopback_url(&cfg.url) {
        bail!("{}", tr!("refuz să trimit parola WebDAV necriptat: folosiți o adresă https://"));
    }
    let url = format!("{}/{}", cfg.url.trim_end_matches('/'), encode_segment(&file_name(path)?));
    let file = File::open(path)?;
    let len = file.metadata()?.len();
    let mut req = ureq::put(&url).set("Content-Length", &len.to_string());
    if !cfg.user.is_empty() {
        let cred = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", cfg.user, cfg.password));
        req = req.set("Authorization", &format!("Basic {cred}"));
    }
    match req.send(file) {
        Ok(_) => Ok(url),
        Err(ureq::Error::Status(code, _)) => bail!("{}", tr!("serverul WebDAV a răspuns cu {}", code)),
        Err(e) => bail!("{}", tr!("încărcarea a eșuat: {}", e)),
    }
}

/// Încarcă prin POST multipart și întoarce adresa din răspuns.
pub fn custom_post(cfg: &CustomUploader, path: &Path) -> Result<String> {
    require_http(&cfg.url)?;
    let boundary = format!("----pelicula{}", random_hex(12));
    let field = if cfg.field.is_empty() { "file" } else { &cfg.field };
    let name = file_name(path)?.replace(['"', '\r', '\n'], "_");
    let head =
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n");
    let tail = format!("\r\n--{boundary}--\r\n");
    let file = File::open(path)?;
    let total = head.len() as u64 + file.metadata()?.len() + tail.len() as u64;
    let body = Cursor::new(head.into_bytes()).chain(file).chain(Cursor::new(tail.into_bytes()));
    let mut req = ureq::post(&cfg.url).set("Content-Type", &format!("multipart/form-data; boundary={boundary}")).set("Content-Length", &total.to_string());
    for h in &cfg.headers {
        if let Some((k, v)) = h.split_once(':') {
            req = req.set(k.trim(), v.trim());
        }
    }
    let resp = match req.send(body) {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => bail!("{}", tr!("serverul a răspuns cu {}", code)),
        Err(e) => bail!("{}", tr!("încărcarea a eșuat: {}", e)),
    };
    let text = resp.into_string()?;
    extract_url(&text, &cfg.json_key)
}

/// Scoate adresa din răspuns: cheia JSON indicată (cu „.” pentru niveluri) sau tot textul.
pub fn extract_url(body: &str, json_key: &str) -> Result<String> {
    if json_key.is_empty() {
        return Ok(body.trim().to_string());
    }
    let mut v: &serde_json::Value = &serde_json::from_str(body).map_err(|_| anyhow!("{}", tr!("răspunsul nu este JSON")))?;
    for part in json_key.split('.') {
        v = v.get(part).ok_or_else(|| anyhow!("{}", tr!("cheia „{}” lipsește din răspuns", json_key)))?;
    }
    v.as_str().map(|s| s.to_string()).ok_or_else(|| anyhow!("{}", tr!("cheia „{}” nu este text", json_key)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_helpers() {
        assert_eq!(encode_segment("ecran 2026 ă.mp4"), "ecran%202026%20%C4%83.mp4");
        assert_eq!(extract_url(" https://x/y \n", "").unwrap(), "https://x/y");
        assert_eq!(extract_url(r#"{"data":{"link":"https://x/z"}}"#, "data.link").unwrap(), "https://x/z");
        assert!(extract_url("{}", "url").is_err());
        let plain = WebDav { url: "http://nor.exemplu.ro/dav".into(), user: "u".into(), password: "p".into() };
        assert!(webdav_put(&plain, Path::new("a.mp4")).unwrap_err().to_string().contains("https"));
        assert!(is_loopback_url("http://127.0.0.1:8080/x") && !is_loopback_url("http://127.evil.example@nor.ro/"));
        assert!(is_loopback_url("http://[::1]:80/") && is_loopback_url("http://localhost/") && !is_loopback_url("http://127.evil.example/"));
        assert!(webdav_put(&WebDav { url: "ftp://x".into(), ..Default::default() }, Path::new("a")).is_err());
    }

    #[test]
    fn webdav_and_multipart_against_local_server() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let t = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..2 {
                let mut req = server.recv().unwrap();
                let mut body = Vec::new();
                req.as_reader().read_to_end(&mut body).unwrap();
                let auth = req.headers().iter().find(|h| h.field.equiv("Authorization")).map(|h| h.value.to_string());
                seen.push((req.method().to_string(), req.url().to_string(), body, auth));
                req.respond(tiny_http::Response::from_string(r#"{"url":"https://exemplu.ro/f/1"}"#)).unwrap();
            }
            seen
        });
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("un clip.mp4");
        std::fs::write(&f, b"DATE").unwrap();
        let dav = WebDav { url: format!("http://127.0.0.1:{port}/dav/"), user: "u".into(), password: "p".into() };
        assert_eq!(webdav_put(&dav, &f).unwrap(), format!("http://127.0.0.1:{port}/dav/un%20clip.mp4"));
        let up = CustomUploader { url: format!("http://127.0.0.1:{port}/up"), json_key: "url".into(), ..Default::default() };
        assert_eq!(custom_post(&up, &f).unwrap(), "https://exemplu.ro/f/1");
        let seen = t.join().unwrap();
        assert_eq!(seen[0].0, "PUT");
        assert_eq!(seen[0].2, b"DATE");
        assert_eq!(seen[0].3.as_deref(), Some("Basic dTpw"));
        let body = String::from_utf8_lossy(&seen[1].2).into_owned();
        assert!(body.contains("name=\"file\"; filename=\"un clip.mp4\"") && body.contains("\r\n\r\nDATE\r\n--"));
    }
}
