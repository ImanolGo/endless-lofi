//! Minimal terminal player. Type a mood name (or its number) and press Enter.
//! Background textures work like sliders: `rain 0.8`, `rain +`, `hiss off`,
//! `room auto`, and `t` to show them. `p` pauses and plays, `n` skips the
//! track, `seed 42` starts over from a seed, `sleep 30` sets a 30-minute
//! sleep timer, `vol 70` sets the volume, and `s` shows what is playing.
//!
//! Commands reach the audio thread through a lock-free ring buffer
//! (`rtrb`), and the audio thread sends its `Status` back the same way.
//!
//! With `--json` it is for scripts and plugins: commands on stdin, one per
//! line, and only JSON lines on stdout (`--help` lists them all).
//!
//! cargo run --release -p endless-lofi-desktop -- focus
//! cargo run --release -p endless-lofi-desktop -- focus --seed 42
//! cargo run --release -p endless-lofi-desktop -- relax --json --volume 60

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use endless_lofi_core::fx::{Ambience, Texture};
use endless_lofi_core::{Command, Engine, Mood, Status};
use std::io::{BufRead, Write};

/// Default fade of the sleep timer (s), and the volume step of `vol +`.
const SLEEP_FADE_S: f32 = 45.0;
const VOLUME_STEP: f32 = 0.1;

/// Parse a transport command: `p`, `play`, `pause`, `n`/`skip`, `seed N`,
/// `sleep MIN [FADE_S]` / `sleep off`, `vol 0–100 | + | -`. `playing` and
/// `volume` are the engine's current state (for `p` and `vol +`). `None` if
/// the input is none of these; otherwise the command and a line to print,
/// or an error.
fn parse_control(
    input: &str,
    playing: bool,
    volume: f32,
) -> Option<Result<(Command, String), String>> {
    let mut words = input.split_whitespace();
    let first = words.next()?;
    let arg = words.next();
    Some(match (first, arg) {
        ("p", None) if playing => Ok((Command::Pause, "paused".into())),
        ("p", None) | ("play", None) => Ok((Command::Play, "playing".into())),
        ("pause", None) => Ok((Command::Pause, "paused".into())),
        ("n" | "skip", None) => Ok((
            Command::Skip,
            "→ next track (after the transition bar)".into(),
        )),
        ("seed", Some(v)) => match v.parse::<u64>() {
            Ok(seed) => Ok((
                Command::SetSeed(seed),
                format!("→ seed {seed}, from track 1 (after the transition bar)"),
            )),
            Err(_) => Err(format!("seed needs a whole number, got '{v}'")),
        },
        ("sleep", Some("off")) => Ok((
            Command::SleepTimer {
                seconds: 0.0,
                fade_seconds: 0.0,
            },
            "sleep timer off".into(),
        )),
        ("sleep", Some(v)) => {
            let fade = match words.next().map(str::parse::<f32>) {
                None => Ok(SLEEP_FADE_S),
                Some(Ok(f)) if f.is_finite() && f >= 0.0 => Ok(f),
                Some(_) => Err("the fade is in seconds, e.g. sleep 30 45".to_string()),
            };
            match (v.parse::<f32>(), fade) {
                (Ok(min), Ok(fade)) if min.is_finite() && min > 0.0 => Ok((
                    Command::SleepTimer {
                        seconds: min * 60.0,
                        fade_seconds: fade,
                    },
                    format!("sleep timer: {min} min, fading over the last {fade} s"),
                )),
                (_, Err(e)) => Err(e),
                _ => Err(format!("sleep needs minutes or 'off', got '{v}'")),
            }
        }
        ("vol", Some(v)) => {
            let level = match v {
                "+" => Ok(volume + VOLUME_STEP),
                "-" => Ok(volume - VOLUME_STEP),
                _ => match v.trim_end_matches('%').parse::<f32>() {
                    Ok(pct) if pct.is_finite() => Ok(pct / 100.0),
                    _ => Err(format!("vol needs 0–100, + or -, got '{v}'")),
                },
            };
            level.map(|l| {
                let l = (l.clamp(0.0, 1.0) * 100.0).round() / 100.0;
                (Command::SetVolume(l), format!("volume {:.0}%", l * 100.0))
            })
        }
        // A bare `sleep` is the mood (left to the mood parser).
        ("seed" | "vol", None) => Err(format!("{first} needs a value")),
        _ => return None,
    })
}

