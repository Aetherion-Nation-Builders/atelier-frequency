//! Opens a Logic Pro project (a `.logicx` package) as a new session: `soundcraft_interchange::logic` reads it, and this
//! finds its audio and builds the session.
//!
//! The project is only read. Its recordings are linked where they are, and the session has no file of its own until it
//! is saved, so nothing is ever written into the package.

use super::{
    ChannelFormat, Clip, EngineError, FileFormat, OsStr, Path, PathBuf, Result, Session, Source, SourceId, TrackKind, file_found, stored_path,
};
use soundcraft_interchange::logic::{self, AudioFile, Point, Project, Region, Strip, StripKind, fader_db};
use soundcraft_model::{
    AutoParam, AutomationLane, AutomationPoint, BusId, ClipId, Fade, FadeShape, INSERT_SLOTS, Insert, MarkerKind, Route, SEND_SLOTS, SendSlot, Track,
    TrackId,
};
use soundcraft_time::{SampleRate, Samples, TempoMap};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The extension of a Logic Pro project.
pub const EXTENSION: &str = "logicx";
/// Logic Pro plays a mono track in the centre at full level on both sides, and this mixer 3 dB below that.
const CENTRE_DB: f32 = 3.0103;
const SILENCE_DB: f32 = -144.0;
const FADER_MAX_DB: f32 = 12.0;
/// Between two volume points a fader moves evenly in its own steps, not in decibels: pieces of a move are this high.
const PIECE_DB: f64 = 1.5;

/// Whether `path` names a Logic Pro project.
pub fn is_logic_project(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// Reads the project at `path`. Its audio isn't read yet. The second value says what the session doesn't have of it.
pub(super) fn read_project(path: &Path) -> Result<(Session, Vec<String>)> {
    let (data, others) = project_data(path)?;
    let bytes = super::read_file_within(&data, true)?;
    let project = logic::read(&bytes).map_err(|e| EngineError::Io(format!("{}: {}", path.display(), e.0)))?;
    let name = path.file_stem().and_then(OsStr::to_str).unwrap_or("Logic Pro project");
    let (mut session, mut notes) = Builder::build(name, &project, |file| locate(path, file))?;
    if others > 0 {
        notes.insert(0, format!("The project has {} alternatives; this is the one saved last.", others + 1));
    }
    let tracks = session.tracks.iter().filter(|t| t.kind == TrackKind::Audio).count();
    let heading = format!("Opened from the Logic Pro project \"{name}\": {tracks} audio tracks. The project itself is not changed.");
    session.comments = std::iter::once(heading).chain(notes.iter().map(|n| format!("- {n}"))).collect::<Vec<_>>().join("\n");
    Ok((session, notes))
}

/// The data file of the project's alternative that was saved last, and how many others there are.
fn project_data(path: &Path) -> Result<(PathBuf, usize)> {
    let mut found = super::files_in_folders(&path.join("Alternatives"), "ProjectData")
        .map_err(|why| EngineError::Io(format!("{}: not a Logic Pro project that can be read ({why})", path.display())))?;
    let last = found.pop().ok_or_else(|| EngineError::Io(format!("{}: it has no project data in it", path.display())))?;
    Ok((last, found.len()))
}

/// Where the audio file `file` of the project at `project` is: in the package, in the folder the package is in, or at the
/// path the project has for it. A file that isn't there is looked for beside the package by whoever opens the session.
fn locate(project: &Path, file: &AudioFile) -> std::result::Result<PathBuf, String> {
    // A name from a file must not lead out of the folder it is looked up in.
    if file.name.is_empty() || matches!(file.name.as_str(), "." | "..") || file.name.contains(['/', '\\', '\0']) {
        return Err(format!("the project names an audio file that can't be looked up: {:?}", file.name));
    }
    let beside = project.parent().map(|p| p.join("Audio Files").join(&file.name));
    let mut places = vec![project.join("Media").join("Audio Files").join(&file.name)];
    places.extend(beside.clone());
    let folder = Path::new(&file.folder);
    if folder.is_absolute()
        && let Ok(folder) = stored_path(&file.folder, project)
        && crate::file_access::links_stay_on_disk(&folder, &[project])
    {
        places.push(folder.join(&file.name));
    }
    let there = places.iter().find(|p| file_found(p)).cloned();
    there.or(beside).ok_or_else(|| format!("{}: not found", file.name))
}

struct Builder<'a> {
    project: &'a Project,
    s: Session,
    rate: SampleRate,
    notes: Vec<String>,
    busses: BTreeMap<u32, (BusId, ChannelFormat)>,
    /// Buses that whole tracks play into, not just their sends.
    submixes: HashSet<u32>,
    sources: HashMap<usize, Option<SourceId>>,
}

