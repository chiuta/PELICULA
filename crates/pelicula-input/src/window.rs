// SPDX-License-Identifier: Apache-2.0
//! Fereastra activă și „paza” ferestrelor interzise: când fereastra din față se potrivește cu o regulă
//! (managerul de parole, banca, poșta), înregistrarea trebuie pusă în pauză ca cadrele să nu ajungă niciodată pe disc.
//!
//! Limite asumate: fereastra activă se verifică la fiecare câteva sute de milisecunde, deci primele fracțiuni de
//! secundă după apariția unei ferestre interzise pot fi înregistrate; o fereastră interzisă care nu este cea activă
//! (de exemplu o notificare peste altă fereastră) nu este văzută. Sub Wayland pur nu există o interfață
//! pentru fereastra activă, așa că paza nu are efect acolo.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowInfo {
    pub title: String,
    /// Clasa ferestrei (X11) sau numele aplicației (macOS); gol când nu se știe.
    pub class: String,
}

/// O regulă se potrivește dacă apare, fără a ține seama de majuscule, în titlu sau în clasă. Regulile goale se ignoră.
pub fn matches(rules: &[String], w: &WindowInfo) -> bool {
    let (t, c) = (w.title.to_lowercase(), w.class.to_lowercase());
    rules.iter().map(|r| r.trim().to_lowercase()).filter(|r| !r.is_empty()).any(|r| t.contains(&r) || c.contains(&r))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pause,
    Resume,
}

/// Starea pazei: reia doar ce a pus ea în pauză, niciodată o pauză făcută de utilizator.
#[derive(Debug, Default)]
pub struct Guard {
    paused_by_guard: bool,
}

impl Guard {
    /// `blocked`: fereastra activă este interzisă; `paused`: înregistrarea este în pauză acum.
    pub fn decide(&mut self, blocked: bool, paused: bool) -> Option<Action> {
        if blocked && !paused {
            self.paused_by_guard = true;
            return Some(Action::Pause);
        }
        if !blocked && paused && self.paused_by_guard {
            self.paused_by_guard = false;
            return Some(Action::Resume);
        }
        if !paused {
            // utilizatorul (sau altceva) a reluat: nu mai deținem pauza
            self.paused_by_guard = false;
        }
        None
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    use super::WindowInfo;
    use anyhow::{Context, Result};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, Window};
    use x11rb::rust_connection::RustConnection;

    pub struct WindowWatcher {
        conn: RustConnection,
        root: Window,
        active: Atom,
        net_name: Atom,
        utf8: Atom,
    }

    impl WindowWatcher {
        pub fn connect(display: &str) -> Result<WindowWatcher> {
            let d = (!display.is_empty()).then_some(display);
            let (conn, screen) = RustConnection::connect(d).context("conectare la afișajul X11")?;
            let root = conn.setup().roots[screen].root;
            let atom = |n: &str| -> Result<Atom> { Ok(conn.intern_atom(false, n.as_bytes())?.reply()?.atom) };
            let (active, net_name, utf8) = (atom("_NET_ACTIVE_WINDOW")?, atom("_NET_WM_NAME")?, atom("UTF8_STRING")?);
            Ok(WindowWatcher { conn, root, active, net_name, utf8 })
        }

        fn prop(&self, w: Window, prop: Atom, ty: impl Into<Atom>) -> Option<Vec<u8>> {
            let r = self.conn.get_property(false, w, prop, ty, 0, 1024).ok()?.reply().ok()?;
            (!r.value.is_empty()).then_some(r.value)
        }