/// A now-playing line from the engine's status.
fn now_playing(st: &Status, names: [&str; 5]) -> String {
    let t = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
    let [keys, lead, _, _, bass] = names;
    let mut line = format!(
        "{} {} · seed {} track {} · {} · {} bpm, key {} · {} · {keys}, {lead}, {bass} · {} in track",
        if st.playing { "▶" } else { "⏸" },
        st.mood.name(),
        st.seed,
        st.track,
        st.arrangement,
        st.bpm,
        st.key,
        st.progression,
        t(st.track_elapsed_s),
    );
    if st.volume < 1.0 {
        line += &format!(" · volume {:.0}%", st.volume * 100.0);
    }
    if let Some(r) = st.sleep_remaining_s {
        line += &format!(" · sleep in {}", t(r));
    }
    line
}

/// One slider step, and where `+` / `-` start from while the mood decides.
const TEXTURE_STEP: f32 = 0.1;
const TEXTURE_DEFAULT: f32 = 0.8;

/// Parse a texture command such as `rain 0.8`, `hiss +`, `room off` or
/// `rain auto` against the current settings. `None` if the input doesn't
/// start with a texture name; `Some(Err)` for a bad value.
fn parse_texture(
    input: &str,
    current: &[Option<f32>; 3],
) -> Option<Result<(Texture, Option<f32>), String>> {
    let mut words = input.split_whitespace();
    let texture = Texture::from_name(words.next()?)?;
    let now = current[texture as usize];
    let level = match words.next() {
        None => {
            return Some(Err(format!(
                "{}: give a level 0–{}, +, -, off or auto",
                texture.name(),
                Ambience::MAX_LEVEL
            )))
        }
        Some("auto") => None,
        Some("off") => Some(0.0),
        Some("on") => Some(now.unwrap_or(TEXTURE_DEFAULT).max(TEXTURE_STEP)),
        Some("+") => Some(now.unwrap_or(TEXTURE_DEFAULT) + TEXTURE_STEP),
        Some("-") => Some(now.unwrap_or(TEXTURE_DEFAULT) - TEXTURE_STEP),
        Some(v) => match v.parse::<f32>() {
            Ok(l) if l.is_finite() => Some(l),
            _ => {
                return Some(Err(format!(
                    "'{v}' isn't a level (0–{}, +, -, off, auto)",
                    Ambience::MAX_LEVEL
                )))
            }
        },
    };
    let level = level.map(|l| (l.clamp(0.0, Ambience::MAX_LEVEL) * 10.0).round() / 10.0);
    Some(Ok((texture, level)))
}

