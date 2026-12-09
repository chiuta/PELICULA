// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Alexandru-Ionuț Chiuță (Alexio) și contribuitorii PELICULA
//! `pelicula` — interfața în linie de comandă.

use anyhow::{anyhow, bail, Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use pelicula_core::config::{AudioSource, Settings};
use pelicula_core::ffmpeg::{self, Mode, Rect, Target};
use pelicula_core::library::Library;
use pelicula_core::recorder::{self, Kind, Recorder, Request, State};
use pelicula_core::{annotate, control, crypto, devices, post, screens, screenshot, share, upload, Os};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "pelicula", version, about = "PELICULA — înregistrare de ecran, capturi adnotate și partajare auto-găzduită")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Screen,
    ScreenCam,
    Cam,
    Audio,
}

#[derive(Args, Clone, Default)]
struct TargetArgs {
    /// Zonă: X,Y,LxH (de exemplu 100,50,1280x720)
    #[arg(long, conflicts_with_all = ["monitor", "window"])]
    region: Option<String>,
    /// Numărul monitorului (1 = primul)
    #[arg(long, conflicts_with = "window")]
    monitor: Option<usize>,
    /// Titlul ferestrei
    #[arg(long)]
    window: Option<String>,
}

#[derive(Args)]
struct RecordArgs {
    #[arg(long, value_enum, default_value = "screen")]
    mode: ModeArg,
    #[command(flatten)]
    target: TargetArgs,
    /// Durata în secunde (implicit: până la oprire)
    #[arg(long)]
    duration: Option<u32>,
    /// Microfon: off, default sau numele dispozitivului
    #[arg(long)]
    mic: Option<String>,
    /// Sunetul calculatorului: off, default sau numele sursei
    #[arg(long)]
    system: Option<String>,
    #[arg(long)]
    fps: Option<u32>,
    /// Fără numărătoare inversă
    #[arg(long)]
    no_countdown: bool,
    /// Transmite live către o adresă rtmp:// în loc să salveze
    #[arg(long, conflicts_with = "replay")]
    stream: Option<String>,
    /// Tampon de reluare: la oprire se salvează doar ultimele secunde
    #[arg(long)]
    replay: bool,
    /// Cameră virtuală (Linux, v4l2loopback): trimite imaginea către alte programe
    #[arg(long, conflicts_with_all = ["replay", "stream", "netcam"])]
    virtual_cam: bool,
    /// Cameră de rețea: servește imaginea ca MJPEG prin HTTP
    #[arg(long, conflicts_with_all = ["replay", "stream"])]
    netcam: bool,
    /// Efect pentru cameră (se poate repeta; vezi `pelicula effects`)
    #[arg(long = "effect")]
    effects: Vec<String>,
    /// Camera: dispozitiv, fișier video/imagine sau adresă de flux
    #[arg(long)]
    cam: Option<String>,
    /// Camera ca bulă rotundă
    #[arg(long)]
    circle: bool,
    /// Creează un link de partajare la final
    #[arg(long)]
    share: bool,
}

#[derive(Subcommand)]
enum LibCmd {
    /// Listează (opțional filtrat: cuvinte sau #etichetă)
    List { query: Vec<String> },
    /// Adaugă un fișier existent
    Add { path: PathBuf },
    /// Adaugă sau scoate o etichetă
    Tag {
        id: String,
        tag: String,
        #[arg(long)]
        remove: bool,
    },
    /// Pune într-o colecție sau scoate din ea
    Collect {
        id: String,
        name: String,
        #[arg(long)]
        remove: bool,
    },
    /// Scoate din bibliotecă (cu --delete-file șterge și fișierul)
    Remove {
        id: String,
        #[arg(long)]
        delete_file: bool,
    },
    /// Curăță intrările ale căror fișiere au dispărut
    Prune,
}

