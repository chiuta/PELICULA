// SPDX-License-Identifier: Apache-2.0
//! Teste de integrare: client rustls real → proxy TLS → backend TCP în clar, totul pe loopback.

use pelicula_tls::{Identity, PeerMap, TlsFront, TlsFrontOptions};
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

type Tls = StreamOwned<ClientConnection, TcpStream>;

fn identity(dir: &tempfile::TempDir) -> Identity {
    Identity::load_or_create(dir.path(), &[]).unwrap()
}

/// Backend TCP în clar: fiecare conexiune este tratată pe un fir propriu de `handler`.
fn backend<F>(handler: F) -> SocketAddr
where
    F: Fn(TcpStream, SocketAddr) + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handler = Arc::new(handler);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let peer = stream.peer_addr().unwrap();
            let handler = handler.clone();
            thread::spawn(move || handler(stream, peer));
        }
    });
    addr
}

/// Backend care citește o lungime (8 octeți, big-endian), apoi atâția octeți, și răspunde cu fiecare octet XOR 0x5A.
fn xor_backend() -> SocketAddr {
    backend(|mut stream, _| {
        let mut header = [0u8; 8];
        if stream.read_exact(&mut header).is_err() {
            return;
        }
        let mut data = vec![0u8; u64::from_be_bytes(header) as usize];
        stream.read_exact(&mut data).unwrap();
        data.iter_mut().for_each(|b| *b ^= 0x5A);
        stream.write_all(&data).unwrap();
    })
}

fn client_config(trusted: Option<&Identity>) -> Arc<ClientConfig> {
    let mut roots = RootCertStore::empty();
    if let Some(identity) = trusted {
        roots.add(CertificateDer::from(identity.leaf_der().to_vec())).unwrap();
    }
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Arc::new(ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().unwrap().with_root_certificates(roots).with_no_client_auth())
}

fn connect(addr: SocketAddr, config: Arc<ClientConfig>, name: &str) -> Tls {
    let socket = TcpStream::connect(addr).unwrap();
    socket.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    socket.set_write_timeout(Some(Duration::from_secs(20))).unwrap();
    StreamOwned::new(ClientConnection::new(config, ServerName::try_from(name.to_string()).unwrap()).unwrap(), socket)
}

fn xor_round_trip(tls: &mut Tls, payload: &[u8]) {
    tls.write_all(&(payload.len() as u64).to_be_bytes()).unwrap();
    tls.write_all(payload).unwrap();
    tls.flush().unwrap();
    let mut answer = vec![0u8; payload.len()];
    tls.read_exact(&mut answer).unwrap();
    assert!(answer.iter().zip(payload).all(|(a, p)| *a == *p ^ 0x5A), "răspunsul nu corespunde datelor trimise");
}

fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i.wrapping_mul(31) ^ (i >> 7)) as u8).collect()
}

fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(Instant::now() < deadline, "condiție neîndeplinită la timp: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn start(backend: SocketAddr, identity: &Identity) -> TlsFront {
    TlsFront::start("127.0.0.1:0".parse().unwrap(), backend, identity).unwrap()
}

#[test]
fn dus_intors_prin_proxy_inclusiv_cativa_megaocteti() {
    let dir = tempfile::tempdir().unwrap();
    let id = identity(&dir);
    let front = start(xor_backend(), &id);
    let config = client_config(Some(&id));

    let mut small = connect(front.local_addr(), config.clone(), "localhost");
    xor_round_trip(&mut small, b"salut, PELICULA");
    assert!(small.conn.protocol_version().is_some());

    // 3 MiB într-un sens și 3 MiB în celălalt, adresând proxy-ul prin IP (subjectAltName 127.0.0.1).
    let mut big = connect(front.local_addr(), config, "127.0.0.1");
    xor_round_trip(&mut big, &pattern(3 * 1024 * 1024 + 123));

    // Backend-ul închide după răspuns: clientul trebuie să vadă un sfârșit de flux curat (close_notify).
    let mut rest = Vec::new();
    assert_eq!(big.read_to_end(&mut rest).unwrap(), 0);
    front.stop();
}

