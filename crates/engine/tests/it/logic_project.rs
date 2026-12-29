//! Opening Logic Pro projects. The projects here are made by this file, field by field, from the format notes the reader
//! names: nothing in them comes from Logic Pro or from anyone's song.

use serde_json::json;
use soundcraft_engine::Engine;
use soundcraft_interchange::logic;
use soundcraft_model::{AutoParam, ChannelFormat, Route, Track, TrackKind};
use soundcraft_time::Range;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const RATE: u32 = 44_100;
const BPM: u32 = 120;
/// Samples in a bar of 4/4.
const BAR: i64 = 88_200;
const BAR_TICKS: u32 = 3_840;
const NONE: u32 = u32::MAX;

const AUDIO: u8 = 0x40;
const INPUT: u8 = 0x41;
const AUX: u8 = 0x42;
const INSTRUMENT: u8 = 0x43;
const OUTPUT_PAIR: u8 = 0x49;
const OUTPUT: u8 = 0x4c;

fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}

fn put_u16(b: &mut [u8], at: usize, v: u16) {
    put(b, at, &v.to_le_bytes());
}

fn put_u32(b: &mut [u8], at: usize, v: u32) {
    put(b, at, &v.to_le_bytes());
}

/// A fader value, 0 to 127, as the project has it.
fn fader(v: f64) -> u32 {
    (v * f64::from(1 << 24)) as u32
}

#[derive(Default)]
struct Head {
    role: u16,
    object: u32,
    part: u32,
    order: u16,
    link: u16,
}

/// A mixer strip.
struct Strip {
    kind: u8,
    stereo_in: bool,
    channels: u8,
    fader: f64,
    pan: i32,
    mute: bool,
    output: u16,
    input: u16,
}

impl Default for Strip {
    fn default() -> Self {
        Strip { kind: AUDIO, stereo_in: false, channels: 1, fader: 90.0, pan: 0, mute: false, output: 0, input: 0 }
    }
}

struct Project {
    data: Vec<u8>,
    placements: Vec<u8>,
    automation: Vec<u8>,
    strips: u32,
    tracks: u16,
    files: u32,
    lists: u32,
}

impl Project {
    fn new() -> Self {
        let mut p = Project {
            data: vec![0x23, 0x47, 0xc0, 0xab],
            placements: Vec::new(),
            automation: Vec::new(),
            strips: 0,
            tracks: 0,
            files: 0,
            lists: 100,
        };
        p.data.resize(0x18, 0);
        let mut song = vec![0; 0x400];
        put_u16(&mut song, 0x11e, 59_760);
        put_u32(&mut song, 0x382, BPM * 10_000);
        p.record(b"Song", Head::default(), &song);
        p
    }

    fn record(&mut self, tag: &[u8; 4], head: Head, payload: &[u8]) {
        let mut h = [0; 0x24];
        put(&mut h, 0, &[tag[3], tag[2], tag[1], tag[0]]);
        put_u16(&mut h, 6, head.role);
        put_u32(&mut h, 8, head.object);
        // The upper half of the object is also a link, which only the records without an object use.
        if head.link != 0 {
            put_u16(&mut h, 0xa, head.link);
        }
        put_u32(&mut h, 0xc, head.part << 16);
        put_u16(&mut h, 0x12, head.order);
        put_u32(&mut h, 0x1c, payload.len() as u32);
        self.data.extend(h);
        self.data.extend(payload);
    }

    /// Adds a strip and returns its part.
    fn strip(&mut self, s: Strip) -> u32 {
        let part = self.strips;
        self.strips += 1;
        let mut b = vec![0; 0x8c];
        b[4] = s.kind;
        b[0x56] = s.stereo_in.into();
        b[0x59] = (s.pan + 64) as u8;
        b[0x5a] = s.mute.into();
        put_u16(&mut b, 0x5c, s.output);
        put_u16(&mut b, 0x5e, s.input);
        put_u32(&mut b, 0x74, fader(s.fader));
        b[0x7b] = s.channels;
        self.record(b"AuCO", Head { object: 0x24_0000, part, ..Head::default() }, &b);
        part
    }

