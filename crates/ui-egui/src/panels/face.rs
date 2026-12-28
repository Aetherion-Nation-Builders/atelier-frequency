//! Atelier Frequency's own faces for built-in plugins: the compressor has one. A plugin without a face keeps upstream's
//! window.
//!
//! This is part of the brand layer (`docs/brand.md`): the faces live in this module and `face/`, and `plugins.rs`,
//! upstream's file, only asks here whether a plugin has one. A face shows every parameter its plugin has and edits them
//! through the same code as the parameter list.

mod compressor;
mod controls;
mod metal;

use egui::{Align2, Color32, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use soundcraft_dsp::PluginInfo;
use soundcraft_model::Insert;

use super::plugins::ParamAt;
use crate::SoundApp;
use controls::Edit;
pub use metal::{LABEL_FAMILY, NAME_FAMILY};

/// The room between a face and its window's edge.
const MARGIN: i8 = 16;

/// A plugin with a face of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Face {
    Compressor,
}

impl Face {
    /// The face of the built-in plugin `id`, if it has one.
    pub fn of(id: &str) -> Option<Self> {
        match id {
            "compressor" => Some(Self::Compressor),
            _ => None,
        }
    }

    /// The size of the face's window, about: its top row is the interface's own.
    pub fn size(self) -> Vec2 {
        match self {
            Self::Compressor => compressor::SIZE + vec2(2.0 * f32::from(MARGIN), 110.0),
        }
    }

    /// A face's window: the faceplate itself, at the face's own size.
    pub fn window<'a>(self, window: egui::Window<'a>, ctx: &egui::Context) -> egui::Window<'a> {
        let frame = egui::Frame::window(&ctx.global_style())
            .fill(metal::PLATE)
            .stroke(egui::Stroke::new(1.0, metal::EDGE))
            .inner_margin(egui::Margin::same(MARGIN));
        window.frame(frame).resizable(false)
    }

    /// Shows a face's window. Its title bar and its menus take their colours from the context's style, so that is the
    /// faceplate's for this one window and then the theme's again.
    pub fn show<R>(ctx: &egui::Context, window: egui::Window<'_>, body: impl FnOnce(&mut Ui) -> R) -> Option<egui::InnerResponse<Option<R>>> {
        let theme = ctx.global_style();
        ctx.global_style_mut(|s| dress(&mut s.visuals));
        let shown = window.show(ctx, body);
        ctx.set_global_style(theme);
        shown
    }

    /// Text and secondary text that read on the faceplate in every theme.
    pub fn inks(self) -> [Color32; 2] {
        [metal::IVORY, metal::FAINT]
    }

    /// A window title that reads on the faceplate in every theme.
    pub fn title(title: String) -> egui::RichText {
        egui::RichText::new(title).color(metal::IVORY)
    }
}

/// The faceplate's colours for the window's own controls (its title bar, toggle, Bypass and Presets) and their menus.
fn dress(v: &mut egui::Visuals) {
    v.dark_mode = true;
    v.override_text_color = None;
    v.window_fill = metal::KEY;
    v.window_stroke = egui::Stroke::new(1.0, metal::EDGE);
    v.panel_fill = metal::PLATE;
    v.extreme_bg_color = metal::WELL;
    v.selection.bg_fill = metal::OCHRE.gamma_multiply(0.45);
    v.selection.stroke.color = metal::IVORY;
    let w = &mut v.widgets;
    for (state, fill) in
        [(&mut w.inactive, metal::KEY), (&mut w.hovered, metal::LIFTED), (&mut w.active, metal::LIFTED), (&mut w.open, metal::LIFTED)]
    {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = egui::Stroke::new(1.0, metal::EDGE);
        state.fg_stroke.color = metal::IVORY;
    }
    w.noninteractive.fg_stroke.color = metal::IVORY;
    w.noninteractive.bg_stroke.color = metal::EDGE;
}

/// The plugin's name, engraved at the start of the window's top row.
pub(super) fn nameplate(ui: &mut Ui, info: &PluginInfo) {
    let name = crate::localization::text(info.name);
    ui.label(egui::RichText::new(name).font(metal::name_font(22.0)).color(metal::IVORY));
    ui.add_space(8.0);
}

/// Draws `face` under the window's top row.
pub(super) fn show(app: &mut SoundApp, ui: &mut Ui, face: Face, at: &ParamAt<'_>, info: &'static PluginInfo, ins: &Insert) {
    ui.add_space(6.0);
    let mut edit = Edit { app, at, info, ins };
    match face {
        Face::Compressor => compressor::show(&mut edit, ui),
    }
}

/// `text` centred at `at`, engraved.
fn engrave(ui: &Ui, at: Pos2, text: &str, size: f32, color: Color32) {
    ui.painter().text(at, Align2::CENTER_CENTER, text, metal::label_font(size), color);
}

/// A square of `side` hanging from `top`, centred on `x`.
fn square(x: f32, top: f32, side: f32) -> Rect {
    Rect::from_min_size(pos2(x - side / 2.0, top), Vec2::splat(side))
}

/// A strip `width` by `height` hanging from `top`, centred on `x`.
fn strip(x: f32, top: f32, width: f32, height: f32) -> Rect {
    Rect::from_min_size(pos2(x - width / 2.0, top), vec2(width, height))
}

/// Room for a drawing of `size`, and the brushing under it, out to the window's edge.
fn plate(ui: &mut Ui, size: Vec2) -> Rect {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    metal::brushed(ui.painter(), r.expand2(vec2(f32::from(MARGIN) - 2.0, 2.0)));
    r
}