/// One line per texture: a bar of 0.1 steps, or "auto".
fn texture_bars(current: &[Option<f32>; 3]) -> String {
    let cells = (Ambience::MAX_LEVEL / TEXTURE_STEP).round() as usize;
    Texture::ALL
        .iter()
        .map(|&t| {
            let name = t.name();
            match current[t as usize] {
                None => format!("  {name:<10} {} auto", "·".repeat(cells)),
                Some(l) => {
                    let on = ((l / TEXTURE_STEP).round() as usize).min(cells);
                    format!(
                        "  {name:<10} {}{} {l:.1}",
                        "▮".repeat(on),
                        "▯".repeat(cells - on)
                    )
                }
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Stereo frames rendered per engine call. The audio callback works through
/// the host buffer in chunks of this size, so it never has to allocate.
const CHUNK_FRAMES: usize = 1024;

const USAGE: &str = "\
usage: endless-lofi [MOOD] [options]

  MOOD                 focus, work, energize, relax or sleep (default focus)
  --seed N             start from this seed (default: from the clock)
  --volume 0-100       start at this volume (default 100)
  --rain|--hiss|--room LEVEL
                       a texture's level, 0-1.5, or off or auto (default auto)
  --sleep MIN          pause after MIN minutes, fading over the last 45 s
  --paused             start paused
  --json               for scripts and plugins: commands on stdin, one per
                       line; only JSON lines on stdout (see below); stops
                       when stdin closes
  --status-every S     with --json, a status line every S seconds (default
                       1; 0 for only on the `status` command)
  --credits            print asset credits and exit
  -h, --help           this help

Commands (typed, or one per line on stdin): a mood name or 1-5 (a bare
`sleep` is the mood), p (play or pause), play, pause, n/skip, seed N,
sleep MIN [FADE_S] | off,
vol 0-100 | + | -, rain|hiss|room 0-1.5 | + | - | on | off | auto, s/status,
t (textures), q/quit.

With --json each stdout line is a JSON object with an \"event\":
  status  what plays: mood, seed (a string), track, playing, bpm, key,
          section, progression, drums, kit, instruments, volume, elapsed,
          track_elapsed, rms, sleep, textures, user
  ok      a command was taken: {\"event\":\"ok\",\"message\":\"paused\"}
  error   a command was not:   {\"event\":\"error\",\"message\":\"...\"}
";

/// What the command line asks for.
#[derive(Debug, PartialEq)]
struct Options {
    mood: Mood,
    seed: Option<u64>,
    /// 0..1.
    volume: Option<f32>,
    textures: [Option<f32>; 3],
    /// Minutes.
    sleep: Option<f32>,
    paused: bool,
    json: bool,
    credits: bool,
    /// Seconds between status lines with `--json`; 0 for none.
    status_every: f32,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            mood: Mood::Focus,
            seed: None,
            volume: None,
            textures: [None; 3],
            sleep: None,
            paused: false,
            json: false,
            credits: false,
            status_every: 1.0,
        }
    }
}

/// Parse the arguments, in any order. `Ok(None)` for `--help`.
fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Option<Options>, String> {
    let mut o = Options::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--json" => o.json = true,
            "--credits" => o.credits = true,
            "--paused" => o.paused = true,
            "--seed" => {
                let v = value("--seed")?;
                o.seed = Some(
                    v.parse()
                        .map_err(|_| format!("--seed needs a whole number, got '{v}'"))?,
                );
            }
            "--mood" => {
                let v = value("--mood")?;
                o.mood = Mood::from_name(&v).ok_or(format!("unknown mood '{v}'"))?;
            }
            "--volume" => {
                let v = value("--volume")?;
                match v.trim_end_matches('%').parse::<f32>() {
                    Ok(p) if (0.0..=100.0).contains(&p) => o.volume = Some(p / 100.0),
                    _ => return Err(format!("--volume needs 0-100, got '{v}'")),
                }
            }
            "--sleep" => {
                let v = value("--sleep")?;
                match v.parse::<f32>() {
                    Ok(m) if m.is_finite() && m > 0.0 => o.sleep = Some(m),
                    _ => return Err(format!("--sleep needs minutes, got '{v}'")),
                }
            }
            "--status-every" => {
                let v = value("--status-every")?;
                match v.parse::<f32>() {
                    Ok(s) if s.is_finite() && s >= 0.0 => o.status_every = s,
                    _ => return Err(format!("--status-every needs seconds, got '{v}'")),
                }
            }
            flag if flag.starts_with("--") && Texture::from_name(&flag[2..]).is_some() => {
                let v = value(flag)?;
                let (t, level) = match parse_texture(&format!("{} {v}", &flag[2..]), &[None; 3]) {
                    Some(Ok(r)) => r,
                    Some(Err(e)) => return Err(e),
                    None => unreachable!("checked above"),
                };
                o.textures[t as usize] = level;
            }
            other => match Mood::from_name(other) {
                Some(m) => o.mood = m,
                None => return Err(format!("unknown argument '{other}'")),
            },
        }
    }
    Ok(Some(o))
}

/// The UI side of the player: what it knows of the engine, which lives on
/// the audio thread.
struct Player {
    /// The user's texture settings.
    textures: [Option<f32>; 3],
    /// The latest status from the audio thread.
    status: Option<Status>,
    /// Names of the loaded drum kits and sampled instruments, by index, so
    /// a status can be named off the audio thread.
    kits: Vec<String>,
    instruments: Vec<String>,
}

/// What a line of input asks for.
#[derive(Debug, PartialEq)]
enum Reply {
    /// Send this to the engine, and say this.
    Send(Command, String),
    /// Only say this.
    Say(String),
    /// Show the status.
    Status,
    Error(String),
    Quit,
}

impl Player {
    /// What plays each role, and the kit, as `Engine::instrument_name` and
    /// `Engine::drum_kit` name them.
    fn names<'a>(&'a self, st: &'a Status) -> ([&'a str; 5], &'a str) {
        let names = std::array::from_fn(|r| match st.sampled[r] {
            Some(i) => self.instruments.get(i).map_or("", |s| s.as_str()),
            None => st.instruments[r],
        });
        let kit = st
            .sample_kit
            .and_then(|k| self.kits.get(k))
            .map_or("808", |s| s.as_str());
        (names, kit)
    }

    /// The status as a JSON line: the web app's status object, with
    /// `"event":"status"` first.
    fn status_json(&self, st: &Status) -> String {
        let (names, kit) = self.names(st);
        let mut json = String::from("{\"event\":\"status\",");
        let mut body = String::new();
        let _ = endless_lofi_wasm::write_status(&mut body, st, kit, names, st.user_textures);
        json.push_str(body.strip_prefix('{').unwrap_or(&body));
        json
    }

    /// Read one line of input.
    fn handle(&mut self, input: &str) -> Reply {
        let input = input.trim();
        match input {
            "" => return Reply::Say(String::new()),
            "q" | "quit" | "exit" => return Reply::Quit,
            "s" | "status" => return Reply::Status,
            "t" | "textures" => return Reply::Say(texture_bars(&self.textures)),
            _ => {}
        }
        let (playing, volume) = self
            .status
            .as_ref()
            .map_or((true, 1.0), |s| (s.playing, s.volume));
        match parse_control(input, playing, volume) {
            Some(Ok((cmd, msg))) => {
                // Keep `p` and `vol +` right until the next status arrives.
                if let Some(st) = &mut self.status {
                    match cmd {
                        Command::Play => st.playing = true,
                        Command::Pause => st.playing = false,
                        Command::SetVolume(v) => st.volume = v,
                        _ => {}
                    }
                }
                return Reply::Send(cmd, msg);
            }
            Some(Err(e)) => return Reply::Error(e),
            None => {}
        }
        match parse_texture(input, &self.textures) {
            Some(Ok((t, level))) => {
                self.textures[t as usize] = level;
                let msg = match level {
                    Some(l) => format!("{} {l:.1}", t.name()),
                    None => format!("{} auto", t.name()),
                };
                return Reply::Send(Command::SetTexture(t, level), msg);
            }
            Some(Err(e)) => return Reply::Error(e),
            None => {}
        }
        let mood = input
            .parse::<usize>()
            .ok()
            .and_then(|i| Mood::ALL.get(i.wrapping_sub(1)).copied())
            .or_else(|| Mood::from_name(input));
        match mood {
            Some(m) => Reply::Send(
                Command::SetMood(m),
                format!("→ switching to {} (after a one-bar transition)", m.name()),
            ),
            None => Reply::Error(format!("unknown command '{input}'")),
        }
    }
}

