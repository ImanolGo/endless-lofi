//! `cargo xtask variety [minutes] [seed]`: what a long session of each
//! mood is made of (docs/PLAN2.md, step T0). The engine is advanced
//! without making sound (`Engine::advance`), so 90 minutes take a few
//! seconds; the composer decides exactly what it would while playing.
//!
//! For each mood it prints the share of every value per category
//! (instrument per role, kit, groove, drummer, progression, form, hook
//! form, key, tempo), the longest run of one value over consecutive
//! tracks, and the smallest gap between two tracks with the same
//! (progression, groove, lead) triple. PLAN2.md V1 sets the targets: no
//! instrument above 25% of a role, no triple again within 30 tracks.

use endless_lofi_core::Mood;
use std::collections::HashMap;

/// Most a single instrument should hold of a role (PLAN2.md V1).
pub const MAX_ROLE_SHARE: f64 = 0.25;
/// Fewest tracks between two identical (progression, groove, lead) triples.
pub const MIN_TRIPLE_GAP: usize = 30;

/// The roles, in `Status::instruments` order.
pub const ROLES: [&str; 5] = ["keys", "lead", "counter", "pad", "bass"];

/// What one track was made of.
#[derive(Clone, Debug, Default)]
pub struct TrackInfo {
    /// Instrument per role (the composer's choice; a sampled stand-in may
    /// play it, see `sampled`).
    pub instruments: [String; 5],
    pub sampled: [bool; 5],
    pub kit: String,
    pub groove: String,
    pub drummer: String,
    pub progression: String,
    /// The sections of its form, joined with "-".
    pub form: String,
    pub hook: String,
    pub key: String,
    pub bpm: u32,
}

impl TrackInfo {
    /// The values of every category, in `CATEGORIES` order.
    pub fn values(&self) -> Vec<String> {
        let mut v: Vec<String> = self.instruments.to_vec();
        v.extend([
            self.kit.clone(),
            self.groove.clone(),
            self.drummer.clone(),
            self.progression.clone(),
            self.form.clone(),
            self.hook.clone(),
            self.key.clone(),
            self.bpm.to_string(),
        ]);
        v
    }

    fn triple(&self) -> (&str, &str, &str) {
        (&self.progression, &self.groove, &self.instruments[1])
    }
}

/// Category names, in `TrackInfo::values` order.
pub const CATEGORIES: [&str; 13] = [
    "keys",
    "lead",
    "counter",
    "pad",
    "bass",
    "kit",
    "groove",
    "drummer",
    "progression",
    "form",
    "hook form",
    "key",
    "tempo",
];

/// The complete tracks of `minutes` of `mood` from `seed`.
pub fn tracks(mood: Mood, seed: u64, minutes: f32) -> Vec<TrackInfo> {
    const SR: u32 = 44_100;
    let mut engine = crate::engine(SR as f32, seed, mood);
    // A quarter of a second at a time: sections last several seconds.
    let chunk = (SR / 4) as u64;
    let total = (minutes as f64 * 60.0 * SR as f64) as u64;
    let start = |e: &endless_lofi_core::Engine| {
        let st = e.status();
        let drums = st.drums != "none";
        TrackInfo {
            instruments: st.instruments.map(String::from),
            sampled: st.sampled.map(|s| s.is_some()),
            kit: if drums {
                e.drum_kit().into()
            } else {
                "—".into()
            },
            groove: st.drums.into(),
            drummer: if drums {
                e.drummer().unwrap_or("none").into()
            } else {
                "—".into()
            },
            progression: st.progression.into(),
            form: st.arrangement.into(),
            hook: st.melody.into(),
            key: st.key.into(),
            bpm: st.bpm.round() as u32,
        }
    };
    let mut done = Vec::new();
    let mut current = start(&engine);
    let (mut track, mut section) = (engine.status().track, engine.status().section);
    let mut played = 0;
    while played < total {
        engine.advance(chunk);
        played += chunk;
        let st = engine.status();
        if st.track != track {
            done.push(std::mem::replace(&mut current, start(&engine)));
            (track, section) = (st.track, st.section);
        } else if st.section != section {
            section = st.section;
            current.form.push('-');
            current.form.push_str(st.arrangement);
        }
    }
    done
}

