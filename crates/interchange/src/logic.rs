//! Reads the arrangement and the mixer of a Logic Pro project: the `ProjectData` file inside a `.logicx` package.
//!
//! The file has no public specification. This reader is our own, written from the format notes published (under the MIT
//! licence) as `PROJECTDATA_FORMAT.md` in <https://github.com/jonkubis/LogicProFormatWriter> and from values measured
//! in projects whose owner compared them with what Logic Pro shows. No code was taken from there or anywhere else.
//!
//! A project is a 24-byte header and then records: a four-letter tag, stored backwards, in a 36-byte header that gives
//! the length of the payload after it. What sits on the timeline is in event lists (`EvSq`), the channel strips are
//! `AuCO` records with their sends and plugins in `AuCU`, and the pieces of audio files are `AuRg`.
//!
//! The file is hostile input. Every read is checked, nothing is sized from a number in the file, and what one list can
//! make another repeat is counted against [`MAX_REGIONS`] and [`MAX_POINTS`].

use crate::{ImportError, Result, invalid};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The most regions, and the most automation points, taken from one project.
pub const MAX_REGIONS: usize = 200_000;
pub const MAX_POINTS: usize = 4_000_000;

const MAGIC: [u8; 4] = [0x23, 0x47, 0xc0, 0xab];
const FILE_HEADER: usize = 0x18;
const RECORD_HEADER: usize = 0x24;
/// Where bar 1 is, in ticks of 1/960 quarter: for regions, and for tempo, meter, markers and automation.
const REGION_ORIGIN: i64 = 34_560;
const EVENT_ORIGIN: i64 = 38_400;
/// The `object` of the records that make up the arrangement, the list of automation, and the mixer.
const ARRANGEMENT: u32 = 0x4_0000;
const AUTOMATION: u32 = 0x8_0000;
const MIXER: u32 = 0x24_0000;
/// "None" where a record names another.
const NONE: u32 = u32::MAX;
/// The fader value of 0 dB, on a scale of 0 to 127.
const UNITY: f64 = 90.0;

