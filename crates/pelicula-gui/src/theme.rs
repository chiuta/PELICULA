//! Tema „cinema” a interfeței: paletă întunecată cu accent roșu/chihlimbar, colțuri rotunde,
//! antet cu perforații de peliculă și piese desenate manual (butonul de înregistrare, bobina).

use eframe::egui::{self, epaint, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};

pub const BG: Color32 = Color32::from_rgb(12, 14, 20);
pub const PANEL: Color32 = Color32::from_rgb(18, 21, 29);
pub const CARD: Color32 = Color32::from_rgb(25, 30, 41);
pub const CARD_HI: Color32 = Color32::from_rgb(34, 41, 56);
pub const STROKE: Color32 = Color32::from_rgb(45, 54, 70);
pub const TEXT: Color32 = Color32::from_rgb(232, 236, 243);
pub const MUTED: Color32 = Color32::from_rgb(138, 149, 168);
pub const RED: Color32 = Color32::from_rgb(244, 80, 86);
pub const RED_DEEP: Color32 = Color32::from_rgb(176, 32, 48);
pub const AMBER: Color32 = Color32::from_rgb(255, 186, 73);
pub const TEAL: Color32 = Color32::from_rgb(64, 201, 190);

fn radius(r: u8) -> CornerRadius {
    CornerRadius::same(r)
}

/// Aplică tema pe tot contextul (se apelează o singură dată la pornire).
pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = PANEL;
    v.window_fill = CARD;
    v.extreme_bg_color = BG;
    v.faint_bg_color = Color32::from_rgb(21, 25, 34);
    v.code_bg_color = BG;
    v.hyperlink_color = TEAL;
    v.warn_fg_color = AMBER;
    v.error_fg_color = RED;
    v.window_corner_radius = radius(14);
    v.menu_corner_radius = radius(10);
    v.window_stroke = Stroke::new(1.0_f32, STROKE);
    v.window_shadow = epaint::Shadow { offset: [0, 10], blur: 32, spread: 2, color: Color32::from_black_alpha(150) };
    v.popup_shadow = epaint::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(130) };
    v.selection.bg_fill = RED.gamma_multiply(0.38);
    v.selection.stroke = Stroke::new(1.0_f32, RED);

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = CARD;
    w.noninteractive.weak_bg_fill = CARD;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, STROKE);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.noninteractive.corner_radius = radius(10);
    w.inactive.bg_fill = CARD_HI;
    w.inactive.weak_bg_fill = CARD_HI;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, STROKE);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.inactive.corner_radius = radius(9);
    w.hovered.bg_fill = Color32::from_rgb(46, 55, 74);
    w.hovered.weak_bg_fill = Color32::from_rgb(46, 55, 74);
    w.hovered.bg_stroke = Stroke::new(1.0_f32, RED.gamma_multiply(0.75));
    w.hovered.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    w.hovered.corner_radius = radius(9);
    w.active.bg_fill = RED_DEEP;
    w.active.weak_bg_fill = RED_DEEP;
    w.active.bg_stroke = Stroke::new(1.0_f32, RED);
    w.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    w.active.corner_radius = radius(9);
    w.open.bg_fill = CARD_HI;
    w.open.weak_bg_fill = CARD_HI;
    w.open.corner_radius = radius(9);
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(10.0, 8.0);
        s.spacing.button_padding = Vec2::new(14.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.window_margin = egui::Margin::same(16);
        s.spacing.menu_margin = egui::Margin::same(8);
        s.spacing.slider_width = 180.0;
        use egui::TextStyle::*;
        s.text_styles.insert(Heading, FontId::proportional(22.0));
        s.text_styles.insert(Body, FontId::proportional(15.0));
        s.text_styles.insert(Button, FontId::proportional(15.0));
        s.text_styles.insert(Small, FontId::proportional(12.5));
        s.text_styles.insert(Monospace, FontId::monospace(14.0));
    });
}

/// Fundal cu degrade vertical (două culori).
pub fn gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = epaint::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// Card: container cu fundal, contur subtil și colțuri rotunde.
pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, STROKE))
        .corner_radius(radius(14))
        .inner_margin(egui::Margin::same(14))
        .shadow(epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(70) })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Bobina de film: cerc cu șase orificii care se rotește cu `angle` radiani.
pub fn reel(painter: &egui::Painter, c: Pos2, r: f32, angle: f32, color: Color32) {
    painter.circle_filled(c, r, color.gamma_multiply(0.18));
    painter.circle_stroke(c, r, Stroke::new((r * 0.09).max(1.2), color));
    for i in 0..6 {
        let a = angle + i as f32 * std::f32::consts::TAU / 6.0;
        let p = c + Vec2::angled(a) * r * 0.58;
        painter.circle_filled(p, r * 0.19, BG);
        painter.circle_stroke(p, r * 0.19, Stroke::new(1.0_f32, color.gamma_multiply(0.7)));
    }
    painter.circle_filled(c, r * 0.17, color);
}

