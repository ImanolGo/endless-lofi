//! `cargo xtask bench [seconds] [seeds]`: how fast the engine renders
//! (docs/PLAN3.md R0).
//!
//! Each mood renders `seconds` from seeds 1 to `seeds`, with the embedded
//! kits and instruments loaded, in blocks of 128 frames at 48 kHz (the
//! AudioWorklet's block), on this thread only. Per mood it prints the
//! real-time factor (seconds of audio per second of this thread's CPU time,
//! so other work on the machine barely moves it; wall time where the
//! kernel doesn't say), and the worst and the 99th- and 99.9th-percentile
//! block as a share of the block's 2.67 ms. Blocks are timed by the wall
//! clock, so a busy machine shows up in the worst block: run it on an idle
//! one. Then a second, timed
//! render of seed 1 says where the time goes: per stage of a frame and per
//! kind of voice (the core's `profile` feature, with this module's clock).
//!
//! Section 4 of PLAN3 sets the desktop budget: a real-time factor of at
//! least 20 for every mood, and no block over 25% of its duration. `--check`
//! exits with an error when a mood misses it.

use endless_lofi_core::profile::{Profile, KINDS, STAGES};
use endless_lofi_core::Mood;
use std::sync::OnceLock;
use std::time::Instant;

/// The AudioWorklet's block at 48 kHz.
pub const BLOCK: usize = 128;
pub const SR: u32 = 48_000;
/// PLAN3 section 4: real-time factor on one core, at least.
pub const MIN_RTF: f64 = 20.0;
/// PLAN3 section 4: the worst block, at most this share of its duration.
pub const MAX_WORST: f64 = 0.25;

#[derive(Clone, Debug, Default)]
pub struct Bench {
    /// Seconds of audio per second of work.
    pub rtf: f64,
    /// Whether `rtf` is from the thread's CPU time (else wall time).
    pub cpu_time: bool,
    /// Block times as a share of the block's duration.
    pub worst: f64,
    pub p99: f64,
    pub p999: f64,
    /// Where the worst block fell: seed and seconds into the render.
    pub worst_at: (u64, f64),
}

impl Bench {
    pub fn passes(&self) -> bool {
        self.rtf >= MIN_RTF && self.worst <= MAX_WORST
    }
}

/// PLAN3 section 4, the web: the worst block at most this share of its
/// duration (in the AudioWorklet on a mid-range laptop).
pub const MAX_WORST_WEB: f64 = 0.5;

/// One mood of `cargo xtask bench --web`.
#[derive(Clone, Debug, Default)]
pub struct WebBench {
    pub mood: String,
    pub bench: Bench,
    /// The longest `lofi_keys_step`, in ms, and how many there were.
    pub step_ms: f64,
    pub steps: u32,
    /// The worst block once the instruments are all in (a share of the
    /// block): without the start's compiling and loading.
    pub steady: f64,
    /// Seconds of playback until the instruments were all in.
    pub load_s: f64,
    /// The engine's WebAssembly memory at the end, MiB.
    pub memory_mib: f64,
    /// The longest start (compiling the module, the worklet's warm-up and
    /// the player), ms: before the first sound, not in a block.
    pub start_ms: f64,
    /// Blocks a garbage collection overlapped (left out of the worst
    /// blocks), and the longest of them as a share of the block.
    pub gc_blocks: u32,
    pub gc_worst: f64,
}

impl WebBench {
    pub fn passes(&self) -> bool {
        self.bench.worst <= MAX_WORST_WEB
    }
}