/// The level of a fader, a send or a volume point `value` (0 to 127) in decibels; minus infinity at the bottom.
pub fn fader_db(value: f64) -> f64 {
    if value > 0.0 { 40.0 * (value / UNITY).log10() } else { f64::NEG_INFINITY }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Project {
    pub sample_rate: u32,
    /// Ticks (960 to the quarter) from bar 1, and beats per minute.
    pub tempos: Vec<(i64, f64)>,
    /// Ticks, numerator, denominator.
    pub meters: Vec<(i64, u32, u32)>,
    pub markers: Vec<(i64, String)>,
    pub files: Vec<AudioFile>,
    /// The channel strips in use: those of the arrangement's tracks in order, then the other Auxes.
    pub strips: Vec<Strip>,
    /// The fader and plugins of the stereo output, and the level of the master fader after it.
    pub output: Option<Strip>,
    pub master_db: f64,
    /// Regions of notes, and software instrument tracks, which aren't read.
    pub midi_regions: usize,
    pub instruments: Vec<String>,
    /// Folders of takes, read as the take or comp that plays, and audio regions without a file or a track.
    pub take_folders: usize,
    pub lost_regions: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioFile {
    pub name: String,
    /// The folder the project keeps for it, as it is written there: relative to the project or a full path.
    pub folder: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripKind {
    Audio,
    Aux,
    Output,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    pub name: String,
    pub kind: StripKind,
    /// Whether it takes a stereo signal in, and gives one out: a plugin can make a mono strip stereo.
    pub stereo_in: bool,
    pub stereo_out: bool,
    pub volume_db: f64,
    /// -64 (left) to 63 (right).
    pub pan: i32,
    pub mute: bool,
    /// The number of the bus it plays into; none for the stereo output.
    pub output_bus: Option<u32>,
    /// The number of the bus an Aux listens to.
    pub input_bus: Option<u32>,
    pub sends: Vec<Send>,
    pub plugins: Vec<PluginUse>,
    pub regions: Vec<Region>,
    pub volume: Vec<Point>,
    pub pans: Vec<Point>,
    /// Automation of anything else: how many parameters.
    pub other_automation: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Send {
    pub slot: u16,
    pub bus: u32,
    pub level_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginUse {
    pub name: String,
    /// Type, subtype and manufacturer of an Audio Unit; none for a plugin that is part of Logic Pro.
    pub audio_unit: Option<[[u8; 4]; 3]>,
    pub preset: String,
    /// The settings of an Audio Unit, as the property list a host gives back to it.
    pub state: Option<Vec<u8>>,
}

/// An automation point: ticks from bar 1, and a value of 0 to 127.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub tick: f64,
    pub value: f64,
}

/// A piece of an audio file on a track. Lengths are frames of the file.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub name: String,
    /// Index into [`Project::files`].
    pub file: usize,
    pub tick: i64,
    pub offset: u64,
    pub length: u64,
    pub fade_in: u64,
    pub fade_out: u64,
    pub muted: bool,
}

fn byte(b: &[u8], at: usize) -> Option<u8> {
    b.get(at).copied()
}

fn bytes<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at.checked_add(N)?)?.try_into().ok()
}

fn word(b: &[u8], at: usize) -> Option<u16> {
    bytes(b, at).map(u16::from_le_bytes)
}

fn long(b: &[u8], at: usize) -> Option<u32> {
    bytes(b, at).map(u32::from_le_bytes)
}

fn fixed(b: &[u8], at: usize) -> Option<f64> {
    long(b, at).map(|v| f64::from(v) / f64::from(1 << 24))
}

/// `n` bytes of text at `at`, up to a zero byte. Text that isn't UTF-8 is taken as Latin-1.
fn text(b: &[u8], at: usize, n: usize) -> Option<String> {
    let b = b.get(at..at.checked_add(n)?)?;
    let b = b.split(|c| *c == 0).next().unwrap_or_default();
    Some(std::str::from_utf8(b).map_or_else(|_| b.iter().copied().map(char::from).collect(), str::to_owned))
}

struct Record<'a> {
    tag: [u8; 4],
    /// Which kind of list an `EvSq` is.
    role: u16,
    object: u32,
    /// The upper half of this is the number of the record within its object.
    part: u32,
    order: u16,
    row_link: u16,
    link: u16,
    payload: &'a [u8],
}

fn records(data: &[u8]) -> Result<Vec<Record<'_>>> {
    if data.get(..4) != Some(MAGIC.as_slice()) {
        return Err(invalid("this isn't Logic Pro project data of a version that can be read"));
    }
    let cut = || invalid("the Logic Pro project data is cut off");
    let mut rest = data.get(FILE_HEADER..).ok_or_else(cut)?;
    let mut out = Vec::new();
    while let Some((header, after)) = rest.split_at_checked(RECORD_HEADER) {
        let field = |at| long(header, at).ok_or_else(cut);
        let half = |at| word(header, at).ok_or_else(cut);
        let size = usize::try_from(field(0x1c)?).map_err(|_| cut())?;
        let (payload, next) = after.split_at_checked(size).ok_or_else(cut)?;
        let mut tag: [u8; 4] = bytes(header, 0).ok_or_else(cut)?;
        tag.reverse();
        out.push(Record {
            tag,
            role: half(6)?,
            object: field(8)?,
            part: field(0xc)? >> 16,
            order: half(0x12)?,
            row_link: half(0x14)?,
            link: half(0xa)?,
            payload,
        });
        rest = next;
    }
    Ok(out)
}