    /// Adds the object that plays through strip `part`, and returns its slot.
    fn object(&mut self, name: &str, part: u32) -> u32 {
        let slot = 0x20 + part;
        let mut b = vec![0; 0xb0 + name.len()];
        b[0x5a] = 4;
        put_u16(&mut b, 0x9e, name.len() as u16);
        put(&mut b, 0xa0, name.as_bytes());
        put_u16(&mut b, 0xa0 + name.len().next_multiple_of(2), (part + 1) as u16);
        self.record(b"Envi", Head { object: slot << 18, ..Head::default() }, &b);
        slot
    }

    /// Adds a track of the arrangement, and returns its number.
    fn track(&mut self, slot: u32) -> u16 {
        let mut b = vec![0; 0x60];
        b[0] = 1;
        put_u32(&mut b, 8, slot * 4);
        self.record(b"Trak", Head { object: 0x4_0000, order: self.tracks, ..Head::default() }, &b);
        self.tracks += 1;
        self.tracks
    }

    fn audio_track(&mut self, name: &str, strip: Strip) -> u16 {
        let part = self.strip(strip);
        let slot = self.object(name, part);
        self.track(slot)
    }

    fn send(&mut self, part: u32, slot: u16, bus: u32, level: f64) {
        let mut b = vec![0; 0x30];
        put_u32(&mut b, 0x14, bus + 1);
        put_u32(&mut b, 0x18, fader(level));
        self.record(b"AuCU", Head { object: 0x24_0000, part, order: slot, ..Head::default() }, &b);
    }

    /// A plugin at `place`: an Audio Unit by its three codes, or one of Logic Pro's own.
    fn plugin(&mut self, part: u32, place: u16, name: &str, unit: Option<[&[u8; 4]; 3]>, settings: &str) {
        let mut b = vec![0; 0xc0];
        put_u16(&mut b, 4, 1);
        put_u16(&mut b, 6, place);
        put(&mut b, 0x78, name.as_bytes());
        let [kind, subtype, maker] = unit.unwrap_or([&[0; 4], &[0; 4], b"EMAG"]);
        for (at, code) in [(0x84, maker), (0x88, kind), (0x8c, subtype)] {
            put(&mut b, at, &[code[3], code[2], code[1], code[0]]);
        }
        b.extend(settings.as_bytes());
        b.extend([1, 2, 3]);
        self.record(b"AuCU", Head { object: 0x24_0000, part, order: 20 - place, ..Head::default() }, &b);
    }

    fn file(&mut self, name: &str, channels: u16, frames: u32) -> u32 {
        let units: Vec<u16> = name.encode_utf16().collect();
        let mut b = vec![0; 0xa + 2 * units.len() + 0x13e + 122];
        put_u16(&mut b, 8, units.len() as u16);
        for (i, u) in units.iter().enumerate() {
            put_u16(&mut b, 0xa + 2 * i, *u);
        }
        let at = b.len() - 122;
        put(&mut b, at - 0x13e, b"Audio Files");
        put(&mut b, at, b"EVAW");
        put_u32(&mut b, at + 0xc, frames);
        put_u32(&mut b, at + 0x14, RATE);
        put_u16(&mut b, at + 0x18, channels);
        let file = self.files;
        self.record(b"AuFl", Head { object: file << 18, ..Head::default() }, &b);
        self.files += 1;
        file
    }

    /// Adds piece number `piece` of `file`, with fades of these lengths.
    fn piece(&mut self, file: u32, piece: u32, name: &str, offset: u32, length: u32, fades: Option<(u32, u32)>) {
        let end = 0x4c + name.len().next_multiple_of(2);
        let mut b = vec![0; end + 0x40];
        put_u32(&mut b, 6, offset);
        put_u32(&mut b, 0x16, length);
        put_u16(&mut b, 0x4a, name.len() as u16);
        put(&mut b, 0x4c, name.as_bytes());
        if let Some((fade_in, fade_out)) = fades {
            put(&mut b, end + 0x12, b"EDAF");
            put_u32(&mut b, end + 0x22, fade_in);
            put_u32(&mut b, end + 0x26, fade_out);
        }
        self.record(b"AuRg", Head { object: file << 18, part: piece, ..Head::default() }, &b);
    }

