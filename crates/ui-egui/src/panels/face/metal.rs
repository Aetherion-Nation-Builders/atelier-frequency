//! What the plugin faces are made of: the faceplate's colours and type, spun-metal knobs with a line of light, and the
//! lit switches. Everything is drawn in code; nothing here knows about plugins.
//!
//! The colours are Atelier Frequency's own (its app icon's: volcanic black, ivory and ochre) and stay the same in the
//! light and dark themes, as a piece of hardware does, so they are named here and not in `theme.rs`, which is upstream's.

use egui::epaint::{Mesh, PathShape, RectShape};
use egui::{Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};

/// The faceplate.
pub const PLATE: Color32 = Color32::from_rgb(31, 27, 23);
/// A raised key on the faceplate.
pub const KEY: Color32 = Color32::from_rgb(42, 37, 32);
/// A selected part of the faceplate.
pub const LIFTED: Color32 = Color32::from_rgb(45, 40, 32);
/// The lit upper edge of a raised part.
pub const EDGE: Color32 = Color32::from_rgb(74, 66, 56);
/// A display sunk into the faceplate.
pub const WELL: Color32 = Color32::from_rgb(12, 11, 9);
/// A display's grid lines.
pub const GRID: Color32 = Color32::from_rgb(43, 38, 32);
/// Engraved text, the sun and the curve.
pub const IVORY: Color32 = Color32::from_rgb(239, 230, 210);
/// Secondary engraved text: 7:1 on the faceplate.
pub const FAINT: Color32 = Color32::from_rgb(184, 173, 152);
/// Lit parts and the waveform.
pub const OCHRE: Color32 = Color32::from_rgb(217, 164, 65);
/// Values: ochre lifted for small text.
pub const VALUE: Color32 = Color32::from_rgb(227, 180, 90);
/// A light that is off. It still reads 3:1 on what it stands on.
pub const UNLIT: Color32 = Color32::from_rgb(122, 111, 94);

/// The gauge's sweep: from seven o'clock, clockwise to five o'clock.
const START: f32 = 0.75 * std::f32::consts::PI;
const SWEEP: f32 = 1.5 * std::f32::consts::PI;

/// The family of a face's labels and values, and that of its nameplate and large readings (`fonts.rs`).
pub const LABEL_FAMILY: &str = "face-label";
pub const NAME_FAMILY: &str = "face-name";

pub fn label_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(LABEL_FAMILY.into()))
}

pub fn name_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(NAME_FAMILY.into()))
}

/// What a knob is turned from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metal {
    /// Brushed gold with a dark pointer: a face's main controls.
    Gold,
    /// Dark metal with an ivory pointer.
    Dark,
}

struct Cut {
    /// The spun cap's colours, evenly spaced around it: where light catches the turning marks.
    cap: [Color32; 8],
    ridge: Color32,
    groove: Color32,
    rim: Color32,
    pointer: Color32,
}

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const GOLD: Cut = Cut {
    cap: [c(138, 106, 44), c(240, 207, 134), c(163, 124, 51), c(111, 83, 32), c(185, 143, 63), c(246, 220, 160), c(163, 124, 51), c(106, 79, 30)],
    ridge: c(124, 97, 46),
    groove: c(44, 33, 13),
    rim: c(255, 238, 196),
    pointer: c(20, 18, 16),
};

const DARK: Cut = Cut {
    cap: [c(42, 37, 32), c(106, 96, 82), c(51, 45, 38), c(27, 24, 21), c(58, 51, 43), c(117, 106, 90), c(51, 45, 38), c(26, 23, 20)],
    ridge: c(84, 75, 63),
    groove: c(16, 14, 12),
    rim: c(150, 139, 120),
    pointer: IVORY,
};

/// The unit vector at `angle`, clockwise from three o'clock.
fn unit(angle: f32) -> Vec2 {
    vec2(angle.cos(), angle.sin())
}

