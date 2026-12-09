// SPDX-License-Identifier: Apache-2.0
//! Dialogul cu portalul `org.freedesktop.portal.ScreenCast` și pornirea procesului de înregistrare.
//!
//! ATENȚIE: acest modul se verifică doar la compilare față de API-ul `ashpd`; dialogul cu portalul nu a
//! putut fi rulat în mediul de dezvoltare (fără compozitor Wayland, PipeWire sau magistrală D-Bus de sesiune).
//! Pe alte sisteme decât Linux funcțiile există, dar întorc o eroare.

#[allow(unused_imports)]
use pelicula_msg::tr;
use std::path::PathBuf;

/// Opțiunile cererii de captură.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreencastOptions {
    /// Utilizatorul poate alege un monitor.
    pub monitor: bool,
    /// Utilizatorul poate alege o fereastră.
    pub window: bool,
    /// Cursorul este desenat de compozitor în imagine (dacă portalul știe acest mod).
    pub embed_cursor: bool,
    /// Jeton de restaurare de la o înregistrare anterioară; are întâietate față de `token_file`.
    pub restore_token: Option<String>,
    /// Fișier în care jetonul este citit și apoi rescris, ca utilizatorul să nu fie întrebat de fiecare dată.
    pub token_file: Option<PathBuf>,
}

impl Default for ScreencastOptions {
    fn default() -> Self {
        Self { monitor: true, window: true, embed_cursor: true, restore_token: None, token_file: None }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::ScreencastOptions;
    use crate::detect::{load_restore_token, save_restore_token, CaptureBackend};
    use crate::pipeline::{recorder_command, RecordSpec};
    use anyhow::{anyhow, bail, Context, Result};
    use ashpd::desktop::screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType};
    use ashpd::desktop::{PersistMode, ResponseError, Session};
    use ashpd::enumflags2::BitFlags;
    use std::future::Future;
    use std::os::fd::{AsRawFd, BorrowedFd, OwnedFd};
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::pin::pin;
    use std::process::{Child, Command, ExitStatus, Stdio};
    use std::sync::Arc;
    use std::task::{Context as TaskContext, Poll, Wake, Waker};
    use std::thread::{self, Thread};
    use std::time::{Duration, Instant};

    /// Debitul video folosit de [`spawn_recorder`], în kbit/s.
    pub const DEFAULT_BITRATE_KBPS: u32 = 8000;

    struct ThreadWaker(Thread);

    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    /// Executor blocant minimal: rulează viitorul pe firul curent și doarme între treziri.
    /// Este de ajuns fiindcă `zbus` (cu `async-io`) își ține intrările/ieșirile pe propriile fire.
    pub(super) fn block_on<F: Future>(fut: F) -> F::Output {
        let mut fut = pin!(fut);
        let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
        let mut cx = TaskContext::from_waker(&waker);
        loop {
            match fut.as_mut().poll(&mut cx) {
                Poll::Ready(v) => return v,
                Poll::Pending => thread::park(),
            }
        }
    }

    /// Un flux de captură acordat de portal.
    ///
    /// Sesiunea portalului este ținută deschisă cât trăiește această valoare; dacă este abandonată,
    /// compozitorul oprește fluxul. Păstrați-o deci până după [`stop`].
    pub struct ScreencastStream {
        /// Nodul video PipeWire.
        pub node_id: u32,
        /// Conexiunea PipeWire pe care nodul este vizibil.
        pub fd: OwnedFd,
        /// Lățimea fluxului în pixeli; 0 dacă portalul nu a spus-o.
        pub width: u32,
        /// Înălțimea fluxului în pixeli; 0 dacă portalul nu a spus-o.
        pub height: u32,
        /// Jeton nou de restaurare (cel vechi nu mai este valabil după folosire).
        pub restore_token: Option<String>,
        keepalive: Option<(Screencast, Session<Screencast>)>,
    }