impl<'a> Builder<'a> {
    fn build(name: &str, project: &'a Project, find: impl Fn(&AudioFile) -> std::result::Result<PathBuf, String>) -> Result<(Session, Vec<String>)> {
        let rate = SampleRate::new(project.sample_rate).map_err(|e| EngineError::Io(format!("the project's sample rate: {e}")))?;
        let mut s = Session::new(name, rate);
        crate::new_session_view(&mut s);
        let mut b = Builder { project, s, rate, notes: Vec::new(), busses: BTreeMap::new(), submixes: HashSet::new(), sources: HashMap::new() };
        b.time()?;
        b.add_busses();
        for strip in &project.strips {
            b.track(strip, &find);
        }
        b.output();
        b.left_out();
        Ok((b.s, b.notes))
    }

    fn at(&self, tick: f64) -> Samples {
        // The tempo map takes whole ticks; the rest of one is a straight line to the next.
        let whole = tick.floor();
        let from = self.s.tempo.tick_to_samples(whole as i64, self.rate);
        let next = self.s.tempo.tick_to_samples(whole as i64 + 1, self.rate);
        from + ((next - from) as f64 * (tick - whole)).round() as Samples
    }

    fn time(&mut self) -> Result<()> {
        let (tempo, meter) = (self.project.tempos.first(), self.project.meters.first());
        let (bpm, (n, d)) = (tempo.map_or(120.0, |t| t.1), meter.map_or((4, 4), |m| (m.1, m.2)));
        self.s.tempo = TempoMap::new(bpm, n, d).map_err(|e| EngineError::Io(format!("the project's tempo: {e}")))?;
        let mut refused = 0;
        for (tick, bpm) in self.project.tempos.iter().skip(1) {
            refused += usize::from(self.s.tempo.set_tempo(*tick, *bpm).is_err());
        }
        for (tick, n, d) in self.project.meters.iter().skip(1) {
            refused += usize::from(self.s.tempo.set_meter(*tick, *n, *d).is_err());
        }
        if refused > 0 {
            self.notes.push(format!("Tempo or time signature changes that don't fit here, left out: {refused}."));
        }
        for (tick, name) in &self.project.markers {
            let at = self.at(*tick as f64);
            self.s.add_marker(name, MarkerKind::Marker, at, at);
        }
        Ok(())
    }

    fn add_busses(&mut self) {
        let strips = &self.project.strips;
        self.submixes = strips.iter().filter_map(|s| s.output_bus).collect();
        let mut used: BTreeMap<u32, Option<bool>> = self.submixes.iter().map(|n| (*n, None)).collect();
        for s in strips {
            s.sends.iter().for_each(|x| {
                used.entry(x.bus).or_default();
            });
            if let Some(n) = s.input_bus {
                let stereo = used.entry(n).or_default();
                *stereo = Some(stereo.unwrap_or(false) || s.stereo_out);
            }
        }
        for (n, stereo) in used {
            let format = if stereo == Some(false) { ChannelFormat::Mono } else { ChannelFormat::Stereo };
            self.busses.insert(n, (self.s.add_bus(&format!("Bus {n}"), format), format));
        }
    }

    fn bus(&self, n: Option<u32>) -> Option<Route> {
        self.busses.get(&n?).map(|(id, _)| Route::Bus(*id))
    }

