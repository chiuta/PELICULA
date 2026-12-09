// SPDX-License-Identifier: Apache-2.0
//! Corespondența „port local dinspre backend → IP-ul real al clientului”.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Proxy-ul se conectează la backend de pe un port local efemer; backend-ul vede un client de pe
/// loopback și folosește portul acestuia (`peer_addr().port()`) ca să afle IP-ul real.
///
/// Clonarea este ieftină (un `Arc`).
#[derive(Clone, Debug, Default)]
pub struct PeerMap {
    inner: Arc<Mutex<HashMap<u16, IpAddr>>>,
}

impl PeerMap {
    fn guard(&self) -> MutexGuard<'_, HashMap<u16, IpAddr>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// IP-ul real al clientului pentru conexiunea pe care backend-ul o vede venind de pe portul dat.
    /// `None` dacă portul nu aparține unei conexiuni active a proxy-ului.
    pub fn lookup(&self, backend_side_local_port: u16) -> Option<IpAddr> {
        self.guard().get(&backend_side_local_port).copied()
    }

    /// Numărul de conexiuni înregistrate în acest moment.
    pub fn len(&self) -> usize {
        self.guard().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Se conectează la backend și înregistrează portul local ținând lacătul pe toată durata:
    /// un `lookup` făcut de backend imediat după `accept` așteaptă până când intrarea există.
    pub(crate) fn connect_and_register(&self, backend: SocketAddr, timeout: Duration, client: IpAddr) -> io::Result<(TcpStream, u16)> {
        let mut map = self.guard();
        let stream = TcpStream::connect_timeout(&backend, timeout)?;
        let port = stream.local_addr()?.port();
        map.insert(port, client);
        Ok((stream, port))
    }

    /// Se apelează cât timp conexiunea către backend este încă deschisă (portul nu poate fi refolosit între timp).
    pub(crate) fn unregister(&self, port: u16) {
        self.guard().remove(&port);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, TcpListener};

    #[test]
    fn inregistrare_cautare_stergere() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let map = PeerMap::default();
        let ip = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7));
        let (stream, port) = map.connect_and_register(listener.local_addr().unwrap(), Duration::from_secs(2), ip).unwrap();
        let (_accepted, peer) = listener.accept().unwrap();
        assert_eq!(peer.port(), port);
        assert_eq!(map.clone().lookup(peer.port()), Some(ip));
        assert_eq!(map.len(), 1);
        map.unregister(port);
        drop(stream);
        assert_eq!(map.lookup(port), None);
        assert!(map.is_empty());
    }

    #[test]
    fn conectare_esuata_nu_lasa_urme() {
        // Port închis: ascultătorul este eliberat înainte de conectare.
        let addr = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let map = PeerMap::default();
        assert!(map.connect_and_register(addr, Duration::from_secs(1), IpAddr::V4(Ipv4Addr::LOCALHOST)).is_err());
        assert!(map.is_empty());
    }
}