    impl std::fmt::Debug for ScreencastStream {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("ScreencastStream")
                .field("node_id", &self.node_id)
                .field("fd", &self.fd)
                .field("width", &self.width)
                .field("height", &self.height)
                .field("restore_token", &self.restore_token.as_ref().map(|_| "…"))
                .finish_non_exhaustive()
        }
    }

    impl ScreencastStream {
        /// Închide sesiunea portalului (indicatorul de captură al compozitorului dispare).
        pub fn close(mut self) -> Result<()> {
            match self.keepalive.take() {
                Some((_proxy, session)) => block_on(session.close()).map_err(|e| anyhow!("{}", tr!("sesiunea portalului nu a putut fi închisă: {}", e))),
                None => Ok(()),
            }
        }
    }

    fn portal_error(step: &str, e: ashpd::Error) -> anyhow::Error {
        match e {
            ashpd::Error::Response(ResponseError::Cancelled) => anyhow!("{}", tr!("{}: cererea de captură a fost refuzată sau anulată de utilizator", step)),
            ashpd::Error::PortalNotFound(_) => {
                anyhow!(
                    "{}",
                    tr!("{}: portalul ScreenCast lipsește (instalați xdg-desktop-portal și varianta pentru mediul dvs.: -gnome, -kde sau -wlr)", step)
                )
            }
            other => anyhow!("{step}: {other}"),
        }
    }

    async fn request(opts: &ScreencastOptions) -> Result<ScreencastStream> {
        if !opts.monitor && !opts.window {
            bail!("{}", tr!("trebuie permis cel puțin un tip de sursă: monitor sau fereastră"));
        }
        let proxy = Screencast::new().await.map_err(|e| portal_error("conectarea la portal", e))?;

        let mut wanted: BitFlags<SourceType> = BitFlags::empty();
        if opts.monitor {
            wanted |= SourceType::Monitor;
        }
        if opts.window {
            wanted |= SourceType::Window;
        }
        let available = proxy.available_source_types().await.map_err(|e| portal_error("citirea tipurilor de surse", e))?;
        let sources = wanted & available;
        if sources.is_empty() {
            bail!("portalul nu oferă niciunul dintre tipurile de surse cerute (disponibile: {available:?})");
        }

        let mut select = SelectSourcesOptions::default().set_sources(sources).set_multiple(false);
        if opts.embed_cursor {
            // Proprietatea AvailableCursorModes există abia din versiunea 2 a interfeței.
            let modes = proxy.available_cursor_modes().await.unwrap_or_else(|_| BitFlags::empty());
            if modes.contains(CursorMode::Embedded) {
                select = select.set_cursor_mode(CursorMode::Embedded);
            }
        }
        // Jetoanele de restaurare există din versiunea 4 a interfeței.
        let persistent = proxy.version() >= 4;
        let old_token = opts.restore_token.clone().or_else(|| opts.token_file.as_deref().and_then(load_restore_token));
        if persistent {
            select = select.set_persist_mode(PersistMode::ExplicitlyRevoked);
            if let Some(token) = old_token.as_deref() {
                select = select.set_restore_token(token);
            }
        }

        let session = proxy.create_session(Default::default()).await.map_err(|e| portal_error("crearea sesiunii", e))?;
        proxy.select_sources(&session, select).await.and_then(|r| r.response()).map_err(|e| portal_error("alegerea sursei", e))?;
        let streams = proxy.start(&session, None, Default::default()).await.and_then(|r| r.response()).map_err(|e| portal_error("pornirea capturii", e))?;
        let first = streams.streams().first().ok_or_else(|| anyhow!("{}", tr!("portalul nu a întors niciun flux video")))?;
        let node_id = first.pipe_wire_node_id();
        let (width, height) = first.size().map(|(w, h)| (w.max(0) as u32, h.max(0) as u32)).unwrap_or((0, 0));
        let restore_token = streams.restore_token().map(str::to_string);
        let fd = proxy.open_pipe_wire_remote(&session, Default::default()).await.map_err(|e| portal_error("deschiderea conexiunii PipeWire", e))?;

        if let (Some(file), Some(token)) = (opts.token_file.as_deref(), restore_token.as_deref()) {
            save_restore_token(file, token)?;
        }
        Ok(ScreencastStream { node_id, fd, width, height, restore_token, keepalive: Some((proxy, session)) })
    }

    /// Cere portalului un flux de captură. Blochează până când utilizatorul răspunde la dialogul compozitorului.
    pub fn request_screencast(opts: &ScreencastOptions) -> Result<ScreencastStream> {
        block_on(request(opts))
    }

    /// Pornește un program care moștenește exact descriptorul `fd`, cu același număr ca în procesul părinte.
    pub(super) fn spawn_with_fd(program: &str, args: &[String], fd: BorrowedFd<'_>) -> Result<Child> {
        let raw = fd.as_raw_fd();
        let mut cmd = Command::new(program);
        cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null());
        // SAFETY: între fork și exec se apelează numai `fcntl`, care este sigur în context de semnal
        // (async-signal-safe); nu se alocă memorie și nu se ia niciun zăvor. `raw` rămâne deschis în
        // părinte pe toată durata apelului `spawn`, fiindcă îl împrumutăm prin `BorrowedFd`.
        unsafe {
            cmd.pre_exec(move || {
                let flags = libc::fcntl(raw, libc::F_GETFD);
                if flags < 0 || libc::fcntl(raw, libc::F_SETFD, flags & !libc::FD_CLOEXEC) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        cmd.spawn().with_context(|| tr!("nu s-a putut porni `{}`", program).to_string())
    }

    /// Pornește înregistrarea fluxului în fișierul `out` (Matroska, H.264), la `fps` cadre pe secundă.
    ///
    /// `stream` trebuie păstrat în viață până după [`stop`]: el ține deschisă sesiunea portalului.
    pub fn spawn_recorder(stream: &ScreencastStream, backend: CaptureBackend, out: &Path, fps: u32) -> Result<Child> {
        let spec = RecordSpec { node_id: stream.node_id, fd: Some(stream.fd.as_raw_fd()), fps, bitrate_kbps: DEFAULT_BITRATE_KBPS, output: out };
        let (program, args) = recorder_command(&spec, backend)?;
        spawn_with_fd(program, &args, std::os::fd::AsFd::as_fd(&stream.fd))
    }

    /// Oprește înregistrarea: SIGINT (cu `-e`, fișierul este încheiat corect), așteaptă cel mult `grace`, apoi omoară procesul.
    pub fn stop(child: &mut Child, grace: Duration) -> Result<ExitStatus> {
        if let Some(status) = child.try_wait().context(tr!("starea procesului de înregistrare nu a putut fi citită"))? {
            return Ok(status);
        }
        let pid = libc::pid_t::try_from(child.id()).context(tr!("identificator de proces nevalid"))?;
        // SAFETY: `kill` cu un pid pozitiv al unui copil încă neașteptat (deci nereciclat) și un semnal valid.
        unsafe { libc::kill(pid, libc::SIGINT) };
        let deadline = Instant::now() + grace;
        loop {
            if let Some(status) = child.try_wait().context(tr!("așteptarea procesului de înregistrare a eșuat"))? {
                return Ok(status);
            }
            if Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        // Nu a răspuns la SIGINT: îl oprim forțat (fișierul poate rămâne neîncheiat).
        let _ = child.kill();
        child.wait().context(tr!("așteptarea procesului de înregistrare a eșuat"))
    }
}

#[cfg(target_os = "linux")]
pub use linux::{request_screencast, spawn_recorder, stop, ScreencastStream, DEFAULT_BITRATE_KBPS};

#[cfg(not(target_os = "linux"))]
mod other {
    use super::ScreencastOptions;
    use crate::detect::CaptureBackend;
    use anyhow::{bail, Result};
    use std::path::Path;
    use std::process::{Child, ExitStatus};
    use std::time::Duration;

    const MSG: &str = "captura prin portalul ScreenCast există numai pe Linux";

    /// Pe acest sistem nu se poate obține niciun flux; tipul există doar ca semnăturile să fie aceleași.
    #[derive(Debug)]
    pub struct ScreencastStream {
        pub node_id: u32,
        pub width: u32,
        pub height: u32,
        pub restore_token: Option<String>,
    }

    pub fn request_screencast(_opts: &ScreencastOptions) -> Result<ScreencastStream> {
        bail!(MSG)
    }

    pub fn spawn_recorder(_stream: &ScreencastStream, _backend: CaptureBackend, _out: &Path, _fps: u32) -> Result<Child> {
        bail!(MSG)
    }

    pub fn stop(_child: &mut Child, _grace: Duration) -> Result<ExitStatus> {
        bail!(MSG)
    }
}

#[cfg(not(target_os = "linux"))]
pub use other::{request_screencast, spawn_recorder, stop, ScreencastStream};

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::linux::{block_on, spawn_with_fd};
    use super::*;
    use std::io::{Read, Write};
    use std::os::fd::{AsFd, AsRawFd};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    #[test]
    fn executorul_asteapta_trezirea_de_pe_alt_fir() {
        use std::sync::{Arc, Mutex};
        use std::task::{Poll, Waker};
        let stare: Arc<Mutex<(bool, Option<Waker>)>> = Arc::new(Mutex::new((false, None)));
        let s2 = stare.clone();
        let fir = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            let mut g = s2.lock().unwrap();
            g.0 = true;
            if let Some(w) = g.1.take() {
                w.wake();
            }
        });
        let v = block_on(std::future::poll_fn(|cx| {
            let mut g = stare.lock().unwrap();
            if g.0 {
                Poll::Ready(42)
            } else {
                g.1 = Some(cx.waker().clone());
                Poll::Pending
            }
        }));
        assert_eq!(v, 42);
        fir.join().unwrap();
    }

    #[test]
    fn copilul_mosteneste_exact_descriptorul_dat() {
        // Un fișier temporar ține locul conexiunii PipeWire; std îl deschide cu CLOEXEC.
        let dir = tempfile::tempdir().unwrap();
        let sursa = dir.path().join("sursa");
        std::fs::write(&sursa, "salut prin descriptor").unwrap();
        let iesire = dir.path().join("iesire");
        let f = std::fs::File::open(&sursa).unwrap();
        let altul = std::fs::File::open(&sursa).unwrap();
        let script = format!(
            "cat <&{} > '{}'; if [ -e /proc/self/fd/{} ]; then echo SCURS >> '{}'; fi",
            f.as_raw_fd(),
            iesire.display(),
            altul.as_raw_fd(),
            iesire.display()
        );
        let mut copil = spawn_with_fd("sh", &["-c".to_string(), script], f.as_fd()).unwrap();
        assert!(copil.wait().unwrap().success());
        // Descriptorul cerut a ajuns la copil; celălalt (tot CLOEXEC) nu.
        assert_eq!(std::fs::read_to_string(&iesire).unwrap(), "salut prin descriptor");
    }

    #[test]
    fn oprirea_blanda_si_cea_fortata() {
        let mut bland = Command::new("sleep").arg("30").spawn().unwrap();
        let t = Instant::now();
        let st = stop(&mut bland, Duration::from_secs(5)).unwrap();
        assert!(!st.success());
        assert!(t.elapsed() < Duration::from_secs(4));
        // A doua oprire a unui proces deja încheiat nu este o eroare.
        assert!(stop(&mut bland, Duration::from_secs(1)).is_ok());

        // Un proces care ignoră SIGINT este omorât după răgaz.
        let mut incapatanat = Command::new("sh").args(["-c", "trap '' INT; echo gata; while :; do sleep 1; done"]).stdout(Stdio::piped()).spawn().unwrap();
        let mut b = [0u8; 5];
        incapatanat.stdout.as_mut().unwrap().read_exact(&mut b).unwrap();
        let t = Instant::now();
        let st = stop(&mut incapatanat, Duration::from_millis(400)).unwrap();
        assert!(t.elapsed() >= Duration::from_millis(400));
        assert_eq!(std::os::unix::process::ExitStatusExt::signal(&st), Some(libc::SIGKILL));
        std::io::stdout().flush().unwrap();
    }

    #[test]
    fn fara_magistrala_dbus_eroarea_este_limpede() {
        // Rulează doar acolo unde nu există magistrală de sesiune; altfel ar deschide dialogul portalului.
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some() || std::env::var_os("XDG_RUNTIME_DIR").is_some() {
            return;
        }
        let e = request_screencast(&ScreencastOptions::default()).unwrap_err().to_string();
        assert!(e.contains("conectarea la portal"), "{e}");
        let e = request_screencast(&ScreencastOptions { monitor: false, window: false, ..Default::default() }).unwrap_err().to_string();
        assert!(e.contains("cel puțin un tip"), "{e}");
    }
}