#[derive(Subcommand)]
enum Cmd {
    /// Înregistrează ecranul, camera și/sau sunetul
    Record(RecordArgs),
    /// Oprește înregistrarea pornită în alt proces
    Stop,
    /// Pune pe pauză înregistrarea în curs
    Pause,
    /// Reia înregistrarea
    Resume,
    /// Pauză/reluare (bună de legat la o scurtătură globală)
    Toggle,
    /// Renunță la înregistrarea în curs
    Cancel,
    /// Face o captură de ecran
    Shot {
        #[command(flatten)]
        target: TargetArgs,
        /// Întârziere în secunde
        #[arg(long, default_value_t = 0)]
        delay: u32,
        #[arg(long)]
        out: Option<PathBuf>,
        /// Fișier JSON cu adnotări de aplicat
        #[arg(long)]
        annotate: Option<PathBuf>,
    },
    /// Aplică adnotări (JSON) pe o imagine existentă
    Annotate {
        image: PathBuf,
        shapes: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Face o fotografie cu camera (cu efectele alese)
    Photo {
        #[arg(long = "effect")]
        effects: Vec<String>,
        #[arg(long)]
        cam: Option<String>,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Listează efectele disponibile pentru cameră
    Effects,
    /// Recuperează înregistrările rămase neterminate după o oprire forțată
    Recover,
    /// Listează monitoarele
    Monitors,
    /// Listează microfoanele și camerele
    Devices,
    /// Biblioteca: etichete, colecții, căutare
    #[command(subcommand)]
    Library(LibCmd),
    /// Taie un clip între două momente (secunde); exact la cadru, sau rapid cu --fast
    Trim {
        item: String,
        start: f64,
        end: f64,
        /// Fără recodificare (începutul se rotunjește la cadrul-cheie anterior)
        #[arg(long)]
        fast: bool,
    },
    /// Transformă un clip în GIF animat
    Gif {
        item: String,
        #[arg(long, default_value_t = 12)]
        fps: u32,
        #[arg(long, default_value_t = 800)]
        width: u32,
    },
    /// Convertește în mp4, webm sau mkv
    Convert { item: String, format: String },
    /// Extrage pista audio
    Audio { item: String },
    /// Schimbă viteza (0,25–4)
    Speed { item: String, factor: f64 },
    /// Transcrie local în subtitrări .vtt (cere whisper-cli configurat)
    Transcribe {
        item: String,
        #[arg(long, default_value = "")]
        language: String,
    },
    /// Criptează un fișier cu parolă (PELICULA_PASSWORD sau întrebare)
    Encrypt {
        item: String,
        #[arg(long)]
        keep: bool,
    },
    /// Decriptează un fișier .pelicula
    Decrypt { path: PathBuf },
    /// Creează un link de partajare pentru un fișier sau un element din bibliotecă
    Share {
        item: String,
        #[arg(long, default_value_t = 0)]
        hours: u32,
        /// Parola linkului; „-” o citește din PELICULA_PASSWORD sau o cere (nu apare în lista de procese)
        #[arg(long, default_value = "")]
        password: String,
        #[arg(long, default_value = "")]
        title: String,
    },
    /// Pornește serverul de partajare (Ctrl+C îl oprește)
    Serve,
    /// Listează linkurile și vizionările lor
    Links,
    /// Arată cine a vizionat un link, când și cât
    Stats { token: String },
    /// Retrage un link
    Revoke { token: String },
    /// Încarcă pe WebDAV sau la adresa personalizată din setări
    Upload {
        item: String,
        #[arg(long)]
        custom: bool,
    },
    /// Verifică mediul: FFmpeg, codificatoare, afișaj
    Doctor,
    /// Arată setările și locul lor
    Config,
}

fn parse_region(s: &str) -> Result<Rect> {
    let err = || anyhow!("zonă invalidă „{s}”; forma este X,Y,LxH");
    let parts: Vec<&str> = s.split(',').collect();
    if parts.len() != 3 {
        return Err(err());
    }
    let (w, h) = parts[2].split_once(['x', 'X']).ok_or_else(err)?;
    let r = Rect {
        x: parts[0].trim().parse().map_err(|_| err())?,
        y: parts[1].trim().parse().map_err(|_| err())?,
        w: w.trim().parse().map_err(|_| err())?,
        h: h.trim().parse().map_err(|_| err())?,
    };
    if r.w < 2 || r.h < 2 {
        return Err(err());
    }
    Ok(r)
}

fn target_of(a: &TargetArgs) -> Result<Target> {
    Ok(if let Some(r) = &a.region {
        Target::Region(parse_region(r)?)
    } else if let Some(m) = a.monitor {
        if m == 0 {
            bail!("monitoarele se numără de la 1");
        }
        Target::Monitor { index: m - 1, rect: None }
    } else if let Some(w) = &a.window {
        Target::Window(w.clone())
    } else {
        Target::FullScreen
    })
}

fn audio_of(s: &str) -> AudioSource {
    match s {
        "off" => AudioSource::Off,
        "default" => AudioSource::Default,
        name => AudioSource::Device(name.to_string()),
    }
}

/// Un argument „element” este fie o cale existentă, fie un identificator din bibliotecă.
fn resolve_item(item: &str) -> Result<PathBuf> {
    let p = PathBuf::from(item);
    if p.is_file() {
        return Ok(p);
    }
    Ok(Library::open_default().find(item)?.path.clone())
}

fn password(arg: &str) -> Result<String> {
    if !arg.is_empty() {
        return Ok(arg.to_string());
    }
    if let Ok(p) = std::env::var("PELICULA_PASSWORD") {
        if !p.is_empty() {
            return Ok(p);
        }
    }
    // Parola nu se afișează în timp ce este tastată.
    let p = rpassword::prompt_password("Parolă: ")?;
    if p.is_empty() {
        bail!("parola nu poate fi goală");
    }
    Ok(p)
}

/// Copiază text în clipboard. Pe Linux se preferă utilitarele care rămân în
/// fundal, fiindcă selecția X11 dispare odată cu procesul care o deține.
fn copy_text(text: &str) -> bool {
    #[cfg(target_os = "linux")]
    for (prog, args) in [("wl-copy", &[][..]), ("xclip", &["-selection", "clipboard"][..]), ("xsel", &["--clipboard", "--input"][..])] {
        if let Ok(mut child) = std::process::Command::new(prog)
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            if let Some(mut si) = child.stdin.take() {
                let _ = si.write_all(text.as_bytes());
            }
            if child.wait().map(|s| s.success()).unwrap_or(false) {
                return true;
            }
        }
    }
    arboard::Clipboard::new().and_then(|mut c| c.set_text(text.to_string())).is_ok()
}

fn fmt_secs(s: u64) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn share_base(settings: &Settings) -> String {
    let host = if settings.share_lan { share::local_ip().map(|ip| ip.to_string()).unwrap_or_else(|| "127.0.0.1".into()) } else { "127.0.0.1".into() };
    format!("http://{host}:{}", settings.share_port)
}

fn make_link(settings: &Settings, path: &Path, title: &str, hours: u32, pass: &str) -> Result<()> {
    let link = share::Store::open_default().create(path, title, hours, pass)?;
    let url = share::link_url(&share_base(settings), &link.token);
    println!("{url}");
    if settings.copy_link && copy_text(&url) {
        eprintln!("Link copiat în clipboard.");
    }
    eprintln!("Linkul este servit cât timp rulează serverul: `pelicula serve` sau fila Partajare din interfața grafică.");
    Ok(())
}

fn record(a: RecordArgs) -> Result<()> {
    let mut settings = Settings::load();
    if let Some(m) = &a.mic {
        settings.mic = audio_of(m);
    }
    if let Some(s) = &a.system {
        settings.system_audio = audio_of(s);
    }
    if let Some(f) = a.fps {
        settings.fps = f;
    }
    if let Some(d) = a.duration {
        settings.max_duration_secs = d;
    }
    let mode = match a.mode {
        ModeArg::Screen => Mode::Screen,
        ModeArg::ScreenCam => Mode::ScreenAndCam,
        ModeArg::Cam => Mode::CamOnly,
        ModeArg::Audio => Mode::AudioOnly,
    };
    let kind = match (&a.stream, a.replay) {
        (Some(url), _) => Kind::Stream(url.clone()),
        (None, true) => Kind::Replay,
        _ if a.virtual_cam => Kind::VirtualCam,
        _ if a.netcam => Kind::NetCam,
        _ => Kind::File,
    };
    if !a.effects.is_empty() {
        settings.cam_effects = a.effects.clone();
    }
    if let Some(cam) = &a.cam {
        settings.webcam_device = cam.clone();
    }
    if a.circle {
        settings.pip.circle = true;
    }
    let req = Request { mode, target: target_of(&a.target)?, kind: kind.clone() };
    let prepared = recorder::prepare(&settings, &req)?;
    let ffmpeg_path = prepared.ffmpeg.clone();

    if !a.no_countdown {
        for n in (1..=settings.countdown_secs).rev() {
            eprint!("\rÎncepe în {n}… ");
            std::thread::sleep(Duration::from_secs(1));
        }
        eprint!("\r                 \r");
    }
    let interrupted = Arc::new(AtomicBool::new(false));
    {
        let flag = interrupted.clone();
        ctrlc::set_handler(move || flag.store(true, Ordering::SeqCst)).ok();
    }
    let mut rec = Recorder::start(prepared)?;
    if let Some(url) = rec.netcam_url() {
        eprintln!("Cameră de rețea la {url} (flux: {url}flux.mjpg, cadru: {url}cadru.jpg)");
    }
    control::announce(match kind {
        Kind::File => "file",
        Kind::Stream(_) => "stream",
        Kind::Replay => "replay",
        Kind::VirtualCam => "virtual-cam",
        Kind::NetCam => "netcam",
    })?;
    eprintln!("Se înregistrează. Ctrl+C sau `pelicula stop` oprește; `pelicula toggle` pune pauză/reia.");
    let mut cancelled = false;
    loop {
        std::thread::sleep(Duration::from_millis(150));
        if interrupted.load(Ordering::SeqCst) {
            break;
        }
        if rec.poll() == State::Finished {
            break;
        }
        match control::take() {
            Some(control::Command::Stop) => break,
            Some(control::Command::Cancel) => {
                cancelled = true;
                break;
            }
            Some(control::Command::Pause) => rec.pause()?,
            Some(control::Command::Resume) => rec.resume()?,
            Some(control::Command::Toggle) => {
                if rec.state() == State::Paused {
                    rec.resume()?
                } else {
                    rec.pause()?
                }
            }
            None => {}
        }
        let label = if rec.state() == State::Paused { "pauză" } else { "REC" };
        eprint!("\r{label} {}  ", fmt_secs(rec.elapsed().as_secs()));
    }
    eprintln!();
    control::clear();
    if cancelled {
        rec.cancel();
        eprintln!("Înregistrare abandonată.");
        return Ok(());
    }
    match rec.stop()? {
        Some(path) => {
            let dur = ffmpeg::probe_duration(&ffmpeg_path, &path);
            let id = Library::open_default().add(&path, dur)?;
            println!("{}", path.display());
            eprintln!("Adăugat în bibliotecă: {id}");
            if a.share {
                make_link(&settings, &path, "", 0, "")?;
            }
        }
        None => eprintln!("Transmisia s-a încheiat."),
    }
    Ok(())
}

fn load_shapes(path: &Path) -> Result<Vec<annotate::Shape>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("nu pot citi {}", path.display()))?;
    serde_json::from_str(&text).context("fișierul de adnotări nu este valid")
}

