// SPDX-License-Identifier: Apache-2.0
//! Markerul de ecran: model de adnotări peste o captură înghețată, rasterizare antialiasată, zoom pe mai multe niveluri și
//! lupă. Clean-room: comportamentul vine din descrierea publică a unui marker de ecran (îngheață ecranul, desenezi, anulezi,
//! salvezi); niciun cod sau binar al altui produs nu a fost citit.

mod doc;
mod geom;
mod magnify;
mod render;

#[cfg(feature = "gui")]
pub mod app;
#[cfg(feature = "gui")]
mod output;

pub use doc::{Color, Document, Item, Kind, Style};
pub use geom::{snap45, square, Pt, Rect};
pub use magnify::{magnify, View, ZOOM_LEVELS};
pub use render::{render, render_to_png};