#[test]
fn ambele_versiuni_tls_functioneaza() {
    let dir = tempfile::tempdir().unwrap();
    let id = identity(&dir);
    let front = start(xor_backend(), &id);
    for version in [&rustls::version::TLS12, &rustls::version::TLS13] {
        let mut roots = RootCertStore::empty();
        roots.add(CertificateDer::from(id.leaf_der().to_vec())).unwrap();
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config =
            ClientConfig::builder_with_provider(provider).with_protocol_versions(&[version]).unwrap().with_root_certificates(roots).with_no_client_auth();
        let mut tls = connect(front.local_addr(), Arc::new(config), "localhost");
        xor_round_trip(&mut tls, &pattern(100_000));
        assert_eq!(tls.conn.protocol_version(), Some(version.version));
    }
}

#[test]
fn peer_map_da_ip_ul_clientului_si_se_goleste() {
    let dir = tempfile::tempdir().unwrap();
    let id = identity(&dir);
    let (map_tx, map_rx) = mpsc::channel::<PeerMap>();
    let (seen_tx, seen_rx) = mpsc::channel::<(u16, IpAddr, Option<IpAddr>)>();
    let (map_rx, seen_tx) = (std::sync::Mutex::new(map_rx), std::sync::Mutex::new(seen_tx));
    let backend_addr = backend(move |mut stream, peer| {
        let map = map_rx.lock().unwrap().recv().unwrap();
        // Căutarea se face imediat după accept, înainte de a citi vreun octet.
        let found = map.lookup(peer.port());
        seen_tx.lock().unwrap().send((peer.port(), peer.ip(), found)).unwrap();
        let mut byte = [0u8; 1];
        stream.read_exact(&mut byte).unwrap();
        stream.write_all(format!("{found:?}").as_bytes()).unwrap();
        // Ține conexiunea deschisă până o închide clientul.
        let _ = stream.read(&mut byte);
    });
    let front = start(backend_addr, &id);
    let map = front.peer_map();
    map_tx.send(map.clone()).unwrap();

    let mut tls = connect(front.local_addr(), client_config(Some(&id)), "localhost");
    tls.write_all(b"?").unwrap();
    let expected = format!("{:?}", Some(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    let mut answer = vec![0u8; expected.len()];
    tls.read_exact(&mut answer).unwrap();
    assert_eq!(String::from_utf8(answer).unwrap(), expected);

    let (port, backend_peer_ip, found) = seen_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(backend_peer_ip.is_loopback());
    assert_eq!(found, Some(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    assert_eq!(map.lookup(port), Some(IpAddr::V4(Ipv4Addr::LOCALHOST)), "maparea există cât timp conexiunea este deschisă");
    assert_eq!(map.lookup(port.wrapping_add(1)), None);

    tls.conn.send_close_notify();
    let _ = tls.flush();
    drop(tls);
    wait_until("maparea dispare după închidere", || map.lookup(port).is_none());
    wait_until("nicio conexiune activă", || front.active_connections() == 0);
    assert!(map.is_empty());
}

#[test]
fn http_in_clar_pe_portul_tls_nu_strica_nimic() {
    let dir = tempfile::tempdir().unwrap();
    let id = identity(&dir);
    let front = start(xor_backend(), &id);
    for _ in 0..3 {
        let mut plain = TcpStream::connect(front.local_addr()).unwrap();
        plain.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        plain.write_all(b"GET / HTTP/1.0\r\n\r\n").unwrap();
        // Proxy-ul trebuie să închidă repede conexiunea (eventual după o alertă TLS), nu să o țină până la expirare.
        let started = Instant::now();
        let mut rest = Vec::new();
        let _ = plain.read_to_end(&mut rest);
        assert!(started.elapsed() < Duration::from_secs(3), "conexiunea în clar a rămas agățată");
        assert!(!rest.starts_with(b"HTTP/"), "backend-ul nu trebuie să primească cererea în clar");
    }
    // O conexiune care nu trimite nimic și una cu gunoi nu blochează acceptarea.
    let _silent = TcpStream::connect(front.local_addr()).unwrap();
    let mut garbage = TcpStream::connect(front.local_addr()).unwrap();
    garbage.write_all(&[0xFF; 64]).unwrap();
    let mut tls = connect(front.local_addr(), client_config(Some(&id)), "localhost");
    xor_round_trip(&mut tls, &pattern(50_000));
    assert!(front.peer_map().len() <= 1, "conexiunile eșuate nu ajung la backend");
}

#[test]
fn client_care_nu_are_incredere_in_certificat_esueaza() {
    let dir = tempfile::tempdir().unwrap();
    let id = identity(&dir);
    let other_dir = tempfile::tempdir().unwrap();
    let other = identity(&other_dir);
    let front = start(xor_backend(), &id);

    for config in [client_config(None), client_config(Some(&other))] {
        let mut tls = connect(front.local_addr(), config, "localhost");
        let error = tls.write_all(b"12345678").and_then(|_| tls.flush()).unwrap_err();
        assert!(error.to_string().to_lowercase().contains("certificate") || error.to_string().contains("UnknownIssuer"), "eroare neașteptată: {error}");
    }
    // Nume care nu este în certificat, deși certificatul este de încredere.
    let mut wrong_name = connect(front.local_addr(), client_config(Some(&id)), "alt-nume.example");
    assert!(wrong_name.write_all(b"12345678").and_then(|_| wrong_name.flush()).is_err());

    // După eșecuri, un client corect merge în continuare.
    let mut tls = connect(front.local_addr(), client_config(Some(&id)), "localhost");
    xor_round_trip(&mut tls, b"tot bine");
}

#[test]
fn certificat_refolosit_regenerat_si_protejat() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("tls").join("identitate");
    let first = Identity::load_or_create(&nested, &[]).unwrap();
    let fingerprint = first.fingerprint_sha256();

    // Format: 32 de octeți în hexazecimal cu majuscule, separați prin „:”.
    let parts: Vec<&str> = fingerprint.split(':').collect();
    assert_eq!(parts.len(), 32);
    assert!(parts.iter().all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))), "{fingerprint}");
    assert_eq!(fingerprint.len(), 95);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for file in ["key.pem", "cert.pem"] {
            assert_eq!(std::fs::metadata(nested.join(file)).unwrap().permissions().mode() & 0o777, 0o600, "{file}");
        }
    }
    let leftovers: Vec<_> =
        std::fs::read_dir(&nested).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n != "cert.pem" && n != "key.pem").collect();
    assert!(leftovers.is_empty(), "fișiere temporare rămase: {leftovers:?}");

    // A doua încărcare refolosește certificatul; la fel și numele deja acoperite.
    assert_eq!(Identity::load_or_create(&nested, &[]).unwrap().fingerprint_sha256(), fingerprint);
    assert_eq!(Identity::load_or_create(&nested, &["LOCALHOST".into(), "[::1]".into()]).unwrap().fingerprint_sha256(), fingerprint);
    assert_eq!(Identity::from_pem_files(&nested.join("cert.pem"), &nested.join("key.pem")).unwrap().fingerprint_sha256(), fingerprint);

    // Un nume nou → certificat nou, care rămâne stabil și păstrează numele vechi.
    let extra = vec!["192.168.50.7".to_string(), "pelicula.lan".to_string()];
    let second = Identity::load_or_create(&nested, &extra).unwrap();
    assert_ne!(second.fingerprint_sha256(), fingerprint);
    assert_eq!(Identity::load_or_create(&nested, &extra).unwrap().fingerprint_sha256(), second.fingerprint_sha256());
    let third = Identity::load_or_create(&nested, &["10.9.8.7".into()]).unwrap();
    assert_ne!(third.fingerprint_sha256(), second.fingerprint_sha256());
    assert_eq!(Identity::load_or_create(&nested, &extra).unwrap().fingerprint_sha256(), third.fingerprint_sha256());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(nested.join("key.pem")).unwrap().permissions().mode() & 0o777, 0o600);
    }

    // Numele suplimentar chiar este acceptat de un client TLS.
    let front = start(xor_backend(), &third);
    let mut tls = connect(front.local_addr(), client_config(Some(&third)), "pelicula.lan");
    xor_round_trip(&mut tls, b"nume suplimentar");

    // Fișier stricat sau lipsă → regenerare, fără eroare.
    std::fs::write(nested.join("cert.pem"), b"nu este un certificat").unwrap();
    let fourth = Identity::load_or_create(&nested, &[]).unwrap();
    assert_ne!(fourth.fingerprint_sha256(), third.fingerprint_sha256());
    std::fs::remove_file(nested.join("key.pem")).unwrap();
    let fifth = Identity::load_or_create(&nested, &[]).unwrap();
    assert_ne!(fifth.fingerprint_sha256(), fourth.fingerprint_sha256());
    assert!(Identity::from_pem_files(&nested.join("lipsa.pem"), &nested.join("key.pem")).is_err());
}