/// The gauge angle at `t` of its sweep.
fn gauge(t: f32) -> f32 {
    START + SWEEP * t.clamp(0.0, 1.0)
}

/// A disc whose colour runs around it through `stops`, with a soft edge.
fn spun(p: &Painter, center: Pos2, radius: f32, stops: &[Color32; 8]) {
    const SIDES: u32 = 96;
    let feather = 0.5 / p.pixels_per_point();
    let mut mesh = Mesh::default();
    for i in 0..SIDES {
        let turn = i as f32 / SIDES as f32;
        // The first stop stands a little past twelve o'clock, so the light seems to come from above.
        let angle = (turn * 360.0 + 25.0 - 90.0).to_radians();
        let along = turn * stops.len() as f32;
        let at = along as usize % stops.len();
        let from = stops.get(at).copied().unwrap_or_default();
        let to = stops.get((at + 1) % stops.len()).copied().unwrap_or_default();
        let color = from.lerp_to_gamma(to, along.fract());
        mesh.colored_vertex(center + unit(angle) * radius * 0.05, color);
        mesh.colored_vertex(center + unit(angle) * (radius - feather), color);
        mesh.colored_vertex(center + unit(angle) * (radius + feather), Color32::TRANSPARENT);
    }
    let middle = mesh.vertices.len() as u32;
    mesh.colored_vertex(center, stops.first().copied().unwrap_or_default());
    for i in 0..SIDES {
        let (a, b) = (i * 3, (i + 1) % SIDES * 3);
        mesh.add_triangle(middle, a, b);
        for ring in 0..2 {
            mesh.add_triangle(a + ring, a + ring + 1, b + ring);
            mesh.add_triangle(b + ring, a + ring + 1, b + ring + 1);
        }
    }
    p.add(mesh);
}

/// A soft shadow under a disc, thrown downwards.
fn shadow(p: &Painter, center: Pos2, radius: f32) {
    let r = Rect::from_center_size(center + vec2(0.0, radius * 0.2), Vec2::splat(radius * 2.0));
    let round = CornerRadius::same(radius.min(255.0) as u8);
    p.add(RectShape::filled(r, round, Color32::from_black_alpha(170)).with_blur_width(radius * 0.4));
}

/// The line of light (or its unlit groove) between `from` and `to` of the gauge.
fn arc(p: &Painter, center: Pos2, radius: f32, from: f32, to: f32, stroke: Stroke) {
    let (a, b) = (gauge(from.min(to)), gauge(from.max(to)));
    let n = ((b - a) * radius / 3.0).ceil().max(1.0) as usize;
    let points = (0..=n).map(|i| center + unit(a + (b - a) * i as f32 / n as f32) * radius).collect();
    p.add(Shape::Path(PathShape::line(points, stroke)));
}

/// How a knob stands.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub metal: Metal,
    /// Where the pointer stands, 0 to 1 of the sweep.
    pub at: f32,
    /// Where the light starts: the bottom of the sweep, or its middle for a control that goes both ways.
    pub origin: f32,
    pub lit: bool,
    /// Hovered or being turned: the pointer and the light brighten.
    pub active: bool,
    /// Engraved marks around the gauge.
    pub marks: bool,
}

