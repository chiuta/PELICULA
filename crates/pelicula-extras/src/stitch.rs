// SPDX-License-Identifier: Apache-2.0
//! Lipirea cadrelor unei capturi cu derulare într-o singură imagine înaltă.
//!
//! Algoritm (gândit de la zero):
//! 1. fiecare rând de pixeli primește o semnătură formată din câteva sume de control, câte una pe segment
//!    orizontal; două rânduri „se potrivesc” dacă diferă în cel mult câteva segmente (astfel un cursor care
//!    clipește sau cursorul barei de derulare, aflate într-o coloană îngustă, nu strică potrivirea);
//! 2. benzile fixe (antet lipicios sus, subsol jos) sunt rândurile care rămân pe loc în toate perechile de cadre
//!    consecutive care nu sunt duplicate;
//! 3. pentru fiecare pereche se caută deplasarea verticală `d` pentru care cele mai multe rânduri din zona
//!    derulabilă se suprapun; candidații sunt apoi verificați pixel cu pixel;
//! 4. din fiecare cadru se adaugă doar rândurile noi; dacă nu se găsește nicio suprapunere, se adaugă toată zona
//!    derulabilă și se consemnează un avertisment.

use anyhow::{bail, Result};
use image::RgbaImage;
#[allow(unused_imports)]
use pelicula_msg::tr;

/// Înălțimea maximă a imaginii rezultate, în pixeli.
pub const MAX_OUTPUT_HEIGHT: u32 = 60_000;

/// Numărul maxim de segmente orizontale ale semnăturii unui rând.
const MAX_SEGMENTS: usize = 16;
/// Proporția minimă de rânduri potrivite pentru ca o deplasare să fie luată în calcul.
const MIN_ROW_RATIO: f64 = 0.90;
/// Proporția maximă de pixeli diferiți acceptată la verificarea finală a suprapunerii.
const MAX_PIXEL_DIFF: f64 = 0.03;
/// Câți candidați (cei mai buni) se verifică pixel cu pixel.
const MAX_CANDIDATES: usize = 8;

/// Rezultatul comparării a două cadre consecutive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairShift {
    /// Cadrul al doilea arată același lucru ca primul și a fost sărit.
    Duplicate,
    /// Conținutul a urcat cu atâția pixeli; s-au adăugat tot atâtea rânduri noi.
    Shift(u32),
    /// Nu s-a găsit nicio suprapunere; zona derulabilă a fost adăugată în întregime.
    NoOverlap,
}

/// Raportul unei lipiri.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StitchReport {
    /// Numărul de cadre primite.
    pub frames: usize,
    /// Înălțimea benzii fixe de sus (antet), păstrată o singură dată.
    pub header_rows: u32,
    /// Înălțimea benzii fixe de jos (subsol), păstrată o singură dată.
    pub footer_rows: u32,
    /// Câte un rezultat pentru fiecare pereche de cadre consecutive (`frames - 1` elemente).
    pub shifts: Vec<PairShift>,
    /// Avertismente în limba română (de exemplu perechi fără suprapunere).
    pub warnings: Vec<String>,
    /// Dimensiunile imaginii rezultate.
    pub width: u32,
    pub height: u32,
}

/// Semnăturile rândurilor unui cadru: `segs` valori pe rând.
struct Sigs {
    segs: usize,
    data: Vec<u64>,
}

impl Sigs {
    fn row(&self, y: usize) -> &[u64] {
        &self.data[y * self.segs..(y + 1) * self.segs]
    }
}

/// Câte segmente folosim pentru o lățime dată (cel puțin 8 pixeli pe segment).
fn segments_for(width: u32) -> usize {
    ((width as usize) / 8).clamp(1, MAX_SEGMENTS)
}

/// Câte segmente diferite se tolerează între două rânduri socotite egale.
fn tolerance_for(segs: usize) -> usize {
    segs / 8
}

