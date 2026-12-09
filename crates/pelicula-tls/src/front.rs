// SPDX-License-Identifier: Apache-2.0
//! Proxy-ul frontal: acceptă TLS, decriptează și trece octeții către backend-ul HTTP local.
//!
//! Model: un fir pentru `accept`, iar pentru fiecare conexiune două fire blocante
//! (client → backend și backend → client) care împart aceeași stare rustls sub un lacăt.
//! Octeții TLS de trimis sunt scoși din rustls în memorie și scriși pe soclu în afara lacătului
//! stării, astfel încât un client care citește încet nu blochează sensul de citire.

use crate::identity::Identity;
use crate::peer_map::PeerMap;
use anyhow::{anyhow, bail, Context, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use rustls::{ServerConfig, ServerConnection};
use std::collections::HashMap;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// La cât timp verifică firele blocate în citire oprirea și inactivitatea.
const POLL: Duration = Duration::from_millis(200);
/// Cât mai așteaptă clientul după ce backend-ul a închis conexiunea.
const LINGER: Duration = Duration::from_secs(5);
/// Timp maxim pentru conectarea la backend (loopback).
const BACKEND_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Cât așteaptă `stop` terminarea conexiunilor după ce le-a închis soclurile.
const STOP_GRACE: Duration = Duration::from_secs(2);
const BUFFER: usize = 16 * 1024;

/// Limitele proxy-ului.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TlsFrontOptions {
    /// Timp maxim pentru negocierea TLS.
    pub handshake_timeout: Duration,
    /// Conexiunea se închide după atâta timp fără trafic în niciun sens.
    pub idle_timeout: Duration,
    /// Numărul maxim de conexiuni simultane; cele în plus sunt închise imediat.
    pub max_connections: usize,
}