        /// Fereastra activă: `_NET_ACTIVE_WINDOW` (cu manager de ferestre), altfel fereastra cu focus.
        pub fn active(&self) -> Option<WindowInfo> {
            let mut win = self
                .prop(self.root, self.active, AtomEnum::WINDOW)
                .and_then(|v| v.get(..4).map(|b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]])))
                .filter(|w| *w != 0);
            if win.is_none() {
                let f = self.conn.get_input_focus().ok()?.reply().ok()?.focus;
                win = (f > 1).then_some(f); // 0 = None, 1 = PointerRoot
            }
            let win = win?;
            let title = self
                .prop(win, self.net_name, self.utf8)
                .or_else(|| self.prop(win, AtomEnum::WM_NAME.into(), AtomEnum::STRING))
                .map(|v| String::from_utf8_lossy(&v).into_owned())
                .unwrap_or_default();
            let class = self
                .prop(win, AtomEnum::WM_CLASS.into(), AtomEnum::STRING)
                .map(|v| v.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).collect::<Vec<_>>().join(" "))
                .unwrap_or_default();
            Some(WindowInfo { title, class })
        }
    }
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
mod imp {
    use super::WindowInfo;
    use anyhow::Result;
    use std::process::{Command, Stdio};

    /// Windows și macOS: fereastra din față se află printr-o comandă a sistemului (mai lentă, deci se interoghează rar).
    pub struct WindowWatcher;

    impl WindowWatcher {
        pub fn connect(_display: &str) -> Result<WindowWatcher> {
            Ok(WindowWatcher)
        }

        pub fn active(&self) -> Option<WindowInfo> {
            let out = if cfg!(windows) {
                const PS: &str = "Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class W{[DllImport(\"user32.dll\")]public static extern IntPtr GetForegroundWindow();[DllImport(\"user32.dll\",CharSet=CharSet.Unicode)]public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);}';$s=New-Object System.Text.StringBuilder 512;[void][W]::GetWindowText([W]::GetForegroundWindow(),$s,512);$s.ToString()";
                Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", PS]).stdin(Stdio::null()).output().ok()?
            } else {
                Command::new("osascript")
                    .args(["-e", "tell application \"System Events\" to get name of first application process whose frontmost is true"])
                    .stdin(Stdio::null())
                    .output()
                    .ok()?
            };
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            (out.status.success() && !text.is_empty()).then(|| {
                if cfg!(windows) {
                    WindowInfo { title: text, class: String::new() }
                } else {
                    WindowInfo { title: String::new(), class: text }
                }
            })
        }
    }
}

pub use imp::WindowWatcher;

#[cfg(test)]
mod tests {
    use super::*;

    fn w(title: &str, class: &str) -> WindowInfo {
        WindowInfo { title: title.into(), class: class.into() }
    }

    #[test]
    fn rules_match_title_or_class_ignoring_case_and_empty_rules() {
        let rules = vec!["KeePass".to_string(), "  ".to_string(), "banca".to_string()];
        assert!(matches(&rules, &w("Baza.kdbx - keepass", "")));
        assert!(matches(&rules, &w("", "org.keepassxc.KeePassXC")));
        assert!(matches(&rules, &w("Internet BANCA Transilvania", "firefox")));
        assert!(!matches(&rules, &w("Terminal", "xterm")));
        assert!(!matches(&["  ".to_string()], &w("orice", "orice")), "o regulă goală nu blochează tot");
        assert!(!matches(&[], &w("orice", "")));
    }

    #[test]
    fn guard_pauses_and_resumes_only_its_own_pause() {
        let mut g = Guard::default();
        assert_eq!(g.decide(false, false), None);
        assert_eq!(g.decide(true, false), Some(Action::Pause));
        assert_eq!(g.decide(true, true), None, "rămâne în pauză cât timp fereastra e interzisă");
        assert_eq!(g.decide(false, true), Some(Action::Resume));
        assert_eq!(g.decide(false, false), None);
        // pauza utilizatorului nu se reia singură
        let mut g = Guard::default();
        assert_eq!(g.decide(false, true), None);
        assert_eq!(g.decide(false, true), None);
        // utilizatorul reia manual cât fereastra e încă interzisă: paza o pune iar în pauză
        let mut g = Guard::default();
        assert_eq!(g.decide(true, false), Some(Action::Pause));
        assert_eq!(g.decide(true, false), Some(Action::Pause));
    }
}