    fn list(&mut self, role: u16, events: &[u8]) -> u32 {
        let n = self.lists;
        self.lists += 1;
        self.record(b"EvSq", Head { role, object: n << 18, ..Head::default() }, events);
        n
    }

    fn finish(mut self) -> Vec<u8> {
        let (placements, automation) = (std::mem::take(&mut self.placements), std::mem::take(&mut self.automation));
        self.record(b"EvSq", Head { role: 0x17, object: 0x4_0000, ..Head::default() }, &placements);
        self.record(b"EvSq", Head { role: 0x17, object: 0x8_0000, ..Head::default() }, &automation);
        self.data
    }
}

/// What a placement puts on a track.
#[derive(Clone, Copy)]
enum What {
    /// A piece of a file.
    Audio(u32, u32),
    /// A list, for the object at a slot.
    List(u32, u32),
}

fn placement(what: What, tick: u32, flags: u32, track: u16) -> Vec<u8> {
    let (status, slot, list, file, piece) = match what {
        What::Audio(file, piece) => (0x24, 0, NONE, file, piece),
        What::List(list, slot) => (0x20, slot, list * 4, 0, 0),
    };
    let mut b = vec![0; 80];
    b[0] = status;
    (b[0x17], b[0x37]) = (0x89, 0x8a);
    put_u32(&mut b, 4, 34_560 + tick);
    put_u32(&mut b, 0xc, flags);
    put_u32(&mut b, 0x10, slot * 4);
    put_u16(&mut b, 0x14, track);
    put_u32(&mut b, 0x20, list);
    put_u32(&mut b, 0x28, piece);
    put_u32(&mut b, 0x2c, file * 4);
    b
}

fn region(tick: u32, track: u16, file: u32, piece: u32) -> Vec<u8> {
    placement(What::Audio(file, piece), tick, 0, track)
}

/// Automation points of parameter `what` at ticks, with values of 0 to 127.
fn points(what: u8, at: &[(u32, f64)]) -> Vec<u8> {
    let mut b = Vec::new();
    for (tick, value) in at {
        let mut ev = [0; 16];
        ev[0] = 0x50;
        put_u32(&mut ev, 4, 38_400 + tick);
        put_u32(&mut ev, 8, fader(*value));
        ev[12] = what;
        b.extend(ev);
    }
    b
}

fn wav(level: f32, channels: usize, frames: usize) -> Vec<u8> {
    let audio = craft_audio::AudioBuffer { sample_rate: RATE, channels: vec![vec![level; frames]; channels] };
    let options = craft_audio::EncodeOptions::new(craft_audio::EncodeFormat::Wav).with_bit_depth(craft_audio::BitDepth::Float32);
    craft_audio::encode(&audio, &options).unwrap()
}

/// Writes a project package with `data` in it, and returns its path.
fn package(dir: &Path, data: &[u8]) -> PathBuf {
    let path = dir.join("Song.logicx");
    std::fs::create_dir_all(path.join("Alternatives/000")).unwrap();
    std::fs::create_dir_all(path.join("Media/Audio Files")).unwrap();
    std::fs::create_dir_all(dir.join("Audio Files")).unwrap();
    std::fs::write(path.join("Alternatives/000/ProjectData"), data).unwrap();
    path
}

fn open(path: &Path) -> (Engine, serde_json::Value) {
    let mut e = Engine::default();
    let opened = e.execute("session.open", &json!({"path": path})).unwrap();
    (e, opened)
}

fn opened(project: Project) -> (TempDir, Engine, String) {
    let dir = tempfile::tempdir().unwrap();
    let path = package(dir.path(), &project.finish());
    let (e, opened) = open(&path);
    let report = opened["report"].as_str().unwrap().to_owned();
    (dir, e, report)
}

fn track<'a>(e: &'a Engine, name: &str) -> &'a Track {
    e.session().tracks.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("no track {name}"))
}

fn every_file(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            every_file(&path, out);
        } else {
            out.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
}

