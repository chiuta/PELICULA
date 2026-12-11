// SPDX-License-Identifier: Apache-2.0
//! Server PCM local: predă eșantioanele unui singur client (FFmpeg) printr-un soclu TCP pe 127.0.0.1.

use crate::pacing::{frames_due, plan_tick};
use crate::ring::RingBuffer;
use crate::PcmFormat;
use anyhow::{Context, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use std::io::{ErrorKind, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Pasul firului de ritm.
const TICK: Duration = Duration::from_millis(10);
/// Capacitatea tamponului dintre producător și soclu.
const RING_MS: u64 = 500;
/// Cât poate rămâne fluxul în urma ceasului înainte de a se insera liniște.
const SLACK_MS: u64 = 100;
/// Cât așteaptă `stop` golirea finală înainte de a închide forțat soclul.
const STOP_GRACE: Duration = Duration::from_secs(2);
/// Mărimea cozii de pachete cerute FFmpeg pentru această intrare.
const THREAD_QUEUE_SIZE: u32 = 1024;

/// Totaluri la oprire, toate în cadre (un cadru = câte un eșantion pe fiecare canal).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PcmStats {
    /// Cadre trimise clientului, cu tot cu liniștea inserată.
    pub samples_sent: u64,
    /// Dintre ele, cadre de liniște inserate ca fluxul să țină pasul cu ceasul.
    pub silence_inserted: u64,
    /// Cadre pierdute: depășirea tamponului sau cadre incomplete la scriere.
    pub dropped: u64,
}

struct Shared {
    ring: Mutex<RingBuffer>,
    stop: AtomicBool,
    connected: AtomicBool,
    sent: AtomicU64,
    silence: AtomicU64,
    /// Copie a soclului clientului, ca `stop` să poată debloca o scriere înțepenită.
    client: Mutex<Option<TcpStream>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Un fir care a intrat în panică nu trebuie să blocheze și oprirea.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Capătul de scriere al serverului; se poate clona și muta între fire.
#[derive(Clone)]
pub struct PcmWriter {
    shared: Arc<Shared>,
    format: PcmFormat,
}

impl PcmWriter {
    /// Adaugă eșantioane întrețesute în tampon. Nu blochează; la depășire se pierd cele mai vechi cadre.
    /// Ce se scrie înainte de conectarea clientului se aruncă la conectare.
    pub fn write(&self, samples: &[i16]) {
        lock(&self.shared.ring).push(samples);
    }

    /// Formatul așteptat de server.
    pub fn format(&self) -> PcmFormat {
        self.format
    }
}

/// Server PCM pentru un singur client, cu ritm de timp real.
pub struct PcmServer {
    shared: Arc<Shared>,
    format: PcmFormat,
    port: u16,
    thread: Option<JoinHandle<()>>,
}

impl PcmServer {
    /// Ascultă pe 127.0.0.1, pe un port ales de sistem, și așteaptă exact un client.
    /// Ceasul fluxului pornește în clipa conectării.
    pub fn start(format: PcmFormat) -> Result<PcmServer> {
        format.validate()?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).context(tr!("nu pot deschide soclul local pentru sunet"))?;
        let port = listener.local_addr().context(tr!("nu pot afla portul soclului pentru sunet"))?.port();
        listener.set_nonblocking(true).context(tr!("nu pot configura soclul pentru sunet"))?;
        let capacity = (u64::from(format.sample_rate) * RING_MS / 1000) as usize;
        let shared = Arc::new(Shared {
            ring: Mutex::new(RingBuffer::new(format.channels, capacity)),
            stop: AtomicBool::new(false),
            connected: AtomicBool::new(false),
            sent: AtomicU64::new(0),
            silence: AtomicU64::new(0),
            client: Mutex::new(None),
        });
        let worker = Arc::clone(&shared);
        let thread =
            thread::Builder::new().name("pelicula-pcm".into()).spawn(move || run(listener, &worker, format)).context(tr!("nu pot porni firul de sunet"))?;
        Ok(PcmServer { shared, format, port, thread: Some(thread) })
    }

    /// Portul TCP pe care ascultă serverul.
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn format(&self) -> PcmFormat {
        self.format
    }

    /// Argumentele FFmpeg care citesc acest server ca intrare (FFmpeg se conectează ca client TCP).
    pub fn ffmpeg_input_args(&self) -> Vec<String> {
        ffmpeg_input_args(self.format, self.port)
    }

    /// Capăt de scriere pentru producătorul de eșantioane.
    pub fn writer(&self) -> PcmWriter {
        PcmWriter { shared: Arc::clone(&self.shared), format: self.format }
    }

    /// S-a conectat clientul?
    pub fn is_connected(&self) -> bool {
        self.shared.connected.load(Ordering::SeqCst)
    }

    /// Așteaptă conectarea clientului cel mult `timeout`; întoarce `true` dacă s-a conectat.
    pub fn wait_connected(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while !self.is_connected() {
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(5));
        }
        true
    }

    /// Oprește serverul: completează fluxul până la clipa opririi și închide soclul,
    /// astfel încât FFmpeg vede sfârșitul intrării.
    pub fn stop(mut self) -> PcmStats {
        self.shutdown();
        self.stats()
    }

    fn stats(&self) -> PcmStats {
        PcmStats {
            samples_sent: self.shared.sent.load(Ordering::SeqCst),
            silence_inserted: self.shared.silence.load(Ordering::SeqCst),
            dropped: lock(&self.shared.ring).dropped_frames(),
        }
    }

    fn shutdown(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        let Some(thread) = self.thread.take() else { return };
        let deadline = Instant::now() + STOP_GRACE;
        while !thread.is_finished() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }
        if !thread.is_finished() {
            // Clientul nu mai citește: închiderea soclului deblochează scrierea.
            if let Some(stream) = lock(&self.shared.client).as_ref() {
                let _ = stream.shutdown(Shutdown::Both);
            }
        }
        let _ = thread.join();
    }
}

