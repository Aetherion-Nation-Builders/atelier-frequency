//! The controls on a plugin face: a knob with its value, and a switch. Upstream's own controls do the work, unseen: its
//! knob takes the pointer, the keyboard and assistive technology, and `edit_param` edits the insert and takes typed
//! values, so undo, linked tracks and automation passes treat a face as they treat the parameter list. The face is
//! drawn over them.

use egui::{Rect, Response, Sense, Ui, UiBuilder};
use soundcraft_dsp::{ParamInfo, PluginInfo};
use soundcraft_model::Insert;

use super::metal::{self, Look, Metal};
use crate::SoundApp;
use crate::knob::Knob;
use crate::localization::text;
use crate::panels::plugins::{ParamAt, edit_param};

/// The insert a face edits.
pub(super) struct Edit<'a> {
    pub app: &'a mut SoundApp,
    pub at: &'a ParamAt<'a>,
    pub info: &'static PluginInfo,
    pub ins: &'a Insert,
}

/// Where a knob's value stands, and how large it is written.
pub(super) struct Field {
    pub rect: Rect,
    pub size: f32,
}

impl Edit<'_> {
    pub fn value(&self, id: &str) -> f32 {
        self.ins.params.get(id).copied().or_else(|| self.info.param(id).map(|p| p.default)).unwrap_or(0.0)
    }

    fn id(&self, what: &str, id: &str) -> egui::Id {
        egui::Id::unique((what, self.at.tid.0, self.at.slot, id))
    }

    /// A knob for the parameter `id` filling the square `r`, with its value in `field`: engraved text that a click opens
    /// for typing and a sideways drag scrubs. A drag up or to the right turns the knob, Ctrl or Command turns it finely,
    /// an Alt-click or a double click returns it to its default, and the arrow keys step it.
    pub fn knob(&mut self, ui: &mut Ui, r: Rect, id: &'static str, metal: Metal, lit: bool, field: &Field) {
        let Some(p) = self.info.param(id) else { return };
        let name = text(p.name);
        let v = self.value(id);
        let mut x = v;
        let mut unseen = ui.new_child(UiBuilder::new().max_rect(r).id_salt("face_knobs"));
        unseen.set_opacity(0.0);
        // Its own square is four points wider than its radius all round.
        let resp = Knob::new(p, name, metal::OCHRE, r.width() / 2.0 - 4.0).show(&mut unseen, r.center(), &mut x);
        let x = self.typed(ui, p, [v, x], field);

        let two_ways = p.min < 0.0 && p.max > 0.0;
        let origin = if two_ways { p.to_normalized(0.0) } else { 0.0 };
        let active = resp.hovered() || resp.dragged() || resp.has_focus();
        metal::knob(ui.painter(), r, Look { metal, at: p.to_normalized(x), origin, lit, active, marks: r.width() > 120.0 });
        if resp.has_focus() {
            metal::focus_ring(ui.painter(), r.shrink(1.0), r.width() / 2.0);
        }
        resp.on_hover_cursor(egui::CursorIcon::ResizeVertical);
    }

    /// Applies what the knob of `p` did, from `v` to `x`, and shows its value in `field`. The field is the parameter
    /// list's own; its box only shows while the keyboard is in it. Returns the value now.
    fn typed(&mut self, ui: &mut Ui, p: &'static ParamInfo, [v, x]: [f32; 2], field: &Field) -> f32 {
        let r = field.rect;
        let open_id = self.id("face_typing", p.id);
        let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
        let mut child = ui.new_child(UiBuilder::new().max_rect(r).id_salt(("face_value", p.id)));
        if !open {
            // Still there for the pointer, the keyboard and screen readers; the engraved value stands in for it.
            child.set_opacity(0.0);
        }
        let now = edit_param(self.app, &mut child, self.at, p, text(p.name), [v, x], Some(Some(r)));
        let focused = ui.memory(|m| m.focused()).and_then(|f| ui.ctx().read_response(f)).is_some_and(|f| r.expand(1.0).contains_rect(f.rect));
        let typing = focused && ui.ctx().text_edit_focused();
        if typing != open {
            ui.data_mut(|d| d.insert_temp(open_id, typing));
            ui.ctx().request_repaint();
        }
        if !open {
            // The field writes the region's decimal mark, so what stands in for it does too.
            let decimal = craft_ui::runtime::env::Env::of(ui).units().reader(None).decimal_separator();
            let words = shown_value(p, now).replace('.', decimal.encode_utf8(&mut [0; 4]));
            let galley = ui.painter().layout_no_wrap(words, metal::label_font(field.size), metal::VALUE);
            let at = r.center() - galley.size() / 2.0;
            let under = egui::Rangef::new(at.x, at.x + galley.size().x);
            let base = at.y + galley.size().y - 1.0;
            ui.painter().galley(at, galley, metal::VALUE);
            if ui.rect_contains_pointer(r) || focused {
                ui.painter().hline(under, base, egui::Stroke::new(1.0, metal::VALUE));
            }
        }
        now
    }

    /// Sets the switch `p` as an undo step of its own; while an automation pass writes, as a part of the pass's.
    fn set(&mut self, ui: &mut Ui, p: &ParamInfo, x: f32) {
        self.end_step(p);
        edit_param(self.app, ui, self.at, p, text(p.name), [self.value(p.id), x], None);
        self.end_step(p);
    }

    /// Ends the undo step that changes of `p` join. A step held by something else goes on.
    fn end_step(&mut self, p: &ParamInfo) {
        let own = format!("param:{}:{}:{}", self.at.tid.0, self.at.slot, p.id);
        if self.app.engine.merge_key() == Some(own.as_str()) {
            self.app.engine.end_merge();
        }
    }

    /// A lit switch for an on/off parameter. An Alt-click returns it to its default.
    pub fn switch(&mut self, ui: &mut Ui, r: Rect, id: &'static str) -> Option<Response> {
        let p = self.info.param(id)?;
        let on = self.value(id) >= 0.5;
        let mut resp = ui.interact(r, self.id("face_switch", id), Sense::click());
        let mut now = on;
        if resp.clicked() {
            now = if ui.input(|i| i.modifiers.alt) { p.default >= 0.5 } else { !on };
            if now != on {
                self.set(ui, p, if now { 1.0 } else { 0.0 });
                resp.mark_changed();
            }
        }
        let name = text(p.name);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), now, name));
        metal::key(ui.painter(), r, name, now, resp.hovered(), resp.has_focus());
        Some(resp)
    }
}

/// The engraved value: the parameter's own readout, with a plus where it could as well be a minus.
fn shown_value(p: &ParamInfo, v: f32) -> String {
    let words = p.format(v);
    let up = p.min < 0.0 && v > 0.0 && words.chars().any(|c| ('1'..='9').contains(&c));
    if up { format!("+{words}") } else { words }
}
