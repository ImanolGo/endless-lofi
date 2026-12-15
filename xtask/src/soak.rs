//! `cargo xtask soak [hours] [seed] [--check]`: long runs (docs/PLAN3.md
//! R1). Every mood plays `hours` from `seed`, each on its own thread, as
//! the app does (the embedded instruments loaded, 128-frame blocks at
//! 48 kHz), and each 10-minute window is measured:
//!
//! - every sample finite and at or under full scale;
//! - integrated loudness, against the mood's target;
//! - the most voices sounding at once, and the voices stolen at the
//!   engine's limit: a problem only if one was louder than `AUDIBLE_STEAL`;
//! - the render's CPU time, as a real-time factor;
//! - the heap the mood's thread holds (`Counting`, the xtask's allocator),
//!   and, for the record, the whole process's resident memory.
//!
//! Over the run (two hours or more): the loudness trend (a line through
//! the windows) within `MAX_DRIFT_LU` an hour, no heap growth after the
//! first hour, and the last hour's speed (its median window) within
//! `MAX_SLOWDOWN` of the first hour's (PLAN3 section 4, long runs). A
//! single slow window is a dense passage, not a slowdown: only one that
//! grows over the session counts. The heap is counted per
//! thread because the process's memory isn't one mood's: it falls as the
//! quicker moods finish.
//!
//! `--check` fails when a window breaks one of `Soak::problems`. A short
//! run (20 minutes: `cargo xtask soak 0.333 1 --check`) is the nightly
//! version.

use crate::bench::{thread_cpu, BLOCK, SR};
use ebur128::{EbuR128, Mode};
use endless_lofi_core::Mood;

/// The window each line measures (s).
pub const WINDOW_S: u32 = 600;
/// How far a window's loudness may sit from the mood's target (LU): a
/// window holds a few tracks, quieter and louder ones.
pub const WINDOW_LU: f64 = 3.0;
/// How much slower the last hour may render than the first (their median
/// windows' real-time factors): more is a cost that grows with the
/// session, such as denormals or a list that keeps growing.
pub const MAX_SLOWDOWN: f64 = 1.25;
/// Windows shorter than this (the last, when the run isn't a whole number
/// of windows) are too short to hold their loudness to the target.
pub const MIN_LOUDNESS_S: u32 = 300;
/// A voice stolen at the limit louder than this (its recent peak, −60
/// dBFS) may be heard stopping. The oldest voice goes first, and in a
/// dense track it is a pad's tail far under this; reaching the limit is
/// not a problem in itself (docs/PLAN3.md R1).
pub const AUDIBLE_STEAL: f32 = 1e-3;
/// The most the loudness may drift (LU per hour), from a line fitted
/// through the windows.
pub const MAX_DRIFT_LU: f64 = 1.0;
/// The most a mood's heap may grow after its first hour (MB).
pub const MAX_GROWTH_MB: f64 = 1.0;
/// How long a run must be for the drift and growth checks (s).
pub const TREND_S: u32 = 7200;

#[derive(Clone, Debug)]
pub struct Window {
    /// Start of the window (s into the session) and its length (s).
    pub start_s: u32,
    pub len_s: u32,
    pub lufs: f64,
    /// Largest sample magnitude.
    pub peak: f32,
    pub non_finite: u64,
    pub max_voices: usize,
    /// Voices stolen at the limit in the window, and the loudest one's
    /// recent peak (linear).
    pub stolen: u64,
    pub loudest_stolen: f32,
    /// Seconds of audio per second of CPU (`None` without a thread clock).
    pub rtf: Option<f64>,
    /// The real-time factor of a reference render on the same thread at
    /// the window's end (`reference_rtf`): how fast the machine is just
    /// then, which changes as other threads finish or other work runs.
    pub ref_rtf: Option<f64>,
    /// Tracks started by the end of the window.
    pub tracks: u64,
    /// The heap the mood's thread holds at the window's end (MB), when
    /// `Counting` is the allocator.
    pub heap_mb: Option<f64>,
    /// The whole process's resident memory at the window's end (MB),
    /// where `/proc/self/statm` tells it.
    pub rss_mb: Option<f64>,
}