impl Drop for PcmServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Argumentele de intrare FFmpeg pentru un flux s16le citit de la `tcp://127.0.0.1:port`.
pub(crate) fn ffmpeg_input_args(format: PcmFormat, port: u16) -> Vec<String> {
    vec![
        "-thread_queue_size".into(),
        THREAD_QUEUE_SIZE.to_string(),
        "-f".into(),
        "s16le".into(),
        "-ar".into(),
        format.sample_rate.to_string(),
        "-ac".into(),
        format.channels.to_string(),
        "-i".into(),
        format!("tcp://127.0.0.1:{port}"),
    ]
}

/// Acceptă doar adrese de buclă locală.
pub(crate) fn peer_allowed(peer: &SocketAddr) -> bool {
    peer.ip().is_loopback()
}

/// Eșantioane → octeți little-endian.
pub(crate) fn samples_to_le_bytes(samples: &[i16], out: &mut Vec<u8>) {
    out.reserve(samples.len() * 2);
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
}

fn accept_one(listener: &TcpListener, shared: &Shared) -> Option<TcpStream> {
    loop {
        if shared.stop.load(Ordering::SeqCst) {
            return None;
        }
        match listener.accept() {
            Ok((stream, peer)) if peer_allowed(&peer) => return Some(stream),
            Ok((stream, _)) => drop(stream), // nu vine de pe această mașină
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted | ErrorKind::ConnectionAborted) => {
                thread::sleep(Duration::from_millis(5))
            }
            Err(_) => return None,
        }
    }
}

/// Scrie tot, dar renunță când s-a cerut oprirea și clientul tot nu citește (după `STOP_GRACE`) sau când scrierea eșuează.
fn write_until_stopped(stream: &mut TcpStream, mut data: &[u8], shared: &Shared) -> bool {
    let mut stop_seen: Option<Instant> = None;
    while !data.is_empty() {
        match stream.write(data) {
            Ok(0) => return false,
            Ok(n) => data = &data[n..],
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {
                if shared.stop.load(Ordering::SeqCst) {
                    let since = *stop_seen.get_or_insert_with(Instant::now);
                    if since.elapsed() >= STOP_GRACE {
                        return false;
                    }
                }
            }
            Err(_) => return false,
        }
    }
    true
}

