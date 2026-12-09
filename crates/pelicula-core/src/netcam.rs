// SPDX-License-Identifier: Apache-2.0
//! Cameră de rețea: imaginea în direct (ecran și/sau cameră, cu efecte) este
//! servită ca MJPEG prin HTTP (`multipart/x-mixed-replace`), pentru mai mulți
//! clienți simultan — browser, VLC sau orice program care citește MJPEG.

use crate::tr;
use anyhow::{anyhow, Result};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const MAX_CLIENTS: usize = 16;
const MAX_CONNECTIONS: usize = 64;
const MAX_FRAME: usize = 16 * 1024 * 1024;

#[derive(Default)]
struct Frames {
    latest: Mutex<(u64, Arc<Vec<u8>>)>,
    fresh: Condvar,
    stop: AtomicBool,
    clients: AtomicUsize,
    connections: AtomicUsize,
    /// Jeton aleator din adresă: fără el, nimeni din rețea nu poate vedea imaginea.
    token: String,
}

/// Desparte un flux de imagini JPEG concatenate (SOI `FFD8` … EOI `FFD9`).
/// În datele comprimate octetul `FF` este mereu urmat de `00`, deci marcajul
/// de sfârșit nu poate apărea accidental.
#[derive(Default)]
pub struct JpegSplitter {
    buf: Vec<u8>,
}

impl JpegSplitter {
    pub fn push(&mut self, data: &[u8]) -> Vec<Vec<u8>> {
        self.buf.extend_from_slice(data);
        let mut out = Vec::new();
        loop {
            let Some(start) = self.buf.windows(2).position(|w| w == [0xFF, 0xD8]) else {
                let keep = self.buf.len().min(1);
                self.buf.drain(..self.buf.len() - keep);
                break;
            };
            let Some(rel) = self.buf[start + 2..].windows(2).position(|w| w == [0xFF, 0xD9]) else {
                self.buf.drain(..start);
                if self.buf.len() > MAX_FRAME {
                    self.buf.clear();
                }
                break;
            };
            let end = start + 2 + rel + 2;
            out.push(self.buf[start..end].to_vec());
            self.buf.drain(..end);
        }
        out
    }
}

pub struct NetCam {
    frames: Arc<Frames>,
    threads: Vec<std::thread::JoinHandle<()>>,
    pub port: u16,
    pub lan: bool,
    front: Option<pelicula_tls::TlsFront>,
}

const PAGE: &str =
    "<!doctype html><html lang=\"ro\"><meta charset=\"utf-8\"><meta name=\"referrer\" content=\"no-referrer\"><title>PELICULA — cameră de rețea</title>\
<body style=\"margin:0;background:#000\"><img src=\"flux.mjpg\" style=\"width:100vw;height:100vh;object-fit:contain\" alt=\"\"></body></html>";