impl Default for TlsFrontOptions {
    fn default() -> Self {
        TlsFrontOptions { handshake_timeout: Duration::from_secs(10), idle_timeout: Duration::from_secs(120), max_connections: 128 }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn is_timeout(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted)
}

/// Adresa la care se poate conecta `stop` ca să trezească firul de `accept` (0.0.0.0 → 127.0.0.1, :: → ::1).
fn wake_addr(local: SocketAddr) -> SocketAddr {
    let ip = match local.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    SocketAddr::new(ip, local.port())
}

/// IP-ul clientului, cu adresele IPv4 mapate în IPv6 (`::ffff:a.b.c.d`) aduse la forma IPv4.
fn client_ip(peer: SocketAddr) -> IpAddr {
    peer.ip().to_canonical()
}

/// Starea comună a proxy-ului.
struct Shared {
    config: Arc<ServerConfig>,
    backend: SocketAddr,
    options: TlsFrontOptions,
    peers: PeerMap,
    stop: AtomicBool,
    active: AtomicUsize,
    next_id: AtomicU64,
    /// Clone ale soclurilor clienților, ca `stop` să le poată închide imediat.
    clients: Mutex<HashMap<u64, TcpStream>>,
}

/// Eliberează locul conexiunii chiar dacă firul ei se termină prin panică.
struct Slot {
    shared: Arc<Shared>,
    id: u64,
}

impl Drop for Slot {
    fn drop(&mut self) {
        lock(&self.shared.clients).remove(&self.id);
        self.shared.active.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Proxy TLS pornit; se oprește cu [`TlsFront::stop`] sau la `drop`.
pub struct TlsFront {
    shared: Arc<Shared>,
    local_addr: SocketAddr,
    accept_thread: Option<JoinHandle<()>>,
}

impl TlsFront {
    /// Ascultă TLS pe `listen` și trimite traficul decriptat către `backend`, cu limitele implicite
    /// (negociere 10 s, inactivitate 120 s, 128 de conexiuni simultane).
    pub fn start(listen: SocketAddr, backend: SocketAddr, identity: &Identity) -> Result<TlsFront> {
        TlsFront::start_with(listen, backend, identity, TlsFrontOptions::default())
    }

    /// Ca [`TlsFront::start`], cu limite alese de apelant.
    pub fn start_with(listen: SocketAddr, backend: SocketAddr, identity: &Identity, options: TlsFrontOptions) -> Result<TlsFront> {
        if options.max_connections == 0 || options.handshake_timeout.is_zero() || options.idle_timeout.is_zero() {
            bail!("{}", tr!("limitele proxy-ului TLS trebuie să fie mai mari decât zero"));
        }
        let config = identity.server_config()?;
        let listener = TcpListener::bind(listen).with_context(|| tr!("nu pot asculta TLS pe {}", listen).to_string())?;
        let local_addr = listener.local_addr().context(tr!("nu pot afla adresa locală a proxy-ului TLS"))?;
        let shared = Arc::new(Shared {
            config,
            backend,
            options,
            peers: PeerMap::default(),
            stop: AtomicBool::new(false),
            active: AtomicUsize::new(0),
            next_id: AtomicU64::new(0),
            clients: Mutex::new(HashMap::new()),
        });
        let for_thread = shared.clone();
        let accept_thread = thread::Builder::new()
            .name("pelicula-tls-accept".into())
            .spawn(move || accept_loop(listener, for_thread))
            .context(tr!("nu pot porni firul de acceptare TLS"))?;
        Ok(TlsFront { shared, local_addr, accept_thread: Some(accept_thread) })
    }

    /// Adresa pe care ascultă efectiv proxy-ul (utilă când s-a cerut portul 0).
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Harta prin care backend-ul află IP-ul real al clientului.
    pub fn peer_map(&self) -> PeerMap {
        self.shared.peers.clone()
    }

    /// Numărul de conexiuni deschise în acest moment.
    pub fn active_connections(&self) -> usize {
        self.shared.active.load(Ordering::SeqCst)
    }

    /// Oprește ascultarea și închide conexiunile în curs.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        let Some(handle) = self.accept_thread.take() else { return };
        self.shared.stop.store(true, Ordering::SeqCst);
        // Firul de acceptare stă blocat în `accept`; o conexiune locală îl trezește.
        let _ = TcpStream::connect_timeout(&wake_addr(self.local_addr), Duration::from_millis(500));
        let _ = handle.join();
        for stream in lock(&self.shared.clients).values() {
            let _ = stream.shutdown(Shutdown::Both);
        }
        let deadline = Instant::now() + STOP_GRACE;
        while self.shared.active.load(Ordering::SeqCst) > 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for TlsFront {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn accept_loop(listener: TcpListener, shared: Arc<Shared>) {
    loop {
        let accepted = listener.accept();
        if shared.stop.load(Ordering::SeqCst) {
            break;
        }
        let (stream, peer) = match accepted {
            Ok(pair) => pair,
            Err(_) => {
                // De exemplu prea multe fișiere deschise: așteaptă puțin și reîncearcă.
                thread::sleep(Duration::from_millis(50));
                continue;
            }
        };
        if shared.active.load(Ordering::SeqCst) >= shared.options.max_connections {
            // Peste limită: conexiunea este refuzată prin închidere imediată.
            continue;
        }
        let id = shared.next_id.fetch_add(1, Ordering::SeqCst);
        shared.active.fetch_add(1, Ordering::SeqCst);
        let slot = Slot { shared: shared.clone(), id };
        if let Ok(clone) = stream.try_clone() {
            lock(&shared.clients).insert(id, clone);
        }
        // Dacă firul nu poate fi pornit, închiderea este abandonată și `slot` eliberează locul.
        let _ = thread::Builder::new().name("pelicula-tls-conn".into()).spawn(move || {
            let slot = slot;
            // Erorile unei conexiuni (negociere eșuată, HTTP în clar, client dispărut) nu afectează restul.
            let _ = handle_connection(&slot.shared, stream, peer);
        });
    }
}

/// Negocierea TLS pe firul conexiunii, cu termen-limită; nu trece niciun octet către backend.
fn handshake(shared: &Shared, client: &TcpStream) -> Result<ServerConnection> {
    let mut conn = ServerConnection::new(shared.config.clone()).context(tr!("nu pot crea starea TLS"))?;
    let deadline = Instant::now() + shared.options.handshake_timeout;
    let mut socket = client;
    while conn.is_handshaking() || conn.wants_write() {
        if shared.stop.load(Ordering::SeqCst) {
            bail!("{}", tr!("proxy-ul se oprește"));
        }
        if Instant::now() >= deadline {
            bail!("{}", tr!("negocierea TLS a depășit timpul permis"));
        }
        if conn.wants_write() {
            match conn.write_tls(&mut socket) {
                Ok(_) => {}
                Err(e) if is_timeout(&e) => {}
                Err(e) => return Err(e).context(tr!("scriere eșuată în timpul negocierii TLS")),
            }
            continue;
        }
        match conn.read_tls(&mut socket) {
            Ok(0) => bail!("{}", tr!("clientul a închis conexiunea în timpul negocierii TLS")),
            Ok(_) => {
                if let Err(e) = conn.process_new_packets() {
                    // Trimite alerta TLS (dacă există) și renunță; de exemplu cerere HTTP în clar pe portul TLS.
                    let _ = conn.write_tls(&mut socket);
                    return Err(anyhow!("{}", tr!("negociere TLS eșuată: {}", e)));
                }
            }
            Err(e) if is_timeout(&e) => {}
            Err(e) => return Err(e).context(tr!("citire eșuată în timpul negocierii TLS")),
        }
    }
    Ok(conn)
}

/// Starea unei conexiuni după negociere, împărțită între cele două fire de transfer.
struct Link<'a> {
    shared: &'a Shared,
    conn: Mutex<ServerConnection>,
    /// Soclul clientului pentru scriere; lacătul păstrează ordinea înregistrărilor TLS.
    client_out: Mutex<TcpStream>,
    client: TcpStream,
    backend: TcpStream,
    started: Instant,
    /// Momentul ultimului trafic, în milisecunde de la `started`.
    last_activity: AtomicU64,
    closed: AtomicBool,
    backend_done: AtomicBool,
}

impl Link<'_> {
    fn touch(&self) {
        self.last_activity.store(self.started.elapsed().as_millis() as u64, Ordering::Relaxed);
    }

    fn idle_for(&self) -> Duration {
        self.started.elapsed().saturating_sub(Duration::from_millis(self.last_activity.load(Ordering::Relaxed)))
    }

    /// Închide ambele socluri; celălalt fir se trezește cu eroare sau la următoarea verificare.
    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        let _ = self.client.shutdown(Shutdown::Both);
        let _ = self.backend.shutdown(Shutdown::Both);
    }

    /// Adevărat dacă transferul trebuie abandonat (oprire, închidere, inactivitate).
    fn should_end(&self) -> bool {
        self.closed.load(Ordering::SeqCst) || self.shared.stop.load(Ordering::SeqCst) || self.idle_for() >= self.shared.options.idle_timeout
    }

    /// Scoate din rustls tot ce este de trimis și scrie pe soclul clientului.
    /// Ordinea lacătelor: întâi `client_out`, apoi `conn`; scrierea pe soclu se face fără lacătul `conn`.
    fn flush_tls(&self) -> io::Result<()> {
        let mut out = lock(&self.client_out);
        let mut bytes = Vec::new();
        {
            let mut conn = lock(&self.conn);
            while conn.wants_write() {
                conn.write_tls(&mut bytes)?;
            }
        }
        if !bytes.is_empty() {
            out.write_all(&bytes)?;
            self.touch();
        }
        Ok(())
    }

    /// Criptează și trimite clientului un bloc de date venit de la backend.
    fn send_to_client(&self, plain: &[u8]) -> io::Result<()> {
        let mut out = lock(&self.client_out);
        let mut bytes = Vec::with_capacity(plain.len() + 512);
        {
            let mut conn = lock(&self.conn);
            let mut rest = plain;
            while !rest.is_empty() {
                let written = conn.writer().write(rest)?;
                rest = &rest[written..];
                while conn.wants_write() {
                    conn.write_tls(&mut bytes)?;
                }
                if written == 0 && bytes.is_empty() {
                    return Err(io::Error::new(ErrorKind::WriteZero, "rustls nu mai acceptă date"));
                }
            }
        }
        out.write_all(&bytes)?;
        self.touch();
        Ok(())
    }

    /// Introduce în rustls octeți TLS primiți și adună textul clar.
    /// Întoarce (clientul a încheiat fluxul, rustls are ceva de trimis).
    fn decrypt(&self, mut tls: &[u8], plain: &mut Vec<u8>) -> io::Result<(bool, bool)> {
        let mut conn = lock(&self.conn);
        let mut eof = false;
        loop {
            if !tls.is_empty() {
                if conn.read_tls(&mut tls)? == 0 {
                    return Err(io::Error::new(ErrorKind::InvalidData, "rustls nu mai acceptă date"));
                }
                if let Err(e) = conn.process_new_packets() {
                    return Err(io::Error::new(ErrorKind::InvalidData, e));
                }
            }
            let mut chunk = [0u8; BUFFER];
            loop {
                match conn.reader().read(&mut chunk) {
                    Ok(0) => {
                        eof = true;
                        break;
                    }
                    Ok(n) => plain.extend_from_slice(&chunk[..n]),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) => return Err(e),
                }
            }
            if eof || tls.is_empty() {
                return Ok((eof, conn.wants_write()));
            }
        }
    }

