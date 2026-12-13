//! Saved seeds as tapes on a shelf (docs/PLAN2.md U7): links kept with
//! "keep", newest first, one per line where the host stores them.

use crate::link::Link;

/// The most tapes on the shelf; keeping one more drops the oldest.
pub const MOST: usize = 8;

/// The tapes in what `write` wrote: one link fragment a line, those with
/// a seed, at most `MOST`.
pub fn parse(text: &str) -> Vec<Link> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(Link::parse)
        .filter(|l| l.seed.is_some())
        .take(MOST)
        .collect()
}

pub fn write(tapes: &[Link]) -> String {
    tapes
        .iter()
        .map(Link::fragment)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The shelf with `link` first: the same mood, seed and track kept once, with
/// the textures it has now.
pub fn keep(tapes: &[Link], link: Link) -> Vec<Link> {
    let mut out = vec![link];
    out.extend(
        tapes
            .iter()
            .filter(|t| (t.mood, t.seed, t.track) != (link.mood, link.seed, link.track))
            .copied(),
    );
    out.truncate(MOST);
    out
}

/// What a tape's spine says: the mood, the seed and a saved track.
pub fn spine(tape: &Link) -> String {
    match (tape.seed, tape.track) {
        (Some(s), Some(t)) => format!("{} {s} · {t}", tape.mood.name()),
        (Some(s), None) => format!("{} {s}", tape.mood.name()),
        _ => tape.mood.name().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use endless_lofi_core::Mood;

    fn tape(mood: Mood, seed: u64) -> Link {
        Link {
            mood,
            seed: Some(seed),
            ..Link::default()
        }
    }

    #[test]
    fn tapes_keep_newest_first_once_each_and_round_trip() {
        let a = tape(Mood::Relax, 12);
        let b = tape(Mood::Sleep, 99);
        let shelf = keep(&keep(&[], a), b);
        assert_eq!(shelf, vec![b, a]);
        // Keeping one again moves it to the front, with its textures now.
        let mut a2 = a;
        a2.textures[0] = Some(0.4);
        assert_eq!(keep(&shelf, a2), vec![a2, b]);
        // The same seed in another mood is another tape.
        assert_eq!(keep(&shelf, tape(Mood::Work, 12)).len(), 3);
        assert_eq!(parse(&write(&keep(&shelf, a2))), vec![a2, b]);
        // At most MOST, the oldest dropped; lines without a seed ignored.
        let full = (0..20).fold(Vec::new(), |s, i| keep(&s, tape(Mood::Focus, i)));
        assert_eq!(full.len(), MOST);
        assert_eq!(full[0].seed, Some(19));
        assert_eq!(
            parse("#mood=work\n\n#mood=sleep&seed=5"),
            vec![tape(Mood::Sleep, 5)]
        );
        assert_eq!(spine(&b), "sleep 99");
        // Tracks of one seed are tapes of their own.
        let b5 = Link {
            track: Some(5),
            ..b
        };
        assert_eq!(spine(&b5), "sleep 99 · 5");
        assert_eq!(keep(&keep(&[], b), b5), vec![b5, b]);
        assert_eq!(parse(&write(&[b5])), vec![b5]);
    }
}
