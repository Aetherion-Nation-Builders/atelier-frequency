//! The 7-band equalizer's face: its response with a point per band, and a column of knobs per band under it. The points
//! are upstream's response plot (`plugin_view.rs`), which keeps its dragging, keys, wheel and names for screen readers;
//! this draws over it.

use egui::{Align2, Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use soundcraft_dsp::{EqView, PluginView};

use super::controls::Edit;
use super::metal::{self, FAINT, GRID, IVORY, KEY, LIFTED, Metal, OCHRE, UNLIT, WELL};
use super::{engrave, plate, square, strip};
use crate::localization::text;

pub const WIDTH: f32 = 860.0;
const COLUMNS: f32 = 216.0;
/// The gain the graph spans each way, in dB: close in, and the bands' whole range.
const NEAR: f64 = 12.0;
const FAR: f64 = 24.0;
/// The band whose column and shape stand out before one is touched: the low mids.
const FIRST: usize = 2;

/// The engraved names of the seven bands, in the order of the equalizer's own.
const NAMES: [&str; 7] = ["HPF", "Low", "Low mid", "Mid", "High mid", "High", "LPF"];

pub fn show(edit: &mut Edit<'_>, ui: &mut Ui) {
    let Some(PluginView::Eq(view)) = edit.info.view() else { return };
    let picked_id = egui::Id::unique(("face_eq_band", edit.track.0, edit.slot));
    let near_id = egui::Id::unique(("face_eq_near", edit.track.0, edit.slot));
    let picked = ui.data(|d| d.get_temp::<usize>(picked_id)).unwrap_or(FIRST);
    // A band past the near range would sit clamped at its edge and jump when dragged, so the graph opens out for it.
    let loud = view.bands.iter().filter_map(|b| b.gain).any(|id| f64::from(edit.value(id).abs()) > NEAR);
    let near = ui.data(|d| d.get_temp::<bool>(near_id)).unwrap_or(true);
    let range = if near && !loud { NEAR } else { FAR };
    let mut next = picked;

    // Upstream's plot, unseen: what the pointer, the keyboard and screen readers work with.
    let place = Rect::from_min_size(ui.cursor().min, vec2(WIDTH, ui.available_height()));
    let mut unseen = ui.new_child(UiBuilder::new().max_rect(place).id_salt("face_eq_plot"));
    unseen.set_opacity(0.0);
    let plot = crate::panels::plugin_view::eq_view(edit.app, &mut unseen, edit.track, edit.slot, edit.info, view, edit.ins, range);
    let graph = plot.response.rect;
    ui.allocate_rect(graph, Sense::hover());
    let mut focused = None;
    let mut hovered = None;
    for (i, node) in plot.nodes.iter().enumerate() {
        let resp = &node.edit.response;
        if resp.has_focus() {
            (focused, next) = (Some(i), i);
        }
        if resp.contains_pointer() {
            hovered = Some(i);
            if ui.input(|i| i.pointer.any_down()) {
                next = i;
            }
        }
        if node.edit.events.began() || node.wheel != 0 {
            next = i;
        }
    }
    let inset = plot.nodes.first().map_or(12.0, |n| n.edit.response.rect.width() / 2.0);
    let axes = Axes { area: graph.shrink(inset), range };
    draw(edit, ui, view, graph, axes, Marks { picked, focused, hovered });

    // How far the graph spans, at its upper left where no curve or label runs.
    let zoom = Rect::from_min_size(graph.min + vec2(10.0, 10.0), vec2(104.0, 24.0));
    let resp = ui.interact(zoom, near_id.with("button"), if loud { Sense::hover() } else { Sense::click() });
    let words = crate::localized_format!("Range ±{db} dB", db = range as i32);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !loud, &words));
    metal::key(ui.painter(), zoom, &words, None, resp.hovered() && !loud, resp.has_focus());
    if resp.clicked() {
        ui.data_mut(|d| d.insert_temp(near_id, !near));
    }
    if loud {
        resp.on_hover_text(text("A band is past 12 dB, so the graph shows the whole range"));
    }

    ui.add_space(6.0);
    let r = plate(ui, vec2(WIDTH, COLUMNS));
    let lit = !edit.ins.bypass;
    let (trim, cut, gap) = (62.0, 88.0, 7.0);
    let band = (WIDTH - 2.0 * (trim + cut) - 8.0 * gap) / 5.0;
    let mut left = r.left();
    let mut column = |width: f32| {
        let c = Rect::from_min_size(pos2(left, r.top()), vec2(width, r.height()));
        left += width + gap;
        c
    };
    let input = column(trim);
    trim_column(edit, ui, input, "input_gain", lit);
    for (i, (shape, name)) in view.bands.iter().zip(NAMES).enumerate() {
        let c = column(if shape.gain.is_some() { band } else { cut });
        if ui.rect_contains_pointer(c) && ui.input(|i| i.pointer.any_pressed()) {
            next = i;
        }
        if i == picked {
            ui.painter().rect_filled(c, 7.0, LIFTED);
        }
        let name = format!("{} {}", i + 1, text(name));
        if let (Some(gain), Some(q)) = (shape.gain, shape.q) {
            engrave(ui, pos2(c.center().x, c.top() + 14.0), &name, 13.5, IVORY);
            edit.knob(ui, square(c.center().x, c.top() + 26.0, 86.0), gain, Metal::Gold, lit);
            edit.typed(ui, strip(c.center().x, c.top() + 111.0, 70.0, 19.0), gain, 13.5);
            for (id, label, x) in [(shape.freq, "Freq", 0.26), (q, "Q", 0.74)] {
                knob(edit, ui, c.left() + c.width() * x, c.top() + 134.0, 46.0, id, text(label), lit);
            }
        } else if let Some(on) = shape.on {
            let live = lit && edit.value(on) >= 0.5;
            edit.switch(ui, strip(c.center().x, c.top() + 8.0, 76.0, 30.0), on, &name);
            knob(edit, ui, c.center().x, c.top() + 50.0, 56.0, shape.freq, text("Freq"), live);
            let slope = if on == "hpf_on" { "hpf_slope" } else { "lpf_slope" };
            edit.choice(ui, strip(c.center().x, c.top() + 152.0, 80.0, 26.0), slope);
        }
    }
    let output = column(trim);
    trim_column(edit, ui, output, "output_gain", lit);
    if next != picked {
        ui.data_mut(|d| d.insert_temp(picked_id, next));
        ui.ctx().request_repaint();
    }
}