fn main() {
    // Ieșirea trimisă într-un program care se închide devreme (`| head`) nu este o eroare.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.payload().downcast_ref::<String>().map(|s| s.as_str()).unwrap_or("");
        if msg.contains("failed printing to stdout") {
            std::process::exit(0);
        }
        default_hook(info);
    }));
    // Erorile sunt pentru oameni: un mesaj scurt, fără urme de stivă.
    if let Err(e) = run() {
        eprintln!("Eroare: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let settings = Settings::load();
    match cli.cmd {
        Cmd::Record(a) => record(a)?,
        Cmd::Stop => control::send(control::Command::Stop)?,
        Cmd::Pause => control::send(control::Command::Pause)?,
        Cmd::Resume => control::send(control::Command::Resume)?,
        Cmd::Toggle => control::send(control::Command::Toggle)?,
        Cmd::Cancel => control::send(control::Command::Cancel)?,
        Cmd::Shot { target, delay, out, annotate: shapes } => {
            if delay > 0 {
                std::thread::sleep(Duration::from_secs(delay as u64));
            }
            let mut img = screenshot::capture(&settings, &target_of(&target)?, settings.show_cursor)?;
            if let Some(s) = shapes {
                img = annotate::render(&img, &load_shapes(&s)?);
            }
            let path = match out {
                Some(p) => p,
                None => settings.new_output_path("captura", if settings.screenshot_jpeg { "jpg" } else { "png" })?,
            };
            screenshot::save(&img, &path)?;
            Library::open_default().add(&path, None)?;
            println!("{}", path.display());
        }
        Cmd::Annotate { image, shapes, out } => {
            let img = image::open(&image)?.to_rgba8();
            let done = annotate::render(&img, &load_shapes(&shapes)?);
            let path = out.unwrap_or_else(|| post::derived(&image, "adnotat", "png"));
            screenshot::save(&done, &path)?;
            println!("{}", path.display());
        }
        Cmd::Photo { effects, cam, out } => {
            let mut s = settings.clone();
            if !effects.is_empty() {
                s.cam_effects = effects;
            }
            if let Some(cam) = cam {
                s.webcam_device = cam;
            }
            let img = screenshot::camera_photo(&s)?;
            let path = match out {
                Some(p) => p,
                None => s.new_output_path("foto", if s.screenshot_jpeg { "jpg" } else { "png" })?,
            };
            screenshot::save(&img, &path)?;
            Library::open_default().add(&path, None)?;
            println!("{}", path.display());
        }
        Cmd::Effects => {
            for (key, _) in pelicula_core::effects::CATALOG {
                let name: &'static str = Box::leak(format!("fx_{key}").into_boxed_str());
                println!("{key:<10} {}", pelicula_core::i18n::t(&settings.language, name));
            }
        }
        Cmd::Recover => {
            let found = recorder::recover_orphans(&settings)?;
            if found.is_empty() {
                eprintln!("Nu am găsit înregistrări întrerupte.");
            }
            for path in found {
                let dur = ffmpeg::locate(&settings).ok().and_then(|f| ffmpeg::probe_duration(&f, &path));
                Library::open_default().add(&path, dur)?;
                println!("{}", path.display());
            }
        }
        Cmd::Monitors => {
            let ff = ffmpeg::locate(&settings).ok();
            let mons = screens::list_monitors(Os::current(), &settings.display, ff.as_deref());
            if mons.is_empty() {
                println!("Nu am putut enumera monitoarele (pe Linux este nevoie de xrandr sau xdpyinfo).");
            }
            for m in mons {
                let geo = m.rect.map(|r| format!("{}x{}+{}+{}", r.w, r.h, r.x, r.y)).unwrap_or_else(|| "?".into());
                println!("{}  {}  {}{}", m.index + 1, m.name, geo, if m.primary { "  (principal)" } else { "" });
            }
        }
        Cmd::Devices => {
            let d = devices::list(Os::current(), &ffmpeg::locate(&settings)?);
            println!("Surse audio:");
            d.audio.iter().for_each(|a| println!("  {a}"));
            println!("Camere:");
            d.video.iter().for_each(|v| println!("  {v}"));
        }
        Cmd::Library(c) => {
            let mut lib = Library::open_default();
            match c {
                LibCmd::List { query } => {
                    for it in lib.search(&query.join(" ")) {
                        let dur = it.duration_secs.map(|d| fmt_secs(d as u64)).unwrap_or_else(|| "--:--:--".into());
                        let tags: String = it.tags.iter().map(|t| format!(" #{t}")).collect();
                        let cols = if it.collections.is_empty() { String::new() } else { format!(" [{}]", it.collections.join(", ")) };
                        println!(
                            "{}  {}  {}  {}{}{}{}",
                            it.id,
                            it.created.format("%Y-%m-%d %H:%M"),
                            dur,
                            it.title,
                            tags,
                            cols,
                            if it.encrypted { "  🔒" } else { "" }
                        );
                    }
                }
                LibCmd::Add { path } => {
                    let dur = ffmpeg::locate(&settings).ok().and_then(|f| ffmpeg::probe_duration(&f, &path));
                    println!("{}", lib.add(&std::fs::canonicalize(&path)?, dur)?);
                }
                LibCmd::Tag { id, tag, remove } => lib.tag(&id, &tag, !remove)?,
                LibCmd::Collect { id, name, remove } => lib.collect(&id, &name, !remove)?,
                LibCmd::Remove { id, delete_file } => {
                    let p = lib.remove(&id, delete_file)?;
                    eprintln!("Scos din bibliotecă: {}", p.display());
                }
                LibCmd::Prune => eprintln!("{} intrări curățate.", lib.prune_missing()?),
            }
        }
        Cmd::Trim { item, start, end, fast } => finish(post::trim(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, start, end, fast)?, &settings)?,
        Cmd::Gif { item, fps, width } => finish(post::to_gif(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, fps, width)?, &settings)?,
        Cmd::Convert { item, format } => finish(post::convert(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, &format)?, &settings)?,
        Cmd::Audio { item } => finish(post::extract_audio(&ffmpeg::locate(&settings)?, &resolve_item(&item)?)?, &settings)?,
        Cmd::Speed { item, factor } => finish(post::speed(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, factor)?, &settings)?,
        Cmd::Transcribe { item, language } => {
            let vtt = post::transcribe(&settings, &ffmpeg::locate(&settings)?, &resolve_item(&item)?, &language)?;
            println!("{}", vtt.display());
        }
        Cmd::Encrypt { item, keep } => {
            let src = resolve_item(&item)?;
            let dst = PathBuf::from(format!("{}.pelicula", src.display()));
            if dst.exists() {
                bail!("{} există deja", dst.display());
            }
            let pass = password("")?;
            if std::env::var("PELICULA_PASSWORD").map(|p| p.is_empty()).unwrap_or(true) {
                // Parolă tastată: se cere a doua oară, fiindcă o greșeală ar face fișierul irecuperabil.
                eprint!("Din nou, pentru confirmare. ");
                if password("")? != pass {
                    bail!("parolele nu coincid; nu am criptat nimic");
                }
            }
            crypto::encrypt_file(&src, &dst, &pass)?;
            let mut lib = Library::open_default();
            if let Some(it) = lib.items.iter_mut().find(|i| i.path == src) {
                it.path = dst.clone();
                it.encrypted = true;
                lib.save()?;
            }
            if !keep {
                std::fs::remove_file(&src)?;
            }
            println!("{}", dst.display());
        }
        Cmd::Decrypt { path } => {
            let name = path.to_string_lossy();
            let dst = PathBuf::from(name.strip_suffix(".pelicula").map(|s| s.to_string()).unwrap_or_else(|| format!("{name}.decriptat")));
            if dst.exists() {
                bail!("{} există deja", dst.display());
            }
            crypto::decrypt_file(&path, &dst, &password("")?)?;
            let mut lib = Library::open_default();
            if let Some(it) = lib.items.iter_mut().find(|i| i.path == path) {
                it.path = dst.clone();
                it.encrypted = false;
                lib.save()?;
            }
            println!("{}", dst.display());
        }
        Cmd::Share { item, hours, password: pass, title } => {
            // O parolă dată ca argument se vede în lista de procese: se preferă variabila de mediu.
            let pass = if pass == "-" { password("")? } else { pass };
            make_link(&settings, &resolve_item(&item)?, &title, hours, &pass)?
        }
        Cmd::Serve => {
            let server = share::Server::start(share::Store::open_default(), settings.share_port, settings.share_lan)?;
            eprintln!("Server de partajare la {} (Ctrl+C oprește).", server.base_url());
            let stop = Arc::new(AtomicBool::new(false));
            let flag = stop.clone();
            ctrlc::set_handler(move || flag.store(true, Ordering::SeqCst)).ok();
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(200));
            }
            server.stop();
        }
        Cmd::Links => {
            let store = share::Store::open_default();
            let base = share_base(&settings);
            for l in store.links() {
                let st = store.stats(&l.token);
                println!(
                    "{}  {}  vizionări: {}  vizitatori: {}  timp: {}{}{}",
                    share::link_url(&base, &l.token),
                    l.title,
                    st.views,
                    st.visitors,
                    fmt_secs(st.total_seconds),
                    if l.password_hash.is_some() { "  🔒" } else { "" },
                    if l.is_active() { "" } else { "  (retras/expirat)" }
                );
            }
        }
        Cmd::Stats { token } => {
            let store = share::Store::open_default();
            let link = store.links().into_iter().find(|l| l.token.starts_with(&token)).ok_or_else(|| anyhow!("link necunoscut"))?;
            println!("{} — {}", link.title, link.path.display());
            for v in store.views(&link.token) {
                println!("{}  {}  {}  {}", v.at.format("%Y-%m-%d %H:%M:%S"), v.ip, fmt_secs(v.seconds as u64), v.agent);
            }
        }
        Cmd::Revoke { token } => share::Store::open_default().revoke(&token)?,
        Cmd::Upload { item, custom } => {
            let path = resolve_item(&item)?;
            let url = if custom { upload::custom_post(&settings.uploader, &path)? } else { upload::webdav_put(&settings.webdav, &path)? };
            println!("{url}");
            if settings.copy_link {
                copy_text(&url);
            }
        }
        Cmd::Doctor => doctor(&settings),
        Cmd::Config => {
            println!("{}", Settings::path().display());
            let mut shown = settings.clone();
            if !shown.webdav.password.is_empty() {
                shown.webdav.password = "********".into();
            }
            println!("{}", serde_json::to_string_pretty(&shown)?);
        }
    }
    Ok(())
}

