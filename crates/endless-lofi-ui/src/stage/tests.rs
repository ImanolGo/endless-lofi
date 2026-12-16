use super::auto::{self, Auto, Inputs, Overrides};
use super::layout::{TAP_HISS, TAP_RAIN, TAP_ROOM};
use super::*;
use endless_lofi_core::Mood;

const SIZES: [(usize, usize); 4] = [(320, 180), (400, 180), (180, 228), (180, 400)];

pub(super) fn params(place: Place, view: View) -> Params {
    Params {
        place,
        view,
        seed: 7,
        hour: 21.0,
        moon: 3,
        knobs: [1.0, 0.5, 1.0, 0.6, 0.5, 0.5, 0.5, 0.8, 0.7, 0.7, 0.6],
        energy: 0.7,
        music: true,
        station: 0.5,
        bpm: 84.0,
        perk: false,
    }
}

fn frame(p: &Params, tick: u64, (w, h): (usize, usize)) -> Frame {
    let mut f = Frame::new(w, h);
    draw(p, tick, (0, 0, w as i32), &mut Memory::default(), &mut f);
    f
}

#[test]
fn every_place_and_view_draws_at_every_size() {
    for place in Place::ALL {
        for view in View::ALL {
            for size in SIZES {
                for tick in [0, 1, 5_000, 1_000_000] {
                    let f = frame(&params(place, view), tick, size);
                    // Something besides the sky, in the frame's inks.
                    assert!(
                        f.px.iter().any(|&i| (i & 63) > 7),
                        "{place:?} {view:?} {size:?}"
                    );
                    assert!(
                        f.px.iter().all(|&i| i & 63 != 0),
                        "{place:?} {view:?} {size:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_props_stay_put_when_the_place_changes() {
    for (w, h) in SIZES {
        let ls: Vec<Layout> = Place::ALL
            .iter()
            .map(|&p| Layout::new(p, w, h, (0, 0, w as i32)))
            .collect();
        for l in &ls {
            assert_eq!(
                (l.radio, l.mug, l.plant, l.ledge),
                (ls[0].radio, ls[0].mug, ls[0].plant, ls[0].ledge)
            );
            // In the frame, apart, and the lamp right of the rest.
            assert!(l.radio >= 0 && l.radio + layout::RADIO_W < l.mug && l.mug + 10 < l.plant);
            assert!(l.plant + 20 < l.lamp && l.lamp + 24 <= w as i32, "{w}×{h}");
        }
        if w > h {
            // Right of the panel, which covers about the left third.
            assert!(ls[0].radio > w as i32 / 3);
        }
    }
}

#[test]
fn the_props_stay_where_the_screen_shows_them() {
    // A portrait frame whose sides a whole-pixel scale crops by 20.
    let l = Layout::new(Place::Bedroom, 180, 400, (20, 60, 160));
    assert!(l.radio >= 20 && l.lamp + 36 <= 160);
    let (x0, y0, x1, _) = l.win.unwrap();
    assert!(x0 >= 20 && x1 <= 160 && y0 >= 60);
}

#[test]
fn taps_open_the_slider_of_what_they_touch() {
    let l = Layout::new(Place::Rooftop, 320, 180, (0, 0, 320));
    assert_eq!(l.hit(l.radio + 10, l.ledge - 8), Some(TAP_HISS));
    assert_eq!(l.hit(l.lamp + 4, l.ledge - 6), Some(TAP_ROOM));
    assert_eq!(l.hit(l.mug + 3, l.ledge - 4), Some(TAP_ROOM));
    assert_eq!(l.hit(200, 20), Some(TAP_RAIN));
    assert_eq!(l.hit(10, l.h - 2), None);
}

#[test]
fn the_same_scene_draws_the_same_picture() {
    let p = params(Place::Beach, View::Sea);
    assert_eq!(frame(&p, 99, (320, 180)), frame(&p, 99, (320, 180)));
    assert_ne!(
        frame(&p, 99, (320, 180)),
        frame(&Params { seed: 8, ..p }, 99, (320, 180))
    );
}

#[test]
fn a_kept_background_draws_what_a_fresh_one_would() {
    for place in Place::ALL {
        let p = params(place, place.views()[0]);
        let mut mem = Memory::default();
        let mut kept = Frame::new(320, 180);
        for tick in 100..104 {
            // The same meter peaks, a background drawn from nothing.
            let mut fresh_mem = Memory {
                peaks: mem.peaks,
                back: None,
            };
            let mut fresh = Frame::new(320, 180);
            draw(&p, tick, (0, 0, 320), &mut fresh_mem, &mut fresh);
            draw(&p, tick, (0, 0, 320), &mut mem, &mut kept);
            assert_eq!(kept, fresh, "{place:?} {tick}");
        }
    }
}

#[test]
fn each_knob_shows() {
    let base = params(Place::Bedroom, View::City);
    for k in [
        Knob::Lamp,
        Knob::Plant,
        Knob::Steam,
        Knob::Clouds,
        Knob::Rain,
        Knob::Wind,
        Knob::Fog,
        Knob::Density,
        Knob::Height,
    ] {
        let mut lo = base;
        lo.knobs[k as usize] = 0.0;
        let mut hi = base;
        hi.knobs[k as usize] = 1.0;
        assert_ne!(
            frame(&lo, 300, (320, 180)),
            frame(&hi, 300, (320, 180)),
            "{k:?}"
        );
    }
    // The train's view moves with the speed.
    let train = params(Place::Train, View::Hills);
    let mut fast = train;
    fast.knobs[Knob::Speed as usize] = 1.0;
    assert_ne!(
        frame(&train, 300, (320, 180)),
        frame(&fast, 300, (320, 180))
    );
}

#[test]
fn the_lamp_lights_rings_only_when_on() {
    let mut p = params(Place::Forest, View::Forest);
    p.knobs[Knob::Lamp as usize] = 0.0;
    assert!(frame(&p, 10, (320, 180)).px.iter().all(|&i| i < 64));
    p.knobs[Knob::Lamp as usize] = 1.0;
    let lit = frame(&p, 10, (320, 180));
    for step in 1..4u8 {
        assert!(lit.px.iter().any(|&i| i >> 6 == step), "step {step}");
    }
}

#[test]
fn moods_are_palettes_and_the_lamp_is_its_brightness() {
    let p = params(Place::Beach, View::Sea);
    let pals: Vec<_> = Mood::ALL.iter().map(|&m| palette(colours(m), &p)).collect();
    for i in 0..pals.len() {
        for j in i + 1..pals.len() {
            assert_ne!(pals[i], pals[j]);
        }
    }
    let off = palette(
        colours(Mood::Work),
        &Params {
            knobs: [0.0; KNOBS],
            ..p
        },
    );
    // With the lamp off, every light step is the plain ink.
    assert_eq!(off.0[ink::WALL as usize], off.0[ink::WALL as usize + 192]);
    assert_ne!(
        pals[1].0[ink::WALL as usize],
        pals[1].0[ink::WALL as usize + 192]
    );
    // Halfway through a fade, halfway between.
    let half = blend(&pals[0], &pals[4], 0.5);
    assert_eq!(half.0[0], pals[0].0[0].mix(pals[4].0[0], 0.5));
}

#[test]
fn the_meter_follows_the_music() {
    let mut quiet = params(Place::Bedroom, View::City);
    quiet.energy = 0.0;
    let loud = Params {
        energy: 1.0,
        ..quiet
    };
    let l = Layout::new(Place::Bedroom, 320, 180, (0, 0, 320));
    let meter = |f: &Frame| {
        (0..7)
            .flat_map(|i| (1..8).map(move |k| (l.radio + 18 + i * 2, l.ledge - 2 - k)))
            .filter(|&(x, y)| draw::get(f, x, y) & 63 == ink::METER)
            .count()
    };
    assert_eq!(meter(&frame(&quiet, 50, (320, 180))), 0);
    assert!(meter(&frame(&loud, 50, (320, 180))) > 7);
}

fn inputs(mood: Mood, hour: f32) -> Inputs {
    Inputs {
        mood,
        seed: 5,
        track: 2,
        place: Place::Bedroom,
        hour: Some(hour),
        moon: 4,
        quiet_section: false,
        rms: 0.08,
        bpm: 80.0,
        music: true,
        track_elapsed: 0.0,
        perk: false,
    }
}

#[test]
fn the_clock_the_mood_and_the_track_drive_the_scene() {
    let o = Overrides::default();
    let noon = auto::settled(&inputs(Mood::Work, 12.0), &o);
    let night = auto::settled(&inputs(Mood::Work, 23.0), &o);
    assert!(noon.k(Knob::Lamp) < 0.05 && night.k(Knob::Lamp) > 0.95);
    assert!(noon.k(Knob::Plant) > 0.5 && night.k(Knob::Plant) < 0.05);
    // Sleep is night whatever the clock says.
    assert_eq!(auto::settled(&inputs(Mood::Sleep, 12.0), &o).hour, 23.5);
    // The cup cools over a track.
    let late = auto::settled(
        &Inputs {
            track_elapsed: 600.0,
            ..inputs(Mood::Work, 12.0)
        },
        &o,
    );
    assert!(late.k(Knob::Steam) < 0.1 && noon.k(Knob::Steam) == 1.0);
    // Rain brings clouds; another track, other weather.
    let wet = auto::settled(
        &inputs(Mood::Work, 12.0),
        &Overrides {
            knobs: std::array::from_fn(|k| (k == Knob::Rain as usize).then_some(1.0)),
            ..o
        },
    );
    assert!(wet.k(Knob::Clouds) > noon.k(Knob::Clouds));
    let next = auto::settled(
        &Inputs {
            track: 3,
            ..inputs(Mood::Work, 12.0)
        },
        &o,
    );
    assert_ne!(next.k(Knob::Wind), noon.k(Knob::Wind));
}

#[test]
fn pins_win_and_knobs_ease() {
    let mut o = Overrides::default();
    o.knobs[Knob::Fog as usize] = Some(0.9);
    o.view = Some(View::Sea);
    o.hour = Some(3.0);
    let p = auto::settled(&inputs(Mood::Work, 12.0), &o);
    assert_eq!((p.k(Knob::Fog), p.view, p.hour), (0.9, View::Sea, 3.0));
    // The lamp warms up over a few seconds after dusk.
    let mut a = Auto::default();
    a.step(&inputs(Mood::Work, 12.0), &Overrides::default(), 0.1);
    let first = a.step(&inputs(Mood::Work, 23.0), &Overrides::default(), 0.1);
    assert!(first.k(Knob::Lamp) < 0.2);
    let mut p = first;
    for _ in 0..100 {
        p = a.step(&inputs(Mood::Work, 23.0), &Overrides::default(), 0.1);
    }
    assert!(p.k(Knob::Lamp) > 0.9 && p.energy > 0.0);
}

#[test]
fn the_moon_has_its_phase() {
    // A known full moon (2024-01-25, 17:54 UTC) and new moon (2024-01-11,
    // 11:57 UTC), as days since 1970.
    assert_eq!(moon_phase(19_747.75), 4);
    assert_eq!(moon_phase(19_733.5), 0);
}

/// Time a frame of each place (release build: `cargo test --release -p
/// endless-lofi-ui frame_cost -- --ignored --nocapture`).
#[test]
#[ignore]
fn frame_cost() {
    for place in Place::ALL {
        let p = params(place, place.views()[0]);
        let mut f = Frame::new(320, 180);
        let mut mem = Memory::default();
        let mut rgba = Vec::new();
        let pal = palette(colours(Mood::Focus), &p);
        let start = std::time::Instant::now();
        const N: u64 = 600;
        for t in 0..N {
            draw(&p, t, (0, 0, 320), &mut mem, &mut f);
            f.rgba(&pal, &mut rgba);
        }
        let ms = start.elapsed().as_secs_f64() * 1000.0 / N as f64;
        println!(
            "{:8} {ms:.3} ms a frame, {:.2}% of a core at 12 fps",
            place.name(),
            ms * 12.0 / 10.0
        );
    }
}

/// Write stills to `$STAGE_DUMP` as PPM, to look at.
#[test]
#[ignore]
fn dump() {
    let Ok(dir) = std::env::var("STAGE_DUMP") else {
        return;
    };
    let cases: &[(Place, View, Mood, f32, [f32; 3])] = &[
        (
            Place::Bedroom,
            View::City,
            Mood::Work,
            14.0,
            [0.0, 0.3, 0.0],
        ),
        (
            Place::Train,
            View::Hills,
            Mood::Focus,
            19.2,
            [0.5, 0.3, 0.0],
        ),
        (
            Place::Rooftop,
            View::City,
            Mood::Energize,
            21.0,
            [0.0, 0.6, 0.0],
        ),
        (Place::Beach, View::Sea, Mood::Relax, 18.3, [0.0, 0.3, 0.0]),
        (
            Place::Forest,
            View::Forest,
            Mood::Sleep,
            23.0,
            [0.0, 0.3, 0.7],
        ),
        (Place::Bedroom, View::Sea, Mood::Sleep, 2.0, [1.0, 0.3, 0.0]),
    ];
    for (i, &(place, view, mood, hour, [rain, wind, fog])) in cases.iter().enumerate() {
        for (j, size) in [(320, 180), (180, 228)].into_iter().enumerate() {
            let mut a = Auto::default();
            let inp = Inputs {
                mood,
                place,
                hour: Some(hour),
                ..inputs(mood, hour)
            };
            let mut o = Overrides {
                view: Some(view),
                hour: Some(hour),
                ..Default::default()
            };
            o.knobs[Knob::Rain as usize] = Some(rain);
            o.knobs[Knob::Wind as usize] = Some(wind);
            o.knobs[Knob::Fog as usize] = Some(fog);
            let mut p = a.step(&inp, &o, 0.1);
            for _ in 0..60 {
                p = a.step(&inp, &o, 0.1);
            }
            let mut f = Frame::new(size.0, size.1);
            draw(
                &p,
                200,
                (0, 0, size.0 as i32),
                &mut Memory::default(),
                &mut f,
            );
            let mut rgba = Vec::new();
            f.rgba(&palette(colours(mood), &p), &mut rgba);
            let mut out = format!("P6 {} {} 255\n", size.0, size.1).into_bytes();
            for px in rgba.chunks(4) {
                out.extend_from_slice(&px[..3]);
            }
            std::fs::write(format!("{dir}/{i}-{j}.ppm"), out).unwrap();
        }
    }
}

#[test]
fn a_host_without_a_clock_still_moves_the_meter() {
    let mut auto = Auto::default();
    let i = inputs(Mood::Energize, 14.0);
    let mut p = auto.step(&i, &Overrides::default(), f32::NAN);
    for _ in 0..30 {
        p = auto.step(&i, &Overrides::default(), f32::NAN);
    }
    assert!(p.energy.is_finite() && p.energy > 0.3, "{}", p.energy);
    assert!(p.knobs.iter().all(|k| k.is_finite()));
}

#[test]
fn the_tuner_glides_to_the_moods_station() {
    let o = Overrides::default();
    let mut a = Auto::default();
    let dt = 1.0 / 60.0;
    assert_eq!(a.step(&inputs(Mood::Sleep, 22.0), &o, dt).station, 0.0);
    let p = a.step(&inputs(Mood::Energize, 22.0), &o, dt);
    assert!(p.station > 0.0 && p.station < 0.3, "{}", p.station);
    let mut p = p;
    for _ in 0..60 {
        p = a.step(&inputs(Mood::Energize, 22.0), &o, dt);
    }
    assert!(p.station > 0.98, "{}", p.station);
}

#[test]
fn the_meter_stays_inside_its_glass() {
    use super::palette::ink::{HOT, METER, SUN};
    let p = Params {
        energy: 1.0,
        ..params(Place::Bedroom, View::City)
    };
    let mut mem = Memory::default();
    let mut f = Frame::new(320, 180);
    for tick in 0..200 {
        draw(&p, tick, (0, 0, 320), &mut mem, &mut f);
        let l = Layout::new(p.place, 320, 180, (0, 0, 320));
        // The row between the tuner and the meter, and the meter's top.
        for y in [l.ledge - 10, l.ledge - 9] {
            for x in l.radio + 13..l.radio + 24 {
                let ink = f.px[y as usize * 320 + x as usize] & 63;
                assert!(![HOT, METER, SUN].contains(&ink), "tick {tick} ({x}, {y})");
            }
        }
    }
}

#[test]
fn automatic_showers_depend_on_place_and_arrangement() {
    let o = Overrides::default();
    let mut i = inputs(Mood::Focus, 21.0);
    i.place = Place::Train;
    i.quiet_section = true;
    i.track_elapsed = 80.0;
    let rain = |i: &Inputs| auto::settled(i, &o).k(Knob::Rain);
    let tracks: Vec<_> = (1..=64)
        .filter(|&track| rain(&Inputs { track, ..i }) > 0.0)
        .collect();
    assert!(!tracks.is_empty() && tracks.len() < 64);
    i.track = tracks[0];
    assert_eq!(
        rain(&Inputs {
            quiet_section: false,
            ..i
        }),
        0.0
    );
    assert_eq!(
        rain(&Inputs {
            track_elapsed: 0.0,
            ..i
        }),
        0.0
    );
    assert_eq!(
        rain(&Inputs {
            mood: Mood::Energize,
            ..i
        }),
        0.0
    );
    for place in [Place::Beach, Place::Forest, Place::Rooftop] {
        assert_eq!(rain(&Inputs { place, ..i }), 0.0);
    }
}
