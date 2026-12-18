//! Serialize passive score observations beside a listening fixture.

use endless_lofi_core::score_trace::{ScoreEvent, ACTIVITY_FLOOR};
use endless_lofi_core::{synth::Bus, Engine};
use hound::{WavReader, WavWriter};
use serde_json::{json, Value};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

#[derive(Default)]
pub(crate) struct Trace {
    chords: Vec<Value>,
    notes: Vec<Value>,
    samples: Vec<Value>,
    activity: Vec<Value>,
    pitch: Vec<Value>,
    delays: Vec<Value>,
}

impl Trace {
    pub fn collect(&mut self, engine: &Engine) -> Result<(), &'static str> {
        let (events, overflowed) = engine.score_events();
        if overflowed {
            return Err("score trace event buffer overflowed");
        }
        for event in events {
            match *event {
                ScoreEvent::Chord(c) => {
                    let tones: Vec<_> = c
                        .quality
                        .intervals()
                        .iter()
                        .map(|&interval| (c.root_pc + interval).rem_euclid(12))
                        .collect();
                    self.chords.push(json!({
                        "grid_frame": c.grid_frame, "frame": c.frame, "track": c.track,
                        "section_index": c.section, "bar": c.bar, "half": c.half,
                        "loop_bar": c.loop_bar, "loop_bars": c.loop_bars, "root_pc": c.root_pc,
                        "quality": format!("{:?}", c.quality), "pitch_classes": tones,
                    }));
                }
                ScoreEvent::Note(note) => {
                    let part = match note.bus {
                        Bus::Bass => "bass",
                        Bus::Keys => "keys",
                        Bus::Lead => "lead",
                        Bus::Counter => "counter",
                        Bus::Pad => "pad",
                        Bus::Drums | Bus::Snare => {
                            return Err("unexpected percussion in score trace")
                        }
                    };
                    let mut entry = json!({
                        "id": note.id, "frame": note.frame, "track": note.track,
                        "bar": note.bar, "step": note.step, "part": part,
                        "midi": note.midi, "velocity": note.velocity,
                        "delay_frames": note.delay, "gate_frames": note.gate,
                    });
                    if note.muted {
                        entry["muted"] = json!(true);
                    }
                    self.notes.push(entry);
                }
                ScoreEvent::Sample(sample) => {
                    self.samples.push(json!({
                        "id": sample.id, "instrument": engine.score_sample_name(sample.instrument),
                        "zone": sample.zone, "buffer": sample.buffer,
                        "root_midi": sample.root, "source_key": sample.source_key,
                        "shift_semitones": sample.shift, "nominal_step": sample.nominal_step,
                    }));
                }
                ScoreEvent::Pitch(p) => self.pitch.push(json!({
                    "id": p.id, "frame": p.frame, "age_frames": p.age_frames,
                    "voice_ratio": p.ratio, "source_samples_per_frame": p.source_samples_per_frame,
                })),
                ScoreEvent::Delays(d) => self.delays.push(json!({
                    "frame": d.frame, "track_frame": d.track_frame, "keys_chorus": d.keys_chorus,
                    "pad_chorus": d.pad_chorus, "azimuth": d.azimuth, "wow": d.wow, "echo": d.echo,
                })),
                ScoreEvent::Activity {
                    id,
                    release,
                    activity,
                } => self.activity.push(json!({
                    "id": id, "release": release, "first_frame": activity.first,
                    "end_frame": activity.end, "frames_above_floor": activity.frames_above_floor,
                    "peak": activity.peak,
                })),
            }
        }
        Ok(())
    }

    pub fn write(
        self,
        path: &Path,
        rate: u32,
        start: u64,
        end: u64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let report = json!({
            "schema": 1, "sample_rate_hz": rate, "clip_first_frame": start, "clip_end_frame": end,
            "activity_floor": ACTIVITY_FLOOR, "chords": self.chords, "notes": self.notes,
            "samples": self.samples, "activity": self.activity,
            "pitch": self.pitch, "delays": self.delays,
        });
        let mut out = BufWriter::new(File::create(path)?);
        serde_json::to_writer(&mut out, &report)?;
        writeln!(out)?;
        out.flush()?;
        Ok(())
    }
}

/// Write three aligned diagnostics with one shared static gain. The last
/// uses tapped returns, while mix.wav is the actual processed mix.
pub(crate) fn previews(folder: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let inputs = [
        "dry-bass",
        "dry-keys",
        "dry-lead",
        "dry-counter",
        "dry-pad",
        "return-plate",
        "return-pad-tail",
        "return-echo",
    ];
    let mut readers = inputs
        .iter()
        .map(|name| WavReader::open(folder.join(format!("{name}.wav"))))
        .collect::<Result<Vec<_>, _>>()?;
    let spec = readers[0].spec();
    let len = readers[0].len();
    if readers
        .iter()
        .any(|reader| reader.spec() != spec || reader.len() != len)
    {
        return Err("diagnostic input lengths or rates differ".into());
    }
    let mut streams: Vec<_> = readers.iter_mut().map(WavReader::samples::<f32>).collect();
    let mut combined = Vec::with_capacity(len as usize);
    let mut peak = 0.0f32;
    for _ in 0..len {
        let mut frame = [0.0f32; 8];
        for (x, stream) in frame.iter_mut().zip(&mut streams) {
            *x = stream.next().ok_or("short diagnostic input")??;
        }
        let rhythm = frame[0] + frame[1];
        let melody = rhythm + frame[2] + frame[3];
        let tails = melody + frame[4..].iter().sum::<f32>();
        for x in [rhythm, melody, tails] {
            peak = peak.max(x.abs());
        }
        combined.push([rhythm, melody, tails]);
    }
    let gain = (0.8 / peak).min(1.0);
    let stages = ["01-bass-keys", "02-add-melody", "03-add-pad-and-returns"];
    for (i, name) in stages.into_iter().enumerate() {
        let mut out = WavWriter::create(folder.join(format!("{name}.wav")), spec)?;
        for parts in &combined {
            out.write_sample(parts[i] * gain)?;
        }
        out.finalize()?;
    }
    Ok(())
}