/// An allocator that counts, per thread, the bytes allocated less those
/// freed. A binary that sets it as its `#[global_allocator]` gives the
/// soak each mood's heap; the engine lives on its own thread, so what it
/// frees, it allocated there.
pub struct Counting;

std::thread_local! {
    static HEAP: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
}
static COUNTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn count(bytes: i64) {
    // `try_with`: a thread being torn down has no counter left.
    let _ = HEAP.try_with(|h| h.set(h.get() + bytes));
}

// SAFETY: every call goes to the system allocator unchanged; the counting
// touches a const-initialised thread-local, which doesn't allocate.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        COUNTING.store(true, std::sync::atomic::Ordering::Relaxed);
        count(layout.size() as i64);
        unsafe { std::alloc::System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        count(-(layout.size() as i64));
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        COUNTING.store(true, std::sync::atomic::Ordering::Relaxed);
        count(layout.size() as i64);
        unsafe { std::alloc::System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, new: usize) -> *mut u8 {
        count(new as i64 - layout.size() as i64);
        unsafe { std::alloc::System.realloc(ptr, layout, new) }
    }
}

/// The heap this thread holds (MB), if `Counting` is the allocator.
pub fn heap_mb() -> Option<f64> {
    COUNTING
        .load(std::sync::atomic::Ordering::Relaxed)
        .then(|| HEAP.with(|h| h.get()) as f64 / 1e6)
}

/// The process's resident memory (MB), on Linux.
pub fn rss_mb() -> Option<f64> {
    let s = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: f64 = s.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096.0 / 1e6)
}

pub struct Soak {
    pub mood: Mood,
    pub windows: Vec<Window>,
}

impl Soak {
    /// The loudness trend (LU per hour): the slope of a line fitted
    /// through the full windows. `None` for a run under `TREND_S`.
    pub fn drift(&self) -> Option<f64> {
        let pts: Vec<(f64, f64)> = self
            .windows
            .iter()
            .filter(|w| w.len_s >= MIN_LOUDNESS_S && w.lufs.is_finite())
            .map(|w| (f64::from(w.start_s) / 3600.0, w.lufs))
            .collect();
        let span = self.windows.last().map_or(0, |w| w.start_s + w.len_s);
        if span < TREND_S || pts.len() < 3 {
            return None;
        }
        let n = pts.len() as f64;
        let (mx, my) = (
            pts.iter().map(|p| p.0).sum::<f64>() / n,
            pts.iter().map(|p| p.1).sum::<f64>() / n,
        );
        let sxy: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
        let sxx: f64 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
        Some(sxy / sxx)
    }

    /// How much the mood's heap grew after its first hour (MB): the last
    /// window against the most in the first hour. `None` for a run under
    /// `TREND_S` or without the heap figure.
    pub fn growth_mb(&self) -> Option<f64> {
        let span = self.windows.last().map_or(0, |w| w.start_s + w.len_s);
        if span < TREND_S {
            return None;
        }
        let first = self
            .windows
            .iter()
            .filter(|w| w.start_s < 3600)
            .filter_map(|w| w.heap_mb)
            .fold(f64::NEG_INFINITY, f64::max);
        let last = self.windows.last()?.heap_mb?;
        first.is_finite().then_some(last - first)
    }

    /// How much slower the last hour renders than the first: the first
    /// hour's median real-time factor over the last hour's, each window's
    /// taken against the reference render's at the time (`ref_rtf`), so
    /// the machine's speed, which rises as other moods finish, cancels
    /// out. `None` for a run under `TREND_S` or without a thread clock.
    pub fn slowdown(&self) -> Option<f64> {
        let span = self.windows.last().map_or(0, |w| w.start_s + w.len_s);
        if span < TREND_S {
            return None;
        }
        let median = |pick: &dyn Fn(&Window) -> bool| {
            let mut v: Vec<f64> = self
                .windows
                .iter()
                .filter(|w| pick(w) && w.len_s >= MIN_LOUDNESS_S)
                .filter_map(|w| Some(w.rtf? / w.ref_rtf?))
                .collect();
            v.sort_by(f64::total_cmp);
            v.get(v.len() / 2).copied()
        };
        let first = median(&|w| w.start_s < 3600)?;
        let last = median(&|w| w.start_s + 3600 >= span)?;
        Some(first / last)
    }