    /// Sensul client → backend. Rulează pe firul conexiunii.
    fn client_to_backend(&self) -> io::Result<()> {
        let mut tls = vec![0u8; BUFFER];
        let mut plain = Vec::with_capacity(BUFFER);
        let mut pending: usize = 0;
        let mut backend_done_since: Option<Instant> = None;
        loop {
            // La prima trecere `pending` este 0: se scot doar datele sosite odată cu negocierea.
            plain.clear();
            let decrypted = self.decrypt(&tls[..pending], &mut plain);
            let (eof, wants_write) = match decrypted {
                Ok(state) => state,
                Err(e) => {
                    // Trimite alerta TLS pregătită de rustls, dacă există.
                    let _ = self.flush_tls();
                    return Err(e);
                }
            };
            if !plain.is_empty() {
                (&self.backend).write_all(&plain)?;
                self.touch();
            }
            if wants_write {
                self.flush_tls()?;
            }
            if eof {
                // Clientul a terminat de trimis; backend-ul mai poate răspunde.
                let _ = self.backend.shutdown(Shutdown::Write);
                return Ok(());
            }
            pending = loop {
                match (&self.client).read(&mut tls) {
                    Ok(0) => {
                        let _ = self.backend.shutdown(Shutdown::Write);
                        return Ok(());
                    }
                    Ok(n) => break n,
                    Err(e) if is_timeout(&e) => {
                        if self.should_end() {
                            return Err(io::Error::new(ErrorKind::TimedOut, "conexiune oprită sau inactivă"));
                        }
                        if self.backend_done.load(Ordering::SeqCst) && backend_done_since.get_or_insert_with(Instant::now).elapsed() >= LINGER {
                            return Ok(());
                        }
                    }
                    Err(e) => return Err(e),
                }
            };
            self.touch();
        }
    }