#[test]
fn a_project_opens_with_its_clips_in_place_and_is_never_written_to() {
    let mut p = Project::new();
    let beat = p.audio_track("Beat", Strip { stereo_in: true, channels: 2, fader: 45.0, ..Strip::default() });
    let voice = p.audio_track("Voice", Strip { pan: -32, mute: true, ..Strip::default() });
    let (a, b) = (p.file("beat.wav", 2, 400_000), p.file("voice.wav", 1, 300_000));
    p.piece(a, 0, "Beat", 0, 400_000, None);
    p.piece(b, 7, "Verse", 1_000, 88_200, Some((441, 882)));
    p.placements.extend(region(0, beat, a, 0));
    // Some placements have a block of another kind after them.
    p.placements.extend([0x88; 80]);
    p.placements.extend(region(2 * BAR_TICKS, voice, b, 7));
    p.placements.extend(placement(What::Audio(b, 7), 3 * BAR_TICKS, 1, voice));

    let dir = tempfile::tempdir().unwrap();
    let path = package(dir.path(), &p.finish());
    std::fs::write(path.join("Media/Audio Files/beat.wav"), wav(0.5, 2, 400_000)).unwrap();
    std::fs::write(dir.path().join("Audio Files/voice.wav"), wav(0.25, 1, 300_000)).unwrap();
    let mut before = BTreeMap::new();
    every_file(dir.path(), &mut before);

    let (mut e, opened) = open(&path);
    assert_eq!(opened["missing"], json!([]), "audio in the package and beside it is found");
    let s = e.session();
    assert_eq!((s.sample_rate.hz(), s.tempo.tempo_at_tick(0)), (RATE, f64::from(BPM)));
    let (beat, voice) = (track(&e, "Beat"), track(&e, "Voice"));
    assert_eq!((beat.format, voice.format), (ChannelFormat::Stereo, ChannelFormat::Mono));
    // The fader's scale: half way down is a quarter of the level.
    assert!((beat.mixer.volume_db + 12.04).abs() < 0.01 && voice.mixer.volume_db.abs() < 0.001);
    assert!(voice.mixer.mute && !beat.mixer.mute && (voice.mixer.pan[0] + 0.5).abs() < 0.01);
    let [first, second] = voice.clips() else { panic!("two clips") };
    assert_eq!((first.start, first.length, first.name.as_str(), first.muted), (2 * BAR, 88_200, "Verse", false));
    assert_eq!((first.fade_in.len, first.fade_out.len), (441, 882));
    assert_eq!((second.start, second.muted), (3 * BAR, true));
    assert!(matches!(first.content, soundcraft_model::ClipContent::Audio { offset: 1_000, .. }));

    // Save has nowhere to go until it is told where, and that isn't into the project.
    assert!(e.is_dirty(), "it isn't saved yet");
    assert!(e.path.is_none() && e.execute("session.save", &json!({})).is_err());
    let elsewhere = tempfile::tempdir().unwrap();
    e.execute("session.save_as", &json!({"path": elsewhere.path().join("Song.scraft")})).unwrap();
    assert!(!e.is_dirty());
    let mut after = BTreeMap::new();
    every_file(dir.path(), &mut after);
    assert!(before == after, "nothing in the project's folder changed");
}

/// Logic Pro plays a mono track in the centre at full level on both sides, and so does a stereo one; a send to a mono
/// bus takes that level too.
#[test]
fn mono_and_stereo_tracks_keep_their_balance() {
    for (name, stereo, bus) in [("Mono", false, false), ("Stereo", true, false), ("Sent", false, true)] {
        let mut p = Project::new();
        for _ in 0..4 {
            p.strip(Strip { kind: INPUT, ..Strip::default() });
        }
        p.strip(Strip { kind: OUTPUT_PAIR, ..Strip::default() });
        let part = p.strip(Strip { stereo_in: stereo, channels: 1 + u8::from(stereo), output: if bus { 1 } else { 0 }, ..Strip::default() });
        let slot = p.object(name, part);
        let t = p.track(slot);
        if bus {
            // The first bus comes after the four inputs.
            let aux = p.strip(Strip { kind: AUX, input: 4, ..Strip::default() });
            p.object("Submix", aux);
        }
        let file = p.file("tone.wav", 1 + u16::from(stereo), 60_000);
        p.piece(file, 0, "Tone", 0, 60_000, None);
        p.placements.extend(region(0, t, file, 0));
        let dir = tempfile::tempdir().unwrap();
        let path = package(dir.path(), &p.finish());
        std::fs::write(path.join("Media/Audio Files/tone.wav"), wav(0.25, 1 + usize::from(stereo), 60_000)).unwrap();
        let (e, _) = open(&path);
        let mix = soundcraft_mix::render_range(e.session(), Range::new(0, 60_000), 512);
        for channel in &mix {
            assert!((channel[30_000] - 0.25).abs() < 0.001, "{name}: {}", channel[30_000]);
        }
    }
}