/// Reads the contents of a `ProjectData` file.
pub fn read(data: &[u8]) -> Result<Project> {
    let records = records(data)?;
    let of = |tag: &'static [u8; 4]| records.iter().filter(move |r| &r.tag == tag);
    let song = of(b"Song").next().ok_or_else(|| invalid("the Logic Pro project data has no song in it"))?.payload;
    let mut project = Project { master_db: 0.0, ..Project::default() };

    // The first record of a kind counts: a project keeps the lists of its other arrangements after it.
    let mut lists: HashMap<(u32, u16), &[u8]> = HashMap::new();
    for r in of(b"EvSq") {
        lists.entry((r.object, r.role)).or_insert(r.payload);
    }
    let of_role = |role: u16| of(b"EvSq").find(move |r| r.role == role).map(|r| r.payload);
    project.tempos = tempos(song, of_role(3).unwrap_or_default())?;
    project.meters = meters(of_role(1).unwrap_or_default());
    project.markers = markers(&records, &lists);

    let mut mixer = Mixer::read(&records);
    let mut files = Files::read(&records);
    project.sample_rate = sample_rate(song, &files.list)?;
    let mut rows = Vec::new();
    // Tracks of the arrangement by their number, and the strip each plays through. Two can share one.
    let mut tracks: HashMap<u32, usize> = HashMap::new();
    let mut strips: Vec<Strip> = Vec::new();
    let mut placed: HashMap<u32, usize> = HashMap::new();
    for r in of(b"Trak").filter(|r| r.object == ARRANGEMENT && r.row_link == 0) {
        if let (Some(kind), Some(slot)) = (byte(r.payload, 0), long(r.payload, 8))
            && kind != 3
        {
            rows.push((u32::from(r.order) + 1, slot / 4));
        }
    }
    rows.sort_by_key(|(track, _)| *track);
    for (track, slot) in rows {
        if let Some(at) = placed.get(&slot) {
            tracks.insert(track, *at);
            continue;
        }
        match mixer.take(slot) {
            Taken::Strip(strip) => {
                placed.insert(slot, strips.len());
                tracks.insert(track, strips.len());
                strips.push(*strip);
            }
            Taken::Instrument(name) => project.instruments.push(name),
            Taken::Other => {}
        }
    }
    for slot in mixer.auxes() {
        if let Taken::Strip(strip) = mixer.take(slot)
            && strip.input_bus.is_some()
        {
            placed.insert(slot, strips.len());
            strips.push(*strip);
        }
    }
    project.output = mixer.output();
    project.master_db = mixer.master_db();

    arrange(&mut project, &lists, &tracks, &mut strips, &mut files)?;
    automation(&lists, &placed, &mut strips)?;
    project.files = files.list;
    project.strips = strips;
    Ok(project)
}

fn sample_rate(song: &[u8], files: &[AudioFile]) -> Result<u32> {
    match word(song, 0x11e) {
        Some(59_760) => return Ok(44_100),
        Some(63_660) => return Ok(48_000),
        _ => {}
    }
    // How higher rates are written isn't known. A project's recordings are made at its rate.
    let mut counts: HashMap<u32, usize> = HashMap::new();
    for f in files {
        *counts.entry(f.sample_rate).or_default() += 1;
    }
    let rate = counts.into_iter().max_by_key(|(rate, n)| (*n, *rate)).map(|(rate, _)| rate);
    rate.ok_or_else(|| invalid("the sample rate of the Logic Pro project can't be read"))
}

fn bpm(v: u32) -> Option<f64> {
    let bpm = f64::from(v) / 10_000.0;
    (1.0..=2000.0).contains(&bpm).then_some(bpm)
}

fn tempos(song: &[u8], list: &[u8]) -> Result<Vec<(i64, f64)>> {
    let first = long(song, 0x382).and_then(bpm).ok_or_else(|| invalid("the tempo of the Logic Pro project can't be read"))?;
    let mut out = vec![(0, first)];
    for ev in list.as_chunks::<32>().0.iter().take_while(|ev| ev.first() == Some(&0x60)) {
        if let (Some(at), Some(bpm)) = (long(ev, 4), long(ev, 0x10).and_then(bpm)) {
            let tick = i64::from(at) - EVENT_ORIGIN;
            if tick <= 0 {
                out[0] = (0, bpm);
            } else {
                out.push((tick, bpm));
            }
        }
    }
    Ok(out)
}