/// Share of each value, most common first.
pub fn shares<'a>(values: impl Iterator<Item = &'a str>) -> Vec<(String, f64)> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut n = 0;
    for v in values {
        *counts.entry(v).or_default() += 1;
        n += 1;
    }
    let mut out: Vec<(String, f64)> = counts
        .into_iter()
        .map(|(k, c)| (k.to_string(), c as f64 / n.max(1) as f64))
        .collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

/// The longest run of one value over consecutive items, and that value.
pub fn longest_run<'a>(values: impl Iterator<Item = &'a str>) -> (usize, String) {
    let (mut best, mut run, mut last): ((usize, &str), usize, Option<&str>) = ((0, ""), 0, None);
    for v in values {
        run = if last == Some(v) { run + 1 } else { 1 };
        last = Some(v);
        if run > best.0 {
            best = (run, v);
        }
    }
    (best.0, best.1.to_string())
}

/// The smallest distance (in tracks) between two tracks with the same
/// (progression, groove, lead), if any repeats.
pub fn smallest_triple_gap(tracks: &[TrackInfo]) -> Option<usize> {
    let mut seen: HashMap<(&str, &str, &str), usize> = HashMap::new();
    let mut best: Option<usize> = None;
    for (i, t) in tracks.iter().enumerate() {
        if let Some(j) = seen.insert(t.triple(), i) {
            best = Some(best.map_or(i - j, |b| b.min(i - j)));
        }
    }
    best
}

/// The report for one mood, as text.
pub fn report(mood: Mood, minutes: f32, tracks: &[TrackInfo]) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "{}: {} tracks in {minutes} min",
        mood.name(),
        tracks.len()
    );
    for (c, name) in CATEGORIES.iter().enumerate() {
        let column: Vec<String> = tracks.iter().map(|t| t.values()[c].clone()).collect();
        let sh = shares(column.iter().map(String::as_str));
        let (run, value) = longest_run(column.iter().map(String::as_str));
        let shown: Vec<String> = sh
            .iter()
            .take(8)
            .map(|(v, p)| format!("{v} {:.0}%", p * 100.0))
            .collect();
        let more = sh.len().saturating_sub(8);
        let more = if more > 0 {
            format!(", +{more} more")
        } else {
            String::new()
        };
        let over = c < ROLES.len() && sh.first().is_some_and(|(_, p)| *p > MAX_ROLE_SHARE);
        let _ = writeln!(
            s,
            "  {name:<12}{} {} distinct; longest run {run} ({value}): {}{more}",
            if over { "!" } else { " " },
            sh.len(),
            shown.join(", ")
        );
        if c < ROLES.len() {
            let sampled = tracks.iter().filter(|t| t.sampled[c]).count();
            if sampled > 0 {
                let _ = writeln!(
                    s,
                    "  {:<13} sampled stand-in on {:.0}% of tracks",
                    "",
                    100.0 * sampled as f64 / tracks.len().max(1) as f64
                );
            }
        }
    }
    let gap = smallest_triple_gap(tracks);
    let _ = writeln!(
        s,
        "  same (progression, groove, lead) again after: {}{}",
        gap.map_or("never".into(), |g| format!("{g} tracks")),
        if gap.is_some_and(|g| g < MIN_TRIPLE_GAP) {
            format!("  (target: >= {MIN_TRIPLE_GAP})")
        } else {
            String::new()
        }
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_runs_and_gaps() {
        let v = ["a", "b", "b", "b", "a"];
        assert_eq!(longest_run(v.into_iter()), (3, "b".into()));
        let sh = shares(v.into_iter());
        assert_eq!(sh[0], ("b".into(), 0.6));
        let t = |p: &str| TrackInfo {
            progression: p.into(),
            ..TrackInfo::default()
        };
        let list = [t("x"), t("y"), t("z"), t("x"), t("y"), t("y")];
        assert_eq!(smallest_triple_gap(&list), Some(1));
        assert_eq!(smallest_triple_gap(&list[..3]), None);
    }

    #[test]
    fn a_session_has_whole_tracks_with_forms() {
        let list = tracks(Mood::Focus, 1, 8.0);
        assert!(list.len() >= 2, "{list:?}");
        for t in &list {
            // A cold open or a beat tape starts on the hook or the groove.
            assert!(
                ["intro", "hook", "groove"]
                    .iter()
                    .any(|p| t.form.starts_with(p)),
                "{}",
                t.form
            );
            assert!(t.form.ends_with("outro"), "{}", t.form);
            assert!(t.form.contains('-'));
            assert!(t.bpm > 40);
        }
    }
}