fn respond(sock: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let head = format!("HTTP/1.0 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len());
    let _ = sock.write_all(head.as_bytes()).and_then(|_| sock.write_all(body)).and_then(|_| sock.flush());
}

/// Servește un client. HTTP este scris direct pe soclu, ca fiecare cadru să
/// plece imediat (fără tampoane intermediare care ar întârzia imaginea).
fn serve_client(mut sock: TcpStream, frames: Arc<Frames>) {
    let _ = sock.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = sock.set_write_timeout(Some(Duration::from_secs(10)));
    let mut req = Vec::new();
    let mut buf = [0u8; 1024];
    while !req.windows(4).any(|w| w == b"\r\n\r\n") && req.len() < 8192 {
        match sock.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => req.extend_from_slice(&buf[..n]),
        }
    }
    let line = String::from_utf8_lossy(&req);
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if method != "GET" {
        return respond(&mut sock, "405 Method Not Allowed", "text/plain", b"");
    }
    // Calea trebuie să înceapă cu jetonul; orice altceva primește același 404.
    let path = target.split('?').next().unwrap_or("");
    let Some(rest) = path.strip_prefix('/').and_then(|p| p.strip_prefix(frames.token.as_str())) else {
        return respond(&mut sock, "404 Not Found", "text/plain", b"");
    };
    match rest {
        "/" => respond(&mut sock, "200 OK", "text/html; charset=utf-8", PAGE.as_bytes()),
        "/cadru.jpg" => {
            let jpeg = frames.latest.lock().map(|g| g.1.clone()).unwrap_or_default();
            if jpeg.is_empty() {
                respond(&mut sock, "503 Service Unavailable", "text/plain", b"");
            } else {
                respond(&mut sock, "200 OK", "image/jpeg", &jpeg);
            }
        }
        "/flux.mjpg" => {
            if frames.clients.fetch_add(1, Ordering::SeqCst) >= MAX_CLIENTS {
                frames.clients.fetch_sub(1, Ordering::SeqCst);
                return respond(&mut sock, "503 Service Unavailable", "text/plain", b"");
            }
            let head = "HTTP/1.0 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=cadru\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n";
            let mut alive = sock.write_all(head.as_bytes()).is_ok();
            let mut seen = 0u64;
            while alive {
                let jpeg = {
                    let Ok(mut guard) = frames.latest.lock() else { break };
                    while guard.0 == seen && !frames.stop.load(Ordering::Relaxed) {
                        match frames.fresh.wait_timeout(guard, Duration::from_millis(500)) {
                            Ok((g, _)) => guard = g,
                            Err(_) => return,
                        }
                    }
                    if guard.0 == seen {
                        break; // oprire
                    }
                    seen = guard.0;
                    guard.1.clone()
                };
                let part = format!("--cadru\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n", jpeg.len());
                alive = sock
                    .write_all(part.as_bytes())
                    .and_then(|_| sock.write_all(&jpeg))
                    .and_then(|_| sock.write_all(b"\r\n"))
                    .and_then(|_| sock.flush())
                    .is_ok();
            }
            frames.clients.fetch_sub(1, Ordering::SeqCst);
        }
        _ => respond(&mut sock, "404 Not Found", "text/plain", b""),
    }
}

impl NetCam {
    /// Pornește serverul și citește cadrele din `source` (ieșirea FFmpeg).
    pub fn start(source: impl Read + Send + 'static, port: u16, lan: bool) -> Result<NetCam> {
        Self::start_with(source, port, lan, None)
    }

