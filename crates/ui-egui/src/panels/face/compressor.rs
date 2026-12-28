//! The compressor's face. Its meter is the app icon's hidden sun: it rises whole while the compressor rests and sinks
//! behind the waveform as gain is taken away, its upper edge reading on a scale in dB.

use egui::accesskit::Role;
use egui::{Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};

use super::controls::{Edit, Field};
use super::metal::{self, FAINT, IVORY, Metal, OCHRE, UNLIT, WELL};
use super::{engrave, plate, square, strip};
use crate::localization::text;

pub const SIZE: Vec2 = vec2(720.0, 404.0);

/// The meter's scale, in dB of gain reduction, and where it ends.
const SCALE: [f32; 6] = [0.0, 3.0, 6.0, 10.0, 15.0, 20.0];
const MOST: f32 = 20.0;

pub fn show(edit: &mut Edit<'_>, ui: &mut Ui) {
    let r = plate(ui, SIZE);
    let bypassed = edit.ins.bypass;
    meter(edit, ui, Rect::from_min_size(r.min, vec2(288.0, r.height())), bypassed);

    let lit = !bypassed;
    let left = r.left() + 308.0;
    let width = r.right() - left;
    for (i, id) in ["threshold", "ratio"].into_iter().enumerate() {
        let x = left + width * (0.25 + 0.5 * i as f32);
        dial(edit, ui, square(x, r.top() - 2.0, 144.0), id, Metal::Gold, lit, 14.5);
    }
    let limiting = edit.value("limiter") >= 0.5;
    let filtered = edit.value("sc_hpf_on") >= 0.5;
    let small = [["attack", "release", "knee", "lookahead"], ["makeup", "mix", "sc_hpf_freq", ""]];
    for (row, ids) in small.into_iter().enumerate() {
        let top = r.top() + 200.0 + 106.0 * row as f32;
        for (i, id) in ids.into_iter().enumerate().filter(|(_, id)| !id.is_empty()) {
            let x = left + width * (0.125 + 0.25 * i as f32);
            let lit = lit && (id != "sc_hpf_freq" || filtered);
            dial(edit, ui, square(x, top, 66.0), id, Metal::Dark, lit, 12.5);
        }
    }
    let x = left + width * 0.875;
    edit.switch(ui, strip(x, r.top() + 312.0, 84.0, 30.0), "sc_hpf_on");
    edit.switch(ui, strip(x, r.top() + 352.0, 84.0, 30.0), "limiter");
    if limiting {
        // Limiting overrides the ratio, which the knob keeps for when it ends.
        engrave(ui, pos2(left + width * 0.75, r.top() + 184.0), text("Limiting"), 12.0, FAINT);
    }
}

/// The parameter `id` as a knob in `r`, with its name and its value, `size` points tall, under it.
fn dial(edit: &mut Edit<'_>, ui: &mut Ui, r: Rect, id: &'static str, metal: Metal, lit: bool, size: f32) {
    let Some(p) = edit.info.param(id) else { return };
    let top = r.bottom() + if metal == Metal::Gold { 4.0 } else { 5.0 };
    engrave(ui, pos2(r.center().x, top), text(p.name), size, IVORY);
    let field = Field { rect: strip(r.center().x, top + size * 0.62, 88.0, size + 6.0), size };
    edit.knob(ui, r, id, metal, lit, &field);
}

/// The hidden sun in the display `r`.
fn meter(edit: &Edit<'_>, ui: &Ui, r: Rect, bypassed: bool) {
    let shown = edit.app.meters.get(&edit.at.tid);
    let gr = shown.and_then(|m| m.insert_gr.get(edit.at.slot)).copied().filter(|_| !bypassed).unwrap_or(0.0).max(0.0);
    let level = shown.map_or(0.0, |m| m.level.iter().copied().fold(0.0, f32::max));
    // The waveform swells with the track's level, over its top 48 dB.
    let swell = if level > 0.0 { (1.0 + 20.0 * level.log10() / 48.0).clamp(0.07, 1.0) } else { 0.07 };

    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    metal::well(ui.painter(), r);
    let (sun_x, sun_r, rest, horizon) = (r.left() + 130.0, 89.0, r.top() + 33.0, r.top() + 269.0);
    let at_db = |db: f32| rest + (db.min(MOST) / MOST) * 220.0;
    let top = at_db(gr);
    let (sun, light) = if bypassed { (UNLIT, UNLIT) } else { (IVORY, OCHRE) };
    p.circle_filled(pos2(sun_x, top + sun_r), sun_r, sun);

    // The horizon is the waveform itself: everything under it is night.
    let shape = [
        (0.0, 0.0),
        (33.0, 0.0),
        (50.0, -24.0),
        (71.0, 30.0),
        (92.0, -59.0),
        (111.0, 48.0),
        (130.0, -53.0),
        (148.0, 30.0),
        (166.0, -24.0),
        (181.0, 0.0),
        (213.0, 0.0),
    ];
    let wave: Vec<Pos2> = shape.iter().map(|(x, y)| pos2(r.left() + 23.0 + x, horizon + y * swell)).collect();
    let mut night = Mesh::default();
    let ends = [pos2(r.left() + 1.0, horizon), pos2(r.right() - 1.0, horizon)];
    for (i, at) in ends.iter().take(1).chain(&wave).chain(ends.iter().skip(1)).enumerate() {
        night.colored_vertex(*at, WELL);
        night.colored_vertex(pos2(at.x, r.bottom() - 9.0), WELL);
        let n = i as u32 * 2;
        if i > 0 {
            night.add_triangle(n - 2, n - 1, n);
            night.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(night);
    for (width, color) in [(16.0, WELL), (6.0, light)] {
        for (a, b) in wave.iter().zip(wave.iter().skip(1)) {
            p.line_segment([*a, *b], Stroke::new(width, color));
        }
        // Round joins and ends, as the icon's.
        for joint in &wave {
            p.circle_filled(*joint, width / 2.0, color);
        }
    }

    // The sun's upper edge reads on the scale.
    let pointer = r.left() + 252.0;
    p.hline(sun_x..=pointer - 8.0, top, Stroke::new(1.25, light));
    p.add(Shape::convex_polygon(vec![pos2(pointer, top), pos2(pointer - 9.0, top - 4.5), pos2(pointer - 9.0, top + 4.5)], light, Stroke::NONE));
    for db in SCALE {
        p.text(pos2(r.right() - 14.0, at_db(db)), egui::Align2::RIGHT_CENTER, format!("{db:.0}"), metal::label_font(12.0), FAINT);
    }
    let foot = r.bottom() - 34.0;
    let name = text("Gain reduction");
    p.text(pos2(r.left() + 20.0, foot), egui::Align2::LEFT_CENTER, name, metal::label_font(13.0), FAINT);
    let reading = crate::localized_format!("{db:.1} dB", db = gr);
    p.text(pos2(r.right() - 18.0, foot - 4.0), egui::Align2::RIGHT_CENTER, &reading, metal::name_font(32.0), if bypassed { FAINT } else { IVORY });

    let resp = ui.interact(r, egui::Id::unique(("face_meter", edit.at.tid.0, edit.at.slot)), Sense::hover());
    ui.ctx().accesskit_node_builder(resp.id, |node| {
        node.set_role(Role::Meter);
        node.set_label(name);
        node.set_value(reading);
        node.set_numeric_value(f64::from(gr));
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(f64::from(MOST));
    });
}