/// Antetul aplicației: degrade, marca (bobină) și cuvântul PELICULA; dedesubt, banda de film cu perforații
/// care se derulează cât timp se înregistrează. Returnează dreptunghiul rămas pentru file.
pub fn header(ui: &mut egui::Ui, recording: bool) {
    let time = ui.input(|i| i.time) as f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.0), Sense::hover());
    let p = ui.painter_at(rect);
    gradient(&p, rect, Color32::from_rgb(28, 22, 34), PANEL);
    // banda de film
    let strip = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - 12.0), rect.right_bottom());
    p.rect_filled(strip, 0.0, Color32::from_rgb(8, 9, 13));
    let step = 18.0;
    let shift = if recording { (time * 28.0) % step } else { 0.0 };
    let mut x = rect.left() - step + shift;
    while x < rect.right() {
        let hole = Rect::from_center_size(Pos2::new(x + step / 2.0, strip.center().y), Vec2::new(9.0, 5.0));
        p.rect_filled(hole, 2.0, if recording { AMBER.gamma_multiply(0.55) } else { Color32::from_rgb(46, 52, 66) });
        x += step;
    }
    // marca
    let c = Pos2::new(rect.left() + 34.0, rect.top() + 21.0);
    let angle = if recording { time * 3.0 } else { 0.3 };
    reel(&p, c, 14.0, angle, RED);
    p.text(Pos2::new(c.x + 26.0, c.y), egui::Align2::LEFT_CENTER, "PELICULA", FontId::proportional(22.0), TEXT);
    if recording {
        let pulse = 0.5 + 0.5 * (time * 5.0).sin();
        let dot = Pos2::new(rect.right() - 28.0, c.y);
        p.circle_filled(dot, 9.0 + pulse * 3.0, RED.gamma_multiply(0.25));
        p.circle_filled(dot, 6.0, RED);
    }
}

/// File ca pastile: cea activă are accent și o linie luminoasă dedesubt.
pub fn tabs<T: PartialEq + Copy>(ui: &mut egui::Ui, current: &mut T, items: &[(T, String)]) {
    ui.horizontal_wrapped(|ui| {
        for (tab, label) in items {
            let selected = *current == *tab;
            let galley = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(15.0), if selected { Color32::WHITE } else { MUTED });
            let size = galley.size() + Vec2::new(28.0, 14.0);
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
            let hot = resp.hovered();
            if selected {
                ui.painter().rect_filled(rect, radius(10), RED_DEEP);
                let top = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.center().y));
                ui.painter().rect_filled(top, CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }, Color32::from_white_alpha(22));
                ui.painter().rect_stroke(rect, radius(10), Stroke::new(1.0_f32, RED), StrokeKind::Inside);
            } else if hot {
                ui.painter().rect_filled(rect, radius(10), CARD_HI);
            }
            let pos = Pos2::new(rect.center().x - galley.size().x / 2.0, rect.center().y - galley.size().y / 2.0);
            ui.painter().galley(pos, galley, Color32::WHITE);
            if resp.clicked() {
                *current = *tab;
            }
        }
    });
}

/// Butonul principal de înregistrare: disc cu aură pulsatorie; când se înregistrează arată un pătrat de oprire
/// și o bobină care se învârte în jur. Returnează răspunsul pentru clic.
pub fn record_button(ui: &mut egui::Ui, recording: bool, label: &str) -> egui::Response {
    let time = ui.input(|i| i.time) as f32;
    let size = Vec2::new(260.0, 150.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter_at(rect);
    let c = Pos2::new(rect.center().x, rect.top() + 56.0);
    let hot = resp.hovered();
    let breathe = if recording || hot { 0.5 + 0.5 * (time * 2.6).sin() } else { 0.0 };
    // aură: cercuri cu transparență descrescătoare
    for i in 0..6 {
        let k = i as f32 / 6.0;
        let rr = 44.0 + k * (16.0 + 10.0 * breathe);
        p.circle_filled(c, rr, RED.gamma_multiply((0.16 * (1.0 - k)).max(0.0)));
    }
    if recording {
        reel(&p, c, 50.0, time * 2.4, RED);
    } else {
        p.circle_stroke(c, 47.0, Stroke::new(2.0_f32, RED.gamma_multiply(0.55 + 0.4 * breathe)));
    }
    let core = if hot { 36.0 } else { 34.0 };
    p.circle_filled(c, core, RED_DEEP);
    // luciu: un cerc mai mic, deplasat în sus
    p.circle_filled(c - Vec2::new(0.0, 4.0), core * 0.82, RED);
    if recording {
        let s = 15.0;
        p.rect_filled(Rect::from_center_size(c, Vec2::splat(s * 2.0)), 5.0, Color32::WHITE);
    } else {
        p.circle_filled(c, 11.0, Color32::WHITE);
    }
    p.text(Pos2::new(rect.center().x, rect.bottom() - 28.0), egui::Align2::CENTER_CENTER, label, FontId::proportional(20.0), TEXT);
    if recording || hot {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Cronometru mare cu licărire (aceeași cifră desenată de două ori, estompat) și punct „REC” care pulsează.
pub fn big_timer(ui: &mut egui::Ui, text: &str, label: &str, color: Color32, blinking: bool) {
    let time = ui.input(|i| i.time) as f32;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 120.0), Sense::hover());
    let p = ui.painter_at(rect);
    let cx = rect.center().x;
    let alpha = if blinking { 0.55 + 0.45 * (time * 4.0).sin().abs() } else { 1.0 };
    let dot = Pos2::new(cx - 6.0 - ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(22.0), color).size().x / 2.0, rect.top() + 18.0);
    p.circle_filled(dot, 7.0, color.gamma_multiply(alpha));
    p.text(Pos2::new(dot.x + 16.0, dot.y), egui::Align2::LEFT_CENTER, label, FontId::proportional(22.0), color);
    let font = FontId::monospace(76.0);
    let c = Pos2::new(cx, rect.top() + 76.0);
    for (dx, dy, a) in [(0.0, 3.0, 0.20), (0.0, 6.0, 0.10)] {
        p.text(c + Vec2::new(dx, dy), egui::Align2::CENTER_CENTER, text, font.clone(), color.gamma_multiply(a));
    }
    p.text(c, egui::Align2::CENTER_CENTER, text, font, TEXT);
}