    /// Ca `start`, dar prin HTTPS când se dă un certificat (proxy TLS în fața serverului local).
    pub fn start_with(mut source: impl Read + Send + 'static, port: u16, lan: bool, tls: Option<&pelicula_tls::Identity>) -> Result<NetCam> {
        let host = if lan { "0.0.0.0" } else { "127.0.0.1" };
        let inner = if tls.is_some() { ("127.0.0.1", 0) } else { (host, port) };
        let listener = TcpListener::bind(inner).map_err(|e| anyhow!("{}", tr!("nu pot deschide portul {}: {}", port, e)))?;
        listener.set_nonblocking(true)?;
        let inner_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
        let (front, port) = match tls {
            Some(identity) => {
                let listen: std::net::SocketAddr = format!("{host}:{port}").parse()?;
                let backend: std::net::SocketAddr = format!("127.0.0.1:{inner_port}").parse()?;
                let front = pelicula_tls::TlsFront::start(listen, backend, identity)
                    .map_err(|e| anyhow!("{}", tr!("nu pot deschide portul {} pentru HTTPS: {}", port, e)))?;
                let public = front.local_addr().port();
                (Some(front), public)
            }
            None => (None, inner_port),
        };
        let frames = Arc::new(Frames { token: crate::random_hex(8), ..Default::default() });

        let f1 = frames.clone();
        let reader = std::thread::spawn(move || {
            let mut split = JpegSplitter::default();
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                match source.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if let Some(last) = split.push(&buf[..n]).pop() {
                            if let Ok(mut g) = f1.latest.lock() {
                                *g = (g.0 + 1, Arc::new(last));
                            }
                            f1.fresh.notify_all();
                        }
                    }
                }
            }
            f1.stop.store(true, Ordering::Relaxed);
            f1.fresh.notify_all();
        });

        let f2 = frames.clone();
        let http = std::thread::spawn(move || {
            while !f2.stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((sock, _)) => {
                        if f2.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                            f2.connections.fetch_sub(1, Ordering::SeqCst);
                            continue; // conexiunea se închide
                        }
                        let _ = sock.set_nonblocking(false);
                        let frames = f2.clone();
                        std::thread::spawn(move || {
                            serve_client(sock, frames.clone());
                            frames.connections.fetch_sub(1, Ordering::SeqCst);
                        });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(100)),
                }
            }
        });
        Ok(NetCam { frames, threads: vec![reader, http], port, lan, front })
    }

    pub fn url(&self) -> String {
        let host = if self.lan { crate::share::local_ip().map(|ip| ip.to_string()).unwrap_or_else(|| "127.0.0.1".into()) } else { "127.0.0.1".into() };
        format!("{}://{host}:{}/{}/", if self.front.is_some() { "https" } else { "http" }, self.port, self.frames.token)
    }

    pub fn stop(mut self) {
        if let Some(front) = self.front.take() {
            front.stop();
        }
        self.frames.stop.store(true, Ordering::Relaxed);
        self.frames.fresh.notify_all();
        // Firul cititor se încheie când FFmpeg își închide ieșirea.
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_jpeg(fill: u8, len: usize) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8];
        v.extend(std::iter::repeat_n(fill, len));
        v.extend([0xFF, 0xD9]);
        v
    }

    #[test]
    fn splitter_handles_arbitrary_chunking_and_garbage() {
        let (a, b) = (fake_jpeg(1, 100), fake_jpeg(2, 50));
        let mut stream = vec![9, 9, 9];
        stream.extend(&a);
        stream.extend(&b);
        stream.extend([0xFF, 0xD8, 7, 7]); // cadru neterminat
        for chunk in [1usize, 3, 7, 64, 1000] {
            let mut s = JpegSplitter::default();
            let got: Vec<Vec<u8>> = stream.chunks(chunk).flat_map(|c| s.push(c)).collect();
            assert_eq!(got, vec![a.clone(), b.clone()], "bucăți de {chunk}");
        }
    }

    #[test]
    fn serves_snapshot_and_multipart_stream() {
        let (rx, mut tx) = std::io::pipe().unwrap();
        let cam = NetCam::start(rx, 0, false).unwrap();
        let url = cam.url();
        let frame = fake_jpeg(5, 2000);
        tx.write_all(&frame).unwrap();
        tx.flush().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let mut snap = Vec::new();
        ureq::get(&format!("{url}cadru.jpg")).call().unwrap().into_reader().read_to_end(&mut snap).unwrap();
        assert_eq!(snap, frame);
        // Fără jeton (sau cu unul greșit) nu se vede nimic.
        let bare = format!("http://127.0.0.1:{}/cadru.jpg", cam.port);
        assert!(matches!(ureq::get(&bare).call(), Err(ureq::Error::Status(404, _))));
        let wrong = format!("http://127.0.0.1:{}/{}/cadru.jpg", cam.port, "0".repeat(16));
        assert!(matches!(ureq::get(&wrong).call(), Err(ureq::Error::Status(404, _))));

        let resp = ureq::get(&format!("{url}flux.mjpg")).call().unwrap();
        assert!(resp.header("Content-Type").unwrap().contains("multipart/x-mixed-replace"));
        let mut reader = resp.into_reader();
        let mut head = vec![0u8; 60];
        reader.read_exact(&mut head).unwrap();
        assert!(String::from_utf8_lossy(&head).starts_with("--cadru\r\nContent-Type: image/jpeg"));
        drop(reader);
        drop(tx);
        cam.stop();
    }
}