/// A JSON line for an `ok` or `error` event.
fn event_json(event: &str, message: &str) -> String {
    let mut m = String::new();
    for c in message.chars() {
        match c {
            '"' => m.push_str("\\\""),
            '\\' => m.push_str("\\\\"),
            c if (c as u32) < 0x20 => m.push_str(&format!("\\u{:04x}", c as u32)),
            c => m.push(c),
        }
    }
    format!("{{\"event\":\"{event}\",\"message\":\"{m}\"}}")
}

fn main() {
    let o = match parse_args(std::env::args().skip(1)) {
        Ok(Some(o)) => o,
        Ok(None) => {
            print!("{USAGE}");
            return;
        }
        Err(e) => {
            eprintln!("{e}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    if o.credits {
        print!("{}", endless_lofi_assets::credits::MARKDOWN);
        return;
    }
    if let Err(e) = run(o) {
        eprintln!("endless-lofi: {e}");
        std::process::exit(1);
    }
}

fn run(o: Options) -> Result<(), String> {
    let seed = o.seed.unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1)
    });
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no audio output device")?;
    let config = device
        .default_output_config()
        .map_err(|e| format!("no output configuration: {e}"))?;
    let sample_rate = config.sample_rate() as f32;
    let channels = config.channels() as usize;
    let stream_config: cpal::StreamConfig = config.into();

    // Lock-free single-producer queues: commands to the audio thread, and
    // its status back, at least four times a second.
    let (mut tx, mut rx) = rtrb::RingBuffer::<Command>::new(64);
    let (mut status_tx, status_rx) = rtrb::RingBuffer::<Status>::new(8);
    let per_second = if o.status_every > 0.0 {
        (1.0 / o.status_every).max(4.0)
    } else {
        4.0
    };
    let status_every = (sample_rate / per_second) as usize;
    let mut since_status = status_every;
    let mut engine = Engine::new(sample_rate, seed, o.mood);
    // The embedded drum kits and instruments, loaded before the audio
    // thread starts; their names stay here for the status.
    let bank = endless_lofi_assets::bank();
    let player = Player {
        textures: o.textures,
        status: None,
        kits: (0..bank.kit_count())
            .map(|k| bank.kit_name(k).to_string())
            .collect(),
        instruments: (0..bank.instrument_count())
            .map(|i| bank.instrument(i).name.clone())
            .collect(),
    };
    engine.load_samples(bank);
    // The starting settings, applied before the first sample.
    for (t, level) in Texture::ALL.iter().zip(o.textures) {
        if level.is_some() {
            engine.apply(Command::SetTexture(*t, level));
        }
    }
    if let Some(v) = o.volume {
        engine.apply(Command::SetVolume(v));
    }
    if let Some(min) = o.sleep {
        engine.apply(Command::SleepTimer {
            seconds: min * 60.0,
            fade_seconds: SLEEP_FADE_S,
        });
    }
    if o.paused {
        engine.apply(Command::Pause);
    }
    // Fixed scratch buffer, allocated once here and never resized.
    let mut scratch = vec![0.0f32; CHUNK_FRAMES * 2];

    let stream = device
        .build_output_stream(
            stream_config,
            move |out: &mut [f32], _| {
                // Non-blocking command intake: never lock on the audio thread.
                while let Ok(cmd) = rx.pop() {
                    engine.apply(cmd);
                }
                // Host buffers can be any size: render in fixed chunks
                // instead of growing the scratch buffer (no allocation here).
                for out_chunk in out.chunks_mut(CHUNK_FRAMES * channels) {
                    let frames = out_chunk.len() / channels;
                    let stereo = &mut scratch[..frames * 2];
                    engine.render(stereo);
                    for (frame, src) in out_chunk
                        .chunks_exact_mut(channels)
                        .zip(stereo.chunks_exact(2))
                    {
                        for (ch, sample) in frame.iter_mut().enumerate() {
                            *sample = if ch < 2 { src[ch] } else { 0.0 };
                        }
                    }
                }
                since_status += out.len() / channels;
                if since_status >= status_every {
                    since_status = 0;
                    // Dropped if the UI hasn't read the last ones.
                    let _ = status_tx.push(engine.status());
                }
            },
            |err| eprintln!("audio stream error: {err}"),
            None,
        )
        .map_err(|e| format!("could not open the audio output (is it f32?): {e}"))?;
    stream
        .play()
        .map_err(|e| format!("could not start the audio output: {e}"))?;

    let mut send = move |cmd: Command| tx.push(cmd).is_ok();
    if o.json {
        json_mode(player, status_rx, &mut send, o.status_every);
    } else {
        println!(
            "endless-lofi — playing '{}' at {} Hz, seed {} (--help for options)",
            o.mood.name(),
            sample_rate,
            seed
        );
        let attribution: Vec<_> = endless_lofi_assets::credits::rows()
            .filter(|credit| credit.license.starts_with("CC-BY-"))
            .filter_map(|credit| {
                let (_, asset) = credit.asset.split_once(", instrument \"")?;
                let (name, _) = asset.split_once('"')?;
                player
                    .instruments
                    .iter()
                    .any(|loaded| loaded == name)
                    .then(|| format!("{} · {} ({})", credit.title, credit.author, credit.license))
            })
            .collect();
        if !attribution.is_empty() {
            println!(
                "Sample credits: {} (--credits for details)",
                attribution.join(" · ")
            );
        }
        println!("moods: 1 focus · 2 work · 3 energize · 4 relax · 5 sleep · q quit");
        println!("textures: rain|hiss|room <0–1.5 | + | - | off | auto> · t to show");
        println!(
            "p play/pause · n skip · seed N · sleep MIN [FADE_S] | off · vol 0–100 | + | - · s status"
        );
        terminal_mode(player, status_rx, &mut send);
    }
    Ok(())
}