/// Build engine.wasm and time it in Node, as the AudioWorklet runs it
/// (`bench_web.mjs` says how): `seconds` of each mood from seeds 1 to
/// `seeds`. Needs `node` on the PATH.
pub fn bench_web(
    root: &std::path::Path,
    seconds: f64,
    seeds: u64,
) -> Result<Vec<WebBench>, String> {
    use crate::web::{cargo, target_dir, WASM};
    cargo(
        root,
        &[
            "build",
            "--release",
            "--lib",
            "-p",
            "endless-lofi-wasm",
            "--target",
            WASM,
        ],
    )?;
    let target = target_dir(root);
    let wasm = target
        .join(WASM)
        .join("release")
        .join("endless_lofi_wasm.wasm");
    let keys = root.join("crates/endless-lofi-assets/data/keys.lofikit");
    let script = target.join("bench_web.mjs");
    std::fs::write(&script, include_str!("bench_web.mjs"))
        .map_err(|e| format!("{}: {e}", script.display()))?;
    let out = std::process::Command::new("node")
        .arg("--expose-gc")
        .arg(&script)
        .arg(&wasm)
        .arg(&keys)
        .arg(seconds.to_string())
        .arg(seeds.to_string())
        .output()
        .map_err(|e| format!("node: {e} (the web bench needs Node.js on the PATH)"))?;
    if !out.status.success() {
        return Err(format!("node: {}", String::from_utf8_lossy(&out.stderr)));
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(parse_web)
        .collect()
}

/// One line of `bench_web.mjs`.
fn parse_web(line: &str) -> Result<WebBench, String> {
    let f: Vec<&str> = line.split_whitespace().collect();
    let num = |i: usize| -> Result<f64, String> {
        f.get(i)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| format!("bench_web.mjs: unexpected line {line:?}"))
    };
    Ok(WebBench {
        mood: f.first().unwrap_or(&"?").to_string(),
        bench: Bench {
            rtf: num(1)?,
            cpu_time: num(2)? == 1.0,
            p99: num(3)?,
            p999: num(4)?,
            worst: num(5)?,
            worst_at: (num(6)? as u64, num(7)?),
        },
        step_ms: num(8)?,
        steps: num(9)? as u32,
        steady: num(10)?,
        load_s: num(11)?,
        memory_mib: num(12)?,
        start_ms: num(13)?,
        gc_blocks: num(14)? as u32,
        gc_worst: num(15)?,
    })
}

/// Render `seconds` of `mood` from each of `seeds`, a block at a time,
/// timing every block.
pub fn bench(mood: Mood, seeds: &[u64], seconds: f64) -> Bench {
    let block_s = BLOCK as f64 / SR as f64;
    let blocks = (seconds / block_s).ceil() as usize;
    let mut times = Vec::with_capacity(blocks * seeds.len());
    let mut worst_at = (0, 0.0);
    let mut worst = 0.0;
    let mut buf = vec![0.0f32; BLOCK * 2];
    let mut cpu = Some(0.0);
    for &seed in seeds {
        let mut engine = crate::engine(SR as f32, seed, mood);
        let start = thread_cpu();
        for b in 0..blocks {
            let t = Instant::now();
            engine.render(&mut buf);
            let d = t.elapsed().as_secs_f64();
            std::hint::black_box(&buf);
            if d > worst {
                worst = d;
                worst_at = (seed, b as f64 * block_s);
            }
            times.push(d);
        }
        cpu = match (cpu, start, thread_cpu()) {
            (Some(c), Some(a), Some(b)) => Some(c + b - a),
            _ => None,
        };
    }
    let total: f64 = times.iter().sum();
    times.sort_by(f64::total_cmp);
    let at = |q: f64| times[((times.len() - 1) as f64 * q) as usize] / block_s;
    let audio = times.len() as f64 * block_s;
    Bench {
        rtf: audio / cpu.unwrap_or(total),
        cpu_time: cpu.is_some(),
        worst: worst / block_s,
        p99: at(0.99),
        p999: at(0.999),
        worst_at,
    }
}

/// This thread's CPU time in seconds, from the scheduler's own count
/// (Linux); `None` elsewhere.
pub(crate) fn thread_cpu() -> Option<f64> {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let ns: u64 = s.split_whitespace().next()?.parse().ok()?;
    Some(ns as f64 * 1e-9)
}

/// Nanoseconds since the first call: the clock lent to the engine.
fn clock() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

