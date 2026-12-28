//! The controls on a plugin face: a knob, a switch, a choice list and a value that takes typed text. They edit the
//! insert through `mix.insert_param` with the parameter list's merge keys, so undo, the control channel and a plugin's
//! automation see the same edits whichever way a parameter is shown.

use egui::accesskit::{Action, ActionData};
use egui::{Key, Modifiers, Rect, Response, Sense, Ui, UiBuilder};
use serde_json::json;
use soundcraft_dsp::{ParamInfo, PluginInfo};
use soundcraft_model::{Insert, TrackId};

use super::metal::{self, Look, Metal};
use crate::SoundApp;
use crate::localization::text;
use crate::panels::plugins::{Edges, Entry, value_field};

/// How much of a knob's sweep one point of travel turns, and how much finer a turn is with Ctrl or Command held.
const TURN_PER_POINT: f32 = 1.0 / 200.0;
const FINE: f32 = 0.1;
/// How much of the sweep an arrow key turns.
const KEY_TURN: f32 = 0.01;

/// The insert a face edits.
pub(super) struct Edit<'a> {
    pub app: &'a mut SoundApp,
    pub track: TrackId,
    pub slot: usize,
    pub info: &'static PluginInfo,
    pub ins: &'a Insert,
}

/// The face's last refused entry: the pass it was last shown in, and the words.
type Refusal = (u64, String);