#[test]
fn sends_buses_and_plugins_come_over_and_a_return_without_its_effect_is_muted() {
    let mut p = Project::new();
    for _ in 0..2 {
        p.strip(Strip { kind: INPUT, ..Strip::default() });
    }
    p.strip(Strip { kind: OUTPUT_PAIR, ..Strip::default() });
    let voice = p.strip(Strip { output: 3, ..Strip::default() });
    p.send(voice, 0, 1, 45.0);
    p.send(voice, 1, 2, 0.0);
    let settings = "<?xml version=\"1.0\"?><plist><dict/></plist>";
    p.plugin(voice, 1, "Channel EQ", None, "");
    // Plugins go by their place, not by the order of the records.
    p.plugin(voice, 2, "Second", Some([b"aufx", b"TWO ", b"Test"]), settings);
    p.plugin(voice, 0, "First", Some([b"aufx", b"ONE ", b"Test"]), "");
    let slot = p.object("Voice", voice);
    p.track(slot);
    let reverb = p.strip(Strip { kind: AUX, input: 2, channels: 2, ..Strip::default() });
    p.plugin(reverb, 0, "Reverb", Some([b"aufx", b"VERB", b"Test"]), settings);
    p.object("Hall", reverb);
    let delay = p.strip(Strip { kind: AUX, input: 3, ..Strip::default() });
    p.plugin(delay, 0, "Echo", None, "");
    p.object("Delay", delay);
    // Stereo: numbered after the one pair of inputs.
    let submix = p.strip(Strip { kind: AUX, stereo_in: true, channels: 2, input: 3, ..Strip::default() });
    p.plugin(submix, 0, "Compressor", None, "");
    p.object("Vocals", submix);
    p.strip(Strip { kind: OUTPUT, stereo_in: true, channels: 2, fader: 45.0, ..Strip::default() });
    let synth = p.strip(Strip { kind: INSTRUMENT, ..Strip::default() });
    let synth = p.object("Keys", synth);
    p.track(synth);
    let (_dir, e, report) = opened(p);

    let s = e.session();
    let bus = |n: u32| Route::Bus(s.busses.iter().find(|b| b.name == format!("Bus {n}")).unwrap().id);
    let voice = track(&e, "Voice");
    let sends: Vec<_> = voice.mixer.sends.iter().flatten().map(|x| (x.target.clone(), x.level_db.round())).collect();
    assert_eq!(sends, [(bus(1), -12.0), (bus(2), -144.0)]);
    assert_eq!(voice.mixer.output, bus(3));
    let units: Vec<_> = voice.mixer.inserts.iter().flatten().filter(|i| i.plugin.starts_with("au:")).collect();
    assert_eq!(units.iter().map(|i| i.plugin.as_str()).collect::<Vec<_>>(), ["au:aufx:ONE :Test", "au:aufx:TWO :Test"]);
    assert_eq!((units[0].state_bytes(), units[1].state_bytes()), (None, Some(settings.as_bytes().to_vec())));

    let (hall, delay, vocals) = (track(&e, "Hall"), track(&e, "Delay"), track(&e, "Vocals"));
    assert_eq!([&hall.mixer.input, &delay.mixer.input, &vocals.mixer.input], [&bus(1), &bus(2), &bus(3)]);
    assert_eq!((hall.kind, hall.format, delay.format), (TrackKind::Aux, ChannelFormat::Stereo, ChannelFormat::Mono));
    assert!(delay.mixer.mute, "it would play the dry send");
    assert!(!hall.mixer.mute && !vocals.mixer.mute, "one has its effect, the other carries the track itself");
    let master = s.tracks.iter().find(|t| t.kind == TrackKind::Master).unwrap();
    assert!((master.mixer.volume_db + 12.04).abs() < 0.01);
    for left_out in ["Channel EQ", "Echo", "Compressor", "Keys"] {
        assert!(report.contains(left_out), "{left_out} is in the report: {report}");
    }
    assert!(voice.comments.contains("Channel EQ"));
}

