// SPDX-License-Identifier: Apache-2.0
//! PELICULA — proxy frontal TLS.
//!
//! Serverele HTTP ale PELICULA ascultă în clar pe 127.0.0.1. Acest modul le expune prin HTTPS:
//! acceptă conexiuni TLS (rustls + `ring`), le decriptează și trece octeții către serverul local.
//!
//! - [`Identity`] — certificatul și cheia (auto-semnate și păstrate pe disc, sau furnizate de utilizator);
//! - [`TlsFront`] — proxy-ul propriu-zis (fire de execuție blocante, fără runtime asincron);
//! - [`PeerMap`] — îi spune serverului din spate care este IP-ul real al clientului.

mod der;
mod front;
mod identity;
mod peer_map;

pub use front::{TlsFront, TlsFrontOptions};
pub use identity::Identity;
pub use peer_map::PeerMap;
