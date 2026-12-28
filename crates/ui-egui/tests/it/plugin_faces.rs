//! Atelier's faces for the compressor and the 7-band EQ: they keep every parameter in reach and edit as the list does.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use soundcraft_model::TrackId;
use soundcraft_ui_egui::{MeterDisplay, Services, SoundApp};

const EQ: usize = 0;
const COMP: usize = 1;

/// Kick's insert `slot` open in the real app: its EQ (0) or its compressor (1).
fn open(slot: usize, params: serde_json::Value) -> (Harness<'static, SoundApp>, TrackId) {
    let mut app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    let kick = app.engine.session().track_by_name("Kick").unwrap().id;
    app.run("mix.insert_params", json!({"track": kick.0, "slot": slot, "params": params})).unwrap();
    app.engine.end_merge();
    app.ui.plugin_windows = vec![(kick, slot)];
    // Frames as short as the app's: two clicks a default quarter second apart are not a double click.
    let mut h = Harness::builder()
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(soundcraft_ui_egui::framework::install_headless)
        .with_size(vec2(1600.0, 1000.0))
        .build_ui_state(
            |ui, app: &mut SoundApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
    h.run_steps(4);
    (h, kick)
}

fn value(h: &Harness<'_, SoundApp>, track: TrackId, slot: usize, id: &str) -> f32 {
    let ins = h.state().engine.session().track(track).unwrap().mixer.inserts[slot].as_ref().unwrap();
    ins.params.get(id).copied().unwrap_or_else(|| soundcraft_dsp::plugin_info(&ins.plugin).unwrap().param(id).unwrap().default)
}

fn undo_steps(h: &Harness<'_, SoundApp>) -> usize {
    h.state().engine.undo_history().len()
}

fn click(h: &mut Harness<'_, SoundApp>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
}

#[test]
fn a_face_has_a_control_for_every_parameter() {
    for (slot, plugin) in [(EQ, "eq_7band"), (COMP, "compressor")] {
        let (h, _) = open(slot, json!({}));
        for p in soundcraft_dsp::plugin_info(plugin).unwrap().params {
            let role = match p.unit {
                soundcraft_dsp::Unit::Toggle => Role::CheckBox,
                _ if !p.choices.is_empty() => Role::ComboBox,
                _ => Role::Slider,
            };
            assert!(h.query_by_role_and_label(role, p.name).is_some(), "{plugin} has no control for {}", p.name);
            if role == Role::Slider {
                assert!(h.query_by_role_and_label(Role::SpinButton, p.name).is_some(), "{} takes no typed value", p.name);
            }
        }
    }
}

#[test]
fn a_double_click_returns_a_knob_to_its_default_in_one_undo_step() {
    let (mut h, kick) = open(COMP, json!({"threshold": -40.0}));
    let at = h.get_by_role_and_label(Role::Slider, "Threshold").rect().center();
    let steps = undo_steps(&h);
    click(&mut h, at);
    assert_eq!(value(&h, kick, COMP, "threshold"), -40.0, "one click moved the knob");
    click(&mut h, at);
    assert_eq!(value(&h, kick, COMP, "threshold"), -20.0);
    assert_eq!(undo_steps(&h), steps + 1);
}

#[test]
fn dragging_up_turns_a_knob_up_and_two_drags_are_two_undo_steps() {
    let (mut h, kick) = open(COMP, json!({}));
    let steps = undo_steps(&h);
    let mut last = value(&h, kick, COMP, "ratio");
    for n in 1..=2 {
        let at = h.get_by_role_and_label(Role::Slider, "Ratio").rect().center();
        h.event(Event::PointerMoved(at));
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.run_steps(1);
        for i in 1..=3 {
            h.event(Event::PointerMoved(at - vec2(0.0, 8.0 * i as f32)));
            h.run_steps(1);
        }
        h.event(Event::PointerButton { pos: at - vec2(0.0, 24.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        h.run_steps(1);
        let now = value(&h, kick, COMP, "ratio");
        assert!(now > last, "drag {n} left the ratio at {now}");
        assert_eq!(undo_steps(&h), steps + n);
        last = now;
    }
}

#[test]
fn the_arrow_keys_turn_a_focused_knob() {
    let (mut h, kick) = open(COMP, json!({}));
    h.get_by_role_and_label(Role::Slider, "Attack").focus();
    h.run_steps(2);
    let before = value(&h, kick, COMP, "attack");
    h.key_press(Key::ArrowUp);
    h.run_steps(2);
    let up = value(&h, kick, COMP, "attack");
    assert!(up > before, "Up left Attack at {up}");
    h.key_press(Key::ArrowLeft);
    h.run_steps(2);
    assert!(value(&h, kick, COMP, "attack") < up, "Left did not turn it back");
}

#[test]
fn a_switch_is_one_undo_step() {
    let (mut h, kick) = open(COMP, json!({}));
    let steps = undo_steps(&h);
    let at = h.get_by_role_and_label(Role::CheckBox, "Limit").rect().center();
    click(&mut h, at);
    h.run_steps(1);
    assert_eq!((value(&h, kick, COMP, "limiter"), undo_steps(&h)), (1.0, steps + 1));
}

/// The meter shows this insert's own reading, not the track's first, and rests while the insert is bypassed.
#[test]
fn the_meter_reads_its_own_insert() {
    let (mut h, kick) = open(COMP, json!({}));
    let mut meter = MeterDisplay { gr: 12.0, ..MeterDisplay::default() };
    meter.insert_gr[EQ] = 12.0;
    meter.insert_gr[COMP] = 5.0;
    h.state_mut().meters.insert(kick, meter);
    h.run_steps(1);
    let read = |h: &Harness<'_, SoundApp>| h.get_by_role_and_label(Role::Meter, "Gain reduction").accesskit_node().numeric_value().unwrap();
    assert_eq!(read(&h), 5.0);
    h.state_mut().run("mix.insert_bypass", json!({"track": kick.0, "slot": COMP})).unwrap();
    h.run_steps(1);
    assert_eq!(read(&h), 0.0);
}

/// A band past the close range opens the graph out, so its point stands at its real gain and doesn't jump when dragged.
#[test]
fn the_graph_opens_out_for_a_loud_band() {
    let (h, _) = open(EQ, json!({"mid_gain": 3.0}));
    assert!(h.query_by_label("Range ±12 dB").is_some());
    let (mut h, kick) = open(EQ, json!({"mid_gain": -20.0}));
    let button = h.get_by_label("Range ±24 dB").rect().center();
    click(&mut h, button);
    h.run_steps(2);
    assert!(h.query_by_label("Range ±24 dB").is_some(), "the graph closed in on a band it can't show");
    let point = h.get_all_by_role(Role::Group).find(|n| n.accesskit_node().label().is_some_and(|l| l.ends_with(" MF"))).unwrap().rect().center();
    h.event(Event::PointerMoved(point));
    h.event(Event::PointerButton { pos: point, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    for i in 1..=3 {
        h.event(Event::PointerMoved(point + vec2(10.0 * i as f32, 0.0)));
        h.run_steps(1);
    }
    h.event(Event::PointerButton { pos: point + vec2(30.0, 0.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(1);
    assert!(value(&h, kick, EQ, "mid_freq") > 1000.0, "the drag moved nothing");
    assert!((value(&h, kick, EQ, "mid_gain") + 20.0).abs() < 0.6, "the gain jumped to {}", value(&h, kick, EQ, "mid_gain"));
}