/// What one reading of [`clock`] costs, in nanoseconds (the median of a
/// few runs), so it can be taken out of the profile.
pub fn clock_cost() -> f64 {
    let mut runs: Vec<f64> = (0..9)
        .map(|_| {
            let n = 200_000;
            let t = Instant::now();
            for _ in 0..n {
                std::hint::black_box(clock());
            }
            t.elapsed().as_nanos() as f64 / n as f64
        })
        .collect();
    runs.sort_by(f64::total_cmp);
    runs[runs.len() / 2]
}

/// Render `seconds` of `mood` from `seed` with the clock lent, and return
/// where the time went.
pub fn profile(mood: Mood, seed: u64, seconds: f64) -> Profile {
    let mut engine = crate::engine(SR as f32, seed, mood);
    engine.set_clock(Some(clock));
    let mut buf = vec![0.0f32; BLOCK * 2];
    let blocks = (seconds * SR as f64 / BLOCK as f64).ceil() as usize;
    for _ in 0..blocks {
        engine.render(&mut buf);
    }
    engine.profile().clone()
}

/// Names and their shares of the frame's time, largest first.
pub type Shares = Vec<(&'static str, f64)>;

/// A profile as shares of the frame's time, with the clock's cost taken
/// out of each lap: stages, then the voice kinds that took at least 0.5%.
pub fn shares(p: &Profile, clock_ns: f64) -> (Shares, Shares) {
    let net = |ns: u64, laps: u64| (ns as f64 - clock_ns * laps as f64).max(0.0);
    let stages: Vec<f64> = (0..STAGES.len())
        .map(|i| net(p.stage_ns[i], p.stage_laps[i]))
        .collect();
    let kinds: Vec<f64> = (0..KINDS.len())
        .map(|i| net(p.kind_ns[i], p.kind_ticks[i]))
        .collect();
    // The voices stage holds the time between the last voice and its lap;
    // the kinds hold the rest of it.
    let voices: f64 = kinds.iter().sum::<f64>() + stages[1];
    let total: f64 = stages.iter().sum::<f64>() + kinds.iter().sum::<f64>();
    let mut st: Vec<_> = STAGES
        .iter()
        .zip(&stages)
        .enumerate()
        .map(|(i, (&n, &v))| (n, if i == 1 { voices } else { v } / total))
        .collect();
    st.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut ki: Vec<_> = KINDS
        .iter()
        .zip(&kinds)
        .map(|(&n, &v)| (n, v / total))
        .filter(|&(_, s)| s >= 0.005)
        .collect();
    ki.sort_by(|a, b| b.1.total_cmp(&a.1));
    (st, ki)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_web_bench_lines() {
        let b =
            parse_web("work 9.5 1 0.27 0.4 0.52 3 12.5 0.8 210 0.3 34.6 141 55.5 4 1.3").unwrap();
        assert_eq!(b.mood, "work");
        assert_eq!(b.bench.worst_at, (3, 12.5));
        assert!(b.bench.cpu_time && b.steps == 210 && !b.passes());
        assert_eq!((b.steady, b.load_s, b.memory_mib), (0.3, 34.6, 141.0));
        assert_eq!(b.start_ms, 55.5);
        assert_eq!((b.gc_blocks, b.gc_worst), (4, 1.3));
        assert!(parse_web("work 9.5").is_err());
    }

    /// Lending the clock changes no sample of the output.
    #[test]
    fn profiling_changes_nothing() {
        for mood in [Mood::Focus, Mood::Sleep] {
            let mut a = crate::engine(SR as f32, 3, mood);
            let mut b = crate::engine(SR as f32, 3, mood);
            b.set_clock(Some(clock));
            let mut x = vec![0.0f32; BLOCK * 2];
            let mut y = vec![0.0f32; BLOCK * 2];
            for _ in 0..(5 * SR as usize / BLOCK) {
                a.render(&mut x);
                b.render(&mut y);
                assert!(x.iter().zip(&y).all(|(p, q)| p.to_bits() == q.to_bits()));
            }
            assert!(b.profile().stage_laps[0] > 0);
            assert!(b.profile().peak_voices > 0);
        }
    }
}
