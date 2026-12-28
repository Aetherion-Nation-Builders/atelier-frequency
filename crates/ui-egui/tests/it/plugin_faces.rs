//! Atelier's face for the compressor: it keeps every parameter in reach and edits as the list does.

use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use soundcraft_model::TrackId;
use soundcraft_ui_egui::{MeterDisplay, Services, SoundApp};

const EQ: usize = 0;
const COMP: usize = 1;

/// Kick's compressor open in the real app, with `params` set.
fn open(params: serde_json::Value) -> (Harness<'static, SoundApp>, TrackId) {
    let mut app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    let kick = app.engine.session().track_by_name("Kick").unwrap().id;
    app.run("mix.insert_params", json!({"track": kick.0, "slot": COMP, "params": params})).unwrap();
    app.engine.end_merge();
    app.ui.plugin_windows = vec![(kick, COMP)];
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

fn value(h: &Harness<'_, SoundApp>, track: TrackId, id: &str) -> f32 {
    let ins = h.state().engine.session().track(track).unwrap().mixer.inserts[COMP].as_ref().unwrap();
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
    let (h, _) = open(json!({}));
    for p in soundcraft_dsp::plugin_info("compressor").unwrap().params {
        let role = if p.unit == soundcraft_dsp::Unit::Toggle { Role::CheckBox } else { Role::Slider };
        assert!(h.query_by_role_and_label(role, p.name).is_some(), "no control for {}", p.name);
        if role == Role::Slider {
            assert!(h.query_by_role_and_label(Role::SpinButton, p.name).is_some(), "{} takes no typed value", p.name);
        }
    }
}

#[test]
fn a_double_click_returns_a_knob_to_its_default_in_one_undo_step() {
    let (mut h, kick) = open(json!({"threshold": -40.0}));
    let at = h.get_by_role_and_label(Role::Slider, "Threshold").rect().center();
    let steps = undo_steps(&h);
    click(&mut h, at);
    assert_eq!(value(&h, kick, "threshold"), -40.0, "one click moved the knob");
    click(&mut h, at);
    assert_eq!(value(&h, kick, "threshold"), -20.0);
    assert_eq!(undo_steps(&h), steps + 1);
}

#[test]
fn dragging_up_turns_a_knob_up_and_two_drags_are_two_undo_steps() {
    let (mut h, kick) = open(json!({}));
    let steps = undo_steps(&h);
    let mut last = value(&h, kick, "ratio");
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
        let now = value(&h, kick, "ratio");
        assert!(now > last, "drag {n} left the ratio at {now}");
        assert_eq!(undo_steps(&h), steps + n);
        last = now;
    }
}

#[test]
fn the_arrow_keys_turn_a_focused_knob() {
    let (mut h, kick) = open(json!({}));
    h.get_by_role_and_label(Role::Slider, "Attack").focus();
    h.run_steps(2);
    let before = value(&h, kick, "attack");
    h.key_press(Key::ArrowUp);
    h.run_steps(2);
    let up = value(&h, kick, "attack");
    assert!(up > before, "Up left Attack at {up}");
    h.key_press(Key::ArrowLeft);
    h.run_steps(2);
    assert!(value(&h, kick, "attack") < up, "Left did not turn it back");
}

#[test]
fn a_switch_is_one_undo_step() {
    let (mut h, kick) = open(json!({}));
    let steps = undo_steps(&h);
    let at = h.get_by_role_and_label(Role::CheckBox, "Limit").rect().center();
    click(&mut h, at);
    h.run_steps(1);
    assert_eq!((value(&h, kick, "limiter"), undo_steps(&h)), (1.0, steps + 1));
}

/// The meter shows this insert's own reading, not the track's first, and rests while the insert is bypassed.
#[test]
fn the_meter_reads_its_own_insert() {
    let (mut h, kick) = open(json!({}));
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