    /// What is wrong with the run, one line each; empty if nothing.
    pub fn problems(&self) -> Vec<String> {
        let target = crate::target(self.mood);
        let mut out = Vec::new();
        for w in &self.windows {
            let at = format!("{} at {}", self.mood.name(), clock(w.start_s));
            if w.non_finite > 0 {
                out.push(format!("{at}: {} samples not finite", w.non_finite));
            }
            if w.peak > 1.0 {
                out.push(format!("{at}: peak {:.3} over full scale", w.peak));
            }
            if w.len_s >= MIN_LOUDNESS_S && (w.lufs - target).abs() > WINDOW_LU {
                out.push(format!(
                    "{at}: {:.1} LUFS, more than {WINDOW_LU} LU from {target}",
                    w.lufs
                ));
            }
            if w.loudest_stolen > AUDIBLE_STEAL {
                out.push(format!(
                    "{at}: {} voices stolen at the limit, the loudest at {:.0} dBFS (over {:.0})",
                    w.stolen,
                    20.0 * w.loudest_stolen.log10(),
                    20.0 * AUDIBLE_STEAL.log10()
                ));
            }
        }
        if let Some(d) = self.drift() {
            if d.abs() > MAX_DRIFT_LU {
                out.push(format!(
                    "{}: loudness drifts {d:+.2} LU an hour",
                    self.mood.name()
                ));
            }
        }
        if let Some(x) = self.slowdown() {
            if x > MAX_SLOWDOWN {
                out.push(format!(
                    "{}: the last hour renders {x:.2}x slower than the first",
                    self.mood.name()
                ));
            }
        }
        if let Some(g) = self.growth_mb() {
            if g > MAX_GROWTH_MB {
                out.push(format!(
                    "{}: the heap grew {g:.2} MB after the first hour",
                    self.mood.name()
                ));
            }
        }
        out
    }
}

/// `h:mm`.
pub fn clock(s: u32) -> String {
    format!("{}:{:02}", s / 3600, s / 60 % 60)
}

/// Play `mood` for `seconds` from `seed` and measure each window.
/// Seconds of audio the reference render plays.
const REFERENCE_S: u32 = 2;

/// The real-time factor of a fixed render: a fresh engine of `mood`, seed
/// 1, no instruments, its first `REFERENCE_S`, timed on this thread. The
/// same work every time, so it measures the machine, not the music.
pub fn reference_rtf(mood: Mood) -> Option<f64> {
    let mut engine = endless_lofi_core::Engine::new(SR as f32, 1, mood);
    let mut buf = [0.0f32; 2 * BLOCK];
    let t0 = thread_cpu()?;
    for _ in 0..(REFERENCE_S * SR) as usize / BLOCK {
        engine.render(&mut buf);
    }
    let cpu = thread_cpu()? - t0;
    (cpu > 0.0).then(|| f64::from(REFERENCE_S) / cpu)
}

pub fn soak(mood: Mood, seed: u64, seconds: u32) -> Soak {
    let mut engine = crate::engine(SR as f32, seed, mood);
    let mut buf = [0.0f32; 2 * BLOCK];
    let blocks_per_window = (WINDOW_S * SR) as usize / BLOCK;
    let windows = seconds.div_ceil(WINDOW_S);
    let mut out = Vec::new();
    for k in 0..windows {
        let len = (seconds - k * WINDOW_S).min(WINDOW_S);
        let blocks = (len * SR) as usize / BLOCK;
        let mut meter = EbuR128::new(2, SR, Mode::I).expect("ebur128 meter");
        let (mut peak, mut non_finite, mut max_voices) = (0.0f32, 0u64, 0usize);
        let (mut stolen, mut loudest_stolen) = (0u64, 0.0f32);
        let mut cpu = 0.0;
        for _ in 0..blocks.min(blocks_per_window) {
            let t0 = thread_cpu();
            engine.render(&mut buf);
            if let (Some(a), Some(b)) = (t0, thread_cpu()) {
                cpu += b - a;
            }
            for &s in &buf {
                if s.is_finite() {
                    peak = peak.max(s.abs());
                } else {
                    non_finite += 1;
                }
            }
            max_voices = max_voices.max(engine.voice_count());
            let st = engine.take_stolen();
            stolen += st.count;
            loudest_stolen = loudest_stolen.max(st.loudest);
            meter.add_frames_f32(&buf).expect("ebur128 frames");
        }
        let audio_s = (blocks * BLOCK) as f64 / f64::from(SR);
        out.push(Window {
            start_s: k * WINDOW_S,
            len_s: len,
            lufs: meter.loudness_global().unwrap_or(f64::NEG_INFINITY),
            peak,
            non_finite,
            max_voices,
            stolen,
            loudest_stolen,
            rtf: (cpu > 0.0).then(|| audio_s / cpu),
            ref_rtf: reference_rtf(mood),
            tracks: engine.status().track,
            heap_mb: heap_mb(),
            rss_mb: rss_mb(),
        });
    }
    Soak { mood, windows: out }
}