    fn track(&mut self, strip: &Strip, find: &impl Fn(&AudioFile) -> std::result::Result<PathBuf, String>) {
        let format = if strip.stereo_out { ChannelFormat::Stereo } else { ChannelFormat::Mono };
        let kind = if strip.kind == StripKind::Aux { TrackKind::Aux } else { TrackKind::Audio };
        let id = self.s.add_track(kind, format, Some(strip.name.trim()));
        let clips = self.clips(strip, find);
        let (output, input) = (self.bus(strip.output_bus), self.bus(strip.input_bus));
        let sends: Vec<_> = strip.sends.iter().filter_map(|x| Some((self.bus(Some(x.bus))?, x))).collect();
        let volume = self.volume(&strip.volume);
        let pans = [0u8, 1].map(|side| self.pan(&strip.pans, strip.stereo_out, side));
        let returns_a_send = kind == TrackKind::Aux && strip.input_bus.is_some_and(|n| !self.submixes.contains(&n));

        let Some(t) = self.s.tracks.iter_mut().find(|t| t.id == id) else { return };
        let mut said = Vec::new();
        if let Some(lane) = t.playlists.first_mut() {
            lane.clips = clips;
            lane.sort();
        }
        t.mixer.output = output.unwrap_or(Route::Main);
        t.mixer.input = input.unwrap_or(Route::None);
        t.mixer.solo_safe = kind == TrackKind::Aux;
        t.mixer.volume_db = level(strip.volume_db);
        t.mixer.mute = strip.mute;
        t.mixer.pan = if strip.stereo_out {
            vec![pan(strip.pan.into(), true, 0), pan(strip.pan.into(), true, 1)]
        } else {
            vec![pan(strip.pan.into(), false, 0)]
        };
        let extra = sends.len().saturating_sub(SEND_SLOTS);
        for (slot, (target, send)) in t.mixer.sends.iter_mut().zip(sends) {
            // A send leaves after the fader and before the pan.
            *slot = Some(SendSlot { level_db: level(send.level_db), follow_main_pan: false, ..SendSlot::new(target) });
        }
        if extra > 0 {
            said.push(format!("{extra} sends more than a track holds here"));
        }
        let left = inserts(t, strip);
        if !left.is_empty() {
            said.push(format!("plugins {}", left.join(", ")));
        }
        if !strip.stereo_out {
            centre(t);
        }
        for (param, points) in [(AutoParam::Volume, volume), (AutoParam::Pan(0), pans[0].clone()), (AutoParam::Pan(1), pans[1].clone())] {
            if !points.is_empty() {
                t.automation.push(AutomationLane { points, ..AutomationLane::new(param) });
            }
        }
        if strip.other_automation > 0 {
            said.push(format!("automation of {} other parameters", strip.other_automation));
        }
        if !said.is_empty() {
            t.comments = format!("Not brought over from Logic Pro: {}.", said.join("; "));
            let name = t.name.clone();
            // An effect return without its effect would play the dry signal a second time.
            if returns_a_send && !left.is_empty() && !t.mixer.mute {
                t.mixer.mute = true;
                t.comments.push_str(" Muted, as it would play its sends without the effect.");
                said.push("muted, as it would play its sends without the effect".into());
            }
            self.notes.push(format!("{name}: without {}.", said.join("; ")));
        }
    }

    fn source(&mut self, index: usize, find: &impl Fn(&AudioFile) -> std::result::Result<PathBuf, String>) -> Option<SourceId> {
        if let Some(known) = self.sources.get(&index) {
            return *known;
        }
        let file = self.project.files.get(index)?;
        let found =
            find(file).and_then(|p| p.to_str().map(str::to_owned).ok_or_else(|| format!("{}: its folder's name isn't valid text", file.name)));
        let id = match found {
            Ok(path) => {
                let id = SourceId(self.s.alloc());
                let reference = soundcraft_model::SourceReference { external: true, ..Default::default() };
                let name = Path::new(&file.name).file_stem().and_then(OsStr::to_str).unwrap_or(&file.name).to_owned();
                self.s.sources.push(Source {
                    id,
                    name,
                    path,
                    channels: file.channels.max(1),
                    frames: file.frames,
                    sample_rate: file.sample_rate,
                    format: format_of(&file.name),
                    media_identity: None,
                    original_media_identity: None,
                    reference,
                    time_reference: 0,
                    unsaved: false,
                });
                Some(id)
            }
            Err(why) => {
                self.notes.push(format!("Left out: {why}."));
                None
            }
        };
        self.sources.insert(index, id);
        id
    }