fn meters(list: &[u8]) -> Vec<(i64, u32, u32)> {
    let read = |b: &[u8]| {
        let (exponent, numerator) = (byte(b, 0xb)?, byte(b, 0xc)?);
        (exponent <= 6 && (1..=99).contains(&numerator)).then(|| (u32::from(numerator), 1u32 << exponent))
    };
    let (n, d) = read(list).unwrap_or((4, 4));
    let mut out = vec![(0, n, d)];
    for ev in list.get(80..).unwrap_or_default().as_chunks::<48>().0.iter().take_while(|ev| ev.first() == Some(&0x30)) {
        if let (Some(at), Some((n, d))) = (long(ev, 4), read(ev)) {
            out.push(((i64::from(at) - EVENT_ORIGIN).max(0), n, d));
        }
    }
    out
}

fn markers(records: &[Record<'_>], lists: &HashMap<(u32, u16), &[u8]>) -> Vec<(i64, String)> {
    let mut names: HashMap<u32, String> = HashMap::new();
    for r in records.iter().filter(|r| &r.tag == b"TxSq") {
        if let Some(at) = r.payload.windows(5).take(1024).position(|w| w == br"{\rtf") {
            names.entry(u32::from(r.link)).or_insert_with(|| plain_text(r.payload.get(at..).unwrap_or_default()));
        }
    }
    let list = lists.get(&(ARRANGEMENT, 0x16)).copied().unwrap_or_default();
    let mut out = Vec::new();
    for ev in list.as_chunks::<48>().0.iter().take_while(|ev| ev.first() == Some(&0x12)) {
        if let (Some(at), Some(link)) = (long(ev, 4), long(ev, 0x10)) {
            let number = out.len() + 1;
            // An unnamed marker is called by its place, which the name has a sign for.
            let name = names.get(&link).map(|n| n.replace("##", &number.to_string())).filter(|n| !n.is_empty());
            out.push(((i64::from(at) - EVENT_ORIGIN).max(0), name.unwrap_or_else(|| format!("Marker {number}"))));
        }
    }
    out
}

/// The words of a short Rich Text document: what isn't in one of its inner groups (fonts, colours).
fn plain_text(rtf: &[u8]) -> String {
    let (mut out, mut depth, mut at) = (Vec::new(), 0usize, 0usize);
    while let Some(c) = byte(rtf, at) {
        at += 1;
        match c {
            b'{' => depth += 1,
            b'}' if depth <= 1 => break,
            b'}' => depth -= 1,
            b'\r' | b'\n' => {}
            b'\\' => {
                let Some(next) = byte(rtf, at) else { break };
                at += 1;
                if next == b'\'' {
                    let hex = rtf.get(at..at + 2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
                    at += 2;
                    if let (Some(c), 1) = (hex, depth) {
                        out.push(char::from(c));
                    }
                } else if next.is_ascii_alphabetic() {
                    let from = at - 1;
                    while byte(rtf, at).is_some_and(|c| c.is_ascii_alphabetic()) {
                        at += 1;
                    }
                    let number = at;
                    while byte(rtf, at).is_some_and(|c| c.is_ascii_digit() || c == b'-') {
                        at += 1;
                    }
                    if rtf.get(from..number) == Some(b"u".as_slice()) && depth == 1 {
                        let code = rtf.get(number..at).and_then(|n| std::str::from_utf8(n).ok()).and_then(|n| n.parse::<i32>().ok());
                        out.extend(code.and_then(|n| u32::try_from(if n < 0 { n + 65_536 } else { n }).ok()).and_then(char::from_u32));
                    }
                    // A space ends the control word and isn't text.
                    if byte(rtf, at) == Some(b' ') {
                        at += 1;
                    }
                } else if depth == 1 && matches!(next, b'{' | b'}' | b'\\') {
                    out.push(char::from(next));
                }
            }
            _ if depth == 1 => out.push(char::from(c)),
            _ => {}
        }
    }
    out.into_iter().collect::<String>().trim().to_owned()
}

enum Taken {
    Strip(Box<Strip>),
    Instrument(String),
    Other,
}

const AUDIO: u8 = 0x40;
const INPUT: u8 = 0x41;
const AUX: u8 = 0x42;
const INSTRUMENT: u8 = 0x43;
const MASTER: u8 = 0x46;
const OUTPUT_PAIR: u8 = 0x49;
const OUTPUT: u8 = 0x4c;

/// What a track or an Aux is in the arrangement: its name, and the part of its strip.
#[derive(Clone)]
struct Object {
    name: String,
    part: u32,
}

struct Mixer<'a> {
    /// By slot.
    objects: BTreeMap<u32, Object>,
    /// By part.
    strips: BTreeMap<u32, &'a [u8]>,
    units: HashMap<u32, Vec<(u16, &'a [u8])>>,
    taken: HashSet<u32>,
    /// How many inputs and how many stereo outputs of the audio interface have numbers before those of the buses.
    inputs: u32,
    outputs: u32,
}

impl<'a> Mixer<'a> {
    fn read(records: &[Record<'a>]) -> Self {
        let (mut objects, mut strips, mut units) = (BTreeMap::new(), BTreeMap::new(), HashMap::<_, Vec<_>>::new());
        for r in records {
            match &r.tag {
                b"Envi" if byte(r.payload, 0x5a) == Some(4) => {
                    let object = word(r.payload, 0x9e).map(usize::from).and_then(|n| {
                        let part = u32::from(word(r.payload, 0xa0 + n + (n & 1))?).checked_sub(1)?;
                        Some(Object { name: text(r.payload, 0xa0, n)?, part })
                    });
                    if let Some(object) = object {
                        objects.entry(r.object >> 18).or_insert(object);
                    }
                }
                b"AuCO" if r.object == MIXER && r.payload.len() > 0x7b => {
                    strips.entry(r.part).or_insert(r.payload);
                }
                b"AuCU" if r.object == MIXER => units.entry(r.part).or_default().push((r.order, r.payload)),
                _ => {}
            }
        }
        let count = |kind| strips.values().filter(|p: &&&[u8]| byte(p, 4) == Some(kind)).count() as u32;
        let (inputs, outputs) = (count(INPUT), count(OUTPUT_PAIR));
        Mixer { objects, strips, units, taken: HashSet::new(), inputs, outputs }
    }

    fn take(&mut self, slot: u32) -> Taken {
        let Some(Object { name, part }) = self.objects.get(&slot).cloned() else { return Taken::Other };
        let kind = match self.kind(part) {
            Some(AUDIO) => StripKind::Audio,
            Some(AUX) => StripKind::Aux,
            Some(INSTRUMENT) => return Taken::Instrument(name),
            _ => return Taken::Other,
        };
        if !self.taken.insert(slot) {
            return Taken::Other;
        }
        self.strip(part, kind, name).map_or(Taken::Other, |s| Taken::Strip(Box::new(s)))
    }

    fn kind(&self, part: u32) -> Option<u8> {
        byte(self.strips.get(&part)?, 4)
    }

    /// The Auxes not taken yet, in the mixer's order.
    fn auxes(&self) -> Vec<u32> {
        let left = self.objects.iter().filter(|(slot, o)| !self.taken.contains(slot) && self.kind(o.part) == Some(AUX));
        let mut slots: Vec<_> = left.map(|(slot, o)| (o.part, *slot)).collect();
        slots.sort_unstable();
        slots.into_iter().map(|(_, slot)| slot).collect()
    }

    fn first(&self, kind: u8) -> Option<u32> {
        self.strips.keys().copied().find(|part| self.kind(*part) == Some(kind))
    }

    fn output(&self) -> Option<Strip> {
        self.strip(self.first(OUTPUT)?, StripKind::Output, String::new())
    }

    fn master_db(&self) -> f64 {
        self.first(MASTER).and_then(|part| fixed(self.strips.get(&part)?, 0x74)).map_or(0.0, fader_db)
    }

    fn strip(&self, part: u32, kind: StripKind, name: String) -> Option<Strip> {
        let p = *self.strips.get(&part)?;
        let stereo_in = byte(p, 0x56)? != 0;
        // Buses are numbered after the inputs, or the outputs, of the audio interface: after pairs of them for a stereo strip.
        let bus_after = |n: u16, before: u32| (n != u16::MAX).then(|| u32::from(n).checked_sub(before)).flatten().map(|n| n + 1);
        let output_bus = bus_after(word(p, 0x5c)?, self.outputs.max(1));
        let input_bus = bus_after(word(p, 0x5e)?, if stereo_in { self.inputs / 2 } else { self.inputs });
        let mut strip = Strip {
            name,
            kind,
            stereo_in,
            stereo_out: stereo_in || byte(p, 0x7b)? >= 2,
            volume_db: fader_db(fixed(p, 0x74)?),
            pan: i32::from(byte(p, 0x59)?.min(127)) - 64,
            mute: byte(p, 0x5a)? == 1,
            output_bus,
            input_bus: input_bus.filter(|_| kind == StripKind::Aux),
            sends: Vec::new(),
            plugins: Vec::new(),
            regions: Vec::new(),
            volume: Vec::new(),
            pans: Vec::new(),
            other_automation: 0,
        };
        let mut plugins = Vec::new();
        for (slot, unit) in self.units.get(&part).into_iter().flatten() {
            match word(unit, 4) {
                Some(0) => {
                    if let (Some(bus), Some(level)) = (long(unit, 0x14), fixed(unit, 0x18))
                        && (2..=1024).contains(&bus)
                    {
                        strip.sends.push(Send { slot: *slot, bus: bus - 1, level_db: fader_db(level) });
                    }
                }
                Some(1 | 2) => plugins.extend(plugin(unit).map(|p| (word(unit, 6), *slot, p))),
                _ => {}
            }
        }
        strip.sends.sort_by_key(|s| s.slot);
        plugins.sort_by_key(|(place, slot, _)| (*place, *slot));
        strip.plugins = plugins.into_iter().map(|(.., p)| p).collect();
        Some(strip)
    }
}

fn plugin(unit: &[u8]) -> Option<PluginUse> {
    let name = text(unit, 0x78, 12)?.trim().to_owned();
    let code = |at| {
        let mut code: [u8; 4] = bytes(unit, at)?;
        code.reverse();
        Some(code)
    };
    let (maker, kind, subtype) = (code(0x84)?, code(0x88)?, code(0x8c)?);
    let own = &maker == b"EMAG";
    let audio_unit = (!own).then_some([kind, subtype, maker]);
    if name.is_empty() && audio_unit.is_none() {
        return None;
    }
    let find = |what: &[u8], from: usize| unit.get(from..)?.windows(what.len()).position(|w| w == what).map(|at| from + at);
    let state = audio_unit.and_then(|_| {
        let from = find(b"<?xml", 0x90)?;
        let end = find(b"</plist>", from)? + b"</plist>".len();
        unit.get(from..end).map(<[u8]>::to_vec)
    });
    let preset = text(unit, 0x0e, 0x40).unwrap_or_default();
    let preset = preset.strip_suffix(".aupreset").or_else(|| preset.strip_suffix(".pst")).unwrap_or(&preset);
    let preset = if preset.starts_with('#') { String::new() } else { preset.to_owned() };
    Some(PluginUse { name, audio_unit, preset, state })
}

struct Files<'a> {
    list: Vec<AudioFile>,
    by_object: HashMap<u32, usize>,
    /// Pieces of files, by the file's object and their number.
    pieces: HashMap<(u32, u32), &'a [u8]>,
}

impl<'a> Files<'a> {
    fn read(records: &[Record<'a>]) -> Self {
        let mut files = Files { list: Vec::new(), by_object: HashMap::new(), pieces: HashMap::new() };
        for r in records {
            let object = r.object >> 18;
            match &r.tag {
                b"AuFl" if !files.by_object.contains_key(&object) => {
                    if let Some(file) = audio_file(r.payload) {
                        files.by_object.insert(object, files.list.len());
                        files.list.push(file);
                    }
                }
                b"AuRg" => {
                    files.pieces.entry((object, r.part)).or_insert(r.payload);
                }
                _ => {}
            }
        }
        files
    }

    fn region(&self, file: u32, piece: u32, tick: i64, muted: bool) -> Option<Region> {
        let at = *self.by_object.get(&file)?;
        let p = *self.pieces.get(&(file, piece))?;
        let n = usize::from(word(p, 0x4a)?);
        let tail = p.get(0x4c + n + (n & 1)..).unwrap_or_default();
        let fades = tail.get(0x12..).filter(|f| f.starts_with(b"EDAF"));
        let fade = |at| u64::from(fades.and_then(|f| long(f, at)).unwrap_or(0));
        Some(Region {
            name: text(p, 0x4c, n)?,
            file: at,
            tick,
            offset: long(p, 6)?.into(),
            length: Some(long(p, 0x16)?).filter(|n| *n > 0)?.into(),
            fade_in: fade(0x10),
            fade_out: fade(0x14),
            muted,
        })
    }
}

fn audio_file(p: &[u8]) -> Option<AudioFile> {
    let n = usize::from(word(p, 8)?);
    let units: Vec<u16> = p.get(0xa..0xa + 2 * n)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect();
    // The description of the audio is near the end, at a place that depends on nothing else known: look for its kind.
    let kinds: [&[u8; 4]; 4] = [b"EVAW", b"FFIA", b"ffac", b" A4M"];
    let from = 0xa + 2 * n;
    let at = p.get(from..)?.windows(4).rposition(|w| kinds.iter().any(|k| w == k.as_slice()))? + from;
    let folder = at.checked_sub(0x13e).filter(|f| *f >= from).and_then(|f| text(p, f, 220)).unwrap_or_default();
    Some(AudioFile {
        name: String::from_utf16_lossy(&units),
        folder,
        sample_rate: long(p, at + 0x14)?,
        channels: word(p, at + 0x18)?,
        frames: long(p, at + 0xc)?.into(),
    })
}

/// What an event list places on tracks: a region of audio, or another list.
struct Placement {
    audio: bool,
    position: i64,
    muted: bool,
    plays: bool,
    track: u32,
    slot: u32,
    list: u32,
    piece: u32,
    file: u32,
}

/// The placements in `list`. Some have a block of another kind after them, so each is found by the two bytes that are
/// the same in all of them.
fn placements(list: &[u8]) -> Vec<Placement> {
    let (mut out, mut at) = (Vec::new(), 0usize);
    while let Some(ev) = list.get(at..at.saturating_add(80)) {
        let read = || {
            let audio = match byte(ev, 0)? {
                0x24 => true,
                0x20 => false,
                _ => return None,
            };
            if byte(ev, 0x17)? != 0x89 || byte(ev, 0x37)? != 0x8a {
                return None;
            }
            let flags = long(ev, 0xc)?;
            Some(Placement {
                audio,
                position: i64::from(long(ev, 4)?),
                muted: flags & 1 != 0,
                plays: flags & 0x10 == 0,
                track: word(ev, 0x14)?.into(),
                slot: long(ev, 0x10)? / 4,
                list: long(ev, 0x20)?,
                piece: long(ev, 0x28)?,
                file: long(ev, 0x2c)?,
            })
        };
        match read() {
            Some(p) => {
                out.push(p);
                at += 80;
            }
            None => at += 16,
        }
    }
    out
}

fn arrange(
    project: &mut Project,
    lists: &HashMap<(u32, u16), &[u8]>,
    tracks: &HashMap<u32, usize>,
    strips: &mut [Strip],
    files: &mut Files<'_>,
) -> Result<()> {
    let mut count = 0usize;
    let list_of = |n: u32| if n == NONE { None } else { lists.get(&((n / 4) << 18, 0x17)).copied() };
    let mut add = |project: &mut Project, track: u32, p: &Placement, tick: i64, muted: bool| -> Result<()> {
        count += 1;
        if count > MAX_REGIONS {
            return Err(ImportError(format!("the Logic Pro project has more than {MAX_REGIONS} regions")));
        }
        let strip = tracks.get(&track).and_then(|at| strips.get_mut(*at)).filter(|s| s.kind == StripKind::Audio);
        match strip.zip(files.region(p.file / 4, p.piece, tick, muted)) {
            Some((strip, region)) => strip.regions.push(region),
            None => project.lost_regions += 1,
        }
        Ok(())
    };
    let mut takes: HashMap<u32, Vec<Placement>> = HashMap::new();
    for p in placements(lists.get(&(ARRANGEMENT, 0x17)).copied().unwrap_or_default()) {
        let tick = p.position - REGION_ORIGIN;
        if p.audio {
            add(project, p.track, &p, tick, p.muted)?;
            continue;
        }
        let inside = takes.entry(p.list).or_insert_with(|| {
            let mut inside = placements(list_of(p.list).unwrap_or_default());
            inside.retain(|q| q.audio);
            inside
        });
        if inside.is_empty() {
            project.midi_regions += 1;
            continue;
        }
        project.take_folders += 1;
        for q in inside.iter().filter(|q| q.plays) {
            // Their places count from the start of the folder.
            let within = if q.position >= REGION_ORIGIN { q.position - REGION_ORIGIN } else { q.position };
            add(project, p.track, q, tick + within, p.muted || q.muted)?;
        }
    }
    Ok(())
}

fn automation(lists: &HashMap<(u32, u16), &[u8]>, placed: &HashMap<u32, usize>, strips: &mut [Strip]) -> Result<()> {
    let mut count = 0usize;
    for p in placements(lists.get(&(AUTOMATION, 0x17)).copied().unwrap_or_default()) {
        let Some(strip) = placed.get(&p.slot).and_then(|at| strips.get_mut(*at)) else { continue };
        let Some(list) = (p.list != NONE).then(|| lists.get(&((p.list / 4) << 18, 0x17))).flatten() else { continue };
        let start = (p.position - REGION_ORIGIN) as f64;
        let mut others = HashSet::new();
        for ev in list.as_chunks::<16>().0.iter().filter(|ev| ev.first() == Some(&0x50)) {
            count += 1;
            if count > MAX_POINTS {
                return Err(ImportError(format!("the Logic Pro project has more than {MAX_POINTS} automation points")));
            }
            let (Some(part), Some(at), Some(value), Some(what)) = (word(ev, 2), long(ev, 4), fixed(ev, 8), byte(ev, 12)) else { continue };
            let tick = start + f64::from(at) - EVENT_ORIGIN as f64 + f64::from(part) / 65_536.0;
            let point = Point { tick, value: value.min(127.0) };
            match what {
                7 => strip.volume.push(point),
                10 => strip.pans.push(point),
                other => {
                    others.insert(other);
                }
            }
        }
        strip.other_automation += others.len();
    }
    for s in strips {
        s.volume.sort_by(|a, b| a.tick.total_cmp(&b.tick));
        s.pans.sort_by(|a, b| a.tick.total_cmp(&b.tick));
    }
    Ok(())
}