/// Every mood at once, a thread each.
pub fn soak_all(seed: u64, seconds: u32) -> Vec<Soak> {
    std::thread::scope(|s| {
        let runs: Vec<_> = Mood::ALL
            .into_iter()
            .map(|m| s.spawn(move || soak(m, seed, seconds)))
            .collect();
        runs.into_iter()
            .map(|r| r.join().expect("soak thread"))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(lufs: impl Fn(u32) -> f64, heap: impl Fn(u32) -> f64) -> Soak {
        let windows = (0..18)
            .map(|k| Window {
                start_s: k * WINDOW_S,
                len_s: WINDOW_S,
                lufs: lufs(k),
                peak: 0.5,
                non_finite: 0,
                max_voices: 10,
                stolen: 0,
                loudest_stolen: 0.0,
                rtf: Some(10.0),
                ref_rtf: Some(20.0),
                tracks: u64::from(k),
                heap_mb: Some(heap(k)),
                rss_mb: Some(300.0),
            })
            .collect();
        Soak {
            mood: Mood::Focus,
            windows,
        }
    }

    #[test]
    fn drift_and_growth_are_caught() {
        // Three hours, level, with the window-to-window wobble of tracks.
        let steady = run(|k| -16.0 + if k % 2 == 0 { 0.8 } else { -0.8 }, |_| 20.0);
        assert!(steady.drift().unwrap().abs() < 0.2);
        assert!(steady.problems().is_empty(), "{:?}", steady.problems());
        // 2 LU an hour quieter: 1/3 LU a window.
        let drifting = run(|k| -15.0 - f64::from(k) / 3.0, |_| 20.0);
        assert!((drifting.drift().unwrap() + 2.0).abs() < 1e-9);
        assert!(drifting.problems().iter().any(|p| p.contains("drifts")));
        // A quarter of a MB a window, after the first hour too.
        let leaking = run(|_| -16.0, |k| 20.0 + f64::from(k) / 4.0);
        assert!(leaking.problems().iter().any(|p| p.contains("grew")));

        // One slow window (a dense passage) is fine; a run that slows
        // down hour by hour is not.
        let mut dense = run(|_| -16.0, |_| 20.0);
        dense.windows[7].rtf = Some(4.0);
        assert!(dense.problems().is_empty(), "{:?}", dense.problems());
        let mut slowing = run(|_| -16.0, |_| 20.0);
        for (k, w) in slowing.windows.iter_mut().enumerate() {
            w.rtf = Some(10.0 / (1.0 + k as f64 / 10.0));
        }
        assert!(slowing.slowdown().unwrap() > 1.5);
        assert!(slowing.problems().iter().any(|p| p.contains("slower")));
        // Voices stolen at the limit: a tail at -80 dBFS is fine, a voice
        // at -40 is not.
        let mut dense = run(|_| -16.0, |_| 20.0);
        dense.windows[4].stolen = 80;
        dense.windows[4].loudest_stolen = 1e-4;
        assert!(dense.problems().is_empty(), "{:?}", dense.problems());
        dense.windows[4].loudest_stolen = 1e-2;
        assert!(dense.problems().iter().any(|p| p.contains("stolen")));
    }
}