#[test]
fn stop_se_termina_repede_si_elibereaza_portul() {
    let dir = tempfile::tempdir().unwrap();
    let id = identity(&dir);
    let front = start(xor_backend(), &id);
    let addr = front.local_addr();
    // O conexiune TLS deschisă și inactivă, plus una rămasă în negociere.
    let mut tls = connect(addr, client_config(Some(&id)), "localhost");
    tls.write_all(&1_000u64.to_be_bytes()).unwrap();
    tls.flush().unwrap();
    let _half = TcpStream::connect(addr).unwrap();
    wait_until("conexiunile sunt active", || front.active_connections() == 2);

    let started = Instant::now();
    front.stop();
    assert!(started.elapsed() < Duration::from_secs(2), "stop a durat {:?}", started.elapsed());
    assert!(TcpStream::connect_timeout(&addr, Duration::from_secs(1)).is_err(), "portul trebuie să fie închis după stop");
    let mut byte = [0u8; 1];
    assert!(!matches!(tls.read(&mut byte), Ok(n) if n > 0));
}

#[test]
fn limita_de_conexiuni_si_inactivitatea() {
    let dir = tempfile::tempdir().unwrap();
    let id = identity(&dir);
    let options = TlsFrontOptions { handshake_timeout: Duration::from_millis(600), idle_timeout: Duration::from_millis(700), max_connections: 2 };
    let front = TlsFront::start_with("127.0.0.1:0".parse().unwrap(), xor_backend(), &id, options).unwrap();
    let config = client_config(Some(&id));

    let mut a = connect(front.local_addr(), config.clone(), "localhost");
    let mut b = connect(front.local_addr(), config.clone(), "localhost");
    for tls in [&mut a, &mut b] {
        tls.write_all(&5u64.to_be_bytes()).unwrap();
        tls.flush().unwrap();
    }
    wait_until("două conexiuni active", || front.active_connections() == 2);

    // A treia este refuzată: negocierea nu poate reuși.
    let mut c = connect(front.local_addr(), config.clone(), "localhost");
    assert!(c.write_all(b"x").and_then(|_| c.flush()).is_err());
    assert_eq!(front.active_connections(), 2);

    // Fără trafic, conexiunile sunt închise de proxy după `idle_timeout`.
    let started = Instant::now();
    wait_until("conexiunile inactive sunt închise", || front.active_connections() == 0);
    assert!(started.elapsed() < Duration::from_secs(3));
    assert!(front.peer_map().is_empty());

    // O conexiune care nu termină negocierea este închisă după `handshake_timeout`.
    let mut silent = TcpStream::connect(front.local_addr()).unwrap();
    silent.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let started = Instant::now();
    let mut rest = Vec::new();
    let _ = silent.read_to_end(&mut rest);
    assert!(started.elapsed() < Duration::from_secs(3));
    let _ = silent.shutdown(Shutdown::Both);

    // Locurile eliberate pot fi folosite din nou.
    let mut d = connect(front.local_addr(), config, "localhost");
    xor_round_trip(&mut d, b"din nou liber");

    assert!(
        TlsFront::start_with("127.0.0.1:0".parse().unwrap(), "127.0.0.1:9".parse().unwrap(), &id, TlsFrontOptions { max_connections: 0, ..options }).is_err()
    );
}

#[test]
fn backend_oprit_inchide_conexiunea_fara_sa_blocheze_proxy_ul() {
    let dir = tempfile::tempdir().unwrap();
    let id = identity(&dir);
    // Port pe care nu ascultă nimeni.
    let dead = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let front = start(dead, &id);
    let mut tls = connect(front.local_addr(), client_config(Some(&id)), "localhost");
    let _ = tls.write_all(b"x").and_then(|_| tls.flush());
    let mut rest = Vec::new();
    let started = Instant::now();
    let _ = tls.read_to_end(&mut rest);
    assert!(rest.is_empty());
    assert!(started.elapsed() < Duration::from_secs(3));
    wait_until("nicio conexiune activă", || front.active_connections() == 0);
    assert!(front.peer_map().is_empty());
}