    fn clips(&mut self, strip: &Strip, find: &impl Fn(&AudioFile) -> std::result::Result<PathBuf, String>) -> Vec<Clip> {
        let (mut heard, mut muted) = (Vec::new(), Vec::new());
        for r in &strip.regions {
            if let Some(clip) = self.source(r.file, find).and_then(|source| self.clip(r, source)) {
                if r.muted { &mut muted } else { &mut heard }.push(clip);
            }
        }
        // Of two regions on one track Logic Pro plays the one that starts later. (Sorting keeps the order of the project
        // for those that start together.)
        heard.sort_by_key(|c| c.start);
        let mut shortened = 0;
        for i in 1..heard.len() {
            let next = heard.get(i).map_or(Samples::MAX, |c| c.start);
            if let Some(c) = heard.get_mut(i - 1).filter(|c| c.end() > next) {
                c.length = next - c.start;
                c.fade_out = Fade::default();
                c.fade_in.len = c.fade_in.len.min(c.length);
                shortened += 1;
            }
        }
        heard.retain(|c| c.length > 0);
        // A muted region under one that plays has no room of its own here.
        muted.sort_by_key(|c| c.start);
        let all = muted.len();
        let mut end = Samples::MIN;
        muted.retain(|m| {
            let after = heard.partition_point(|c| c.end() <= m.start);
            let free = m.start >= end && heard.get(after).is_none_or(|c| c.start >= m.end());
            if free {
                end = m.end();
            }
            free
        });
        for (n, what) in [(shortened, "regions cut where a later one starts over them"), (all - muted.len(), "muted regions under others, left out")]
        {
            if n > 0 {
                self.notes.push(format!("{}: {n} {what}.", strip.name));
            }
        }
        heard.append(&mut muted);
        heard
    }

    fn clip(&mut self, r: &Region, source: SourceId) -> Option<Clip> {
        let file = self.project.files.get(r.file)?;
        // Frames of the file, at the session's rate.
        let here = |frames: u64| (u128::from(frames) * u128::from(self.rate.hz()) / u128::from(file.sample_rate.max(1))) as Samples;
        let (mut start, mut offset, mut length) = (self.at(r.tick as f64), here(r.offset), here(r.length.min(file.frames.saturating_sub(r.offset))));
        if start < 0 {
            // Before bar 1, where a session starts.
            offset += -start;
            length += start;
            start = 0;
        }
        if length <= 0 {
            return None;
        }
        let mut c = Clip::audio(ClipId(self.s.alloc()), r.name.as_str(), source, offset, start, length);
        let fade = |frames| Fade { len: here(frames).min(length), shape: FadeShape::Linear, curvature: 0.0 };
        if r.fade_in > 0 {
            c.fade_in = fade(r.fade_in);
        }
        if r.fade_out > 0 {
            c.fade_out = fade(r.fade_out);
        }
        c.muted = r.muted;
        Some(c)
    }

    fn volume(&self, points: &[Point]) -> Vec<AutomationPoint> {
        let mut out = Vec::new();
        let mut from: Option<Point> = None;
        for p in points {
            if let Some(a) = from.filter(|a| a.tick < p.tick) {
                let db = |v| f64::from(level(fader_db(v)));
                let pieces = ((db(a.value) - db(p.value)).abs() / PIECE_DB).ceil().clamp(1.0, 96.0) as u32;
                for i in 1..pieces {
                    let t = f64::from(i) / f64::from(pieces);
                    let value = a.value + (p.value - a.value) * t;
                    out.push((self.at(a.tick + (p.tick - a.tick) * t), level(fader_db(value))));
                }
            }
            out.push((self.at(p.tick), level(fader_db(p.value))));
            from = Some(*p);
        }
        line(out)
    }

    fn pan(&self, points: &[Point], stereo: bool, side: u8) -> Vec<AutomationPoint> {
        if side == 1 && !stereo {
            return Vec::new();
        }
        line(points.iter().map(|p| (self.at(p.tick), pan(p.value - 64.0, stereo, side))).collect())
    }

    fn output(&mut self) {
        let Some(out) = &self.project.output else { return };
        let id: TrackId = self.s.add_track(TrackKind::Master, ChannelFormat::Stereo, Some("Stereo Out"));
        let Some(t) = self.s.tracks.iter_mut().find(|t| t.id == id) else { return };
        t.mixer.volume_db = level(out.volume_db + self.project.master_db);
        t.mixer.mute = out.mute;
        let left = inserts(t, out);
        if !left.is_empty() {
            t.comments = format!("Not brought over from Logic Pro: plugins {}.", left.join(", "));
            self.notes.push(format!("Stereo Out: without plugins {}.", left.join(", ")));
        }
    }

    fn left_out(&mut self) {
        let p = self.project;
        if !p.instruments.is_empty() {
            self.notes.push(format!("Software instrument tracks, left out: {}.", p.instruments.join(", ")));
        }
        if p.midi_regions > 0 {
            self.notes.push(format!("MIDI regions, left out: {}.", p.midi_regions));
        }
        if p.take_folders > 0 {
            self.notes.push(format!("Take folders: {}. Only the take or comp that plays came over; check where its clips are.", p.take_folders));
        }
        if p.lost_regions > 0 {
            self.notes.push(format!("Regions whose track or audio file isn't in the project data, left out: {}.", p.lost_regions));
        }
        self.notes.push("Not read from Logic Pro projects yet: solo, region gain and loops, plugin bypass, the curve of a fade, and automation of the stereo output.".into());
    }
}