fn run(listener: TcpListener, shared: &Shared, format: PcmFormat) {
    let Some(mut stream) = accept_one(&listener, shared) else { return };
    drop(listener); // un singur client: ceilalți sunt refuzați de sistem
    if stream.set_nonblocking(false).is_err() {
        return;
    }
    let _ = stream.set_nodelay(true);
    // Scriere cu timeout: un client care nu mai citește nu poate bloca oprirea (pe Windows, `shutdown` dintr-un alt fir nu deblochează întotdeauna `send`).
    let _ = stream.set_write_timeout(Some(Duration::from_millis(100)));
    if let Ok(copy) = stream.try_clone() {
        *lock(&shared.client) = Some(copy);
    }
    // Ce s-a adunat înainte de conectare este vechi: fluxul începe „acum”.
    lock(&shared.ring).clear();
    let started = Instant::now();
    shared.connected.store(true, Ordering::SeqCst);

    let channels = usize::from(format.channels);
    let slack = u64::from(format.sample_rate) * SLACK_MS / 1000;
    let mut sent = 0u64;
    let mut in_silence = false;
    let mut samples: Vec<i16> = Vec::new();
    let mut bytes: Vec<u8> = Vec::new();
    loop {
        let stopping = shared.stop.load(Ordering::SeqCst);
        let due = frames_due(started.elapsed(), format.sample_rate);
        samples.clear();
        let plan = {
            let mut ring = lock(&shared.ring);
            // În liniște (sau la golirea finală) golul se umple imediat, ca sunetul care revine să cadă la locul lui.
            let plan = plan_tick(due, sent, ring.len_frames() as u64, if stopping || in_silence { 0 } else { slack });
            samples.resize(plan.silence as usize * channels, 0);
            ring.pop_into(plan.from_ring as usize, &mut samples);
            plan
        };
        if plan.from_ring > 0 {
            in_silence = false;
        } else if plan.silence > 0 {
            in_silence = true;
        }
        if !samples.is_empty() {
            bytes.clear();
            samples_to_le_bytes(&samples, &mut bytes);
            if !write_until_stopped(&mut stream, &bytes, shared) {
                break; // clientul a plecat
            }
            sent += plan.silence + plan.from_ring;
            shared.sent.store(sent, Ordering::SeqCst);
            shared.silence.fetch_add(plan.silence, Ordering::SeqCst);
        }
        if stopping {
            break;
        }
        thread::sleep(TICK);
    }
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Both);
    *lock(&shared.client) = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    const FMT: PcmFormat = PcmFormat { sample_rate: 48_000, channels: 2 };

    #[test]
    fn argumentele_ffmpeg() {
        let args = ffmpeg_input_args(FMT, 40_123);
        assert_eq!(args, ["-thread_queue_size", "1024", "-f", "s16le", "-ar", "48000", "-ac", "2", "-i", "tcp://127.0.0.1:40123"]);
    }

    #[test]
    fn doar_bucla_locala() {
        assert!(peer_allowed(&"127.0.0.1:5000".parse().unwrap()));
        assert!(peer_allowed(&"[::1]:5000".parse().unwrap()));
        assert!(!peer_allowed(&"192.168.1.20:5000".parse().unwrap()));
        assert!(!peer_allowed(&"8.8.8.8:5000".parse().unwrap()));
    }

    #[test]
    fn octeti_little_endian() {
        let mut out = Vec::new();
        samples_to_le_bytes(&[1, -2, 0x1234], &mut out);
        assert_eq!(out, [0x01, 0x00, 0xFE, 0xFF, 0x34, 0x12]);
    }

    #[test]
    fn format_gresit_este_refuzat() {
        assert!(PcmServer::start(PcmFormat { sample_rate: 0, channels: 2 }).is_err());
    }

    #[test]
    fn oprire_fara_client() {
        let server = PcmServer::start(FMT).unwrap();
        assert!(!server.wait_connected(Duration::from_millis(30)));
        server.writer().write(&[1, 2, 3, 4]);
        assert_eq!(server.stop(), PcmStats::default());
    }

    fn read_all(port: u16) -> JoinHandle<Vec<u8>> {
        let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        thread::spawn(move || {
            let mut buf = Vec::new();
            client.read_to_end(&mut buf).unwrap();
            buf
        })
    }

    #[test]
    fn fara_producator_trimite_liniste_in_ritmul_ceasului() {
        let server = PcmServer::start(FMT).unwrap();
        let reader = read_all(server.port());
        assert!(server.wait_connected(Duration::from_secs(2)));
        thread::sleep(Duration::from_millis(400));
        let stats = server.stop();
        let data = reader.join().unwrap();
        assert_eq!(data.len() as u64, stats.samples_sent * 4);
        assert!(data.iter().all(|b| *b == 0));
        assert_eq!(stats.silence_inserted, stats.samples_sent);
        assert_eq!(stats.dropped, 0);
        // 0,4 s la 48 kHz = 19 200 de cadre; toleranță pentru planificatorul sistemului.
        assert!((19_200..=28_800).contains(&stats.samples_sent), "cadre trimise: {}", stats.samples_sent);
    }

    #[test]
    fn datele_ajung_intregi_si_in_ordine() {
        let server = PcmServer::start(FMT).unwrap();
        let reader = read_all(server.port());
        assert!(server.wait_connected(Duration::from_secs(2)));
        let writer = server.writer();
        // Producător în timp real: 10 ms de cadre la fiecare 10 ms, valori crescătoare nenule.
        let start = Instant::now();
        let mut next = 1i16;
        let mut written = 0u64;
        while start.elapsed() < Duration::from_millis(300) {
            let due = frames_due(start.elapsed(), FMT.sample_rate);
            let mut chunk = Vec::new();
            while written < due {
                chunk.extend([next, next]);
                next = if next == i16::MAX { 1 } else { next + 1 };
                written += 1;
            }
            writer.write(&chunk);
            thread::sleep(Duration::from_millis(10));
        }
        let stats = server.stop();
        let data = reader.join().unwrap();
        assert_eq!(data.len() as u64, stats.samples_sent * 4);
        assert_eq!(stats.dropped, 0);
        let got: Vec<i16> = data.chunks_exact(4).map(|c| i16::from_le_bytes([c[0], c[1]])).filter(|s| *s != 0).collect();
        assert!(got.len() as u64 >= written - 4_800, "prea puține date: {} din {written}", got.len());
        assert!(got.iter().zip(got.iter().skip(1)).all(|(a, b)| *b == a + 1), "datele nu sunt în ordine");
        assert_eq!(got.first(), Some(&1));
    }

    #[test]
    fn al_doilea_client_este_refuzat() {
        let server = PcmServer::start(FMT).unwrap();
        let reader = read_all(server.port());
        assert!(server.wait_connected(Duration::from_secs(2)));
        thread::sleep(Duration::from_millis(30));
        assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, server.port())).is_err());
        server.stop();
        reader.join().unwrap();
    }

    #[test]
    fn clientul_care_pleaca_nu_blocheaza_oprirea() {
        let server = PcmServer::start(FMT).unwrap();
        let client = TcpStream::connect((Ipv4Addr::LOCALHOST, server.port())).unwrap();
        assert!(server.wait_connected(Duration::from_secs(2)));
        drop(client);
        thread::sleep(Duration::from_millis(300));
        let started = Instant::now();
        server.stop();
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn clientul_care_nu_citeste_nu_blocheaza_oprirea() {
        let server = PcmServer::start(PcmFormat { sample_rate: 192_000, channels: 8 }).unwrap();
        let _client = TcpStream::connect((Ipv4Addr::LOCALHOST, server.port())).unwrap();
        assert!(server.wait_connected(Duration::from_secs(2)));
        let started = Instant::now();
        // 3 MB/s de liniște umplu repede tampoanele soclului.
        thread::sleep(Duration::from_secs(3));
        server.stop();
        assert!(started.elapsed() < Duration::from_secs(7));
    }
}
