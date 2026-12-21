//! The share link: what plays, in the URL's fragment, such as
//! `#mood=focus&seed=42&track=5&rain=0.3&hiss=auto`. Opening it plays the
//! same music from the seed's first track (or its `track`th, a saved
//! track), with the same texture settings.
//! The fragment never reaches a server.

use endless_lofi_core::{Mood, ReplayVersion};

/// Short names of the textures in links, in `Texture::ALL` order.
pub const TEXTURE_KEYS: [&str; 3] = ["rain", "hiss", "room"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub mood: Mood,
    pub seed: Option<u64>,
    pub version: ReplayVersion,
    /// The seed's track to start from (`Command::SetTrack`): `None` for
    /// its first.
    pub track: Option<u64>,
    /// `None` while the mood decides (left out of the link, or `auto`).
    pub textures: [Option<f32>; 3],
}

impl Default for Link {
    fn default() -> Self {
        Link {
            mood: Mood::Focus,
            seed: None,
            version: ReplayVersion::CURRENT,
            track: None,
            textures: [None; 3],
        }
    }
}

impl Link {
    /// Read a fragment, with or without its `#`. Unknown keys and bad
    /// values are skipped, so an old or mangled link still plays.
    pub fn parse(fragment: &str) -> Link {
        let mut link = Link::default();
        let mut version = None;
        for pair in fragment.trim_start_matches('#').split('&') {
            let Some((key, value)) = pair.split_once('=') else {
                continue;
            };
            match key {
                "mood" => link.mood = Mood::from_name(value).unwrap_or(link.mood),
                "seed" => link.seed = value.parse().ok().or(link.seed),
                "v" => {
                    if let Some(selected) = value.parse().ok().and_then(ReplayVersion::from_number)
                    {
                        version = Some(selected);
                    }
                }
                "track" => link.track = value.parse().ok().filter(|t| *t > 1),
                _ => {
                    if let Some(i) = TEXTURE_KEYS.iter().position(|k| *k == key) {
                        link.textures[i] = value
                            .parse::<f32>()
                            .ok()
                            .filter(|l| l.is_finite())
                            .map(|l| l.clamp(0.0, MAX_TEXTURE));
                    }
                }
            }
        }
        if link.seed.is_some() {
            link.version = version.unwrap_or(ReplayVersion::V1);
        }
        link
    }

    /// The fragment for this link, with its `#`.
    pub fn fragment(&self) -> String {
        let mut s = format!("#mood={}", self.mood.name());
        if let Some(seed) = self.seed {
            s += &format!("&seed={seed}");
            if self.version != ReplayVersion::V1 {
                s += &format!("&v={}", self.version as u32);
            }
            if let Some(t) = self.track.filter(|t| *t > 1) {
                s += &format!("&track={t}");
            }
        }
        for (key, level) in TEXTURE_KEYS.iter().zip(self.textures) {
            if let Some(l) = level {
                s += &format!("&{key}={}", (l * 100.0).round() / 100.0);
            }
        }
        s
    }
}

/// The highest level a texture slider goes to (`fx::Ambience::MAX_LEVEL`).
pub const MAX_TEXTURE: f32 = endless_lofi_core::fx::Ambience::MAX_LEVEL;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_reads_back() {
        let link = Link {
            mood: Mood::Relax,
            seed: Some(u64::MAX),
            version: ReplayVersion::V1,
            track: None,
            textures: [Some(0.3), None, Some(0.0)],
        };
        assert_eq!(
            link.fragment(),
            "#mood=relax&seed=18446744073709551615&rain=0.3&room=0"
        );
        assert_eq!(Link::parse(&link.fragment()), link);
        // A saved track.
        let saved = Link {
            track: Some(7),
            ..link
        };
        assert_eq!(
            saved.fragment(),
            "#mood=relax&seed=18446744073709551615&track=7&rain=0.3&room=0"
        );
        assert_eq!(Link::parse(&saved.fragment()), saved);
        // The first track is the seed's start; no track without a seed.
        assert_eq!(Link::parse("#seed=3&track=1").track, None);
        assert_eq!(Link::parse("#seed=3&track=x").track, None);
        let no_seed = Link {
            seed: None,
            ..saved
        };
        assert!(!no_seed.fragment().contains("track"));
    }

    #[test]
    fn replay_version_preserves_old_links_and_round_trips_new_ones() {
        let old = Link::parse("#mood=work&seed=2&track=7");
        assert_eq!(old.version, ReplayVersion::V1);
        assert_eq!(old.fragment(), "#mood=work&seed=2&track=7");
        let latest = Link {
            version: ReplayVersion::V2,
            ..old
        };
        assert_eq!(latest.fragment(), "#mood=work&seed=2&v=2&track=7");
        assert_eq!(Link::parse(&latest.fragment()), latest);
        let opt_in = Link::parse("#mood=focus&seed=1704262489&v=3&track=2");
        assert_eq!(opt_in.version, ReplayVersion::V3);
        assert_eq!(Link::parse(&opt_in.fragment()), opt_in);
        let sleep = Link::parse("#mood=sleep&seed=2093803890&v=4&track=2");
        assert_eq!(sleep.version, ReplayVersion::V4);
        assert_eq!(Link::parse(&sleep.fragment()), sleep);
        let relax = Link::parse("#mood=relax&seed=17&v=5&track=2");
        assert_eq!(relax.version, ReplayVersion::V5);
        assert_eq!(Link::parse(&relax.fragment()), relax);
        let energize = Link::parse("#mood=energize&seed=17&v=6&track=2");
        assert_eq!(energize.version, ReplayVersion::V6);
        assert_eq!(Link::parse(&energize.fragment()), energize);
        let arrival = Link::parse("#mood=relax&seed=17&v=7");
        assert_eq!(arrival.version, ReplayVersion::V7);
        assert_eq!(Link::parse(&arrival.fragment()), arrival);
        let default_focus = Link::parse("#mood=focus&seed=17&v=8");
        assert_eq!(default_focus.version, ReplayVersion::V8);
        assert_eq!(Link::parse(&default_focus.fragment()), default_focus);
        assert_eq!(Link::default().version, ReplayVersion::V8);
        assert_eq!(
            Link::parse("#mood=work&seed=2&v=999").version,
            ReplayVersion::V1
        );
    }

    #[test]
    fn bad_parts_are_skipped() {
        let link = Link::parse("mood=loud&seed=x&rain=9&hiss=auto&volume=3&&=");
        assert_eq!(link.mood, Mood::Focus);
        assert_eq!(link.seed, None);
        assert_eq!(link.textures, [Some(MAX_TEXTURE), None, None]);
        assert_eq!(Link::parse(""), Link::default());
    }
}