/// Puts the Audio Units of `strip` on `t` and returns the plugins that can't come along.
fn inserts(t: &mut Track, strip: &Strip) -> Vec<String> {
    let mut left = Vec::new();
    // The last slot of a mono track is for `centre`.
    let room = if strip.stereo_out { INSERT_SLOTS } else { INSERT_SLOTS - 1 };
    let mut free = t.mixer.inserts.iter_mut().take(room);
    for p in &strip.plugins {
        let Some((slot, unit)) = p.audio_unit.as_ref().and_then(|unit| Some((free.next()?, unit))) else {
            left.push(full_name(&p.name).to_owned());
            continue;
        };
        let mut insert = Insert::new(format!("au:{}", unit.map(code).join(":")));
        insert.preset.clone_from(&p.preset);
        if let Some(state) = &p.state {
            insert.set_state_bytes(state);
        }
        *slot = Some(insert);
    }
    left
}

/// The project has the short names of Logic Pro's plugins.
fn full_name(name: &str) -> &str {
    match name {
        "PitchCor" => "Pitch Correction",
        "SmpleDly" => "Sample Delay",
        "St-Delay" => "Stereo Delay",
        other => other,
    }
}

/// A four-letter code as the ids of Audio Units have it.
fn code(code: [u8; 4]) -> String {
    if code.iter().all(|c| (0x20..=0x7e).contains(c)) {
        code.iter().copied().map(char::from).collect()
    } else {
        format!("#{:08X}", u32::from_be_bytes(code))
    }
}

/// Makes up for the lower level of a mono track in the centre, after its plugins and before its fader, so that the fader
/// reads what it did.
fn centre(t: &mut Track) {
    if let Some(last) = t.mixer.inserts.last_mut() {
        let mut gain = Insert::new("gain");
        gain.params.insert("gain".into(), CENTRE_DB);
        gain.preset = "Logic Pro centre level".into();
        *last = Some(gain);
    }
}

fn level(db: f64) -> f32 {
    (db as f32).clamp(SILENCE_DB, FADER_MAX_DB)
}

/// A pan of -64 to 63 for a mono track, or for one of the two sides of a stereo one, where it is a balance.
fn pan(v: f64, stereo: bool, side: u8) -> f32 {
    let v = (if v < 0.0 { v / 64.0 } else { v / 63.0 }).clamp(-1.0, 1.0) as f32;
    match (stereo, side) {
        (false, _) => v,
        (true, 0) => 2.0 * v.max(0.0) - 1.0,
        (true, _) => 2.0 * v.min(0.0) + 1.0,
    }
}

/// The points of a lane from `points` in order of time: one at each sample, none before the start. Where two are at the
/// same time the value jumps from the first to the last.
fn line(points: Vec<(Samples, f32)>) -> Vec<AutomationPoint> {
    let mut out: Vec<AutomationPoint> = Vec::with_capacity(points.len());
    for (at, value) in points {
        let at = at.max(0);
        let n = out.len();
        let before = n.checked_sub(2).and_then(|i| out.get(i)).map_or(-1, |p| p.at);
        match out.last_mut() {
            Some(last) if last.at >= at => {
                if last.value != value && last.at - 1 > before && last.at > 0 {
                    last.at -= 1;
                    out.push(AutomationPoint { at: at.max(last_at(&out) + 1), value });
                } else {
                    last.value = value;
                }
            }
            _ => out.push(AutomationPoint { at, value }),
        }
    }
    out
}

fn last_at(points: &[AutomationPoint]) -> Samples {
    points.last().map_or(-1, |p| p.at)
}

fn format_of(name: &str) -> FileFormat {
    match Path::new(name).extension().and_then(OsStr::to_str).unwrap_or_default().to_ascii_lowercase().as_str() {
        "wav" => FileFormat::Wav,
        "aif" | "aiff" | "aifc" => FileFormat::Aiff,
        "caf" => FileFormat::Caf,
        "mp3" => FileFormat::Mp3,
        "m4a" => FileFormat::Aac,
        _ => FileFormat::Other,
    }
}