impl Edit<'_> {
    pub fn param(&self, id: &str) -> Option<&'static ParamInfo> {
        self.info.params.iter().find(|p| p.id == id)
    }

    pub fn value(&self, id: &str) -> f32 {
        self.ins.params.get(id).copied().or_else(|| self.param(id).map(|p| p.default)).unwrap_or(0.0)
    }

    fn merge(&self, id: &str) -> String {
        format!("param:{}:{}:{id}", self.track.0, self.slot)
    }

    fn id(&self, what: &str, id: &str) -> egui::Id {
        egui::Id::unique((what, self.track.0, self.slot, id))
    }

    fn refusal_id(&self) -> egui::Id {
        egui::Id::unique(("face_refused", self.track.0, self.slot, self.info.id))
    }

    fn set(&mut self, id: &str, value: f32) {
        let merge = self.merge(id);
        let params = json!({"track": self.track.0, "slot": self.slot, "param": id, "value": value});
        let _ = self.app.engine.execute_merged("mix.insert_param", &params, &merge);
        self.tell_editor(id, value);
    }

    fn tell_editor(&self, id: &str, value: f32) {
        if let Some(player) = &self.app.player {
            player.editor_set_param(self.track, self.slot, id, value);
        }
    }

    /// Ends the step still merging when it is this parameter's.
    fn end_step(&mut self, id: &str) {
        if self.app.engine.merge_key() == Some(self.merge(id).as_str()) {
            self.app.engine.end_merge();
        }
    }

    /// The value in the session now, after a step was taken back.
    fn stored(&self, p: &ParamInfo) -> f32 {
        let track = self.app.engine.session().track(self.track);
        track.and_then(|t| t.mixer.inserts.get(self.slot)?.as_ref()).and_then(|i| i.params.get(p.id).copied()).unwrap_or(p.default)
    }

    /// The last refused entry's words, while the face stays open on this plugin.
    pub fn refusal(&self, ui: &Ui) -> Option<String> {
        let (id, pass) = (self.refusal_id(), ui.ctx().cumulative_pass_nr());
        ui.data_mut(|d| match d.get_temp::<Refusal>(id) {
            Some((seen, said)) if seen + 1 >= pass => {
                d.insert_temp(id, (pass, said.clone()));
                Some(said)
            }
            Some(_) => {
                d.remove::<Refusal>(id);
                None
            }
            None => None,
        })
    }

    /// A knob for the parameter `id` filling the square `r`. A drag up or to the right turns it, Ctrl or Command turns
    /// it finely, an Alt-click or a double click returns it to its default, and the arrow keys step it.
    pub fn knob(&mut self, ui: &Ui, r: Rect, id: &'static str, metal: Metal, lit: bool) -> Option<Response> {
        let p = self.param(id)?;
        let now = self.value(id);
        let widget = self.id("face_knob", id);
        // Drags only: a click is a drag that went nowhere, so a turn of one point already counts.
        let mut resp = ui.interact(r, widget, Sense::drag());
        let (alt, fine) = ui.input(|i| (i.modifiers.alt, i.modifiers.command || i.modifiers.ctrl));
        let mut next = now;
        if resp.drag_started() {
            self.end_step(id);
        }
        // Where the drag has turned the knob to, kept apart from the value, which a parameter may round.
        let turned = ui.data(|d| d.get_temp::<f32>(widget)).filter(|_| resp.dragged() && !resp.drag_started());
        if resp.dragged() {
            let at = turned.unwrap_or_else(|| p.to_normalized(now));
            let d = resp.drag_delta();
            let moved = if alt { 0.0 } else { (d.x - d.y) * TURN_PER_POINT * if fine { FINE } else { 1.0 } };
            let at = (at + moved).clamp(0.0, 1.0);
            if moved != 0.0 {
                next = p.from_normalized(at);
            }
            ui.data_mut(|d| d.insert_temp(widget, at));
        }
        if resp.drag_stopped() {
            let (clicked, double) =
                ui.input(|i| (i.pointer.could_any_button_be_click(), i.pointer.button_double_clicked(egui::PointerButton::Primary)));
            if clicked && (alt || double) {
                next = p.default;
                resp.mark_changed();
            }
            ui.data_mut(|d| d.remove::<f32>(widget));
        }
        if resp.has_focus() {
            ui.memory_mut(|m| {
                let arrows = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
                m.set_focus_lock_filter(widget, arrows);
            });
            let steps = ui.input_mut(|i| {
                let mut count = |key| i.count_and_consume_key(Modifiers::NONE, key) as f32;
                count(Key::ArrowUp) + count(Key::ArrowRight) - count(Key::ArrowDown) - count(Key::ArrowLeft)
            });
            if steps != 0.0 {
                next = p.from_normalized(p.to_normalized(next) + steps * KEY_TURN);
            }
        }
        let asked = ui.input(|i| {
            let count = |action| i.num_accesskit_action_requests(widget, action) as f32;
            let steps = count(Action::Increment) - count(Action::Decrement);
            let set = i.accesskit_action_requests(widget, Action::SetValue).filter_map(|r| match r.data {
                Some(ActionData::NumericValue(v)) => Some(v as f32),
                _ => None,
            });
            (steps, set.last())
        });
        if asked.0 != 0.0 {
            next = p.from_normalized(p.to_normalized(next) + asked.0 * KEY_TURN);
        }
        if let Some(v) = asked.1 {
            next = p.clamp(v);
        }
        if (next - now).abs() > f32::EPSILON {
            self.set(id, next);
            ui.data_mut(|d| d.remove::<Refusal>(self.refusal_id()));
            resp.mark_changed();
        }
        if resp.drag_stopped() {
            self.end_step(id);
        }
        let name = text(p.name);
        resp.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), f64::from(next), name));
        ui.ctx().accesskit_node_builder(widget, |node| {
            node.set_min_numeric_value(f64::from(p.min));
            node.set_max_numeric_value(f64::from(p.max));
            node.set_value(p.format(next));
            node.add_action(Action::SetValue);
            node.add_action(Action::Increment);
            node.add_action(Action::Decrement);
        });
        let two_ways = p.min < 0.0 && p.max > 0.0;
        let origin = if two_ways { p.to_normalized(0.0) } else { 0.0 };
        let active = resp.hovered() || resp.dragged() || resp.has_focus();
        metal::knob(ui.painter(), r, Look { metal, at: p.to_normalized(next), origin, lit, active, marks: r.width() > 120.0 });
        if resp.has_focus() {
            metal::focus_ring(ui.painter(), r.shrink(1.0), r.width() / 2.0);
        }
        Some(resp.on_hover_cursor(egui::CursorIcon::ResizeVertical))
    }

    /// The parameter's value in `r`, as engraved text that a click opens for typing and a sideways drag scrubs. The field
    /// is the parameter list's own; it only shows its box while the keyboard is in it.
    pub fn typed(&mut self, ui: &mut Ui, r: Rect, id: &'static str, size: f32) {
        let Some(p) = self.param(id) else { return };
        let now = self.value(id);
        let open_id = self.id("face_typing", id);
        let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
        let mut child =
            ui.new_child(UiBuilder::new().max_rect(r).id_salt(("face_value", id)).layout(egui::Layout::left_to_right(egui::Align::Center)));
        if !open {
            // Still there for the pointer, the keyboard and screen readers; the engraved value stands in for it.
            child.set_opacity(0.0);
        }
        let (entry, edges) = value_field(&mut child, text(p.name), p, now);
        let shown = child.min_rect();
        let focused = ui.memory(|m| m.focused()).and_then(|f| ui.ctx().read_response(f)).is_some_and(|f| shown.contains_rect(f.rect));
        let typing = focused && ui.ctx().text_edit_focused();
        if typing != open {
            ui.data_mut(|d| d.insert_temp(open_id, typing));
            ui.ctx().request_repaint();
        }
        self.apply_entry(ui, p, now, entry, edges);
        if !open {
            let hovered = ui.rect_contains_pointer(shown.intersect(r));
            let galley = ui.painter().layout_no_wrap(shown_value(p, self.stored(p)), metal::label_font(size), metal::VALUE);
            let at = r.center() - galley.size() / 2.0;
            let under = egui::Rangef::new(at.x, at.x + galley.size().x);
            let base = at.y + galley.size().y - 1.0;
            ui.painter().galley(at, galley, metal::VALUE);
            if hovered || focused {
                ui.painter().hline(under, base, egui::Stroke::new(1.0, metal::VALUE));
            }
        }
    }

    /// What the parameter list does with an entry in its value field, step for step (`panels/plugins.rs`), kept here so
    /// upstream's list stays as it is.
    fn apply_entry(&mut self, ui: &Ui, p: &'static ParamInfo, before: f32, entry: Entry, edges: Edges) {
        let refusal = self.refusal_id();
        // The values this field's drag has written, so a cancel that stops partway tells the drag's own first half from
        // an edit made by something else.
        let wrote_id = self.id("face_scrub_wrote", p.id);
        if edges.began {
            ui.data_mut(|d| d.remove::<Vec<f32>>(wrote_id));
            if !matches!(entry, Entry::Cancelled(_)) {
                self.end_step(p.id);
            }
        }
        if !matches!(entry, Entry::None | Entry::Refused(_)) {
            ui.data_mut(|d| d.remove::<Refusal>(refusal));
        }
        match entry {
            Entry::None => {}
            Entry::Refused(said) => {
                let pass = ui.ctx().cumulative_pass_nr();
                ui.data_mut(|d| d.insert_temp::<Refusal>(refusal, (pass, said)));
            }
            // A typed value is exact and a step of its own.
            Entry::Value(typed) => {
                if typed != before {
                    self.app.engine.end_merge();
                    self.set(p.id, typed);
                    self.app.engine.end_merge();
                }
            }
            Entry::Scrubbed(to) => {
                if (to - before).abs() > f32::EPSILON {
                    self.set(p.id, to);
                    ui.data_mut(|d| d.get_temp_mut_or_default::<Vec<f32>>(wrote_id).push(to));
                }
            }
            Entry::Cancelled(first) => {
                let wrote = ui.data_mut(|d| d.remove_temp::<Vec<f32>>(wrote_id)).unwrap_or_default();
                if self.app.engine.cancel_merge(&self.merge(p.id)) {
                    let now = self.stored(p);
                    let ours = wrote.iter().any(|w| (w - now).abs() <= f32::EPSILON);
                    if (now - first).abs() > f32::EPSILON && ours {
                        self.set(p.id, first);
                        self.app.engine.end_merge();
                    } else {
                        self.tell_editor(p.id, first);
                    }
                } else if (first - before).abs() > f32::EPSILON {
                    self.set(p.id, first);
                }
            }
        }
        if edges.committed {
            ui.data_mut(|d| d.remove::<Vec<f32>>(wrote_id));
            self.end_step(p.id);
        }
    }

    /// A lit switch for an on/off parameter, showing `label`.
    pub fn switch(&mut self, ui: &Ui, r: Rect, id: &'static str, label: &str) -> Option<Response> {
        let p = self.param(id)?;
        let on = self.value(id) >= 0.5;
        let mut resp = ui.interact(r, self.id("face_switch", id), Sense::click());
        let mut now = on;
        if resp.clicked() {
            now = !on;
            self.end_step(id);
            self.set(id, if now { 1.0 } else { 0.0 });
            self.app.engine.end_merge();
            resp.mark_changed();
        }
        let name = text(p.name);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), now, name));
        metal::key(ui.painter(), r, label, Some(now), resp.hovered(), resp.has_focus());
        Some(resp)
    }

    /// A choice list for the parameter `id`. An Alt-click returns it to its default instead of opening it.
    pub fn choice(&mut self, ui: &mut Ui, r: Rect, id: &'static str) {
        let Some(p) = self.param(id) else { return };
        let now = self.value(id);
        let mut at = now.round().max(0.0) as usize;
        let mut child = ui.new_child(UiBuilder::new().max_rect(r).id_salt(("face_choice", id)));
        child.spacing_mut().interact_size.y = r.height();
        child.style_mut().override_font_id = Some(metal::label_font(12.0));
        child.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        child.spacing_mut().button_padding.x = 7.0;
        let list = egui::ComboBox::from_id_salt(id).width(r.width()).selected_text(text(p.choices.get(at).copied().unwrap_or("?"))).show_ui(
            &mut child,
            |ui| {
                for (i, name) in p.choices.iter().enumerate() {
                    ui.selectable_value(&mut at, i, text(name));
                }
            },
        );
        let mut next = at as f32;
        if list.response.clicked() && ui.input(|i| i.modifiers.alt) {
            next = p.default;
            egui::Popup::close_all(ui.ctx());
        }
        ui.ctx().accesskit_node_builder(list.response.id, |node| node.set_label(text(p.name)));
        if (next - now).abs() > f32::EPSILON {
            self.end_step(id);
            self.set(id, next);
            self.app.engine.end_merge();
        }
    }
}

/// The engraved value: the parameter's own readout, with a plus where it could as well be a minus.
fn shown_value(p: &ParamInfo, v: f32) -> String {
    let words = p.format(v);
    let up = p.min < 0.0 && v > 0.0 && words.chars().any(|c| ('1'..='9').contains(&c));
    if up { format!("+{words}") } else { words }
}