fn finish(path: PathBuf, settings: &Settings) -> Result<()> {
    let dur = ffmpeg::locate(settings).ok().and_then(|f| ffmpeg::probe_duration(&f, &path));
    Library::open_default().add(&path, dur)?;
    println!("{}", path.display());
    Ok(())
}

fn doctor(settings: &Settings) {
    println!("PELICULA {}", pelicula_core::VERSION);
    println!("Date: {}", pelicula_core::config::data_dir().display());
    match ffmpeg::locate(settings) {
        Ok(f) => {
            println!("FFmpeg: {}", f.display());
            let enc = ffmpeg::probe_encoders(&f);
            for name in ["libx264", "libvpx-vp9", "h264_nvenc", "h264_qsv", "h264_videotoolbox", "libopenh264", "mpeg4", "aac", "libopus"] {
                println!("  {} {name}", if enc.contains(name) { "✔" } else { "—" });
            }
            let codec = ffmpeg::resolve_codec(settings.encoder, settings.container, &enc);
            println!("Codec video ales: {}", codec.ffmpeg_name());
            let mons = screens::list_monitors(Os::current(), &settings.display, Some(&f));
            println!("Monitoare găsite: {}", mons.len());
        }
        Err(e) => println!("FFmpeg: LIPSEȘTE — {e}"),
    }
    if cfg!(target_os = "linux") {
        println!("Afișaj X11: {}", screens::effective_display(&settings.display));
        if screens::is_wayland() {
            println!("ATENȚIE: sesiune Wayland — captura X11 nu vede ferestrele native Wayland.");
        }
    }
    println!("Transcriere: {}", if settings.whisper_bin.is_some() && settings.whisper_model.is_some() { "configurată" } else { "neconfigurată (opțional)" });
}
