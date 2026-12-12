//! Render one phrase on each synthesized instrument, for A/B listening
//! (docs/PLAN2.md I1, B1): a soft-to-hard arpeggio and a held chord, dry;
//! for basses a soft-to-hard line and a held low note.
//!
//! cargo run --release --example instruments -- <out dir> [instrument names...]
//!
//! Without names it renders every instrument. Names as `Inst::name`, such
//! as "vibraphone", "modal vibraphone", "e-piano", "pickup e-piano",
//! "round bass", "finger bass".

use endless_lofi_core::rng::Rng;
use endless_lofi_core::synth::{Bus, Inst, Kind, Voice};
use std::fs::File;
use std::io::{BufWriter, Write};

const SR: u32 = 44_100;

/// (start s, midi note, velocity, length s)
const PHRASE: [(f32, f32, f32, f32); 11] = [
    (0.0, 60.0, 0.3, 0.45),
    (0.5, 64.0, 0.45, 0.45),
    (1.0, 67.0, 0.6, 0.45),
    (1.5, 72.0, 0.8, 0.45),
    (2.0, 76.0, 1.0, 0.9),
    (3.0, 71.0, 0.6, 0.9),
    (4.0, 57.0, 0.6, 2.4),
    (4.0, 60.0, 0.55, 2.4),
    (4.0, 64.0, 0.55, 2.4),
    (4.0, 67.0, 0.6, 2.4),
    (4.0, 71.0, 0.65, 2.4),
];

/// A bass line: soft to hard up from E1, a fifth and octave, a held A1.
const BASS_PHRASE: [(f32, f32, f32, f32); 9] = [
    (0.0, 28.0, 0.3, 0.45),
    (0.5, 35.0, 0.45, 0.45),
    (1.0, 40.0, 0.6, 0.2),
    (1.25, 40.0, 0.6, 0.2),
    (1.5, 38.0, 0.8, 0.45),
    (2.0, 33.0, 1.0, 0.9),
    (3.0, 36.0, 0.6, 0.45),
    (3.5, 38.0, 0.7, 0.45),
    (4.0, 33.0, 0.75, 2.4),
];

fn is_bass(inst: Inst) -> bool {
    inst.name().ends_with("bass")
}

fn render(inst: Inst) -> Vec<f32> {
    let sr = SR as f32;
    let patch = inst.preset();
    let mut rng = Rng::new(7);
    let (phrase, mix): (&[(f32, f32, f32, f32)], f32) = if is_bass(inst) {
        (&BASS_PHRASE, 0.25)
    } else {
        (&PHRASE, 0.2)
    };
    let mut voices: Vec<Voice> = phrase
        .iter()
        .enumerate()
        .map(|(i, &(start, note, vel, len))| {
            let kind = Kind::from_patch(&patch, &mut rng);
            let hz = 440.0 * 2f32.powf((note - 69.0) / 12.0);
            Voice::new(
                kind,
                Bus::Keys,
                hz,
                vel,
                (start * sr) as i64,
                (len * sr) as i64,
                0.0,
                patch.gain,
                i as u64 + 1,
            )
        })
        .collect();
    let n = (8.0 * sr) as usize;
    (0..n)
        .map(|_| voices.iter_mut().map(|v| v.tick(sr)).sum::<f32>() * mix)
        .collect()
}

fn write_wav(path: &str, x: &[f32]) -> std::io::Result<()> {
    let mut w = BufWriter::new(File::create(path)?);
    let data = (x.len() * 2) as u32;
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data).to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?;
    w.write_all(&SR.to_le_bytes())?;
    w.write_all(&(SR * 2).to_le_bytes())?;
    w.write_all(&2u16.to_le_bytes())?;
    w.write_all(&16u16.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&data.to_le_bytes())?;
    for s in x {
        let v = (s.clamp(-1.0, 1.0) * 32_767.0) as i16;
        w.write_all(&v.to_le_bytes())?;
    }
    w.flush()
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.first().cloned().unwrap_or_else(|| ".".into());
    std::fs::create_dir_all(&dir)?;
    let insts: Vec<Inst> = if args.len() > 1 {
        args[1..]
            .iter()
            .map(|n| Inst::from_name(n).unwrap_or_else(|| panic!("unknown instrument {n}")))
            .collect()
    } else {
        Inst::ALL
            .into_iter()
            .filter(|&i| i.tone_range().is_some() || is_bass(i))
            .collect()
    };
    for inst in insts {
        let path = format!("{dir}/{}.wav", inst.name().replace(' ', "-"));
        write_wav(&path, &render(inst))?;
        println!("wrote {path}");
    }
    Ok(())
}