fn row_sigs(img: &RgbaImage, segs: usize) -> Sigs {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let raw = img.as_raw();
    let bounds: Vec<usize> = (0..=segs).map(|k| k * w / segs).collect();
    let mut data = Vec::with_capacity(h * segs);
    for y in 0..h {
        let row = &raw[y * w * 4..(y + 1) * w * 4];
        for k in 0..segs {
            let mut hash: u64 = 0x9e37_79b9_7f4a_7c15;
            for px in row[bounds[k] * 4..bounds[k + 1] * 4].chunks_exact(4) {
                let v = u32::from_le_bytes([px[0], px[1], px[2], px[3]]) as u64;
                hash = (hash.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
            }
            data.push(hash);
        }
    }
    Sigs { segs, data }
}

fn rows_match(a: &[u64], b: &[u64], tol: usize) -> bool {
    let mut miss = 0;
    for (x, y) in a.iter().zip(b) {
        if x != y {
            miss += 1;
            if miss > tol {
                return false;
            }
        }
    }
    true
}

/// Numărul de rânduri aflate pe aceeași poziție care se potrivesc în două cadre.
fn same_position_matches(a: &Sigs, b: &Sigs, h: usize, tol: usize) -> usize {
    (0..h).filter(|&y| rows_match(a.row(y), b.row(y), tol)).count()
}

/// Adevărat dacă două cadre arată același lucru, ignorând zgomotul dintr-o coloană îngustă.
pub(crate) fn frames_equivalent(a: &RgbaImage, b: &RgbaImage) -> bool {
    if a.dimensions() != b.dimensions() {
        return false;
    }
    if a.as_raw() == b.as_raw() {
        return true;
    }
    let segs = segments_for(a.width());
    let tol = tolerance_for(segs);
    if tol == 0 {
        return false;
    }
    let h = a.height() as usize;
    let (sa, sb) = (row_sigs(a, segs), row_sigs(b, segs));
    same_position_matches(&sa, &sb, h, tol) == h && pixel_diff_ok(a, b, 0, 0, h)
}

/// Verifică pixel cu pixel că `rows` rânduri din `a` (de la `ya`) și din `b` (de la `yb`) coincid, cu excepția
/// unei proporții mici de pixeli.
fn pixel_diff_ok(a: &RgbaImage, b: &RgbaImage, ya: usize, yb: usize, rows: usize) -> bool {
    let w = a.width() as usize;
    let (ra, rb) = (a.as_raw(), b.as_raw());
    let limit = ((rows * w) as f64 * MAX_PIXEL_DIFF) as usize;
    let mut diff = 0usize;
    for y in 0..rows {
        let sa = &ra[(ya + y) * w * 4..(ya + y + 1) * w * 4];
        let sb = &rb[(yb + y) * w * 4..(yb + y + 1) * w * 4];
        if sa != sb {
            diff += sa.chunks_exact(4).zip(sb.chunks_exact(4)).filter(|(p, q)| p != q).count();
            if diff > limit {
                return false;
            }
        }
    }
    true
}

/// Caută deplasarea verticală dintre două cadre în zona derulabilă `[top, bot)`.
/// Întoarce `Some(0)` pentru cadre echivalente și `None` dacă nu există o suprapunere credibilă.
fn find_shift(a: &RgbaImage, b: &RgbaImage, sa: &Sigs, sb: &Sigs, top: usize, bot: usize, tol: usize) -> Option<usize> {
    let region = bot - top;
    let min_overlap = (region / 40).max(4).min(region);
    // (rânduri potrivite, deplasare)
    let mut cands: Vec<(usize, usize)> = Vec::new();
    for d in 0..=(region - min_overlap) {
        let overlap = region - d;
        let need = (overlap as f64 * MIN_ROW_RATIO).ceil() as usize;
        let mut matched = 0usize;
        for y in 0..overlap {
            if rows_match(sa.row(top + y + d), sb.row(top + y), tol) {
                matched += 1;
            } else if matched + (overlap - y - 1) < need {
                break;
            }
        }
        if matched >= need {
            cands.push((matched, d));
        }
    }
    // Cele mai multe rânduri potrivite întâi; la egalitate, suprapunerea mai scurtă (proporție mai mare).
    cands.sort_by(|x, y| y.0.cmp(&x.0).then(y.1.cmp(&x.1)));
    for &(_, d) in cands.iter().take(MAX_CANDIDATES) {
        let overlap = region - d;
        if d > 0 {
            // O suprapunere formată doar din rânduri identice între ele (de pildă fond alb) nu dovedește nimic.
            let first = sb.row(top);
            if (1..overlap).all(|y| sb.row(top + y) == first) {
                continue;
            }
        }
        if pixel_diff_ok(a, b, top + d, top, overlap) {
            return Some(d);
        }
    }
    None
}

/// Lipește cadrele și întoarce doar imaginea. Vezi [`stitch_with_report`].
pub fn stitch(frames: &[RgbaImage]) -> Result<RgbaImage> {
    stitch_with_report(frames).map(|(img, _)| img)
}

/// Lipește capturi succesive ale aceleiași ferestre, făcute în timp ce conținutul se derulează în jos, într-o
/// singură imagine înaltă; întoarce și raportul cu deplasările găsite și eventualele avertismente.
pub fn stitch_with_report(frames: &[RgbaImage]) -> Result<(RgbaImage, StitchReport)> {
    let Some(first) = frames.first() else { bail!("{}", tr!("nu există niciun cadru de lipit")) };
    let (w, h) = first.dimensions();
    if w == 0 || h == 0 {
        bail!("{}", tr!("cadrele au dimensiune zero"));
    }
    for (i, f) in frames.iter().enumerate() {
        if f.dimensions() != (w, h) {
            bail!(
                "{}",
                tr!("cadrul {} are {}x{}, dar primul cadru are {}x{}; toate cadrele trebuie să aibă aceeași dimensiune", i + 1, f.width(), f.height(), w, h)
            );
        }
    }
    let hu = h as usize;
    let segs = segments_for(w);
    let tol = tolerance_for(segs);
    let sigs: Vec<Sigs> = frames.iter().map(|f| row_sigs(f, segs)).collect();

    // 1. Perechi duplicate și benzi fixe.
    let mut dup = vec![false; frames.len().saturating_sub(1)];
    let (mut top, mut bottom) = (hu, hu);
    for i in 0..dup.len() {
        let (a, b) = (&sigs[i], &sigs[i + 1]);
        if frames[i].as_raw() == frames[i + 1].as_raw() || (same_position_matches(a, b, hu, tol) == hu && pixel_diff_ok(&frames[i], &frames[i + 1], 0, 0, hu)) {
            dup[i] = true;
            continue;
        }
        top = top.min((0..hu).take_while(|&y| rows_match(a.row(y), b.row(y), tol)).count());
        bottom = bottom.min((0..hu).rev().take_while(|&y| rows_match(a.row(y), b.row(y), tol)).count());
    }
    let mut report = StitchReport { frames: frames.len(), width: w, ..Default::default() };
    if dup.iter().all(|&d| d) {
        // Un singur cadru sau numai duplicate: rezultatul este primul cadru.
        report.shifts = vec![PairShift::Duplicate; dup.len()];
        report.height = h;
        return Ok((first.clone(), report));
    }
    if top + bottom + 8 > hu {
        // Zona derulabilă ar fi prea mică pentru a fi de încredere: renunțăm la benzi.
        report.warnings.push("benzile fixe detectate ocupă aproape tot cadrul; au fost ignorate".to_string());
        top = 0;
        bottom = 0;
    }
    let bot = hu - bottom;
    let region = bot - top;
    report.header_rows = top as u32;
    report.footer_rows = bottom as u32;

    // 2. Deplasări și planul de copiere: (cadru, primul rând, numărul de rânduri).
    let mut plan: Vec<(usize, usize, usize)> = vec![(0, 0, bot)];
    let mut total = bot;
    let mut last = 0usize; // ultimul cadru folosit (cu el se compară următorul)
    for i in 1..frames.len() {
        let shift = if dup[i - 1] && last == i - 1 { Some(0) } else { find_shift(&frames[last], &frames[i], &sigs[last], &sigs[i], top, bot, tol) };
        match shift {
            Some(0) => report.shifts.push(PairShift::Duplicate),
            Some(d) => {
                report.shifts.push(PairShift::Shift(d as u32));
                plan.push((i, bot - d, d));
                total += d;
                last = i;
            }
            None => {
                report.shifts.push(PairShift::NoOverlap);
                report.warnings.push(format!("între cadrele {} și {} nu s-a găsit nicio suprapunere; cadrul {} a fost adăugat în întregime", i, i + 1, i + 1));
                plan.push((i, top, region));
                total += region;
                last = i;
            }
        }
        if total + bottom > MAX_OUTPUT_HEIGHT as usize {
            bail!("{}", tr!("imaginea lipită ar depăși înălțimea maximă de {} px (la cadrul {}); folosește mai puține cadre", MAX_OUTPUT_HEIGHT, i + 1));
        }
    }
    plan.push((last, bot, bottom));
    total += bottom;
    if total > MAX_OUTPUT_HEIGHT as usize {
        bail!("{}", tr!("imaginea lipită ar depăși înălțimea maximă de {} px; folosește mai puține cadre", MAX_OUTPUT_HEIGHT));
    }

    // 3. Copierea rândurilor.
    let stride = w as usize * 4;
    let mut out = Vec::with_capacity(total * stride);
    for (f, y0, rows) in plan {
        out.extend_from_slice(&frames[f].as_raw()[y0 * stride..(y0 + rows) * stride]);
    }
    report.height = total as u32;
    let img = RgbaImage::from_raw(w, total as u32, out).expect("dimensiunile tamponului sunt calculate mai sus");
    Ok((img, report))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use image::Rgba;

    pub(crate) struct Rng(pub u64);
    impl Rng {
        pub(crate) fn next(&mut self) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 16) as u32
        }
    }

    pub(crate) fn random_image(w: u32, h: u32, seed: u64) -> RgbaImage {
        let mut rng = Rng(seed.wrapping_mul(2).wrapping_add(0x1234_5679));
        RgbaImage::from_fn(w, h, |_, _| {
            let v = rng.next();
            Rgba([v as u8, (v >> 8) as u8, (v >> 16) as u8, 255])
        })
    }

    fn gradient_image(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| Rgba([(x * 255 / w) as u8, (y % 256) as u8, (y / 256) as u8, 255]))
    }

    fn rows(img: &RgbaImage, y0: u32, n: u32) -> RgbaImage {
        image::imageops::crop_imm(img, 0, y0, img.width(), n).to_image()
    }

    fn vcat(parts: &[&RgbaImage]) -> RgbaImage {
        let w = parts[0].width();
        let mut raw = Vec::new();
        for p in parts {
            raw.extend_from_slice(p.as_raw());
        }
        let h = (raw.len() / (w as usize * 4)) as u32;
        RgbaImage::from_raw(w, h, raw).unwrap()
    }

    /// Cadrul văzut la poziția de derulare `off`: antet + `region` rânduri din pagină + subsol.
    pub(crate) fn frame_at(page: &RgbaImage, header: &RgbaImage, footer: &RgbaImage, off: u32, region: u32) -> RgbaImage {
        vcat(&[header, &rows(page, off, region), footer])
    }

    fn empty(w: u32) -> RgbaImage {
        RgbaImage::new(w, 0)
    }

    #[test]
    fn pagina_aleatoare_cu_pasi_variabili() {
        let page = random_image(200, 1000, 1);
        let offs = [0u32, 37, 120, 121, 300, 480, 655, 800, 880];
        let frames: Vec<_> = offs.iter().map(|&o| frame_at(&page, &empty(200), &empty(200), o, 120)).collect();
        let (out, rep) = stitch_with_report(&frames).unwrap();
        // 300 -> 480 și următoarele sar peste suprapunere? Nu: pașii sunt aleși astfel încât 180 > 120 apare o dată.
        assert_eq!(rep.shifts[0], PairShift::Shift(37));
        assert_eq!(rep.shifts[1], PairShift::Shift(83));
        assert_eq!(rep.shifts[2], PairShift::Shift(1));
        assert_eq!(rep.shifts[3], PairShift::NoOverlap);
        assert_eq!(rep.header_rows + rep.footer_rows, 0);
        // Până la primul salt rezultatul este exact pagina.
        assert!(rows(&out, 0, 241) == rows(&page, 0, 241));
        assert_eq!(rep.height, out.height());
    }

    #[test]
    fn pagina_aleatoare_exacta() {
        let page = random_image(320, 2000, 2);
        let mut offs = vec![0u32];
        let mut rng = Rng(99);
        while *offs.last().unwrap() < 1700 {
            offs.push((offs.last().unwrap() + 1 + rng.next() % 280).min(1700));
        }
        let frames: Vec<_> = offs.iter().map(|&o| frame_at(&page, &empty(320), &empty(320), o, 300)).collect();
        let (out, rep) = stitch_with_report(&frames).unwrap();
        assert!(rep.warnings.is_empty(), "{:?}", rep.warnings);
        assert!(out == rows(&page, 0, offs.last().unwrap() + 300));
        let got: Vec<_> = rep.shifts.iter().map(|s| if let PairShift::Shift(d) = s { *d } else { 0 }).collect();
        let want: Vec<_> = offs.windows(2).map(|p| p[1] - p[0]).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn gradient_exact() {
        let page = gradient_image(160, 1500);
        let offs = [0u32, 150, 333, 500, 640, 900, 1100];
        let frames: Vec<_> = offs.iter().map(|&o| frame_at(&page, &empty(160), &empty(160), o, 400)).collect();
        assert!(stitch(&frames).unwrap() == page);
    }

    #[test]
    fn antet_si_subsol_pastrate_o_singura_data() {
        let page = random_image(240, 1200, 3);
        let header = random_image(240, 30, 4);
        let footer = random_image(240, 18, 5);
        let offs = [0u32, 90, 200, 201, 390, 560, 700, 880, 1000];
        let frames: Vec<_> = offs.iter().map(|&o| frame_at(&page, &header, &footer, o, 200)).collect();
        let (out, rep) = stitch_with_report(&frames).unwrap();
        assert_eq!((rep.header_rows, rep.footer_rows), (30, 18));
        assert!(rep.warnings.is_empty());
        assert!(out == vcat(&[&header, &page, &footer]));
    }

    #[test]
    fn coloana_zgomotoasa_este_tolerata() {
        let page = random_image(200, 900, 6);
        let header = random_image(200, 20, 7);
        let offs = [0u32, 70, 150, 290, 400, 520, 700];
        let mut rng = Rng(12345);
        let frames: Vec<_> = offs
            .iter()
            .map(|&o| {
                let mut f = frame_at(&page, &header, &empty(200), o, 200);
                // „bară de derulare” de 3 pixeli care se schimbă la fiecare cadru, pe toată înălțimea
                for y in 0..f.height() {
                    for x in 100..103 {
                        f.put_pixel(x, y, Rgba([rng.next() as u8, 0, 0, 255]));
                    }
                }
                f
            })
            .collect();
        let (out, rep) = stitch_with_report(&frames).unwrap();
        assert!(rep.warnings.is_empty(), "{:?}", rep.warnings);
        assert_eq!(rep.header_rows, 20);
        let want = vcat(&[&header, &page]);
        assert_eq!(out.dimensions(), want.dimensions());
        for (x, y, p) in out.enumerate_pixels() {
            if !(100..103).contains(&x) {
                assert_eq!(p, want.get_pixel(x, y), "pixel diferit la ({x},{y})");
            }
        }
    }

    #[test]
    fn cadrele_duplicate_sunt_sarite() {
        let page = random_image(128, 600, 8);
        let offs = [0u32, 0, 80, 80, 80, 210, 400, 400];
        let frames: Vec<_> = offs.iter().map(|&o| frame_at(&page, &empty(128), &empty(128), o, 200)).collect();
        let (out, rep) = stitch_with_report(&frames).unwrap();
        assert!(out == page);
        use PairShift::*;
        assert_eq!(rep.shifts, vec![Duplicate, Shift(80), Duplicate, Duplicate, Shift(130), Shift(190), Duplicate]);
    }

    #[test]
    fn numai_duplicate_sau_un_singur_cadru() {
        let f = random_image(64, 64, 9);
        assert!(stitch(std::slice::from_ref(&f)).unwrap() == f);
        let (out, rep) = stitch_with_report(&[f.clone(), f.clone(), f.clone()]).unwrap();
        assert!(out == f);
        assert_eq!(rep.shifts, vec![PairShift::Duplicate; 2]);
    }

    #[test]
    fn salt_fara_suprapunere() {
        let page = random_image(200, 800, 10);
        let offs = [0u32, 50, 400];
        let frames: Vec<_> = offs.iter().map(|&o| frame_at(&page, &empty(200), &empty(200), o, 100)).collect();
        let (out, rep) = stitch_with_report(&frames).unwrap();
        assert_eq!(rep.shifts, vec![PairShift::Shift(50), PairShift::NoOverlap]);
        assert_eq!(rep.warnings.len(), 1);
        assert!(rep.warnings[0].contains("suprapunere"));
        assert!(out == vcat(&[&rows(&page, 0, 150), &rows(&page, 400, 100)]));
    }

    #[test]
    fn fond_alb_cu_text_rar() {
        // Pagină preponderent albă, cu „rânduri de text” rare: suprapunerile albe nu trebuie să păcălească algoritmul.
        let noise = random_image(300, 1500, 11);
        let page = RgbaImage::from_fn(300, 1500, |x, y| if y % 40 < 6 && x < 200 { *noise.get_pixel(x, y) } else { Rgba([255, 255, 255, 255]) });
        let offs = [0u32, 111, 260, 415, 600, 777, 950, 1100, 1200];
        let frames: Vec<_> = offs.iter().map(|&o| frame_at(&page, &empty(300), &empty(300), o, 300)).collect();
        let (out, rep) = stitch_with_report(&frames).unwrap();
        assert!(rep.warnings.is_empty(), "{:?}", rep.warnings);
        assert!(out == page);
    }

    #[test]
    fn dimensiuni_diferite_si_lista_goala() {
        let e = stitch(&[random_image(10, 10, 1), random_image(10, 11, 1)]).map(|i| i.dimensions()).unwrap_err().to_string();
        assert!(e.contains("aceeași dimensiune"), "{e}");
        assert!(stitch(&[]).is_err());
    }

    #[test]
    fn inaltimea_maxima_este_respectata() {
        // Cadre fără nicio legătură între ele: fiecare se adaugă întreg, deci 31 x 2000 > 60 000.
        let frames: Vec<_> = (0..31).map(|i| random_image(16, 2000, 100 + i)).collect();
        let e = stitch(&frames).map(|i| i.dimensions()).unwrap_err().to_string();
        assert!(e.contains("60000"), "{e}");
    }

    #[test]
    fn semnaturi_si_toleranta() {
        assert_eq!(segments_for(1920), 16);
        assert_eq!(segments_for(40), 5);
        assert_eq!(segments_for(3), 1);
        assert_eq!(tolerance_for(16), 2);
        assert_eq!(tolerance_for(5), 0);
        assert!(rows_match(&[1, 2, 3], &[1, 9, 3], 1));
        assert!(!rows_match(&[1, 2, 3], &[1, 9, 8], 1));
    }

    /// Măsurătoare de performanță: `cargo test -p pelicula-extras --release -- --ignored --nocapture full_hd`.
    #[test]
    #[ignore]
    fn full_hd_30_de_cadre() {
        let (w, region, hh, fh) = (1920u32, 1000u32, 60u32, 20u32);
        let page = random_image(w, 16_000, 21);
        let header = random_image(w, hh, 22);
        let footer = random_image(w, fh, 23);
        let mut rng = Rng(5);
        let mut offs = vec![0u32];
        for _ in 1..30 {
            offs.push(offs.last().unwrap() + 300 + rng.next() % 200);
        }
        let frames: Vec<_> = offs.iter().map(|&o| frame_at(&page, &header, &footer, o, region)).collect();
        assert_eq!(frames[0].dimensions(), (1920, 1080));
        let t = std::time::Instant::now();
        let (out, rep) = stitch_with_report(&frames).unwrap();
        let dt = t.elapsed();
        eprintln!("lipire 30 cadre 1920x1080 -> {}x{} în {:?}", out.width(), out.height(), dt);
        assert!(rep.warnings.is_empty());
        assert!(out == vcat(&[&header, &rows(&page, 0, offs.last().unwrap() + region), &footer]));
    }
}