/// Between two volume points a fader moves evenly along its own scale. In decibels that is a curve.
#[test]
fn volume_automation_follows_the_fader() {
    let mut p = Project::new();
    let part = p.strip(Strip::default());
    let slot = p.object("Voice", part);
    p.track(slot);
    let list = [points(7, &[(0, 90.0), (BAR_TICKS, 0.0)]), points(10, &[(0, 64.0), (BAR_TICKS, 127.0)]), points(3, &[(0, 1.0)])].concat();
    let list = p.list(0x17, &list);
    p.automation.extend(placement(What::List(list, slot), 0, 0, 0));
    let (_dir, e, report) = opened(p);
    let voice = track(&e, "Voice");
    let volume = voice.lane(&AutoParam::Volume).unwrap();
    for (at, value) in [(0, 90.0), (BAR / 4, 67.5), (BAR / 2, 45.0), (BAR * 3 / 4, 22.5)] {
        assert!((f64::from(volume.value_at(at, 0.0)) - logic::fader_db(value)).abs() < 0.2, "at {at}: {}", volume.value_at(at, 0.0));
    }
    assert_eq!(volume.value_at(BAR, 0.0), -144.0);
    assert!((voice.lane(&AutoParam::Pan(0)).unwrap().value_at(BAR / 2, 0.0) - 0.5).abs() < 0.01);
    assert!(report.contains("automation of 1 other parameters"), "{report}");
}

#[test]
fn regions_that_overlap_play_one_at_a_time_and_takes_play_what_is_chosen() {
    let mut p = Project::new();
    let t = p.audio_track("Voice", Strip::default());
    let file = p.file("voice.wav", 1, 1_000_000);
    p.piece(file, 0, "Long", 0, 2 * BAR as u32, None);
    p.placements.extend(region(BAR_TICKS, t, file, 0));
    p.placements.extend(region(0, t, file, 0));
    // One take that plays and one that doesn't, a bar into a folder at bar 5.
    let takes = [placement(What::Audio(file, 0), BAR_TICKS, 0, 0), placement(What::Audio(file, 0), BAR_TICKS, 0x10, 1)].concat();
    let takes = p.list(0x17, &takes);
    p.placements.extend(placement(What::List(takes, 0), 4 * BAR_TICKS, 0, t));
    // Notes.
    let notes = p.list(0x17, &[0x90; 32]);
    p.placements.extend(placement(What::List(notes, 0), 0, 0, t));
    let (_dir, e, report) = opened(p);
    let spans: Vec<_> = track(&e, "Voice").clips().iter().map(|c| (c.start, c.end())).collect();
    assert_eq!(spans, [(0, BAR), (BAR, 3 * BAR), (5 * BAR, 7 * BAR)]);
    assert!(report.contains("Take folders: 1") && report.contains("MIDI regions, left out: 1"), "{report}");
}

