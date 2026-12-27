// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Alexandru-Ionuț Chiuță (Alexio) și contribuitorii PELICULA
//! `pelicula` — interfața în linie de comandă.

use anyhow::{anyhow, bail, Context, Result};
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use pelicula_core::config::{AudioSource, Settings};
use pelicula_core::ffmpeg::{self, Mode, Rect, Target};
use pelicula_core::library::Library;
use pelicula_core::recorder::{self, Kind, Recorder, Request, State};
use pelicula_core::tr;
use pelicula_core::{annotate, control, crypto, devices, post, screens, screenshot, share, upload, Os};
#[cfg(target_os = "linux")]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "pelicula", version, about = "PELICULA — înregistrare de ecran, capturi adnotate și partajare auto-găzduită")]
struct Cli {
    /// Dicționar de pronunție pentru voce (rânduri „termen = pronunție”), folosit la narațiune, dublaj și audiodescriere
    #[arg(long, global = true)]
    pronuntie: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum VersionsAct {
    /// Salvează pașii de acum ca versiune nouă
    Snapshot {
        item: String,
        #[arg(long, default_value = "")]
        nota: String,
        #[arg(long, default_value = "0,0")]
        origin: String,
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Arată versiunile și verifică lanțul de hash-uri
    History { item: String },
    /// Arată pașii unei versiuni
    Show { item: String, n: u32 },
    /// Marchează o versiune ca publicată
    Publish { item: String, n: u32 },
    /// Diferențele de text între două versiuni
    Diff { item: String, a: u32, b: u32 },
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
    /// Pune înregistrarea în pauză cât timp fereastra activă conține acest text în titlu sau clasă (repetabil; ex. keepass)
    #[arg(long = "deny-window")]
    deny_window: Vec<String>,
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
    /// Reduce zgomotul microfonului
    #[arg(long)]
    denoise: bool,
    /// Microfonul și sunetul sistemului pe piste separate
    #[arg(long)]
    separate_audio: bool,
    /// Notează și mișcarea cursorului, pentru `pelicula zoom` care urmărește lin cursorul (Linux/X11)
    #[arg(long)]
    cursor_track: bool,
    /// Zona capturată urmărește cursorul (Linux/X11)
    #[arg(long)]
    follow_mouse: bool,
    /// Desenează chenarul zonei capturate (Linux/X11)
    #[arg(long)]
    show_region: bool,
    /// Oprește când fișierul atinge atâția MiB
    #[arg(long)]
    max_size: Option<u32>,
    /// Pornește după atâtea secunde (înregistrare programată)
    #[arg(long, default_value_t = 0)]
    start_in: u32,
    /// Pornește la ora dată, HH:MM (azi, sau mâine dacă ora a trecut)
    #[arg(long, conflicts_with = "start_in")]
    start_at: Option<String>,
    /// Evidențiază clicurile de mouse în clipul rezultat (Linux/X11)
    #[arg(long)]
    clicks: bool,
    /// Arată tastele apăsate: implicit doar scurtăturile și tastele speciale
    #[arg(long)]
    keys: bool,
    /// Arată TOATE tastele, inclusiv textul tastat (atenție la parole)
    #[arg(long, requires = "keys")]
    all_keys: bool,
    /// Motorul nativ, fără FFmpeg: doar imagine, fișier AVI/MJPEG
    #[arg(long)]
    native: bool,
    /// Captură pe Wayland prin portalul sistemului (cere compilarea cu --features wayland)
    #[arg(long)]
    wayland: bool,
    /// Creează un link de partajare la final
    #[arg(long)]
    share: bool,
    /// Compoziție liberă: fișier JSON cu o scenă (vezi `pelicula scene-example`)
    #[arg(long)]
    scene: Option<PathBuf>,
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
    /// Tipărește o scenă de pornire (JSON) pentru `pelicula record --scene`
    SceneExample,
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
    /// Montaj: păstrează doar intervalele date și le lipește (ex. --keep 0-5 --keep 12.5-20)
    Cut {
        item: String,
        #[arg(long = "keep", required = true)]
        keep: Vec<String>,
    },
    /// Scoate pauzele (liniștea) dintr-un clip, cu o gură de aer la margini
    Silence {
        item: String,
        /// Pragul de liniște în dB
        #[arg(long, default_value_t = -35.0)]
        db: f64,
        /// Cea mai scurtă pauză scoasă, în secunde
        #[arg(long, default_value_t = 0.8)]
        min: f64,
    },
    /// Împarte clipul în capitole după schimbările de scenă (euristic; titluri „Capitolul N”), fără recodificare
    Chapters {
        item: String,
        /// Sensibilitatea la schimbări de scenă (0,05–0,9; mai mic = mai multe capitole)
        #[arg(long, default_value_t = 0.3)]
        threshold: f64,
        /// Cea mai scurtă distanță dintre capitole, în secunde
        #[arg(long, default_value_t = 20.0)]
        min_gap: f64,
        /// Numărul maxim de capitole
        #[arg(long, default_value_t = 12)]
        max: usize,
    },
    /// Refă clipul pentru rețele sociale: 9:16, 1:1 sau 4:5, cu fundal estompat în loc de benzi negre
    Reframe {
        item: String,
        #[arg(default_value = "9:16")]
        ratio: String,
    },
    /// Transformă un clip în GIF animat
    Gif {
        item: String,
        #[arg(long, default_value_t = 12)]
        fps: u32,
        #[arg(long, default_value_t = 800)]
        width: u32,
    },
    /// Recodare compactă: același clip, mult mai mic (analiză automată; codec x265/x264/av1)
    Compact {
        item: String,
        /// Codec: auto, x265, x264, av1 sau hw (placa video)
        #[arg(long, default_value = "auto")]
        codec: String,
        /// Dimensiune țintă în MiB (două treceri)
        #[arg(long)]
        target_mib: Option<u32>,
        /// Reduce zgomotul (pentru cameră; degradează textul fin)
        #[arg(long)]
        denoise: bool,
        /// Calitate cerută în loc de dimensiune: VMAF 0–100 (ex. 93); fără libvmaf, procent SSIM (ex. 98)
        #[arg(long)]
        score: Option<f64>,
        /// CRF impus (ocolește alegerea automată)
        #[arg(long)]
        crf: Option<u8>,
    },
    /// Acoperă automat datele sensibile (e-mail, carduri, IBAN, chei, parole) cu OCR; verificați rezultatul
    Redact {
        item: String,
        /// Limbi tesseract (ex. eng ron)
        #[arg(long)]
        langs: Vec<String>,
    },
    /// Auto-zoom lin spre fiecare clic (din `nume.evenimente.json`, creat de `record --clicks`)
    Zoom {
        item: String,
        /// Factorul de apropiere
        #[arg(long, default_value_t = 1.8)]
        zoom: f64,
        /// Cât rămâne apropiat după clic, în secunde
        #[arg(long, default_value_t = 1.8)]
        hold: f64,
        /// Colțul zonei capturate (X,Y), dacă clipul nu e tot ecranul
        #[arg(long, default_value = "0,0")]
        origin: String,
        /// Apropie și când narațiunea cere atenția („aici”, „look here”); cere `pelicula words` rulat înainte
        #[arg(long)]
        voice: bool,
    },
    /// Ghid pas cu pas din clicurile și tastele înregistrate (cere --clicks la înregistrare; OCR pentru etichete)
    Guide {
        item: String,
        /// Colțul zonei capturate (X,Y), dacă clipul nu e tot ecranul
        #[arg(long, default_value = "0,0")]
        origin: String,
        /// Limbi tesseract, de exemplu ron sau eng (se poate repeta)
        #[arg(long = "lang")]
        langs: Vec<String>,
        /// Scrie Markdown cu un dosar de imagini în loc de un singur fișier HTML
        #[arg(long)]
        markdown: bool,
        /// Nu construiește ghidul, ci verifică pe ecranul de acum că etichetele de sub clicuri s-au păstrat (doar primul clic)
        #[arg(long)]
        check: bool,
        /// Cu --check: redă clicurile pe afișajul X11 și verifică fiecare pas (rulați doar într-un mediu izolat de probă)
        #[arg(long, requires = "check")]
        replay: bool,
        /// Afișajul X11 pentru --check (implicit $DISPLAY)
        #[arg(long)]
        display: Option<String>,
        /// Pauza după fiecare clic redat, în secunde
        #[arg(long, default_value_t = 1.5)]
        wait: f64,
        /// Cu --check: scrie și un raport JUnit XML (pentru integrare continuă)
        #[arg(long, requires = "check")]
        junit: Option<PathBuf>,
        /// Cu --check: scrie un raport JSON (pentru `guide-heal --raport`)
        #[arg(long, requires = "check")]
        raport: Option<PathBuf>,
    },
    /// Viteză adaptivă: accelerează automat porțiunile în care ecranul stă nemișcat; la clic/tastă revine la normal
    Ramp {
        item: String,
        /// Accelerarea (1,5–16)
        #[arg(long, default_value_t = 4.0)]
        factor: f64,
        /// Cât trebuie să stea ecranul nemișcat ca să fie accelerat, în secunde
        #[arg(long, default_value_t = 2.0)]
        min_idle: f64,
    },
    /// Diferențe între două ghiduri (două înregistrări ale aceluiași proces): ce pași au dispărut sau au apărut
    GuideDiff {
        vechi: String,
        nou: String,
        /// Colțul zonei capturate (X,Y), dacă clipurile nu sunt tot ecranul
        #[arg(long, default_value = "0,0")]
        origin: String,
        /// Limbi tesseract (se poate repeta)
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Audit de redactare: caută cu OCR, în clipul final, date care ar fi trebuit acoperite (e-mail, IBAN, CNP, telefon, token)
    AuditRedact {
        item: String,
        /// Interval între cadrele verificate, în secunde
        #[arg(long, default_value_t = 2.0)]
        every: f64,
        /// Limbi tesseract (se poate repeta)
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Descriere pentru cine nu vede ecranul: pistă WebVTT din OCR + clicuri/taste (cu --speak și voce locală)
    Describe {
        item: String,
        /// Citește descrierea cu un motor de voce local și o amestecă în clip
        #[arg(long)]
        speak: bool,
        /// Interval de indexare în secunde, dacă clipul nu are încă index
        #[arg(long, default_value_t = 2.0)]
        every: f64,
        /// Limbi tesseract (se poate repeta)
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Narare: citește pașii ghidului cu o voce locală (limba aplicației) și o amestecă în clip
    Narrate {
        item: String,
        #[arg(long, default_value = "0,0")]
        origin: String,
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Ghid interactiv cu ramificare dintr-un singur HTML: dați două sau mai multe înregistrări ale aceluiași proces (prima e calea de bază)
    GuideBranch {
        #[arg(required = true, num_args = 2..)]
        items: Vec<String>,
        #[arg(long, default_value = "0,0")]
        origin: String,
        /// Limbi tesseract (se poate repeta)
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Quiz din ghid: pagină HTML cu întrebări „după pasul X, ce urmează?” și scor local (fără model de limbă)
    GuideQuiz {
        item: String,
        #[arg(long, default_value = "0,0")]
        origin: String,
        /// Limbi tesseract (se poate repeta)
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Verifică pașii ghidului după un fișier de reguli (interzis:, obligatoriu:, maxim-pasi:, ordine: A < B); ieșire cu eroare la încălcări
    GuidePolicy {
        item: String,
        /// Fișierul de reguli
        reguli: PathBuf,
        #[arg(long, default_value = "0,0")]
        origin: String,
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Audiodescriere: voce suplimentară care spune la fiecare pas ce se face și în ce zonă a ecranului (pentru persoane nevăzătoare)
    AudioDescription {
        item: String,
        /// Limba vocii
        #[arg(long, default_value = "ro")]
        lang: String,
        #[arg(long, default_value = "0,0")]
        origin: String,
        /// Limbi tesseract pentru etichete (se poate repeta)
        #[arg(long = "ocr")]
        ocr: Vec<String>,
    },
    /// Demo interactiv: cititorul trebuie să apese pe imagine locul clicului din fiecare pas; numără greșelile
    GuideHotspot {
        item: String,
        #[arg(long, default_value = "0,0")]
        origin: String,
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Markerul de ecran: îngheață ecranul și desenează peste el (pornește interfața grafică)
    Marker,
    /// Aplică adnotările dintr-un fișier JSON peste o imagine, fără interfață (pentru automatizare)
    MarkerRender {
        /// Imaginea de bază (PNG sau JPEG)
        imagine: PathBuf,
        /// Fișierul de adnotări (JSON, cum îl produce `pelicula_marker::Document`)
        note: PathBuf,
        /// Imaginea rezultată (PNG)
        iesire: PathBuf,
    },
    /// Scrie manifestul de proveniență C2PA (<clip>.c2pa.json) și, cu c2patool și un certificat, îl semnează în clip
    C2paManifest {
        item: String,
        /// Lanțul de certificate (PEM, ES256) pentru c2patool
        #[arg(long)]
        cert: Option<PathBuf>,
        /// Cheia privată (PEM) pentru c2patool
        #[arg(long)]
        cheie: Option<PathBuf>,
        /// Clipul a fost montat/editat
        #[arg(long)]
        editat: bool,
    },
    /// Amprentă perceptuală semnată a clipului (<clip>.amprenta.json), rezistentă la recodare și redimensionare
    Fingerprint {
        item: String,
        /// Secunde între eșantioane
        #[arg(long, default_value_t = 1.0)]
        pas: f64,
    },
    /// Arată ce parte din clipul ORIGINAL se regăsește în COPIE (după amprentă); ieșire cu eroare dacă nu e o copie
    MatchCopy {
        original: String,
        copie: String,
        /// Câte eșantioane de decalaj se caută, în ambele sensuri
        #[arg(long, default_value_t = 30)]
        decalaj: i32,
        /// Secunde între eșantioane (aceeași valoare ca la `fingerprint`)
        #[arg(long, default_value_t = 1.0)]
        pas: f64,
    },
    /// Server MCP local, doar pentru citire (stdin/stdout): un asistent AI poate lista, citi și verifica ghidurile dintr-un dosar
    Mcp {
        /// Dosarul cu ghiduri (*.ghid*.html)
        #[arg(long, default_value = ".")]
        dir: PathBuf,
    },
    /// Ghid în direct: citește ecranul (OCR) și spune la ce pas ați ajuns, după etichetele din clip; nu mișcă mouse-ul
    Coach {
        item: String,
        /// Afișajul X11 (altfel $DISPLAY)
        #[arg(long)]
        display: Option<String>,
        #[arg(long, default_value = "0,0")]
        origin: String,
        #[arg(long = "lang")]
        langs: Vec<String>,
        /// Secunde între citirile ecranului
        #[arg(long, default_value_t = 1.5)]
        interval: f64,
        /// Se oprește singur după atâtea secunde
        #[arg(long, default_value_t = 900.0)]
        timeout: f64,
    },
    /// Verifică accesibilitatea unei pagini HTML (limbă, titlu, h1, alt la imagini, viewport); ieșire cu eroare la lipsuri
    GuideAccess { fisier: PathBuf },
    /// Istoricul ghidului: instantanee legate prin hash (snapshot, history, show, publish, diff)
    GuideVersions {
        #[command(subcommand)]
        act: VersionsAct,
    },
    /// Pachet SCORM 1.2 (ZIP) cu ghidul și un quiz care raportează scorul unui LMS
    GuideScorm {
        item: String,
        #[arg(long, default_value = "0,0")]
        origin: String,
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Ghid HTML care își notează local până unde a citit cititorul și poate exporta un fișier de progres (fără telemetrie)
    GuideTrack {
        item: String,
        #[arg(long, default_value = "0,0")]
        origin: String,
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Adună fișierele de progres exportate de cititori și arată câți au ajuns la fiecare pas
    Heatmap {
        #[arg(required = true, num_args = 1..)]
        files: Vec<PathBuf>,
    },
    /// Repară un ghid învechit: pașii din înregistrarea nouă (doar porțiunea refăcută) iau locul celor stricați
    GuideHeal {
        vechi: String,
        nou: String,
        /// Primul pas vechi stricat (de la 1); altfel din raportul `guide --check --raport`
        #[arg(long)]
        de: Option<usize>,
        /// Ultimul pas vechi de înlocuit; altfel până la primul pas vechi care se potrivește cu ultimul pas nou
        #[arg(long)]
        pana: Option<usize>,
        /// Raportul scris de `guide --check --raport`
        #[arg(long)]
        raport: Option<PathBuf>,
        #[arg(long, default_value = "0,0")]
        origin: String,
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Creează un fișier-cheie pentru cosemnare (se păstrează secret) și scrie cheia publică
    CosignKey { fisier: PathBuf },
    /// Aprobă clipul cu cheia ta (mai multe persoane pot aproba, fiecare cu cheia ei)
    Cosign {
        item: String,
        #[arg(long)]
        key: PathBuf,
        #[arg(long)]
        name: String,
    },
    /// Verifică aprobările: cel puțin --prag semnături valide de la chei diferite (opțional doar din --cheie de încredere)
    VerifyCosign {
        item: String,
        #[arg(long, default_value_t = 2)]
        prag: usize,
        /// Cheie publică de încredere (se poate repeta); fără ea contează orice cheie
        #[arg(long = "cheie")]
        chei: Vec<String>,
    },
    /// Pachet multilingv: subtitrări WebVTT și, unde există voce locală, clipul narat, pentru fiecare limbă cerută
    Dub {
        item: String,
        /// Limbile aplicației, separate prin virgulă (ex. ro,en,fr)
        #[arg(long, value_delimiter = ',')]
        langs: Vec<String>,
        #[arg(long, default_value = "0,0")]
        origin: String,
        /// Limbi tesseract pentru etichetele de pe ecran (se poate repeta)
        #[arg(long = "ocr")]
        ocr: Vec<String>,
    },
    /// Pachet de publicare: clip + ghid + descriere + index + transcript + proveniență + lanț, cu lista a ce nu s-a putut face
    Bundle {
        item: String,
        /// Acoperă întâi datele sensibile din clip (OCR) și împachetează rezultatul
        #[arg(long)]
        redact: bool,
        #[arg(long, default_value = "0,0")]
        origin: String,
        /// Limbi tesseract (se poate repeta)
        #[arg(long = "lang")]
        langs: Vec<String>,
        /// Limba transcrierii (whisper)
        #[arg(long, default_value = "")]
        language: String,
    },
    /// Înregistrare cu acoperirea datelor sensibile LA SURSĂ: cadrele brute rămân în memorie, pe disc ajunge doar clipul acoperit
    RecordSafe {
        /// Durata maximă, în secunde (Ctrl+C oprește mai devreme)
        #[arg(long, default_value_t = 60)]
        seconds: u32,
        #[arg(long, default_value_t = 5)]
        fps: u32,
        /// Afișajul X11 (implicit $DISPLAY)
        #[arg(long)]
        display: Option<String>,
        /// Dimensiunea zonei, LĂȚIMExÎNĂLȚIME (implicit tot ecranul)
        #[arg(long)]
        size: Option<String>,
        /// Colțul zonei, X,Y
        #[arg(long, default_value = "0,0")]
        at: String,
        /// Un eșantion OCR la atâtea cadre
        #[arg(long, default_value_t = 3)]
        sample_every: u64,
        /// Limbi tesseract (se poate repeta)
        #[arg(long = "lang")]
        langs: Vec<String>,
        /// Păstrează zonele acoperite într-un seif criptat cu parolă (a doua copie a datelor sensibile!), ca să se poată readuce cu restore-safe
        #[arg(long)]
        seif: bool,
    },
    /// Readuce, cu parola seifului, imaginea originală în zonele acoperite de record-safe --seif
    RestoreSafe {
        item: String,
        /// Seiful (implicit lângă clip, cu extensia .seif)
        #[arg(long)]
        seif: Option<PathBuf>,
    },
    /// Convertește în mp4, webm, mkv, apng sau webp (ultimele două: animații fără sunet)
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
    /// Transcrie cu timpi pe cuvânt (nume.cuvinte.json și nume.transcript.txt) pentru editare prin text
    Words {
        item: String,
        #[arg(long, default_value = "")]
        language: String,
    },
    /// Taie clipul după un transcript editat (doar ștergeri de cuvinte) sau fără cuvinte de umplutură
    EditText {
        item: String,
        /// Fișierul text editat (implicit nume.transcript.txt)
        #[arg(long)]
        text: Option<PathBuf>,
        /// Scoate și „ăă”, „um”, „uh” etc.
        #[arg(long)]
        fillers: bool,
    },
    /// Indexează textul de pe ecran al unui clip (OCR), ca să poată fi căutat cu `find`
    Index {
        item: String,
        /// Un cadru la câte secunde
        #[arg(long, default_value_t = 5.0)]
        every: f64,
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Caută un cuvânt sau o „expresie” în indexurile din dosar (implicit dosarul de înregistrări)
    Find {
        query: String,
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// Semnează proveniența: amprentă SHA-256 + pași declarați, semnat Ed25519 cu o cheie locală (nu e C2PA)
    Sign {
        item: String,
        /// Un pas de prelucrare de declarat (se poate repeta), de exemplu „redact”
        #[arg(long = "step")]
        steps: Vec<String>,
    },
    /// Sigilează clipul într-un lanț de blocuri semnat (scoaterea sau mutarea unui bloc se vede, cu poziția)
    Seal {
        item: String,
        /// Dimensiunea blocului în KiB
        #[arg(long, default_value_t = 1024)]
        block_kib: u64,
    },
    /// Ancorează lanțul sigilat la o autoritate externă de marcare a timpului (RFC 3161); trimite doar o amprentă de 32 de octeți
    Anchor {
        item: String,
        /// Adresa autorității de timp (https)
        #[arg(long, default_value = pelicula_core::anchor::DEFAULT_TSA)]
        tsa: String,
    },
    /// Verifică ancora de timp a unui clip; cu --ca verifică și semnătura autorității
    VerifyAnchor {
        item: String,
        /// Fișier PEM cu certificatele autorității
        #[arg(long)]
        ca: Option<PathBuf>,
    },
    /// Verifică lanțul de blocuri al unui clip sigilat cu `seal`
    VerifyChain { item: String },
    /// Verifică manifestul de proveniență al unui clip
    Verify { item: String },
    /// Bilet de transfer direct, o singură descărcare, fără server (criptat, dar nu trece de NAT)
    Ticket {
        item: String,
        /// Minute cât așteaptă oferta
        #[arg(long, default_value_t = 15)]
        minutes: u64,
        /// Adresa de pus în bilet, dacă cea găsită automat nu e bună
        #[arg(long)]
        host: Option<std::net::IpAddr>,
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// Oferă printr-un releu (adresă:port) în loc să deschidă un port aici
        #[arg(long)]
        relay: Option<std::net::SocketAddr>,
    },
    /// Pornește un releu pentru bilete (pentru părți fără port deschis); vede doar octeți criptați
    Relay {
        #[arg(long, default_value_t = 7878)]
        port: u16,
    },
    /// Descarcă un fișier cu un bilet primit de la `pelicula ticket`
    Fetch {
        ticket: String,
        /// Dosarul (sau fișierul) de destinație
        #[arg(long, default_value = ".")]
        dest: PathBuf,
        /// Numele fișierului primit
        #[arg(long, default_value = "primit.mp4")]
        name: String,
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
        /// Linkul se închide după atâtea vizionări (0 = nelimitat)
        #[arg(long, default_value_t = 0)]
        max_views: u32,
        /// Pagina nu oferă buton de descărcare
        #[arg(long)]
        no_download: bool,
        /// Arată și un cod QR în terminal
        #[arg(long)]
        qr: bool,
    },
    /// Primește fișiere de pe telefon: arată un cod QR, iar telefonul (din browser) trimite înregistrări în folderul PELICULA
    Pair {
        /// Cât durează sesiunea, în minute
        #[arg(long, default_value_t = 10)]
        minutes: u32,
        /// Limita totală de primit, în MiB
        #[arg(long, default_value_t = 2048)]
        max_mib: u64,
        #[arg(long, default_value_t = 0)]
        port: u16,
    },
    /// Arată un cod QR pentru un text sau o adresă
    Qr {
        text: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Estompează definitiv o zonă X,Y,LxH pe toată durata clipului
    Blur { item: String, region: String },
    /// Suprapune o siglă (imagine) în colțul clipului
    Watermark {
        item: String,
        image: PathBuf,
        #[arg(long, default_value_t = 0.7)]
        opacity: f32,
    },
    /// Arde subtitrările în imagine (implicit fișierul .vtt de lângă clip)
    Subtitles { item: String, subs: Option<PathBuf> },
    /// Curăță sunetul: reduce zgomotul și normalizează volumul
    AudioFix {
        item: String,
        #[arg(long)]
        no_denoise: bool,
        #[arg(long)]
        no_normalize: bool,
    },
    /// Încadrează clipul pe un fundal colorat
    Frame {
        item: String,
        #[arg(long, default_value_t = 6)]
        padding: u32,
        #[arg(long, default_value = "1e293b")]
        color: String,
    },
    /// Lipește mai multe clipuri într-unul
    Join { items: Vec<String> },
    /// Încadrează o captură pe fundal, cu colțuri rotunjite și umbră
    Beautify {
        image: PathBuf,
        #[arg(long, default_value_t = 48)]
        padding: u32,
        #[arg(long, default_value_t = 14)]
        radius: u32,
        #[arg(long, default_value = "1e293b")]
        color: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Pornește serverul de partajare (Ctrl+C îl oprește)
    Serve {
        /// HTTPS cu certificatul autosemnat al acestei instalări
        #[arg(long)]
        tls: bool,
    },
    /// Citește textul dintr-o imagine (cere programul tesseract instalat)
    Ocr {
        image: PathBuf,
        /// Limbi tesseract, de exemplu ron sau eng (se poate repeta)
        #[arg(long = "lang")]
        langs: Vec<String>,
    },
    /// Captură lungă: derulează singur o zonă X,Y,LxH și lipește cadrele (Linux/X11)
    ScrollShot {
        region: String,
        #[arg(long, default_value_t = 20)]
        frames: usize,
        /// Câte „clicuri” de rotiță între cadre
        #[arg(long, default_value_t = 3)]
        clicks: u32,
        #[arg(long, default_value_t = 450)]
        settle_ms: u64,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Suprapune pe un clip clicurile și tastele dintr-un fișier de evenimente
    Highlight {
        item: String,
        /// Fișierul .evenimente.json (implicit cel de lângă clip)
        events: Option<PathBuf>,
    },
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
    /// Caută manual o versiune nouă (contactează api.github.com, care vede adresa ta IP; nu descarcă nimic)
    CheckUpdate,
}

fn parse_region(s: &str) -> Result<Rect> {
    let err = || anyhow!("{}", tr!("zonă invalidă „{}”; forma este X,Y,LxH", s));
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
            bail!("{}", tr!("monitoarele se numără de la 1"));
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
    // Ce nu seamănă cu un identificator din bibliotecă (3+ cifre hexazecimale) este o cale care nu există.
    if item.len() < 3 || !item.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("{}", tr!("fișierul nu există: {}", item));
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
        bail!("{}", tr!("parola nu poate fi goală"));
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

/// Secunde până la ora „HH:MM”, pornind de la secunda curentă a zilei.
fn secs_until(hhmm: &str, now: u32) -> Result<u32> {
    let err = || anyhow!("{}", tr!("ora trebuie scrisă HH:MM, de exemplu 14:30"));
    let (h, m) = hhmm.split_once(':').ok_or_else(err)?;
    let (h, m): (u32, u32) = (h.trim().parse().map_err(|_| err())?, m.trim().parse().map_err(|_| err())?);
    if h > 23 || m > 59 {
        return Err(err());
    }
    let target = h * 3600 + m * 60;
    Ok(if target > now { target - now } else { target + 86_400 - now })
}

fn now_secs_of_day() -> u32 {
    use chrono::Timelike;
    chrono::Local::now().num_seconds_from_midnight()
}

fn fmt_secs(s: u64) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn share_base(settings: &Settings) -> String {
    let host = if settings.share_lan { share::local_ip().map(|ip| ip.to_string()).unwrap_or_else(|| "127.0.0.1".into()) } else { "127.0.0.1".into() };
    format!("{}://{host}:{}", if settings.share_tls { "https" } else { "http" }, settings.share_port)
}

fn make_link(settings: &Settings, path: &Path, opts: &share::LinkOptions, qr: bool) -> Result<()> {
    let link = share::Store::open_default().create(path, opts)?;
    let url = share::link_url(&share_base(settings), &link.token);
    println!("{url}");
    if qr {
        // Codul QR merge pe ieșirea de erori, ca adresa să rămână singură pe ieșirea standard.
        eprint!("{}", pelicula_core::qr::to_terminal(&url)?);
    }
    if settings.copy_link && copy_text(&url) {
        eprintln!("{}", tr!("Link copiat în clipboard."));
    }
    eprintln!("{}", tr!("Linkul este servit cât timp rulează serverul: `pelicula serve` sau fila Partajare din interfața grafică."));
    Ok(())
}

fn record(a: RecordArgs) -> Result<()> {
    let mut settings = Settings::load();
    if a.wayland {
        return record_wayland(&settings, &a);
    }
    // Fără FFmpeg, o înregistrare simplă a ecranului se poate face cu motorul nativ.
    let no_ffmpeg = ffmpeg::locate(&settings).is_err();
    if a.native || (no_ffmpeg && matches!(a.mode, ModeArg::Screen) && a.stream.is_none() && !a.replay && !a.netcam && !a.virtual_cam && a.scene.is_none()) {
        if !a.native {
            eprintln!("{}", tr!("FFmpeg nu a fost găsit: folosesc motorul nativ (doar imagine, AVI)."));
        }
        return record_native(&settings, &a);
    }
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
    settings.mic_denoise |= a.denoise;
    settings.separate_audio |= a.separate_audio;
    settings.follow_mouse |= a.follow_mouse;
    settings.show_region |= a.show_region;
    if let Some(m) = a.max_size {
        settings.max_size_mb = m;
    }
    let req = Request { mode, target: target_of(&a.target)?, kind: kind.clone() };
    let scene = match &a.scene {
        Some(path) => {
            let text = std::fs::read_to_string(path).with_context(|| tr!("nu pot citi {}", path.display()))?;
            Some(pelicula_core::scene::Scene::from_json(&text)?)
        }
        None => None,
    };
    let prepared = recorder::prepare_scene(&settings, &req, scene.as_ref())?;
    let ffmpeg_path = prepared.ffmpeg.clone();

    let wait = match &a.start_at {
        Some(hhmm) => secs_until(hhmm, now_secs_of_day())?,
        None => a.start_in,
    };
    if wait > 0 {
        eprintln!("{}", tr!("Pornesc peste {} (Ctrl+C renunță).", fmt_secs(wait as u64)));
        std::thread::sleep(Duration::from_secs(wait as u64));
    }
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
    // Jurnalul de clicuri și taste pornește odată cu captura și se oprește odată cu ea.
    let mut logger = None;
    let mut log_offset_ms = 0u64;
    if a.clicks || a.keys || a.cursor_track {
        let display = screens::effective_display(&settings.display);
        match pelicula_input::EventLogger::start(&display, pelicula_input::LogOptions { all_keys: a.all_keys, track_moves: a.cursor_track }) {
            Ok(l) => {
                log_offset_ms = rec.since_capture_start().as_millis() as u64;
                logger = Some(l);
            }
            Err(e) => eprintln!("{}", tr!("Evidențierea nu este disponibilă: {}", e)),
        }
    }
    if let Some(url) = rec.netcam_url() {
        // Adresa conține un jeton: doar cine o primește poate vedea imaginea.
        println!("{url}");
        eprintln!("{}", tr!("Cameră de rețea: pagină {} · flux {}flux.mjpg · cadru {}cadru.jpg", url, url, url));
    }
    control::announce(match kind {
        Kind::File => "file",
        Kind::Stream(_) => "stream",
        Kind::Replay => "replay",
        Kind::VirtualCam => "virtual-cam",
        Kind::NetCam => "netcam",
    })?;
    eprintln!("{}", tr!("Se înregistrează. Ctrl+C sau `pelicula stop` oprește; `pelicula toggle` pune pauză/reia."));
    let mut cancelled = false;
    let mut ticks = 0u32;
    let deny: Vec<String> = settings.deny_windows.iter().chain(a.deny_window.iter()).cloned().collect();
    let mut window_guard = None;
    if deny.iter().any(|r| !r.trim().is_empty()) {
        if !rec.can_pause() {
            eprintln!("{}", tr!("--deny-window nu are efect în acest mod: înregistrarea nu poate fi pusă în pauză"));
        } else {
            match pelicula_input::window::WindowWatcher::connect(&screens::effective_display(&settings.display)) {
                Ok(w) => window_guard = Some((w, pelicula_input::window::Guard::default())),
                Err(e) => eprintln!("{}", tr!("Paza ferestrelor nu este disponibilă: {}", e)),
            }
        }
    }
    loop {
        std::thread::sleep(Duration::from_millis(150));
        if interrupted.load(Ordering::SeqCst) {
            break;
        }
        if rec.poll() == State::Finished {
            break;
        }
        ticks += 1;
        if ticks.is_multiple_of(30) && rec.low_disk() {
            eprintln!("{}", tr!("\nDisc aproape plin: opresc și salvez înregistrarea."));
            break;
        }
        if let Some((w, g)) = window_guard.as_mut() {
            // Pe Windows și macOS fereastra activă se află printr-o comandă a sistemului: se întreabă mai rar.
            if cfg!(all(unix, not(target_os = "macos"))) || ticks.is_multiple_of(7) {
                let blocked = w.active().is_some_and(|i| pelicula_input::window::matches(&deny, &i));
                match g.decide(blocked, rec.state() == State::Paused) {
                    Some(pelicula_input::window::Action::Pause) => rec.pause()?,
                    Some(pelicula_input::window::Action::Resume) => rec.resume()?,
                    None => {}
                }
            }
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
    let events: Option<Vec<pelicula_input::InputEvent>> = logger.map(|l| {
        l.stop()
            .into_iter()
            .filter(|e| match e.kind {
                pelicula_input::InputKind::Click { .. } => a.clicks,
                pelicula_input::InputKind::Key { .. } => a.keys,
                pelicula_input::InputKind::Move { .. } => a.cursor_track,
            })
            .map(|mut e| {
                e.t_ms += log_offset_ms;
                e
            })
            .collect()
    });
    let (origin, pauses) = (rec.capture_origin(), rec.pauses());
    if cancelled {
        rec.cancel();
        eprintln!("{}", tr!("Înregistrare abandonată."));
        return Ok(());
    }
    match rec.stop()? {
        Some(path) => {
            let dur = ffmpeg::probe_duration(&ffmpeg_path, &path);
            let id = Library::open_default().add(&path, dur)?;
            println!("{}", path.display());
            eprintln!("{}", tr!("Adăugat în bibliotecă: {}", id));
            if let Some(ev) = events {
                let sidecar = events_path(&path);
                pelicula_input::save(&sidecar, &ev)?;
                if pauses > 0 {
                    eprintln!("{}", tr!("Înregistrarea a avut pauze, deci momentele evenimentelor nu mai corespund: am păstrat doar {}.", sidecar.display()));
                } else if ev.is_empty() {
                    eprintln!("{}", tr!("Nu s-a înregistrat niciun clic sau tastă."));
                } else {
                    let out = burn_highlights(&ffmpeg_path, &path, &ev, origin)?;
                    Library::open_default().add(&out, ffmpeg::probe_duration(&ffmpeg_path, &out))?;
                    println!("{}", out.display());
                }
            }
            if a.share {
                make_link(&settings, &path, &share::LinkOptions::default(), false)?;
            }
        }
        None => eprintln!("{}", tr!("Transmisia s-a încheiat.")),
    }
    Ok(())
}

/// Fișierul de evenimente de lângă un clip: `nume.evenimente.json`.
fn parse_origin(origin: &str) -> Result<(f64, f64)> {
    origin
        .split_once(',')
        .and_then(|(a, b)| Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?)))
        .ok_or_else(|| anyhow!("{}", tr!("origine invalidă „{}”; forma este X,Y", origin)))
}

fn step_texts_of(src: &Path, origin: &str, langs: &[String], settings: &Settings) -> Result<Vec<String>> {
    let (ox, oy) = parse_origin(origin)?;
    let (c, k) = guide_events(src)?;
    Ok(pelicula_core::guide::step_texts(&ffmpeg::locate(settings)?, src, &c, &k, (ox, oy), langs)?.into_iter().map(|(_, t)| t).collect())
}

fn guide_events(src: &Path) -> Result<(Vec<pelicula_core::guide::Click>, Vec<pelicula_core::guide::Key>)> {
    let events = pelicula_input::load(&events_path(src))?;
    let (mut clicks, mut keys) = (Vec::new(), Vec::new());
    for e in &events {
        let t = e.t_ms as f64 / 1000.0;
        match &e.kind {
            pelicula_input::InputKind::Click { x, y, button } => {
                clicks.push(pelicula_core::guide::Click { t, x: f64::from(*x), y: f64::from(*y), button: *button })
            }
            pelicula_input::InputKind::Key { label } => keys.push(pelicula_core::guide::Key { t, label: label.clone() }),
            pelicula_input::InputKind::Move { .. } => {}
        }
    }
    Ok((clicks, keys))
}

fn events_path(video: &Path) -> PathBuf {
    video.with_extension("evenimente.json")
}

/// Arde clicurile și tastele într-o copie a clipului.
fn burn_highlights(ffmpeg_path: &Path, video: &Path, events: &[pelicula_input::InputEvent], origin: (i32, i32)) -> Result<PathBuf> {
    let (Some((w, h)), _) = post::probe_streams(ffmpeg_path, video) else { bail!("{}", tr!("nu pot afla dimensiunea clipului")) };
    let script = pelicula_input::ass_overlay(events, w, h, origin.0, origin.1, &pelicula_input::OverlayStyle::default());
    let ext = video.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let out = post::derived(video, "evidentiat", ext);
    pelicula_input::burn(ffmpeg_path, video, &script, &out)?;
    pelicula_core::config::restrict(&out);
    Ok(out)
}

/// Înregistrare cu motorul nativ (fără FFmpeg): doar imagine, AVI/MJPEG.
fn record_native(settings: &Settings, a: &RecordArgs) -> Result<()> {
    control::ensure_free()?;
    let display = screens::effective_display(&settings.display);
    let region = match target_of(&a.target)? {
        Target::FullScreen => None,
        Target::Region(r) => Some((r.x, r.y, r.w, r.h)),
        _ => bail!("{}", tr!("motorul nativ știe deocamdată doar tot ecranul sau o zonă (--region)")),
    };
    let out = settings.new_output_path("ecran", "avi")?;
    let stop = Arc::new(AtomicBool::new(false));
    {
        let flag = stop.clone();
        ctrlc::set_handler(move || flag.store(true, Ordering::SeqCst)).ok();
    }
    control::announce("nativ")?;
    {
        // `pelicula stop` din alt proces oprește și înregistrarea nativă.
        let flag = stop.clone();
        std::thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                if matches!(control::take(), Some(control::Command::Stop | control::Command::Cancel)) {
                    flag.store(true, Ordering::SeqCst);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        });
    }
    eprintln!("{}", tr!("Se înregistrează cu motorul nativ (fără sunet). Ctrl+C sau `pelicula stop` oprește."));
    let fps = a.fps.unwrap_or(settings.fps).clamp(1, 30);
    let max = a.duration.or((settings.max_duration_secs > 0).then_some(settings.max_duration_secs));
    let stats = pelicula_native::record(&display, region, fps, stop.clone(), max, &out, 82);
    stop.store(true, Ordering::SeqCst);
    control::clear();
    let stats = stats?;
    pelicula_core::config::restrict(&out);
    Library::open_default().add(&out, Some(stats.duration_secs))?;
    eprintln!("{} cadre, {:.1} s, {} repetate.", stats.frames, stats.duration_secs, stats.dropped);
    if stats.limit_reached {
        eprintln!("{}", tr!("Fișierul a atins limita formatului AVI (aproximativ 1,9 GiB) și înregistrarea s-a oprit acolo."));
    }
    println!("{}", out.display());
    Ok(())
}

#[cfg(feature = "wayland")]
fn record_wayland(settings: &Settings, a: &RecordArgs) -> Result<()> {
    let backend = pelicula_wayland::detect_backend().ok_or_else(|| anyhow!("{}", pelicula_wayland::diagnose(&pelicula_wayland::probe_system()).join("\n")))?;
    let opts = pelicula_wayland::ScreencastOptions {
        monitor: true,
        window: true,
        embed_cursor: settings.show_cursor,
        restore_token: None,
        token_file: Some(pelicula_core::config::data_dir().join("wayland.token")),
    };
    eprintln!("{}", tr!("Alegeți în fereastra sistemului ce se înregistrează…"));
    let stream = pelicula_wayland::request_screencast(&opts)?;
    let out = settings.new_output_path("ecran", "mkv")?;
    let mut child = pelicula_wayland::spawn_recorder(&stream, backend, &out, a.fps.unwrap_or(settings.fps))?;
    let stop = Arc::new(AtomicBool::new(false));
    {
        let flag = stop.clone();
        ctrlc::set_handler(move || flag.store(true, Ordering::SeqCst)).ok();
    }
    eprintln!("{}", tr!("Se înregistrează (Wayland, fără sunet). Ctrl+C oprește."));
    let started = std::time::Instant::now();
    while !stop.load(Ordering::SeqCst) && a.duration.map(|d| started.elapsed().as_secs() < d as u64).unwrap_or(true) {
        if child.try_wait()?.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    pelicula_wayland::stop(&mut child, Duration::from_secs(10))?;
    stream.close();
    pelicula_core::config::restrict(&out);
    Library::open_default().add(&out, None)?;
    println!("{}", out.display());
    Ok(())
}

#[cfg(not(feature = "wayland"))]
fn record_wayland(_settings: &Settings, _a: &RecordArgs) -> Result<()> {
    bail!("{}", tr!("această construcție nu include captura Wayland; recompilați cu `cargo build --release -p pelicula-cli --features wayland`"))
}

fn load_shapes(path: &Path) -> Result<Vec<annotate::Shape>> {
    let text = std::fs::read_to_string(path).with_context(|| tr!("nu pot citi {}", path.display()))?;
    serde_json::from_str(&text).context(tr!("fișierul de adnotări nu este valid"))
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
    // Limba mesajelor: PELICULA_LANG, altfel limba din Setări (aceeași ca în interfața grafică).
    let lang = std::env::var("PELICULA_LANG").ok().filter(|l| !l.is_empty()).unwrap_or_else(|| pelicula_core::config::Settings::load().language);
    pelicula_core::msg::set_language(&lang);
    // Erorile sunt pentru oameni: un mesaj scurt, fără urme de stivă.
    if let Err(e) = run() {
        eprintln!("{}: {e:#}", tr!("Eroare"));
        std::process::exit(1);
    }
}

/// Textele de ajutor sunt scrise în română în `///`; aici sunt înlocuite cu traducerea din limba curentă,
/// inclusiv cuvintele pe care clap le scrie singur în engleză („Usage”, „Options”, „Print help”).
fn localize(cmd: clap::Command) -> clap::Command {
    use pelicula_core::msg::lookup;
    let mut cmd = cmd.disable_help_subcommand(false);
    if let Some(a) = cmd.get_about().map(|s| s.to_string()) {
        cmd = cmd.about(lookup(&a));
    }
    if let Some(a) = cmd.get_long_about().map(|s| s.to_string()) {
        cmd = cmd.long_about(lookup(&a));
    }
    let ids: Vec<clap::Id> = cmd.get_arguments().map(|a| a.get_id().clone()).collect();
    for id in ids {
        cmd = cmd.mut_arg(id.clone(), |a| {
            let help = if id == "help" { Some("Arată ajutorul".to_string()) } else { a.get_help().map(|h| h.to_string()) };
            match help {
                Some(h) => a.help(lookup(&h)),
                None => a,
            }
        });
    }
    let (has_pos, has_opt, has_sub) =
        (cmd.get_positionals().next().is_some(), cmd.get_arguments().any(|a| !a.is_positional()), cmd.get_subcommands().next().is_some());
    let mut tpl = format!("{{about-with-newline}}\n{}: {{usage}}\n", lookup("Utilizare"));
    if has_pos {
        tpl.push_str(&format!("\n{}:\n{{positionals}}\n", lookup("Argumente")));
    }
    if has_sub {
        tpl.push_str(&format!("\n{}:\n{{subcommands}}\n", lookup("Comenzi")));
    }
    if has_opt {
        tpl.push_str(&format!("\n{}:\n{{options}}\n", lookup("Opțiuni")));
    }
    cmd = cmd.help_template(tpl);
    let names: Vec<String> = cmd.get_subcommands().map(|s| s.get_name().to_string()).collect();
    for n in names {
        cmd = if n == "help" {
            cmd.mut_subcommand(n, |s| s.about(lookup("Arată acest mesaj sau ajutorul subcomenzii date")))
        } else {
            cmd.mut_subcommand(n, localize)
        };
    }
    cmd
}

/// Toate textele de ajutor ale unei comenzi (pentru unelte și teste).
#[cfg(test)]
fn help_strings(cmd: &clap::Command, out: &mut Vec<String>) {
    for t in [cmd.get_about().map(|s| s.to_string()), cmd.get_long_about().map(|s| s.to_string())].into_iter().flatten() {
        out.push(t);
    }
    for a in cmd.get_arguments() {
        if a.get_id() != "help" {
            if let Some(h) = a.get_help() {
                out.push(h.to_string());
            }
        }
    }
    for s in cmd.get_subcommands() {
        if s.get_name() != "help" {
            help_strings(s, out);
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::from_arg_matches(&localize(Cli::command()).get_matches()).unwrap_or_else(|e| e.exit());
    if let Some(p) = &cli.pronuntie {
        pelicula_core::pronounce::load_file(p)?;
    }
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
                let name = pelicula_core::i18n::keys().iter().copied().find(|k| k.strip_prefix("fx_") == Some(key)).unwrap_or("effects");
                println!("{key:<10} {}", pelicula_core::i18n::t(&settings.language, name));
            }
        }
        Cmd::SceneExample => println!("{}", serde_json::to_string_pretty(&pelicula_core::scene::Scene::example())?),
        Cmd::Recover => {
            let (found, too_fresh) = recorder::recover_orphans(&settings)?;
            if too_fresh > 0 {
                eprintln!("{}", tr!("{} dosar(e) de lucru au fost modificate în ultimele 15 secunde și ar putea aparține unei înregistrări vii; reîncercați peste câteva secunde.", too_fresh));
            } else if found.is_empty() {
                eprintln!("{}", tr!("Nu am găsit înregistrări întrerupte."));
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
                println!("{}", tr!("Nu am putut enumera monitoarele (pe Linux este nevoie de xrandr sau xdpyinfo)."));
            }
            for m in mons {
                let geo = m.rect.map(|r| format!("{}x{}+{}+{}", r.w, r.h, r.x, r.y)).unwrap_or_else(|| "?".into());
                println!("{}  {}  {}{}", m.index + 1, m.name, geo, if m.primary { "  (principal)" } else { "" });
            }
        }
        Cmd::Devices => {
            let d = devices::list(Os::current(), &ffmpeg::locate(&settings)?);
            println!("{}", tr!("Surse audio:"));
            d.audio.iter().for_each(|a| println!("  {a}"));
            println!("{}", tr!("Camere:"));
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
                    eprintln!("{}", tr!("Scos din bibliotecă: {}", p.display()));
                }
                LibCmd::Prune => eprintln!("{}", tr!("{} intrări curățate.", lib.prune_missing()?)),
            }
        }
        Cmd::Trim { item, start, end, fast } => finish(post::trim(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, start, end, fast)?, &settings)?,
        Cmd::Compact { item, codec, target_mib, denoise, score, crf } => {
            let Some(codec) = pelicula_core::compact::Codec::parse(&codec) else { bail!("{}", tr!("codec necunoscut: {}", codec)) };
            let o = pelicula_core::compact::Options { codec, target_mib, denoise, crf, score };
            let r = pelicula_core::compact::compact(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, &o)?;
            let pct = if r.before > 0 { 100.0 - r.after as f64 * 100.0 / r.before as f64 } else { 0.0 };
            eprintln!("{}", tr!("profil: {}; {} → {} octeți (−{}%)", r.profile, r.before, r.after, format!("{pct:.0}")));
            if let Some(c) = r.chosen {
                let m = if c.metric == pelicula_core::perceptual::Metric::Vmaf { "VMAF" } else { "SSIM" };
                eprintln!(
                    "{}",
                    tr!(
                        "CRF {}; {} {} pe fragmente{}",
                        c.crf,
                        m,
                        format!("{:.1}", c.score),
                        if c.reached { String::new() } else { tr!(" (ținta nu a fost atinsă)") }
                    )
                );
            }
            finish(r.dst, &settings)?
        }
        Cmd::Redact { item, langs } => {
            let r = pelicula_core::redact::redact(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, &langs)?;
            eprintln!("{}", tr!("zone acoperite: {}", r.zones));
            finish(r.dst, &settings)?
        }
        Cmd::Guide { item, origin, langs, markdown, check, replay, display, wait, junit, raport } => {
            let src = resolve_item(&item)?;
            let (ox, oy) = origin
                .split_once(',')
                .and_then(|(a, b)| Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?)))
                .ok_or_else(|| anyhow!("{}", tr!("origine invalidă „{}”; forma este X,Y", origin)))?;
            let (clicks, keys) = guide_events(&src)?;
            if check {
                use pelicula_core::guide::{Check, Outcome};
                let ff = ffmpeg::locate(&settings)?;
                let display =
                    display.or_else(|| std::env::var("DISPLAY").ok()).ok_or_else(|| anyhow!("{}", tr!("lipsește afișajul X11 (--display sau $DISPLAY)")))?;
                let steps = pelicula_core::guide::step_labels(&ff, &src, &clicks, &keys, (ox, oy), &langs)?;
                let wait = Duration::from_secs_f64(wait.clamp(0.0, 30.0));
                let rep =
                    pelicula_core::guide::check_live(&ff, &display, &steps, &langs, replay, wait, |x, y, b| pelicula_input::replay::click(&display, x, y, b))?;
                if let Some(j) = &junit {
                    std::fs::write(j, pelicula_core::guide::junit(&steps, &rep.results))?;
                }
                if let Some(r) = &raport {
                    let rows: Vec<serde_json::Value> = rep
                        .results
                        .iter()
                        .map(|(i, o)| match o {
                            Outcome::Checked(Check::Ok) => serde_json::json!({"pas": i + 1, "rezultat": "ok"}),
                            Outcome::Checked(Check::Drift { expected, found }) => {
                                serde_json::json!({"pas": i + 1, "rezultat": "abatere", "asteptat": expected, "gasit": found})
                            }
                            Outcome::Skipped => serde_json::json!({"pas": i + 1, "rezultat": "sarit"}),
                        })
                        .collect();
                    let first = rep.results.iter().find(|(_, o)| matches!(o, Outcome::Checked(Check::Drift { .. }))).map(|(i, _)| i + 1);
                    std::fs::write(
                        r,
                        serde_json::to_string_pretty(&serde_json::json!({"format": "pelicula-raport-ghid-v1", "prima_abatere": first, "pasi": rows}))?,
                    )?;
                }
                let mut drift = 0;
                for (i, o) in &rep.results {
                    if let Outcome::Checked(Check::Drift { expected, found }) = o {
                        drift += 1;
                        eprintln!("{}", tr!("pasul {}: așteptam „{}”, am găsit „{}”", i + 1, expected, found.clone().unwrap_or_else(|| tr!("nimic"))));
                    }
                }
                if drift > 0 {
                    bail!("{}", tr!("ghidul nu mai corespunde interfeței ({} abatere)", drift));
                }
                let ok = rep.results.iter().filter(|(_, o)| matches!(o, Outcome::Checked(Check::Ok))).count();
                println!("{}", tr!("ghid verificat: {} pași potriviți, {} clicuri redate", ok, rep.replayed));
                return Ok(());
            }
            let fmt = if markdown { pelicula_core::guide::Format::Markdown } else { pelicula_core::guide::Format::Html };
            let r = pelicula_core::guide::build(&ffmpeg::locate(&settings)?, &src, &clicks, &keys, (ox, oy), &langs, fmt)?;
            if !r.ocr {
                eprintln!("{}", tr!("tesseract lipsește: pașii nu au etichete, iar datele sensibile de pe cadre NU sunt acoperite"));
            }
            eprintln!("{}", tr!("ghid creat: {} pași", r.steps));
            finish(r.dst, &settings)?
        }
        Cmd::Ramp { item, factor, min_idle } => {
            let src = resolve_item(&item)?;
            let actions: Vec<f64> = pelicula_input::load(&events_path(&src))
                .map(|ev| ev.iter().filter(|e| !matches!(e.kind, pelicula_input::InputKind::Move { .. })).map(|e| e.t_ms as f64 / 1000.0).collect())
                .unwrap_or_default();
            let r = pelicula_core::ramp::run(&ffmpeg::locate(&settings)?, &src, &actions, min_idle, factor)?;
            match r.dst {
                Some(d) => {
                    eprintln!("{}", tr!("{} porțiuni accelerate: {} s → {} s", r.fast_segments, r.original.round() as u64, r.result.round() as u64));
                    finish(d, &settings)?
                }
                None => eprintln!("{}", tr!("nu am găsit porțiuni nemișcate de accelerat")),
            }
        }
        Cmd::RecordSafe { seconds, fps, display, size, at, sample_every, langs, seif } => {
            control::ensure_free()?;
            let display =
                display.or_else(|| std::env::var("DISPLAY").ok()).ok_or_else(|| anyhow!("{}", tr!("lipsește afișajul X11 (--display sau $DISPLAY)")))?;
            let pair = |s: &str, sep: char| -> Option<(u32, u32)> {
                let (a, b) = s.split_once(sep)?;
                Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
            };
            let size = match size {
                Some(s) => Some(pair(&s.to_lowercase(), 'x').ok_or_else(|| anyhow!("{}", tr!("dimensiune invalidă „{}”; forma este LĂȚIMExÎNĂLȚIME", s)))?),
                None => None,
            };
            let origin = pair(&at, ',').ok_or_else(|| anyhow!("{}", tr!("origine invalidă „{}”; forma este X,Y", at)))?;
            std::fs::create_dir_all(&settings.output_dir)?;
            let dst = settings.output_dir.join(format!("ecran-acoperit-{}.mp4", chrono::Local::now().format("%Y%m%d-%H%M%S")));
            let stop = Arc::new(AtomicBool::new(false));
            let flag = stop.clone();
            ctrlc::set_handler(move || flag.store(true, Ordering::SeqCst)).ok();
            eprintln!("{}", tr!("Înregistrez cu acoperire la sursă (întârziere de câteva secunde). Ctrl+C oprește."));
            let vault = if seif {
                let pass = password("")?;
                if password("")? != pass {
                    bail!("{}", tr!("parolele nu coincid"));
                }
                eprintln!("{}", tr!("ATENȚIE: seiful este o a doua copie a datelor acoperite, protejată doar de parolă"));
                Some((pelicula_core::vault::path_for(&dst), pass))
            } else {
                None
            };
            let o = pelicula_core::redactlive::Options { display, origin, size, fps, seconds, sample_every, langs, vault };
            let ffmpeg = ffmpeg::locate(&settings)?;
            control::announce("record-safe")?;
            {
                // `pelicula stop` din alt proces oprește și această înregistrare.
                let flag = stop.clone();
                std::thread::spawn(move || {
                    while !flag.load(Ordering::SeqCst) {
                        if matches!(control::take(), Some(control::Command::Stop | control::Command::Cancel)) {
                            flag.store(true, Ordering::SeqCst);
                        }
                        std::thread::sleep(Duration::from_millis(200));
                    }
                });
            }
            let r = pelicula_core::redactlive::record(&ffmpeg, &dst, &o, &stop);
            stop.store(true, Ordering::SeqCst);
            control::clear();
            let r = r?;
            eprintln!("{}", tr!("{} cadre, {} zone acoperite, {} cadre complet negre", r.frames, r.zones, r.blacked_frames));
            if let Some(v) = &r.vault {
                eprintln!("{}", tr!("seif: {}", v.display()));
            }
            finish(r.dst, &settings)?
        }
        Cmd::RestoreSafe { item, seif } => {
            let clip = resolve_item(&item)?;
            let v = seif.unwrap_or_else(|| pelicula_core::vault::path_for(&clip));
            let dst = pelicula_core::post::derived(&clip, "restaurat", "mp4");
            let n = pelicula_core::redactlive::restore(&ffmpeg::locate(&settings)?, &clip, &v, &password("")?, &dst)?;
            eprintln!("{}", tr!("{} zone readuse", n));
            finish(dst, &settings)?
        }
        Cmd::Bundle { item, redact, origin, langs, language } => {
            let orig = resolve_item(&item)?;
            let ff = ffmpeg::locate(&settings)?;
            let (ox, oy) = origin
                .split_once(',')
                .and_then(|(a, b)| Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?)))
                .ok_or_else(|| anyhow!("{}", tr!("origine invalidă „{}”; forma este X,Y", origin)))?;
            let (clicks, keys) = guide_events(&orig).unwrap_or_default();
            let r = pelicula_core::bundle::make(
                &settings,
                &ff,
                &orig,
                &pelicula_core::bundle::Request { redact, origin: (ox, oy), langs, language, clicks, keys },
            )?;
            for o in &r.omitted {
                eprintln!("{}", tr!("omis: {} ({})", o.what, o.why));
            }
            println!("{}", r.dir.display());
        }
        Cmd::GuideDiff { vechi, nou, origin, langs } => {
            use pelicula_core::guide::Change;
            let (ox, oy) = origin
                .split_once(',')
                .and_then(|(a, b)| Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?)))
                .ok_or_else(|| anyhow!("{}", tr!("origine invalidă „{}”; forma este X,Y", origin)))?;
            let ff = ffmpeg::locate(&settings)?;
            let load = |item: &str| -> Result<Vec<(pelicula_core::guide::Step, Option<String>)>> {
                let src = resolve_item(item)?;
                let (c, k) = guide_events(&src)?;
                pelicula_core::guide::step_labels(&ff, &src, &c, &k, (ox, oy), &langs)
            };
            let (a, b) = (load(&vechi)?, load(&nou)?);
            let d = pelicula_core::guide::diff(&a, &b);
            let mut changed = 0;
            for c in &d {
                match c {
                    Change::Removed(i, t) => {
                        changed += 1;
                        println!("{}", tr!("- pasul {} din ghidul vechi a dispărut: {}", i + 1, t));
                    }
                    Change::Added(j, t) => {
                        changed += 1;
                        println!("{}", tr!("+ pasul {} din ghidul nou e în plus: {}", j + 1, t));
                    }
                    Change::Same(..) => {}
                }
            }
            if changed == 0 {
                println!("{}", tr!("ghidurile au aceiași pași"));
            } else {
                bail!("{}", tr!("ghidurile diferă: {} schimbări", changed));
            }
        }
        Cmd::AuditRedact { item, every, langs } => {
            let src = resolve_item(&item)?;
            let r = pelicula_core::audit::audit(&ffmpeg::locate(&settings)?, &src, every, &langs)?;
            println!("{}", tr!("audit: {} cadre verificate, {} cu text citibil, {} găsiri", r.frames, r.readable, r.findings.len()));
            for f in &r.findings {
                println!("{}", tr!("la {} s: {} ({})", f.t.round() as u64, f.kind, f.hint));
            }
            if !r.findings.is_empty() {
                bail!("{}", tr!("clipul mai are date vizibile care ar fi trebuit acoperite"));
            }
            eprintln!("{}", tr!("nicio găsire; asta nu dovedește că nu a rămas nimic (OCR-ul poate rata text mic sau stilizat)"));
        }
        Cmd::Describe { item, speak, every, langs } => {
            let src = resolve_item(&item)?;
            let ff = ffmpeg::locate(&settings)?;
            let ipath = pelicula_core::search::index_path(&src);
            let idx = match std::fs::read(&ipath).ok().and_then(|d| serde_json::from_slice::<pelicula_core::search::Index>(&d).ok()) {
                Some(i) => i,
                None => pelicula_core::search::build(&ff, &src, every, &langs)?,
            };
            let (Some((w, h)), _) = post::probe_streams(&ff, &src) else { bail!("{}", tr!("nu pot afla dimensiunea clipului")) };
            let mut evs = Vec::new();
            for e in pelicula_input::load(&events_path(&src)).unwrap_or_default() {
                let t = e.t_ms as f64 / 1000.0;
                match e.kind {
                    pelicula_input::InputKind::Click { x, y, button } => evs.push(pelicula_core::describe::Event {
                        t,
                        what: pelicula_core::describe::What::Click {
                            x_pct: (f64::from(x) / f64::from(w) * 100.0).clamp(0.0, 100.0).round() as u32,
                            y_pct: (f64::from(y) / f64::from(h) * 100.0).clamp(0.0, 100.0).round() as u32,
                            right: button == 3,
                        },
                    }),
                    pelicula_input::InputKind::Key { label } => {
                        evs.push(pelicula_core::describe::Event { t, what: pelicula_core::describe::What::Keys(label) })
                    }
                    pelicula_input::InputKind::Move { .. } => {}
                }
            }
            let cues = pelicula_core::describe::cues(&idx.frames, &evs);
            if cues.is_empty() {
                bail!("{}", tr!("nu am găsit nimic de descris (fără text pe ecran și fără clicuri)"));
            }
            let dur = pelicula_core::ffmpeg::probe_duration(&ff, &src).unwrap_or(0.0);
            let vtt = post::derived(&src, "descriere", "vtt");
            pelicula_core::config::write_atomic(&vtt, pelicula_core::describe::webvtt(&cues, dur).as_bytes())?;
            pelicula_core::config::restrict(&vtt);
            eprintln!("{}", tr!("{} replici de descriere", cues.len()));
            println!("{}", vtt.display());
            if speak {
                let c: Vec<_> = cues.into_iter().map(|(t, text)| pelicula_core::narrate::Cue { t, text }).collect();
                let r = pelicula_core::narrate::narrate(&ff, &src, &c, pelicula_core::msg::language())?;
                finish(r.dst, &settings)?
            }
        }
        Cmd::Narrate { item, origin, langs } => {
            let src = resolve_item(&item)?;
            let ff = ffmpeg::locate(&settings)?;
            let (ox, oy) = origin
                .split_once(',')
                .and_then(|(a, b)| Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?)))
                .ok_or_else(|| anyhow!("{}", tr!("origine invalidă „{}”; forma este X,Y", origin)))?;
            let (clicks, keys) = guide_events(&src)?;
            let texts = pelicula_core::guide::step_texts(&ff, &src, &clicks, &keys, (ox, oy), &langs)?;
            let c: Vec<_> = texts.into_iter().map(|(t, text)| pelicula_core::narrate::Cue { t, text }).collect();
            let r = pelicula_core::narrate::narrate(&ff, &src, &c, pelicula_core::msg::language())?;
            eprintln!("{}", tr!("{} replici citite", r.cues));
            finish(r.dst, &settings)?
        }
        Cmd::GuideBranch { items, origin, langs } => {
            let ff = ffmpeg::locate(&settings)?;
            let (ox, oy) = origin
                .split_once(',')
                .and_then(|(a, b)| Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?)))
                .ok_or_else(|| anyhow!("{}", tr!("origine invalidă „{}”; forma este X,Y", origin)))?;
            let mut recs = Vec::new();
            let mut first = None;
            let mut ocr = true;
            for it in &items {
                let src = resolve_item(it)?;
                let (c, k) = guide_events(&src)?;
                let r = pelicula_core::guide::render_steps(&ff, &src, &c, &k, (ox, oy), &langs)?;
                ocr &= r.ocr;
                recs.push(pelicula_core::branch::Recording {
                    name: src.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string(),
                    steps: r.steps,
                    rendered: r.rendered,
                });
                first.get_or_insert(src);
            }
            if !ocr {
                eprintln!("{}", tr!("tesseract lipsește: pașii nu au etichete, iar datele sensibile de pe cadre NU sunt acoperite"));
            }
            let first = first.ok_or_else(|| anyhow!("{}", tr!("nicio înregistrare")))?;
            let b = pelicula_core::branch::build(&tr!("Ghid interactiv: {}", recs[0].name), &recs)?;
            let dst = pelicula_core::post::derived(&first, "ghid-ramuri", "html");
            pelicula_core::config::write_atomic(&dst, b.html.as_bytes())?;
            pelicula_core::config::restrict(&dst);
            eprintln!("{}", tr!("{} înregistrări îmbinate, {} ramuri", recs.len(), b.forks));
            finish(dst, &settings)?
        }
        Cmd::GuideQuiz { item, origin, langs } => {
            let src = resolve_item(&item)?;
            let texts = step_texts_of(&src, &origin, &langs, &settings)?;
            let qs = pelicula_core::quiz::questions(&texts);
            let title = tr!("Quiz: {}", src.file_stem().and_then(|s| s.to_str()).unwrap_or("?"));
            let dst = pelicula_core::post::derived(&src, "quiz", "html");
            pelicula_core::config::write_atomic(&dst, pelicula_core::quiz::html(&title, &qs, false, None)?.as_bytes())?;
            pelicula_core::config::restrict(&dst);
            eprintln!("{}", tr!("{} întrebări", qs.len()));
            finish(dst, &settings)?
        }
        Cmd::GuidePolicy { item, reguli, origin, langs } => {
            let src = resolve_item(&item)?;
            let rules =
                pelicula_core::policy::parse(&std::fs::read_to_string(&reguli).map_err(|_| anyhow!("{}", tr!("fișierul nu există: {}", reguli.display())))?)?;
            let texts = step_texts_of(&src, &origin, &langs, &settings)?;
            let v = pelicula_core::policy::check(&rules, &texts);
            for x in &v {
                println!("{x}");
            }
            if !v.is_empty() {
                bail!("{}", tr!("ghidul încalcă politica: {} încălcări", v.len()));
            }
            println!("{}", tr!("ghidul respectă politica ({} reguli, {} pași)", rules.len(), texts.len()));
        }
        Cmd::AudioDescription { item, lang, origin, ocr } => {
            let src = resolve_item(&item)?;
            let ff = ffmpeg::locate(&settings)?;
            let (ox, oy) = parse_origin(&origin)?;
            let (clicks, keys) = guide_events(&src)?;
            let steps = pelicula_core::guide::step_labels(&ff, &src, &clicks, &keys, (ox, oy), &ocr)?;
            let (Some((w, h)), _) = post::probe_streams(&ff, &src) else { bail!("{}", tr!("nu pot afla dimensiunea clipului")) };
            let cues = pelicula_core::audiodesc::cues(&steps, (f64::from(w), f64::from(h)));
            let txt = pelicula_core::post::derived(&src, "audiodescriere", "txt");
            let body: String = cues.iter().map(|c| format!("{:.1}\t{}\n", c.t, c.text)).collect();
            pelicula_core::config::write_atomic(&txt, body.as_bytes())?;
            eprintln!("{}", tr!("elementele fără text (doar grafice) nu pot fi descrise; verificați textul scris"));
            let dst = pelicula_core::post::derived(&src, "audiodescriere", src.extension().and_then(|e| e.to_str()).unwrap_or("mp4"));
            match pelicula_core::narrate::narrate_to(&ff, &src, &cues, &lang, &dst) {
                Ok(r) => {
                    eprintln!("{}", tr!("{} replici citite", r.cues));
                    println!("{}", txt.display());
                    finish(r.dst, &settings)?
                }
                Err(e) => {
                    eprintln!("{}", tr!("fără voce: {}; textul audiodescrierii a fost scris oricum", e));
                    println!("{}", txt.display());
                }
            }
        }
        Cmd::GuideHotspot { item, origin, langs } => {
            let src = resolve_item(&item)?;
            let ff = ffmpeg::locate(&settings)?;
            let (ox, oy) = parse_origin(&origin)?;
            let (c, k) = guide_events(&src)?;
            let r = pelicula_core::guide::render_steps_marked(&ff, &src, &c, &k, (ox, oy), &langs, false)?;
            if !r.ocr {
                eprintln!("{}", tr!("tesseract lipsește: pașii nu au etichete, iar datele sensibile de pe cadre NU sunt acoperite"));
            }
            let (Some((w, h)), _) = post::probe_streams(&ff, &src) else { bail!("{}", tr!("nu pot afla dimensiunea clipului")) };
            let its = pelicula_core::hotspot::items(&r.steps, &r.rendered, (f64::from(w), f64::from(h)), (ox, oy));
            let title = src.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
            let dst = pelicula_core::post::derived(&src, "demo", "html");
            pelicula_core::config::write_atomic(&dst, pelicula_core::hotspot::html(&title, &its)?.as_bytes())?;
            pelicula_core::config::restrict(&dst);
            eprintln!("{}", tr!("{} pași interactivi", its.len()));
            finish(dst, &settings)?
        }
        Cmd::Marker => {
            let name = if cfg!(windows) { "pelicula-gui.exe" } else { "pelicula-gui" };
            let sibling = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(name))).filter(|p| p.is_file());
            let exe = sibling.unwrap_or_else(|| PathBuf::from(name));
            std::process::Command::new(&exe)
                .args(["--marker", "--delay", "300"])
                .spawn()
                .with_context(|| tr!("nu pot porni interfața grafică ({})", exe.display()))?;
        }
        Cmd::MarkerRender { imagine, note, iesire } => {
            let base = image::open(&imagine)?.to_rgba8();
            let mut doc = pelicula_marker::Document::from_json(&std::fs::read_to_string(&note)?)?;
            doc.width = base.width();
            doc.height = base.height();
            std::fs::write(&iesire, pelicula_marker::render_to_png(&base, &doc)?)?;
            println!("{}", iesire.display());
        }
        Cmd::C2paManifest { item, cert, cheie, editat } => {
            let src = resolve_item(&item)?;
            let title = src.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
            let (dp, s) = pelicula_core::c2pa::run(&src, &title, env!("CARGO_PKG_VERSION"), editat, cert.as_deref(), cheie.as_deref())?;
            println!("{}", dp.display());
            match s {
                pelicula_core::c2pa::Signed::DefinitionOnly(why) => eprintln!("{}", tr!("manifest nesemnat: {}", why)),
                pelicula_core::c2pa::Signed::Done(p) => {
                    eprintln!("{}", tr!("semnat cu c2patool; verificați rezultatul cu c2patool înainte de a-l distribui"));
                    println!("{}", p.display());
                }
            }
        }
        Cmd::Fingerprint { item, pas } => {
            let src = resolve_item(&item)?;
            let ff = ffmpeg::locate(&settings)?;
            let p = pelicula_core::fingerprint::make_default(&ff, &src, pas)?;
            println!("{}", p.display());
        }
        Cmd::MatchCopy { original, copie, decalaj, pas: step } => {
            use pelicula_core::fingerprint as fp;
            let (a, b) = (resolve_item(&original)?, resolve_item(&copie)?);
            let ff = ffmpeg::locate(&settings)?;
            let load = |clip: &Path| -> Result<Vec<[u8; 32]>> {
                let f = fp::path_for(clip);
                if f.is_file() {
                    let (h, pas, ok) = fp::load(&f)?;
                    if !ok {
                        eprintln!("{}", tr!("semnătura amprentei {} nu este validă; o recalculez", f.display()));
                    } else if (pas - step).abs() < 1e-9 {
                        return Ok(h);
                    }
                }
                fp::hashes(&ff, clip, step)
            };
            let m = fp::align(&load(&a)?, &load(&b)?, decalaj);
            let pct = format!("{:.0}", m.ratio() * 100.0);
            let sec = format!("{:.1}", f64::from(m.decalaj) * step);
            println!("{}", tr!("{} din {} cadre informative ale originalului se regăsesc în copie ({}%), decalaj {} s", m.potrivite, m.informative, pct, sec));
            if m.undecidable() {
                bail!(
                    "{}",
                    tr!(
                        "prea puține cadre cu conținut ({}): ecranele aproape goale sau cu puțin text nu pot fi deosebite după amprentă; nu pot decide",
                        m.informative
                    )
                );
            }
            if m.is_copy() {
                println!("{}", tr!("probabil o copie; este un indiciu, nu o dovadă"));
            } else {
                bail!("{}", tr!("nu pare o copie (sub {}% sau sub {} cadre potrivite)", format!("{:.0}", fp::MIN_RATIO * 100.0), fp::MIN_MATCHES));
            }
        }
        Cmd::Mcp { dir } => {
            let stdin = std::io::stdin();
            pelicula_core::mcp::serve(&dir, stdin.lock(), std::io::stdout().lock())?;
        }
        Cmd::Coach { item, display, origin, langs, interval, timeout } => {
            use pelicula_core::coach::{Coach, Event};
            let src = resolve_item(&item)?;
            let ff = ffmpeg::locate(&settings)?;
            let (ox, oy) = parse_origin(&origin)?;
            let display =
                display.or_else(|| std::env::var("DISPLAY").ok()).ok_or_else(|| anyhow!("{}", tr!("lipsește afișajul X11 (--display sau $DISPLAY)")))?;
            let (c, k) = guide_events(&src)?;
            let steps = pelicula_core::guide::step_labels(&ff, &src, &c, &k, (ox, oy), &langs)?;
            let labelled: Vec<(String, String)> =
                steps.iter().filter_map(|(s, l)| l.as_ref().map(|l| (l.clone(), pelicula_core::guide::step_text(s, Some(l))))).collect();
            if labelled.is_empty() {
                bail!("{}", tr!("niciun pas nu are etichetă citită de pe ecran; ghidul în direct nu poate urmări nimic"));
            }
            let total = labelled.len();
            eprintln!("{}", tr!("urmăresc {} pași după ce se vede pe ecran; opriți cu Ctrl+C", total));
            let lang = if langs.is_empty() { "eng".to_string() } else { langs.join("+") };
            let mut coach = Coach::new(labelled);
            let start = std::time::Instant::now();
            let pause = Duration::from_secs_f64(interval.clamp(0.3, 30.0));
            while !coach.finished() && start.elapsed().as_secs_f64() < timeout {
                let words = pelicula_core::guide::live_words(&ff, &display, &lang)?;
                for e in coach.update(&words) {
                    match e {
                        Event::Show(i, t) => println!("{}", tr!("[{}/{}] {}", i + 1, total, t)),
                        Event::Advance(..) => {}
                        Event::Done => println!("{}", tr!("ghidul s-a încheiat")),
                    }
                }
                std::thread::sleep(pause);
            }
        }
        Cmd::GuideAccess { fisier } => {
            let html = std::fs::read_to_string(&fisier).map_err(|_| anyhow!("{}", tr!("fișierul nu există: {}", fisier.display())))?;
            let v = pelicula_core::access::lint(&html);
            for x in &v {
                println!("{x}");
            }
            if !v.is_empty() {
                bail!("{}", tr!("{} lipsuri de accesibilitate", v.len()));
            }
            println!("{}", tr!("nicio lipsă structurală de accesibilitate"));
        }
        Cmd::GuideVersions { act } => {
            use pelicula_core::versions as ver;
            match act {
                VersionsAct::Snapshot { item, nota, origin, langs } => {
                    let src = resolve_item(&item)?;
                    let texts = step_texts_of(&src, &origin, &langs, &settings)?;
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                    let n = ver::snapshot(&src, &texts, &nota, now)?;
                    println!("{}", tr!("versiunea {} salvată ({} pași)", n, texts.len()));
                }
                VersionsAct::History { item } => {
                    let src = resolve_item(&item)?;
                    let h = ver::load(&src)?;
                    for v in &h.versiuni {
                        println!("{}\t{}\t{}\t{}\t{}", v.n, v.creat, v.pasi.len(), if v.publicat { "*" } else { "" }, v.nota);
                    }
                    if let Some(n) = ver::first_broken(&h) {
                        bail!("{}", tr!("lanțul este stricat la versiunea {}", n));
                    }
                    println!("{}", tr!("lanțul de versiuni este întreg ({} versiuni)", h.versiuni.len()));
                }
                VersionsAct::Show { item, n } => {
                    let h = ver::load(&resolve_item(&item)?)?;
                    let v = h.versiuni.iter().find(|v| v.n == n).ok_or_else(|| anyhow!("{}", tr!("versiunea {} nu există", n)))?;
                    for (i, p) in v.pasi.iter().enumerate() {
                        println!("{}. {p}", i + 1);
                    }
                }
                VersionsAct::Publish { item, n } => {
                    ver::publish(&resolve_item(&item)?, n)?;
                    println!("{}", tr!("versiunea {} marcată ca publicată", n));
                }
                VersionsAct::Diff { item, a, b } => {
                    let h = ver::load(&resolve_item(&item)?)?;
                    let get =
                        |n: u32| h.versiuni.iter().find(|v| v.n == n).map(|v| v.pasi.clone()).ok_or_else(|| anyhow!("{}", tr!("versiunea {} nu există", n)));
                    for (c, t) in ver::diff(&get(a)?, &get(b)?) {
                        println!("{c} {t}");
                    }
                }
            }
        }
        Cmd::GuideScorm { item, origin, langs } => {
            let src = resolve_item(&item)?;
            let ff = ffmpeg::locate(&settings)?;
            let (ox, oy) = parse_origin(&origin)?;
            let (c, k) = guide_events(&src)?;
            let r = pelicula_core::guide::render_steps(&ff, &src, &c, &k, (ox, oy), &langs)?;
            if !r.ocr {
                eprintln!("{}", tr!("tesseract lipsește: pașii nu au etichete, iar datele sensibile de pe cadre NU sunt acoperite"));
            }
            let title = src.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
            let texts: Vec<String> = r.rendered.iter().map(|x| x.text.clone()).collect();
            let qs = pelicula_core::quiz::questions(&texts);
            let quiz = pelicula_core::quiz::html(&title, &qs, true, Some("ghid.html"))?;
            let zip = pelicula_core::scorm::package(&title, &pelicula_core::guide::html(&title, &r.rendered), &quiz)?;
            let dst = pelicula_core::post::derived(&src, "scorm", "zip");
            pelicula_core::config::write_atomic(&dst, &zip)?;
            pelicula_core::config::restrict(&dst);
            eprintln!(
                "{}",
                tr!("pachet SCORM 1.2: {} pași, {} întrebări; compatibilitatea cu LMS-ul dumneavoastră nu a fost verificată", texts.len(), qs.len())
            );
            println!("{}", dst.display());
        }
        Cmd::GuideTrack { item, origin, langs } => {
            let src = resolve_item(&item)?;
            let ff = ffmpeg::locate(&settings)?;
            let (ox, oy) = parse_origin(&origin)?;
            let (c, k) = guide_events(&src)?;
            let r = pelicula_core::guide::render_steps(&ff, &src, &c, &k, (ox, oy), &langs)?;
            let title = src.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
            let dst = pelicula_core::post::derived(&src, "ghid-urmarit", "html");
            pelicula_core::config::write_atomic(&dst, pelicula_core::track::tracked_html(&title, &r.rendered).as_bytes())?;
            pelicula_core::config::restrict(&dst);
            finish(dst, &settings)?
        }
        Cmd::Heatmap { files } => {
            let mut all = Vec::new();
            for f in &files {
                all.push(pelicula_core::track::parse(&std::fs::read(f).map_err(|_| anyhow!("{}", tr!("fișierul nu există: {}", f.display())))?)?);
            }
            let reach = pelicula_core::track::reach(&all)?;
            let max = reach.first().copied().unwrap_or(0).max(1);
            println!("{}", tr!("{} cititori, ghid „{}”", all.len(), all[0].ghid));
            for (i, n) in reach.iter().enumerate() {
                println!("{:>3} {:>4}  {}", i + 1, n, "#".repeat(n * 40 / max));
            }
        }
        Cmd::GuideHeal { vechi, nou, de, pana, raport, origin, langs } => {
            use pelicula_core::heal::Pick;
            let ff = ffmpeg::locate(&settings)?;
            let (ox, oy) = parse_origin(&origin)?;
            let load = |item: &str| -> Result<(PathBuf, pelicula_core::guide::RenderedSet)> {
                let src = resolve_item(item)?;
                let (c, k) = guide_events(&src)?;
                let r = pelicula_core::guide::render_steps(&ff, &src, &c, &k, (ox, oy), &langs)?;
                Ok((src, r))
            };
            let from = match (de, &raport) {
                (Some(n), _) if n >= 1 => n - 1,
                (Some(_), _) => bail!("{}", tr!("pașii se numără de la 1")),
                (None, Some(r)) => {
                    let v: serde_json::Value =
                        serde_json::from_slice(&std::fs::read(r).map_err(|_| anyhow!("{}", tr!("fișierul nu există: {}", r.display())))?)?;
                    v["prima_abatere"].as_u64().filter(|n| *n >= 1).ok_or_else(|| anyhow!("{}", tr!("raportul nu arată nicio abatere")))? as usize - 1
                }
                (None, None) => bail!("{}", tr!("dați --de sau --raport")),
            };
            let ((osrc, old), (_, new)) = (load(&vechi)?, load(&nou)?);
            let h = pelicula_core::heal::merge(&old.steps, &new.steps, from, pana.map(|p| p.saturating_sub(1)))?;
            let rendered: Vec<pelicula_core::guide::Rendered> = h
                .picks
                .iter()
                .map(|p| {
                    let r = match p {
                        Pick::Old(i) => &old.rendered[*i],
                        Pick::New(j) => &new.rendered[*j],
                    };
                    pelicula_core::guide::Rendered { text: r.text.clone(), image: r.image.clone() }
                })
                .collect();
            let title = osrc.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
            let dst = pelicula_core::post::derived(&osrc, "ghid-reparat", "html");
            pelicula_core::config::write_atomic(&dst, pelicula_core::guide::html(&title, &rendered).as_bytes())?;
            pelicula_core::config::restrict(&dst);
            eprintln!("{}", tr!("pașii vechi {}–{} înlocuiți cu {} pași noi", h.replaced.0 + 1, h.replaced.1 + 1, new.steps.len()));
            finish(dst, &settings)?
        }
        Cmd::CosignKey { fisier } => {
            let pubk = pelicula_core::cosign::new_key(&fisier)?;
            eprintln!("{}", tr!("păstrați fișierul-cheie secret; trimiteți celorlalți doar cheia publică"));
            println!("{pubk}");
        }
        Cmd::Cosign { item, key, name } => {
            let src = resolve_item(&item)?;
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            println!("{}", pelicula_core::cosign::approve(&src, &pelicula_core::cosign::load_key(&key)?, &name, now)?.display());
        }
        Cmd::VerifyCosign { item, prag, chei } => {
            let o = pelicula_core::cosign::check(&resolve_item(&item)?, &chei)?;
            for (n, k) in &o.valid {
                println!("{}", tr!("aprobat de {} ({}…)", n, &k[..16.min(k.len())]));
            }
            if o.modified {
                bail!("{}", tr!("fișierul s-a schimbat după aprobări"));
            }
            if o.rejected > 0 {
                eprintln!("{}", tr!("{} aprobări respinse (stricate sau de la chei neîncrezute)", o.rejected));
            }
            if o.valid.len() < prag {
                bail!("{}", tr!("sunt {} aprobări valide, se cer cel puțin {}", o.valid.len(), prag));
            }
            println!("{}", tr!("prag atins: {} aprobări valide din {} cerute", o.valid.len(), prag));
        }
        Cmd::Dub { item, langs, origin, ocr } => {
            let src = resolve_item(&item)?;
            let ff = ffmpeg::locate(&settings)?;
            let (ox, oy) = origin
                .split_once(',')
                .and_then(|(a, b)| Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?)))
                .ok_or_else(|| anyhow!("{}", tr!("origine invalidă „{}”; forma este X,Y", origin)))?;
            let (clicks, keys) = guide_events(&src)?;
            let steps = pelicula_core::guide::step_labels(&ff, &src, &clicks, &keys, (ox, oy), &ocr)?;
            let r = pelicula_core::dub::pack(&ff, &src, &steps, &langs)?;
            for m in &r.made {
                match (&m.video, &m.no_voice) {
                    (Some(_), _) => println!("{}", tr!("{}: subtitrări și voce", m.lang)),
                    (None, why) => println!("{}", tr!("{}: doar subtitrări ({})", m.lang, why.clone().unwrap_or_default())),
                }
            }
            println!("{}", r.dir.display());
        }
        Cmd::Zoom { item, zoom, hold, origin, voice } => {
            let src = resolve_item(&item)?;
            let (ox, oy) = origin
                .split_once(',')
                .and_then(|(a, b)| Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?)))
                .ok_or_else(|| anyhow!("{}", tr!("origine invalidă „{}”; forma este X,Y", origin)))?;
            let events = pelicula_input::load(&events_path(&src))?;
            let pick = |want_move: bool| -> Vec<pelicula_core::zoom::Click> {
                events
                    .iter()
                    .filter_map(|e| match e.kind {
                        pelicula_input::InputKind::Click { x, y, .. } if !want_move => {
                            Some(pelicula_core::zoom::Click { t: e.t_ms as f64 / 1000.0, x: x as f64 - ox, y: y as f64 - oy })
                        }
                        pelicula_input::InputKind::Move { x, y } if want_move => {
                            Some(pelicula_core::zoom::Click { t: e.t_ms as f64 / 1000.0, x: x as f64 - ox, y: y as f64 - oy })
                        }
                        _ => None,
                    })
                    .collect()
            };
            let (mut clicks, moves) = (pick(false), pick(true));
            if voice {
                // Pentru fiecare „aici” rostit: ultima poziție cunoscută a cursorului până atunci.
                let cues = pelicula_core::textedit::cue_times(&pelicula_core::textedit::load_words(&src)?);
                let mut pos: Vec<&pelicula_core::zoom::Click> = clicks.iter().chain(moves.iter()).collect();
                pos.sort_by(|a, b| a.t.total_cmp(&b.t));
                let extra: Vec<pelicula_core::zoom::Click> =
                    cues.iter().filter_map(|&t| pos.iter().rev().find(|p| p.t <= t).map(|p| pelicula_core::zoom::Click { t, x: p.x, y: p.y })).collect();
                eprintln!("{}", tr!("semnale vocale cu poziția cursorului: {}", extra.len()));
                clicks.extend(extra);
                clicks.sort_by(|a, b| a.t.total_cmp(&b.t));
            }
            let o = pelicula_core::zoom::Options { zoom: zoom.clamp(1.2, 4.0), hold: hold.clamp(0.5, 10.0), ..Default::default() };
            let r = pelicula_core::zoom::apply(&ffmpeg::locate(&settings)?, &src, &clicks, &moves, &o)?;
            eprintln!("{}", tr!("clicuri urmărite: {}", r.clicks));
            finish(r.dst, &settings)?
        }
        Cmd::Cut { item, keep } => {
            let mut ranges = Vec::new();
            for k in &keep {
                let Some((a, b)) = k.split_once('-').and_then(|(a, b)| Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?))) else {
                    bail!("{}", tr!("interval invalid „{}”; forma este ÎNCEPUT-SFÂRȘIT, în secunde", k))
                };
                ranges.push((a, b));
            }
            finish(post::cut(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, &ranges)?, &settings)?
        }
        Cmd::Silence { item, db, min } => {
            match post::remove_silence(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, db.clamp(-90.0, -10.0), min.clamp(0.2, 30.0))? {
                Some((out, kept)) => {
                    eprintln!("{}", tr!("a rămas {} s", format!("{kept:.1}")));
                    finish(out, &settings)?
                }
                None => eprintln!("{}", tr!("nu am găsit pauze de scos")),
            }
        }
        Cmd::Chapters { item, threshold, min_gap, max } => {
            match pelicula_core::chapters::apply(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, threshold, min_gap, max.clamp(2, 100))? {
                Some(c) => {
                    eprintln!("{}", tr!("capitole create: {}", c.starts.len()));
                    finish(c.dst, &settings)?
                }
                None => eprintln!("{}", tr!("nu am găsit unde să împart clipul în capitole")),
            }
        }
        Cmd::Reframe { item, ratio } => finish(post::reframe(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, &ratio)?, &settings)?,
        Cmd::Pair { minutes, max_mib, port } => {
            let p = pelicula_core::pair::Pair::start(&settings, true, port, minutes, max_mib)?;
            eprintln!("{}", tr!("Rețea locală, HTTP simplu: folosiți doar o rețea de încredere. Ctrl+C oprește sesiunea."));
            println!("{}", pelicula_core::qr::to_terminal(&p.url)?);
            println!("{}", p.url);
            let stop = Arc::new(AtomicBool::new(false));
            {
                let f = stop.clone();
                ctrlc::set_handler(move || f.store(true, Ordering::SeqCst)).ok();
            }
            let mut shown = 0;
            while !stop.load(Ordering::SeqCst) && !p.finished() {
                std::thread::sleep(Duration::from_millis(300));
                let got = p.received();
                for f in got.iter().skip(shown) {
                    let dur = ffmpeg::locate(&settings).ok().and_then(|ff| ffmpeg::probe_duration(&ff, f));
                    let id = Library::open_default().add(f, dur)?;
                    println!("{}", f.display());
                    eprintln!("{}", tr!("Adăugat în bibliotecă: {}", id));
                }
                shown = got.len();
            }
            p.stop();
        }
        Cmd::Gif { item, fps, width } => finish(post::to_gif(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, fps, width)?, &settings)?,
        Cmd::Convert { item, format } => finish(post::convert(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, &format)?, &settings)?,
        Cmd::Qr { text, out } => match out {
            Some(path) => {
                screenshot::save(&pelicula_core::qr::to_image(&text, 8)?, &path)?;
                println!("{}", path.display());
            }
            None => print!("{}", pelicula_core::qr::to_terminal(&text)?),
        },
        Cmd::Blur { item, region } => finish(post::blur_region(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, parse_region(&region)?)?, &settings)?,
        Cmd::Watermark { item, image, opacity } => finish(post::watermark(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, &image, opacity)?, &settings)?,
        Cmd::Subtitles { item, subs } => {
            let src = resolve_item(&item)?;
            let subs = subs.unwrap_or_else(|| src.with_extension("vtt"));
            finish(post::burn_subtitles(&ffmpeg::locate(&settings)?, &src, &subs)?, &settings)?
        }
        Cmd::AudioFix { item, no_denoise, no_normalize } => {
            finish(post::audio_fix(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, !no_denoise, !no_normalize)?, &settings)?
        }
        Cmd::Frame { item, padding, color } => finish(post::frame(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, padding, &color)?, &settings)?,
        Cmd::Join { items } => {
            let parts = items.iter().map(|i| resolve_item(i)).collect::<Result<Vec<_>>>()?;
            finish(post::join(&ffmpeg::locate(&settings)?, &parts)?, &settings)?
        }
        Cmd::Beautify { image, padding, radius, color, out } => {
            let img = image::open(&image)?.to_rgba8();
            let done = annotate::beautify(&img, padding, radius, post::parse_hex_color(&color)?, true);
            let path = out.unwrap_or_else(|| post::derived(&image, "incadrat", "png"));
            screenshot::save(&done, &path)?;
            println!("{}", path.display());
        }
        Cmd::Audio { item } => finish(post::extract_audio(&ffmpeg::locate(&settings)?, &resolve_item(&item)?)?, &settings)?,
        Cmd::Speed { item, factor } => finish(post::speed(&ffmpeg::locate(&settings)?, &resolve_item(&item)?, factor)?, &settings)?,
        Cmd::Transcribe { item, language } => {
            let vtt = post::transcribe(&settings, &ffmpeg::locate(&settings)?, &resolve_item(&item)?, &language)?;
            println!("{}", vtt.display());
        }
        Cmd::Words { item, language } => {
            let src = resolve_item(&item)?;
            let w = pelicula_core::textedit::transcribe_words(&settings, &ffmpeg::locate(&settings)?, &src, &language)?;
            eprintln!("{}", tr!("{} cuvinte; editați fișierul și rulați `pelicula edit-text`", w.len()));
            println!("{}", pelicula_core::textedit::text_path(&src).display());
        }
        Cmd::EditText { item, text, fillers } => {
            use pelicula_core::textedit as te;
            let src = resolve_item(&item)?;
            let words = te::load_words(&src)?;
            let mut removed = vec![false; words.len()];
            if let Some(path) = text.or_else(|| Some(te::text_path(&src)).filter(|p| p.is_file() && !fillers)) {
                let edited = std::fs::read_to_string(&path)?;
                removed = te::removed_from_edit(&words, &edited)?;
            }
            if fillers {
                for (r, f) in removed.iter_mut().zip(te::fillers(&words)) {
                    *r |= f;
                }
            }
            let r = te::apply(&ffmpeg::locate(&settings)?, &src, &words, &removed)?;
            eprintln!("{}", tr!("{} cuvinte scoase; {} segmente păstrate", r.removed_words, r.kept.len()));
            finish(r.dst, &settings)?
        }
        Cmd::Index { item, every, langs } => {
            let src = resolve_item(&item)?;
            let idx = pelicula_core::search::build(&ffmpeg::locate(&settings)?, &src, every, &langs)?;
            eprintln!("{}", tr!("indexate {} cadre cu text", idx.frames.len()));
            println!("{}", pelicula_core::search::index_path(&src).display());
        }
        Cmd::Find { query, dir } => {
            let dir = dir.unwrap_or_else(|| settings.output_dir.clone());
            let hits = pelicula_core::search::find(&dir, &query)?;
            if hits.is_empty() {
                eprintln!("{}", tr!("nicio potrivire (clipurile trebuie indexate mai întâi cu `pelicula index`)"));
            }
            for h in hits {
                println!("{}  {}  {}", h.video, pelicula_core::search::stamp(h.t), h.context);
            }
        }
        Cmd::Sign { item, steps } => {
            let src = resolve_item(&item)?;
            println!("{}", pelicula_core::provenance::sign(&src, &steps)?.display());
        }
        Cmd::Seal { item, block_kib } => {
            let src = resolve_item(&item)?;
            println!("{}", pelicula_core::chain::seal(&src, block_kib.saturating_mul(1024))?.display());
        }
        Cmd::Anchor { item, tsa } => {
            println!("{}", pelicula_core::anchor::anchor(&resolve_item(&item)?, &tsa)?.display());
        }
        Cmd::VerifyAnchor { item, ca } => {
            let r = pelicula_core::anchor::check(&resolve_item(&item)?, ca.as_deref())?;
            match r.signature {
                Some(true) => println!("{}", tr!("ancora e valabilă: lanțul exista la {}; semnătura autorității verificată", r.time)),
                Some(false) => bail!("{}", tr!("semnătura autorității NU s-a verificat cu certificatele date")),
                None => println!("{}", tr!("amprenta se potrivește, ora din răspuns: {}; semnătura autorității NU s-a verificat (dați --ca)", r.time)),
            }
        }
        Cmd::VerifyChain { item } => {
            use pelicula_core::chain::Verdict;
            let (v, c) = pelicula_core::chain::verify(&resolve_item(&item)?)?;
            match v {
                Verdict::Intact => println!("{}", tr!("intact: {} blocuri, lanțul semnat se potrivește", c.lant.len())),
                Verdict::Broken { block, offset } => {
                    bail!("{}", tr!("lanț rupt: primul bloc diferit este {} (de la octetul {})", block, offset))
                }
                Verdict::Resized { expected, found } => bail!("{}", tr!("lungime schimbată: sigilat {} octeți, acum {}", expected, found)),
                Verdict::BadManifest => bail!("{}", tr!("jurnalul înlănțuit a fost alterat sau nu este valid")),
            }
        }
        Cmd::Verify { item } => {
            use pelicula_core::provenance::Verdict;
            let (v, m) = pelicula_core::provenance::verify(&resolve_item(&item)?)?;
            match v {
                Verdict::Valid => {
                    println!("{}", tr!("valid: fișierul este identic cu cel semnat de cheia {}…", &m.cheie_publica[..16.min(m.cheie_publica.len())]))
                }
                Verdict::Modified => bail!("{}", tr!("fișierul s-a schimbat după semnare")),
                Verdict::BadManifest => bail!("{}", tr!("manifestul a fost alterat sau nu este valid")),
            }
        }
        Cmd::Ticket { item, minutes, host, port, relay } => {
            let src = resolve_item(&item)?;
            let o = match relay {
                Some(r) => pelicula_core::ticket::offer_via_relay(&src, r)?,
                None => pelicula_core::ticket::offer(&src, host, port)?,
            };
            println!("{}", o.ticket.render());
            eprintln!("{}", tr!("Oferta e deschisă {} min, pentru o singură descărcare. Ctrl+C o închide.", minutes.clamp(1, 240)));
            if o.serve(std::time::Duration::from_secs(minutes.clamp(1, 240) * 60))? {
                eprintln!("{}", tr!("transfer încheiat"));
            } else {
                eprintln!("{}", tr!("oferta a expirat fără transfer"));
            }
        }
        Cmd::Relay { port } => {
            let l = std::net::TcpListener::bind(("0.0.0.0", port))?;
            eprintln!("{}", tr!("Releu pe portul {} (Ctrl+C îl oprește).", l.local_addr()?.port()));
            pelicula_core::relay::run(l, None)?;
        }
        Cmd::Fetch { ticket, dest, name } => {
            let t = pelicula_core::ticket::Ticket::parse(&ticket)?;
            let p = pelicula_core::ticket::fetch(&t, &dest, &name)?;
            println!("{}", p.display());
        }
        Cmd::Encrypt { item, keep } => {
            let src = resolve_item(&item)?;
            let dst = PathBuf::from(format!("{}.pelicula", src.display()));
            if dst.exists() {
                bail!("{}", tr!("{} există deja", dst.display()));
            }
            let pass = password("")?;
            if std::env::var("PELICULA_PASSWORD").map(|p| p.is_empty()).unwrap_or(true) {
                // Parolă tastată: se cere a doua oară, fiindcă o greșeală ar face fișierul irecuperabil.
                eprint!("Din nou, pentru confirmare. ");
                if password("")? != pass {
                    bail!("{}", tr!("parolele nu coincid; nu am criptat nimic"));
                }
            }
            crypto::encrypt_file(&src, &dst, &pass)?;
            Library::open_default().relocate(&src, &dst, true)?;
            if !keep {
                std::fs::remove_file(&src)?;
            }
            println!("{}", dst.display());
        }
        Cmd::Decrypt { path } => {
            let name = path.to_string_lossy();
            let dst = PathBuf::from(name.strip_suffix(".pelicula").map(|s| s.to_string()).unwrap_or_else(|| format!("{name}.decriptat")));
            if dst.exists() {
                bail!("{}", tr!("{} există deja", dst.display()));
            }
            crypto::decrypt_file(&path, &dst, &password("")?)?;
            pelicula_core::config::restrict(&dst);
            Library::open_default().relocate(&path, &dst, false)?;
            println!("{}", dst.display());
        }
        Cmd::Share { item, hours, password: pass, title, max_views, no_download, qr } => {
            // O parolă dată ca argument se vede în lista de procese: se preferă variabila de mediu.
            let pass = if pass == "-" { password("")? } else { pass };
            let opts = share::LinkOptions { title, expires_hours: hours, password: pass, max_views, no_download };
            make_link(&settings, &resolve_item(&item)?, &opts, qr)?
        }
        Cmd::Ocr { image, langs } => {
            let langs = if langs.is_empty() { vec!["eng".to_string()] } else { langs };
            // Imaginea trece prin aceeași pregătire ca în interfață (inversare pe fond închis, mărire).
            let img = image::open(&image)?.to_rgba8();
            println!("{}", pelicula_extras::ocr_image(&img, &langs)?);
        }
        Cmd::ScrollShot { region, frames, clicks, settle_ms, out } => {
            let r = parse_region(&region)?;
            let display = screens::effective_display(&settings.display);
            let grabber = pelicula_native::Grabber::open(&display)?;
            let grab = || -> Result<image::RgbaImage> {
                let f = grabber.grab(Some((r.x, r.y, r.w, r.h)))?;
                image::RgbaImage::from_raw(f.width, f.height, f.rgba).ok_or_else(|| anyhow!("{}", tr!("cadru invalid")))
            };
            let (cx, cy) = (r.x + r.w as i32 / 2, r.y + r.h as i32 / 2);
            let scroll = || pelicula_extras::x11_scroll(&display, cx, cy, clicks);
            let (img, report) = pelicula_extras::capture_scrolling(grab, scroll, frames.clamp(2, 200), Duration::from_millis(settle_ms))?;
            for w in &report.warnings {
                eprintln!("{}", tr!("Atenție: {}", w));
            }
            let path = match out {
                Some(p) => p,
                None => settings.new_output_path("derulare", "png")?,
            };
            screenshot::save(&img, &path)?;
            Library::open_default().add(&path, None)?;
            eprintln!("{}", tr!("{} cadre, {}×{} px", report.frames, report.width, report.height));
            println!("{}", path.display());
        }
        Cmd::Highlight { item, events } => {
            let src = resolve_item(&item)?;
            let events = events.unwrap_or_else(|| events_path(&src));
            let ev = pelicula_input::load(&events)?;
            let out = burn_highlights(&ffmpeg::locate(&settings)?, &src, &ev, (0, 0))?;
            finish(out, &settings)?
        }
        Cmd::Serve { tls } => {
            let identity = if tls || settings.share_tls { Some(share::tls_identity()?) } else { None };
            let server = share::Server::start_with(share::Store::open_default(), settings.share_port, settings.share_lan, identity.as_ref())?;
            eprintln!("{}", tr!("Server de partajare la {} (Ctrl+C oprește).", server.base_url()));
            if let Some(fp) = &server.fingerprint {
                eprintln!("{}", tr!("HTTPS cu certificat autosemnat: browserul va cere o confirmare la prima deschidere."));
                eprintln!("{}", tr!("Amprenta SHA-256 de comparat: {}", fp));
                if !settings.share_tls {
                    eprintln!("{}", tr!("Notă: linkurile tipărite de `pelicula share` încep cu https:// doar dacă puneți \"share_tls\": true în setări."));
                }
            }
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
                    "{}",
                    tr!(
                        "{}  {}  vizionări: {}  vizitatori: {}  timp: {}{}{}",
                        share::link_url(&base, &l.token),
                        l.title,
                        st.views,
                        st.visitors,
                        fmt_secs(st.total_seconds),
                        if l.password_hash.is_some() { "  🔒" } else { "" },
                        if l.is_active() { "" } else { "  (retras/expirat)" }
                    )
                );
            }
        }
        Cmd::Stats { token } => {
            let store = share::Store::open_default();
            let link = store.links().into_iter().find(|l| l.token.starts_with(&token)).ok_or_else(|| anyhow!("{}", tr!("link necunoscut")))?;
            println!("{} — {}", link.title, link.path.display());
            for v in store.views(&link.token) {
                println!("{}  {}  {}  {}", v.at.format("%Y-%m-%d %H:%M:%S"), v.ip, fmt_secs(v.seconds as u64), v.agent);
            }
            match store.retention(&link.token) {
                Some(r) => {
                    println!("{}", tr!("Curba de reținere (intervale de {} s, {} vizionări):", share::BUCKET_SECS, r.views));
                    for (i, c) in r.counts.iter().enumerate() {
                        let pct = c * 100 / r.views.max(1);
                        println!("{:>6}  {:<20} {}%", fmt_secs(i as u64 * u64::from(share::BUCKET_SECS)), "#".repeat(pct / 5), pct);
                    }
                }
                None => eprintln!("{}", tr!("curba de reținere apare de la {} vizionări (sub prag nu se arată)", share::RETENTION_MIN_VIEWS)),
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
        Cmd::CheckUpdate => check_update()?,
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

/// `pelicula check-update`: singurul moment în care PELICULA întreabă un server străin, și numai la cerere.
fn check_update() -> Result<()> {
    use pelicula_core::update::{self, Outcome};
    let lang = pelicula_core::msg::language();
    eprintln!("{}", tr!("Se contactează {}; serverul vede adresa ta IP. Nu se descarcă și nu se instalează nimic.", update::HOST));
    match update::check(pelicula_core::VERSION)? {
        Outcome::Latest => println!("{}", pelicula_core::i18n::t(lang, "update_latest")),
        Outcome::Newer(v) => println!("{} {v}\n{}", pelicula_core::i18n::t(lang, "update_newer"), update::RELEASES_PAGE),
    }
    Ok(())
}

fn doctor(settings: &Settings) {
    println!("{}", tr!("PELICULA {}", pelicula_core::VERSION));
    println!("{}", tr!("Date: {}", pelicula_core::config::data_dir().display()));
    match ffmpeg::locate(settings) {
        Ok(f) => {
            println!("{}", tr!("FFmpeg: {}", f.display()));
            let enc = ffmpeg::probe_encoders(&f);
            for name in ["libx264", "libvpx-vp9", "h264_nvenc", "h264_qsv", "h264_videotoolbox", "libopenh264", "mpeg4", "aac", "libopus"] {
                println!("  {} {name}", if enc.contains(name) { "✔" } else { "—" });
            }
            let codec = ffmpeg::resolve_codec(settings.encoder, settings.container, &enc);
            println!("{}", tr!("Codec video ales: {}", codec.ffmpeg_name()));
            let mons = screens::list_monitors(Os::current(), &settings.display, Some(&f));
            println!("{}", tr!("Monitoare găsite: {}", mons.len()));
        }
        Err(e) => println!("{}", tr!("FFmpeg: LIPSEȘTE — {}", e)),
    }
    if cfg!(target_os = "linux") {
        println!("{}", tr!("Afișaj X11: {}", screens::effective_display(&settings.display)));
        if screens::is_wayland() {
            println!("{}", tr!("ATENȚIE: sesiune Wayland — captura X11 nu vede ferestrele native Wayland."));
        }
    }
    if pelicula_wayland::session_from_env() == pelicula_wayland::SessionKind::Wayland {
        println!("{}", tr!("Wayland (captura prin portal: `pelicula record --wayland`, construcție cu --features wayland):"));
        for line in pelicula_wayland::diagnose(&pelicula_wayland::probe_system()) {
            println!("  {line}");
        }
    }
    println!("{}", tr!("OCR (tesseract): {}", if pelicula_extras::ocr_available() { "disponibil" } else { "lipsește (opțional)" }));
    println!(
        "{}",
        tr!("Transcriere: {}", if settings.whisper_bin.is_some() && settings.whisper_model.is_some() { "configurată" } else { "neconfigurată (opțional)" })
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cu `PELICULA_DUMP_HELP=cale` scrie textele de ajutor (pentru unealta de traducere); fără, doar verifică.
    #[test]
    fn help_strings_are_collected() {
        // enumul de comenzi a crescut: clap construiește arborele recursiv, iar firul de test are doar 2 MiB de stivă
        std::thread::Builder::new()
            .stack_size(16 << 20)
            .spawn(|| {
                let mut v = Vec::new();
                help_strings(&Cli::command(), &mut v);
                assert!(v.len() > 40, "{}", v.len());
                if let Ok(path) = std::env::var("PELICULA_DUMP_HELP") {
                    std::fs::write(path, serde_json::to_string(&v).unwrap()).unwrap();
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn schedule_and_region_parsing() {
        assert_eq!(secs_until("14:30", 14 * 3600).unwrap(), 1800);
        assert_eq!(secs_until("00:05", 23 * 3600 + 3540).unwrap(), 360, "trece în ziua următoare");
        assert!(secs_until("25:00", 0).is_err() && secs_until("acum", 0).is_err());
        assert_eq!(parse_region("10,20,640x480").unwrap(), Rect { x: 10, y: 20, w: 640, h: 480 });
        assert!(parse_region("10,20,1x1").is_err() && parse_region("zona").is_err());
    }
}
