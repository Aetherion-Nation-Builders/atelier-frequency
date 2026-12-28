//! Every insert has its own gain reduction reading, and the strip's single one stays the first that works.

use craft_audio::AudioBuffer;
use soundcraft_mix::{MixEngine, StripMeter};
use soundcraft_model::{ChannelFormat, Clip, Insert, Session, SourceAudio, SourceId, TrackKind};
use std::sync::Arc;

fn compressor(threshold: f32) -> Insert {
    let mut insert = Insert::new("compressor");
    insert.params.insert("threshold".into(), threshold);
    insert.params.insert("attack".into(), 0.1);
    insert
}

#[test]
fn each_insert_reports_its_own_gain_reduction() {
    let mut s = Session::default();
    s.pool.insert(SourceId(903), Arc::new(SourceAudio::new(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.5f32; 48_000]] })));
    let t = s.add_track(TrackKind::Audio, ChannelFormat::Mono, Some("Voice"));
    let clip = s.new_clip_id();
    let track = s.track_mut(t).unwrap();
    track.playlist_mut().unwrap().clips.push(Clip::audio(clip, "tone", SourceId(903), 0, 0, 48_000));
    track.mixer.inserts[1] = Some(compressor(-12.0));
    track.mixer.inserts[2] = Some(Insert::new("gain"));
    track.mixer.inserts[3] = Some(compressor(-40.0));
    let mut engine = MixEngine::new(48_000.0, 512);
    let mut out = vec![vec![0.0f32; 512]; 2];
    let mut render = |s: &Session, blocks: std::ops::Range<i64>| {
        for b in blocks {
            engine.render(s, b * 512, 512, &mut out);
        }
        engine.meters[&t].clone()
    };
    let meter = render(&s, 0..20);
    let each = meter.insert_gain_reduction_db;
    assert!(each[1] > 1.0 && each[3] > each[1] + 3.0, "the two compressors read {} and {}", each[1], each[3]);
    assert_eq!((each[0], each[2]), (0.0, 0.0), "an empty slot and a gain take nothing away");
    assert_eq!(meter.gain_reduction_db, each[1]);

    s.track_mut(t).unwrap().mixer.inserts[1] = None;
    let each = render(&s, 20..40).insert_gain_reduction_db;
    assert_eq!(each[1], 0.0, "a removed insert's reading stayed");
    assert!(each[3] > 1.0);
}

#[test]
fn blocks_folded_together_keep_each_inserts_highest_reading() {
    let block = |first: f32, last: f32| {
        let mut m = StripMeter::default();
        (m.insert_gain_reduction_db[0], m.insert_gain_reduction_db[9]) = (first, last);
        m
    };
    let mut folded = StripMeter::default();
    folded.accumulate(&block(3.0, 1.0));
    folded.accumulate(&block(2.0, 6.0));
    assert_eq!((folded.insert_gain_reduction_db[0], folded.insert_gain_reduction_db[9]), (3.0, 6.0));
    folded.reset_levels();
    assert_eq!(folded.insert_gain_reduction_db, [0.0; soundcraft_mix::METERED_INSERTS]);
}