fn trim_column(edit: &mut Edit<'_>, ui: &mut Ui, c: Rect, id: &'static str, lit: bool) {
    let Some(p) = edit.param(id) else { return };
    engrave(ui, pos2(c.center().x, c.top() + 14.0), text(p.name), 13.5, IVORY);
    knob(edit, ui, c.center().x, c.top() + 50.0, 56.0, id, "", lit);
}

/// A small knob hanging from `top` with its label and value under it.
#[expect(clippy::too_many_arguments, reason = "a drawing helper: each is a separate measure of the one knob")]
fn knob(edit: &mut Edit<'_>, ui: &mut Ui, x: f32, top: f32, side: f32, id: &'static str, label: &str, lit: bool) {
    edit.knob(ui, square(x, top, side), id, Metal::Dark, lit);
    let mut under = top + side + 7.0;
    if !label.is_empty() {
        engrave(ui, pos2(x, under), label, 11.5, IVORY);
        under += 7.0;
    } else {
        under -= 5.0;
    }
    edit.typed(ui, strip(x, under, 56.0, 17.0), id, 11.5);
}

/// The graph's axes: 20 Hz to 20 kHz across in octaves, `range` dB each way.
#[derive(Clone, Copy)]
struct Axes {
    area: Rect,
    range: f64,
}

impl Axes {
    fn x(&self, hz: f32) -> f32 {
        self.area.left() + (hz.clamp(20.0, 20_000.0) / 20.0).ln() / 1000f32.ln() * self.area.width()
    }

    fn y(&self, db: f32) -> f32 {
        self.area.center().y - db / self.range as f32 * self.area.height() / 2.0
    }
}

struct Marks {
    picked: usize,
    focused: Option<usize>,
    hovered: Option<usize>,
}