    /// Sensul backend → client. Rulează pe un fir separat.
    fn backend_to_client(&self) -> io::Result<()> {
        let mut buffer = vec![0u8; BUFFER];
        loop {
            match (&self.backend).read(&mut buffer) {
                Ok(0) => {
                    // Backend-ul a terminat: anunță clientul (close_notify) și închide sensul de scriere.
                    self.backend_done.store(true, Ordering::SeqCst);
                    lock(&self.conn).send_close_notify();
                    self.flush_tls()?;
                    let _ = self.client.shutdown(Shutdown::Write);
                    return Ok(());
                }
                Ok(n) => {
                    self.touch();
                    self.send_to_client(&buffer[..n])?;
                }
                Err(e) if is_timeout(&e) => {
                    if self.should_end() {
                        return Err(io::Error::new(ErrorKind::TimedOut, "conexiune oprită sau inactivă"));
                    }
                }
                Err(e) => return Err(e),
            }
        }
    }
}

fn handle_connection(shared: &Shared, client: TcpStream, peer: SocketAddr) -> Result<()> {
    let _ = client.set_nodelay(true);
    client.set_read_timeout(Some(POLL))?;
    client.set_write_timeout(Some(POLL))?;
    let conn = handshake(shared, &client)?;

    // Maparea port → IP este înregistrată în timpul conectării, deci înainte de orice octet transmis.
    let (backend, port) =
        shared.peers.connect_and_register(shared.backend, BACKEND_CONNECT_TIMEOUT, client_ip(peer)).context(tr!("backend-ul local nu răspunde"))?;
    let result = (|| -> Result<()> {
        let _ = backend.set_nodelay(true);
        backend.set_read_timeout(Some(POLL))?;
        backend.set_write_timeout(Some(shared.options.idle_timeout))?;
        client.set_write_timeout(Some(shared.options.idle_timeout))?;
        let link = Link {
            shared,
            conn: Mutex::new(conn),
            client_out: Mutex::new(client.try_clone()?),
            client: client.try_clone()?,
            backend: backend.try_clone()?,
            started: Instant::now(),
            last_activity: AtomicU64::new(0),
            closed: AtomicBool::new(false),
            backend_done: AtomicBool::new(false),
        };
        thread::scope(|scope| {
            let reverse = thread::Builder::new().name("pelicula-tls-back".into()).spawn_scoped(scope, || {
                if link.backend_to_client().is_err() {
                    link.close();
                }
            });
            if reverse.is_err() || link.client_to_backend().is_err() {
                link.close();
            }
        });
        link.close();
        Ok(())
    })();
    // Soclul `backend` este încă deschis aici, deci portul nu a putut fi refolosit de altă conexiune.
    shared.peers.unregister(port);
    drop(backend);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresa_de_trezire() {
        assert_eq!(wake_addr("0.0.0.0:8443".parse().unwrap()), "127.0.0.1:8443".parse().unwrap());
        assert_eq!(wake_addr("[::]:8443".parse().unwrap()), "[::1]:8443".parse().unwrap());
        assert_eq!(wake_addr("192.168.1.9:8443".parse().unwrap()), "192.168.1.9:8443".parse().unwrap());
    }

    #[test]
    fn ip_client_canonic() {
        assert_eq!(client_ip("[::ffff:192.0.2.1]:5000".parse().unwrap()), "192.0.2.1".parse::<IpAddr>().unwrap());
        assert_eq!(client_ip("[2001:db8::2]:5000".parse().unwrap()), "2001:db8::2".parse::<IpAddr>().unwrap());
        assert_eq!(client_ip("10.1.2.3:5000".parse().unwrap()), "10.1.2.3".parse::<IpAddr>().unwrap());
    }

    #[test]
    fn limite_implicite_si_invalide() {
        let options = TlsFrontOptions::default();
        assert_eq!((options.handshake_timeout, options.idle_timeout, options.max_connections), (Duration::from_secs(10), Duration::from_secs(120), 128));
    }
}
