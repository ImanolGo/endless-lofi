//! The README's library example: the engine fills buffers for any audio
//! output. Without samples it plays its own synthesized instruments and
//! drums; `endless_lofi_assets::bank()` (feature `engine`) adds the
//! sampled ones.
//!
//! cargo run --release --example quick_start

use endless_lofi_core::{Command, Engine, Mood};

fn main() {
    // Same seed, same music.
    let mut engine = Engine::new(48_000.0, 42, Mood::Focus);
    // Interleaved stereo: [L, R, L, R, ...].
    let mut buffer = [0.0f32; 2 * 512];
    let mut peak = 0.0f32;
    for block in 0..2_000 {
        if block == 1_000 {
            // Changes after a one-bar transition.
            engine.apply(Command::SetMood(Mood::Relax));
        }
        // Real-time safe: call it from your audio callback.
        engine.render(&mut buffer);
        peak = buffer.iter().fold(peak, |p, s| p.max(s.abs()));
    }
    println!(
        "rendered {:.1} s, peak {peak:.2}",
        2_000.0 * 512.0 / 48_000.0
    );
}