/// A small project with something of everything the reader reads.
fn full() -> Vec<u8> {
    let mut p = Project::new();
    p.strip(Strip { kind: INPUT, ..Strip::default() });
    let part = p.strip(Strip { output: 1, ..Strip::default() });
    p.send(part, 0, 1, 80.0);
    p.plugin(part, 0, "First", Some([b"aufx", b"ONE ", b"Test"]), "<?xml?></plist>");
    let slot = p.object("Voice", part);
    let t = p.track(slot);
    let aux = p.strip(Strip { kind: AUX, input: 1, ..Strip::default() });
    p.object("Hall", aux);
    p.strip(Strip { kind: OUTPUT, ..Strip::default() });
    let file = p.file("voice.wav", 1, 100_000);
    p.piece(file, 0, "Verse", 0, 50_000, Some((100, 100)));
    p.placements.extend(region(0, t, file, 0));
    let take = p.list(0x17, &placement(What::Audio(file, 0), 0, 0, 0));
    p.placements.extend(placement(What::List(take, 0), BAR_TICKS, 0, t));
    let list = p.list(0x17, &points(7, &[(0, 90.0), (BAR_TICKS, 10.0)]));
    p.automation.extend(placement(What::List(list, slot), 0, 0, 0));
    let mut tempo = [0; 48];
    tempo[0] = 0x60;
    put_u32(&mut tempo, 4, 38_400 + BAR_TICKS);
    put_u32(&mut tempo, 0x10, 900_000);
    p.record(b"EvSq", Head { role: 3, ..Head::default() }, &tempo);
    let mut meter = [0; 144];
    (meter[0xb], meter[0xc], meter[80], meter[80 + 0xb], meter[80 + 0xc]) = (2, 4, 0x30, 2, 3);
    put_u32(&mut meter, 84, 38_400 + 2 * BAR_TICKS);
    p.record(b"EvSq", Head { role: 1, ..Head::default() }, &meter);
    let mut marker = [0; 64];
    marker[0] = 0x12;
    put_u32(&mut marker, 4, 38_400 + BAR_TICKS);
    put_u32(&mut marker, 0x10, 0x3c);
    p.record(b"EvSq", Head { role: 0x16, object: 0x4_0000, ..Head::default() }, &marker);
    p.record(b"TxSq", Head { link: 0x3c, ..Head::default() }, br"0123{\rtf1{\fonttbl\f0 Font;}\f0\fs24 \cf2 Caf\'e9 ##}");
    p.finish()
}

#[test]
fn tempo_meter_and_markers_are_read() {
    let p = logic::read(&full()).unwrap();
    assert_eq!(p.tempos, [(0, 120.0), (i64::from(BAR_TICKS), 90.0)]);
    assert_eq!(p.meters, [(0, 4, 4), (i64::from(BAR_TICKS) * 2, 3, 4)]);
    assert_eq!(p.markers, [(i64::from(BAR_TICKS), "Café 1".to_owned())]);
}

/// Damaged projects are read or refused, and never crash.
#[test]
fn damaged_projects_are_read_or_refused() {
    let whole = full();
    logic::read(&whole).unwrap();
    for end in 0..whole.len() {
        let _ = logic::read(&whole[..end]);
    }
    let dir = tempfile::tempdir().unwrap();
    for at in 0..whole.len() {
        for value in [0, 0x7f, 0xff] {
            if whole[at] == value {
                continue;
            }
            let mut damaged = whole.clone();
            damaged[at] = value;
            // Building the session is slower, so only some of those that are read go that far.
            if logic::read(&damaged).is_ok() && at % 7 == 0 {
                let mut e = Engine::default();
                let _ = e.execute("session.open", &json!({"path": package(dir.path(), &damaged)}));
            }
        }
    }
}

/// Lists that many placements share can't make a small file into an endless arrangement.
#[test]
fn a_project_that_repeats_a_list_without_end_is_refused() {
    let mut p = Project::new();
    let part = p.strip(Strip::default());
    let slot = p.object("Voice", part);
    let t = p.track(slot);
    let file = p.file("voice.wav", 1, 100);
    p.piece(file, 0, "Verse", 0, 100, None);
    let take = placement(What::Audio(file, 0), 0, 0, 0).repeat(1_000);
    let take = p.list(0x17, &take);
    p.placements.extend(placement(What::List(take, 0), 0, 0, t).repeat(1_000));
    assert!(logic::read(&p.finish()).is_err());
}

#[test]
fn a_project_cannot_name_audio_outside_the_folders_it_is_looked_up_in() {
    for name in ["../secret.wav", "..", "a/b.wav", "a\\b.wav", ""] {
        let mut p = Project::new();
        let t = p.audio_track("Voice", Strip::default());
        let file = p.file(name, 1, 1_000);
        p.piece(file, 0, "Verse", 0, 1_000, None);
        p.placements.extend(region(0, t, file, 0));
        let (_dir, e, report) = opened(p);
        assert!(e.session().sources.is_empty() && report.contains("can't be looked up"), "{name:?}: {report}");
    }
}