fn draw(edit: &Edit<'_>, ui: &Ui, view: &EqView, graph: Rect, axes: Axes, marks: Marks) {
    metal::well(ui.painter(), graph);
    let p = ui.painter().with_clip_rect(graph.intersect(ui.clip_rect()));
    let labels = metal::label_font(11.5);
    let edge = graph.right() - 34.0;
    for hz in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0] {
        let x = axes.x(hz);
        p.vline(x, graph.top()..=graph.bottom() - 20.0, Stroke::new(1.0, GRID));
        let name = if hz < 1000.0 { format!("{hz:.0}") } else { format!("{:.0}k", hz / 1000.0) };
        p.text(pos2(x, graph.bottom() - 11.0), Align2::CENTER_CENTER, name, labels.clone(), FAINT);
    }
    let range = axes.range as f32;
    // The lines stop short of the frequencies written along the foot.
    let foot = graph.bottom() - 20.0;
    for db in [range, range / 2.0, 0.0, -range / 2.0, -range] {
        let y = axes.y(db);
        if y < foot {
            p.hline(graph.left()..=edge, y, Stroke::new(1.0, if db == 0.0 { UNLIT.gamma_multiply(0.7) } else { GRID }));
        }
        let name = if db > 0.0 { format!("+{db:.0}") } else { format!("{db:.0}") };
        p.text(pos2(graph.right() - 10.0, y), Align2::RIGHT_CENTER, name, labels.clone(), FAINT);
    }

    let rate = edit.app.engine.session().sample_rate.as_f64() as f32;
    let columns: Vec<f32> = (0..=(axes.area.width() / 2.0) as usize).map(|i| axes.area.left() + i as f32 * 2.0).collect();
    let hz: Vec<f32> = columns.iter().map(|x| 20.0 * 1000f32.powf((x - axes.area.left()) / axes.area.width())).collect();
    let now: Vec<(&str, f32)> = edit.info.params.iter().map(|q| (q.id, edit.value(q.id))).collect();
    let lit = !edit.ins.bypass;
    let place = |curve: Vec<f32>| -> Vec<Pos2> { columns.iter().zip(curve).map(|(x, db)| pos2(*x, axes.y(db))).collect() };

    // The picked band's own shape: the equalizer with every other band, and the trims, at rest.
    if lit && let Some(band) = view.bands.get(marks.picked) {
        let alone: Vec<(&str, f32)> = now
            .iter()
            .map(|(id, v)| {
                let others = view.bands.iter().filter(|b| b.freq != band.freq);
                let rests = ["input_gain", "output_gain"].contains(id) || others.into_iter().any(|b| b.gain == Some(id) || b.on == Some(id));
                (*id, if rests { 0.0 } else { *v })
            })
            .collect();
        let shape = place((view.response)(&alone, &hz, rate));
        let zero = axes.y(0.0);
        let mut fill = Mesh::default();
        for (i, at) in shape.iter().enumerate() {
            let light = OCHRE.gamma_multiply(0.3);
            fill.colored_vertex(pos2(at.x, zero), light);
            fill.colored_vertex(*at, light);
            let n = i as u32 * 2;
            if i > 0 {
                fill.add_triangle(n - 2, n - 1, n);
                fill.add_triangle(n - 1, n, n + 1);
            }
        }
        p.add(fill);
    }
    let curve = place((view.response)(&now, &hz, rate));
    p.add(Shape::line(curve, Stroke::new(2.25, if lit { IVORY } else { UNLIT })));

    for (i, band) in view.bands.iter().enumerate() {
        let gain = band.gain.map_or(0.0, |id| edit.value(id));
        let at = pos2(axes.x(edit.value(band.freq)), axes.y(gain.clamp(-range, range)));
        let on = lit && band.is_on(edit.info, &now);
        let picked = i == marks.picked;
        let size = if marks.hovered == Some(i) { 13.0 } else { 12.0 };
        let (fill, ink, ring): (Color32, Color32, Color32) = match (picked && on, on) {
            (true, _) => (IVORY, WELL, OCHRE),
            (false, true) => (KEY, IVORY, OCHRE),
            (false, false) => (WELL, FAINT, UNLIT),
        };
        p.circle_filled(at + vec2(0.0, 1.5), size + 2.0, Color32::from_black_alpha(140));
        p.circle(at, size, fill, Stroke::new(1.5, ring));
        p.text(at, Align2::CENTER_CENTER, (i + 1).to_string(), metal::label_font(12.5), ink);
        if marks.focused == Some(i) {
            p.circle_stroke(at, size + 4.0, Stroke::new(1.5, OCHRE));
        }
    }
    p.rect_stroke(graph, 8.0, Stroke::new(1.0, WELL), StrokeKind::Inside);
}