/// A knob filling the square `r`: its gauge, a ridged skirt that turns, and a spun cap whose light stays put.
pub fn knob(p: &Painter, r: Rect, look: Look) {
    let cut = match look.metal {
        Metal::Gold => &GOLD,
        Metal::Dark => &DARK,
    };
    let center = r.center();
    let half = r.width() / 2.0;
    let gauge_r = half * 0.83;
    if look.marks {
        for i in 0..=30 {
            let dir = unit(gauge(i as f32 / 30.0));
            let inner = if i % 5 == 0 { 0.89 } else { 0.92 };
            p.line_segment([center + dir * half * inner, center + dir * half * 0.97], Stroke::new(1.0, UNLIT));
        }
    }
    arc(p, center, gauge_r, 0.0, 1.0, Stroke::new((half * 0.075).max(2.5), WELL));
    let light = if !look.lit {
        UNLIT
    } else if look.active {
        VALUE
    } else {
        OCHRE
    };
    if (look.at - look.origin).abs() > 0.002 {
        arc(p, center, gauge_r, look.origin, look.at, Stroke::new((half * 0.05).max(1.8), light));
    }
    let skirt = half * 0.68;
    shadow(p, center, skirt);
    p.circle_filled(center, skirt, cut.groove);
    let angle = gauge(look.at);
    let ridges = (skirt * 1.1).round().clamp(28.0, 72.0) as usize;
    for i in 0..ridges {
        let dir = unit(angle + std::f32::consts::TAU * i as f32 / ridges as f32);
        p.line_segment([center + dir * skirt * 0.86, center + dir * (skirt - 0.5)], Stroke::new(1.0, cut.ridge));
    }
    let cap = skirt * 0.88;
    p.circle_filled(center, cap + 0.75, cut.groove);
    spun(p, center, cap, &cut.cap);
    // The cap's upper edge catches the light.
    let edge: Vec<Pos2> = (0..=16).map(|i| center + unit((205.0 + 130.0 * i as f32 / 16.0).to_radians()) * (cap - 0.6)).collect();
    p.add(Shape::Path(PathShape::line(edge, Stroke::new(1.0, cut.rim.gamma_multiply(0.7)))));
    let dir = unit(angle);
    let pointer = if look.active && look.metal == Metal::Dark { Color32::WHITE } else { cut.pointer };
    p.line_segment([center + dir * cap * 0.42, center + dir * cap * 0.88], Stroke::new((half * 0.06).max(2.0), pointer));
}

/// Fine horizontal brushing over a faceplate.
pub fn brushed(p: &Painter, r: Rect) {
    let line = Color32::from_rgba_unmultiplied(239, 230, 210, 4);
    let mut y = r.top().ceil();
    while y < r.bottom() {
        p.rect_filled(Rect::from_min_size(egui::pos2(r.left(), y), vec2(r.width(), 1.0)), 0.0, line);
        y += 3.0;
    }
}

/// A display sunk into the faceplate.
pub fn well(p: &Painter, r: Rect) {
    p.rect_filled(r.translate(vec2(0.0, 1.0)), 8.0, EDGE);
    p.rect_filled(r, 8.0, WELL);
}

/// A raised key with a light on it. `focus` rings it.
pub fn key(p: &Painter, r: Rect, text: &str, lit: Option<bool>, hovered: bool, focus: bool) {
    p.rect_filled(r.translate(vec2(0.0, 1.5)), 5.0, WELL);
    p.rect_filled(r, 5.0, EDGE);
    p.rect_filled(r.with_min_y(r.top() + 1.0), 5.0, if hovered { LIFTED } else { KEY });
    let galley = p.layout_no_wrap(text.to_string(), label_font(12.5), IVORY);
    let lamp = if lit.is_some() { 12.0 } else { 0.0 };
    let left = r.center().x - (galley.size().x + lamp) / 2.0;
    if let Some(on) = lit {
        let bar = Rect::from_center_size(egui::pos2(left + 2.0, r.center().y), vec2(4.0, (r.height() * 0.5).round()));
        p.rect_filled(bar, 2.0, if on { OCHRE } else { UNLIT });
    }
    p.galley(egui::pos2(left + lamp, r.center().y - galley.size().y / 2.0), galley, IVORY);
    if focus {
        focus_ring(p, r, 5.0);
    }
}

/// The ring around the control the keyboard is on.
pub fn focus_ring(p: &Painter, r: Rect, radius: f32) {
    p.rect_stroke(r.expand(2.0), radius + 2.0, Stroke::new(1.5, OCHRE), egui::StrokeKind::Outside);
}