/// For people: answers in words.
fn terminal_mode(
    mut player: Player,
    mut status_rx: rtrb::Consumer<Status>,
    send: &mut impl FnMut(Command) -> bool,
) {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        while let Ok(st) = status_rx.pop() {
            player.status = Some(st);
        }
        match player.handle(&line) {
            Reply::Quit => break,
            Reply::Status => match &player.status {
                Some(st) => println!("{}", now_playing(st, player.names(st).0)),
                None => println!("starting…"),
            },
            Reply::Say(msg) if msg.is_empty() => {}
            Reply::Say(msg) | Reply::Error(msg) => println!("{msg}"),
            Reply::Send(cmd, msg) => {
                if send(cmd) {
                    match cmd {
                        Command::SetTexture(..) => println!("{}", texture_bars(&player.textures)),
                        _ => println!("{msg}"),
                    }
                } else {
                    println!("busy, try again");
                }
            }
        }
    }
}

/// For scripts and plugins: JSON lines out, until stdin closes or `quit`.
/// A thread prints the status every `every` seconds while this one reads
/// commands; each line is written whole.
fn json_mode(
    player: Player,
    mut status_rx: rtrb::Consumer<Status>,
    send: &mut impl FnMut(Command) -> bool,
    every: f32,
) {
    use std::sync::{Arc, Mutex};
    let player = Arc::new(Mutex::new(player));
    let out = |line: &str| {
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "{line}");
        let _ = o.flush();
    };
    let shared = player.clone();
    std::thread::spawn(move || {
        let tick = std::time::Duration::from_millis(50);
        let mut since = std::time::Instant::now();
        let mut first = true;
        loop {
            let mut latest = None;
            while let Ok(st) = status_rx.pop() {
                latest = Some(st);
            }
            if let Some(st) = latest {
                let mut p = shared.lock().unwrap_or_else(|e| e.into_inner());
                p.status = Some(st);
                // The first status as soon as there is one, then on time.
                let due = every > 0.0 && since.elapsed().as_secs_f32() >= every;
                if (first && every > 0.0) || due {
                    first = false;
                    since = std::time::Instant::now();
                    out(&p.status_json(p.status.as_ref().unwrap()));
                }
            } else if status_rx.is_abandoned() {
                return;
            }
            std::thread::sleep(tick);
        }
    });
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let mut p = player.lock().unwrap_or_else(|e| e.into_inner());
        match p.handle(&line) {
            Reply::Quit => break,
            Reply::Status => match &p.status {
                Some(st) => out(&p.status_json(st)),
                None => out(&event_json("error", "starting, no status yet")),
            },
            Reply::Say(msg) if msg.is_empty() => {}
            Reply::Say(msg) => out(&event_json("ok", &msg)),
            Reply::Error(e) => out(&event_json("error", &e)),
            Reply::Send(cmd, msg) => {
                if send(cmd) {
                    out(&event_json("ok", &msg));
                } else {
                    out(&event_json("error", "busy, try again"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Result<Option<Options>, String> {
        parse_args(line.split_whitespace().map(String::from))
    }

    #[test]
    fn arguments() {
        assert_eq!(args("").unwrap().unwrap(), Options::default());
        let o = args("relax --seed 42 --volume 60 --rain 0.5 --hiss off --room auto --sleep 30 --paused --json --status-every 0.5")
            .unwrap()
            .unwrap();
        assert_eq!(
            o,
            Options {
                mood: Mood::Relax,
                seed: Some(42),
                volume: Some(0.6),
                textures: [Some(0.5), Some(0.0), None],
                sleep: Some(30.0),
                paused: true,
                json: true,
                credits: false,
                status_every: 0.5,
            }
        );
        assert_eq!(args("--mood sleep").unwrap().unwrap().mood, Mood::Sleep);
        assert_eq!(args("--help").unwrap(), None);
        assert!(args("--credits").unwrap().unwrap().credits);
        for bad in [
            "--seed x",
            "--volume 120",
            "--rain lots",
            "--sleep 0",
            "--bogus",
            "jazz",
            "--seed",
        ] {
            assert!(args(bad).is_err(), "{bad}");
        }
    }

    fn player() -> Player {
        Player {
            textures: [None; 3],
            status: None,
            kits: vec!["rusty".into()],
            instruments: vec!["wurlitzer".into()],
        }
    }

    #[test]
    fn lines_of_input() {
        let mut p = player();
        assert_eq!(p.handle("quit"), Reply::Quit);
        assert_eq!(p.handle(" status "), Reply::Status);
        assert!(matches!(p.handle("pause"), Reply::Send(Command::Pause, _)));
        assert!(matches!(
            p.handle("3"),
            Reply::Send(Command::SetMood(Mood::Energize), _)
        ));
        assert!(matches!(
            p.handle("sleep"),
            Reply::Send(Command::SetMood(Mood::Sleep), _)
        ));
        assert!(matches!(
            p.handle("rain 0.4"),
            Reply::Send(Command::SetTexture(Texture::Rain, Some(_)), _)
        ));
        assert_eq!(p.textures[0], Some(0.4));
        assert!(matches!(p.handle("vol 200%x"), Reply::Error(_)));
        assert!(matches!(p.handle("jazz"), Reply::Error(_)));
        assert_eq!(p.handle(""), Reply::Say(String::new()));
    }

    #[test]
    fn json_lines() {
        assert_eq!(
            event_json("error", "bad \"x\"\n"),
            r#"{"event":"error","message":"bad \"x\"\u000a"}"#
        );
        // A status, named off the engine's thread as the engine names it.
        let mut engine = Engine::new(8000.0, 3, Mood::Relax);
        let bank = endless_lofi_assets::bank();
        let p = Player {
            textures: [None; 3],
            status: None,
            kits: (0..bank.kit_count())
                .map(|k| bank.kit_name(k).to_string())
                .collect(),
            instruments: (0..bank.instrument_count())
                .map(|i| bank.instrument(i).name.clone())
                .collect(),
        };
        engine.load_samples(bank);
        engine.force_sampled(Some(true));
        engine.apply(Command::SetTexture(Texture::Rain, Some(0.4)));
        engine.render(&mut vec![0.0; 2 * 8000]);
        let st = engine.status();
        assert!(st.sampled.iter().any(|s| s.is_some()));
        let mut body = String::new();
        let names = std::array::from_fn(|i| engine.instrument_name(i));
        let user = Texture::ALL.map(|t| engine.texture(t));
        endless_lofi_wasm::write_status(&mut body, &st, engine.drum_kit(), names, user).unwrap();
        assert_eq!(
            p.status_json(&st),
            format!("{{\"event\":\"status\",{}", &body[1..])
        );
        assert!(p.status_json(&st).ends_with('}'));
    }

    #[test]
    fn texture_commands() {
        let auto = [None; 3];
        let ok = |input: &str, current: &[Option<f32>; 3]| {
            parse_texture(input, current).unwrap().unwrap()
        };
        assert_eq!(ok("rain 0.8", &auto), (Texture::Rain, Some(0.8)));
        assert_eq!(ok("hiss off", &auto), (Texture::TapeHiss, Some(0.0)));
        assert_eq!(ok("room auto", &auto), (Texture::Room, None));
        // + and - step from the current level, or from the default.
        assert_eq!(ok("rain +", &auto), (Texture::Rain, Some(0.9)));
        assert_eq!(
            ok("rain -", &[Some(0.3), None, None]),
            (Texture::Rain, Some(0.2))
        );
        assert_eq!(
            ok("rain on", &[Some(0.0), None, None]),
            (Texture::Rain, Some(0.1))
        );
        // Clamped to the range.
        assert_eq!(
            ok("rain 7", &auto),
            (Texture::Rain, Some(Ambience::MAX_LEVEL))
        );
        assert_eq!(
            ok("rain -", &[Some(0.0), None, None]),
            (Texture::Rain, Some(0.0))
        );
        // Not a texture: left to the mood parser. Bad values: an error.
        assert!(parse_texture("focus", &auto).is_none());
        assert!(parse_texture("rain lots", &auto).unwrap().is_err());
        assert!(parse_texture("rain", &auto).unwrap().is_err());
    }

    #[test]
    fn control_commands() {
        let ok = |input: &str, playing: bool, volume: f32| {
            parse_control(input, playing, volume).unwrap().unwrap().0
        };
        assert_eq!(ok("p", true, 1.0), Command::Pause);
        assert_eq!(ok("p", false, 1.0), Command::Play);
        assert_eq!(ok("play", true, 1.0), Command::Play);
        assert_eq!(ok("n", true, 1.0), Command::Skip);
        assert_eq!(ok("seed 42", true, 1.0), Command::SetSeed(42));
        assert_eq!(
            ok("sleep 30", true, 1.0),
            Command::SleepTimer {
                seconds: 1800.0,
                fade_seconds: SLEEP_FADE_S
            }
        );
        assert_eq!(
            ok("sleep 15 60", true, 1.0),
            Command::SleepTimer {
                seconds: 900.0,
                fade_seconds: 60.0
            }
        );
        assert_eq!(
            ok("sleep off", true, 1.0),
            Command::SleepTimer {
                seconds: 0.0,
                fade_seconds: 0.0
            }
        );
        assert_eq!(ok("vol 70", true, 1.0), Command::SetVolume(0.7));
        assert_eq!(ok("vol 70%", true, 1.0), Command::SetVolume(0.7));
        assert_eq!(ok("vol +", true, 0.5), Command::SetVolume(0.6));
        assert_eq!(ok("vol +", true, 1.0), Command::SetVolume(1.0));
        assert_eq!(ok("vol -", true, 0.05), Command::SetVolume(0.0));
        // Not a control command: left to the other parsers.
        assert!(parse_control("focus", true, 1.0).is_none());
        assert!(parse_control("rain 0.5", true, 1.0).is_none());
        for bad in ["seed x", "seed", "sleep -5", "sleep 10 x", "vol loud"] {
            assert!(parse_control(bad, true, 1.0).unwrap().is_err(), "{bad}");
        }
        // A bare `sleep` is the mood, not the timer.
        assert!(parse_control("sleep", true, 1.0).is_none());
    }

    #[test]
    fn bars_show_levels_and_auto() {
        let bars = texture_bars(&[Some(0.5), None, Some(0.0)]);
        let lines: Vec<&str> = bars.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("▮▮▮▮▮▯") && lines[0].ends_with("0.5"));
        assert!(lines[1].ends_with("auto"));
        assert!(lines[2].ends_with("0.0") && !lines[2].contains('▮'));
    }
}
