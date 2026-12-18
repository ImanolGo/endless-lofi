//! The Android app's native library, `libendless_lofi_android.so`: the
//! engine playing on AAudio (`endless-lofi-player`, cpal), reached from
//! Kotlin through JNI (`io.github.imanolgo.endlesslofi.Native`).
//!
//! The player lives on its own thread (cpal's stream isn't `Send`), which
//! takes messages from a channel; the latest status JSON waits in a mutex
//! for the screen to poll. Every JNI call returns at once.

use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;

use endless_lofi_core::control::Words;
use endless_lofi_core::{Mood, ReplayVersion};

enum Message {
    Apply(Words),
    Suspend,
    Resume,
    Stop,
}

/// To the player thread, while it plays.
static PLAYER: Mutex<Option<Sender<Message>>> = Mutex::new(None);
/// The player's latest status JSON ("" before the first).
static STATUS: Mutex<String> = Mutex::new(String::new());

/// Start playing `mood` (an index into `Mood::ALL`) at `seed`, stopping
/// whatever played before. An error message, or `None`.
pub fn start(seed: u64, mood: usize, version: ReplayVersion) -> Option<String> {
    stop();
    let mood = *Mood::ALL.get(mood).unwrap_or(&Mood::Focus);
    let (tx, rx) = channel();
    let (started_tx, started_rx) = channel();
    let spawned = std::thread::Builder::new()
        .name("lofi-player".into())
        .spawn(move || {
            let player = endless_lofi_player::start_versioned(seed, mood, version, |json| {
                if let Ok(mut s) = STATUS.lock() {
                    *s = json;
                }
                true
            });
            let player = match player {
                Ok(p) => {
                    let _ = started_tx.send(None);
                    p
                }
                Err(e) => {
                    let _ = started_tx.send(Some(e));
                    return;
                }
            };
            while let Ok(m) = rx.recv() {
                match m {
                    Message::Apply(w) => {
                        if let Some(c) = w.decode() {
                            player.send(c);
                        }
                    }
                    Message::Suspend => player.suspend(),
                    Message::Resume => player.resume(),
                    Message::Stop => break,
                }
            }
        });
    if let Err(e) = spawned {
        return Some(e.to_string());
    }
    match started_rx.recv() {
        Ok(None) => {
            if let Ok(mut p) = PLAYER.lock() {
                *p = Some(tx);
            }
            None
        }
        Ok(Some(e)) => Some(e),
        Err(_) => Some("the player thread stopped".into()),
    }
}

fn send(m: Message) {
    if let Some(tx) = PLAYER.lock().ok().and_then(|p| p.clone()) {
        let _ = tx.send(m);
    }
}

/// A command, as `Command::encode` gives it.
pub fn apply(w: Words) {
    send(Message::Apply(w))
}

pub fn suspend() {
    send(Message::Suspend)
}

pub fn resume() {
    send(Message::Resume)
}

/// Stop the sound and forget the player.
pub fn stop() {
    if let Some(tx) = PLAYER.lock().ok().and_then(|mut p| p.take()) {
        let _ = tx.send(Message::Stop);
    }
    if let Ok(mut s) = STATUS.lock() {
        s.clear();
    }
}

pub fn status() -> String {
    STATUS.lock().map(|s| s.clone()).unwrap_or_default()
}

#[cfg(target_os = "android")]
mod jni_api {
    use jni::objects::{JClass, JObject, JString};
    use jni::sys::{jfloat, jint, jlong};
    use jni::EnvUnowned;

    use endless_lofi_core::control::Words;

    type Policy = jni::errors::ThrowRuntimeExAndDefault;

    /// Give cpal the app's context (it looks up audio devices through it).
    /// Once, before `start`.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_io_github_imanolgo_endlesslofi_Native_init<'a>(
        mut env: EnvUnowned<'a>,
        _class: JClass<'a>,
        context: JObject<'a>,
    ) {
        // The process can outlive the screen (the media service keeps it),
        // so a new screen calls this again: ndk-context takes one context.
        static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        env.with_env(|env| -> jni::errors::Result<()> {
            if DONE.swap(true, std::sync::atomic::Ordering::SeqCst) {
                return Ok(());
            }
            let vm = env.get_java_vm()?;
            // Kept for the life of the process, as ndk-context expects.
            let context = env.new_global_ref(context)?;
            unsafe {
                ndk_context::initialize_android_context(
                    vm.get_raw().cast(),
                    context.into_raw().cast(),
                );
            }
            Ok(())
        })
        .resolve::<Policy>()
    }

    /// `null`, or why the sound could not start.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_io_github_imanolgo_endlesslofi_Native_startVersioned<'a>(
        mut env: EnvUnowned<'a>,
        _class: JClass<'a>,
        seed: jlong,
        mood: jint,
        version: jint,
    ) -> JString<'a> {
        env.with_env(|env| -> jni::errors::Result<JString<'a>> {
            let version = super::ReplayVersion::from_number(version as u32)
                .unwrap_or(super::ReplayVersion::V1);
            match super::start(seed as u64, mood.max(0) as usize, version) {
                None => Ok(JString::default()),
                Some(e) => JString::from_str(env, e),
            }
        })
        .resolve::<Policy>()
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_io_github_imanolgo_endlesslofi_Native_apply<'a>(
        _env: EnvUnowned<'a>,
        _class: JClass<'a>,
        op: jint,
        a: jint,
        b: jint,
        x: jfloat,
        y: jfloat,
    ) {
        super::apply(Words {
            op: op as u32,
            a: a as u32,
            b: b as u32,
            x,
            y,
        })
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_io_github_imanolgo_endlesslofi_Native_suspend<'a>(
        _env: EnvUnowned<'a>,
        _class: JClass<'a>,
    ) {
        super::suspend()
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_io_github_imanolgo_endlesslofi_Native_resume<'a>(
        _env: EnvUnowned<'a>,
        _class: JClass<'a>,
    ) {
        super::resume()
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_io_github_imanolgo_endlesslofi_Native_stop<'a>(
        _env: EnvUnowned<'a>,
        _class: JClass<'a>,
    ) {
        super::stop()
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_io_github_imanolgo_endlesslofi_Native_status<'a>(
        mut env: EnvUnowned<'a>,
        _class: JClass<'a>,
    ) -> JString<'a> {
        env.with_env(|env| JString::from_str(env, super::status()))
            .resolve::<Policy>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page may call these before anything plays: they do nothing.
    #[test]
    fn calls_before_start_are_harmless() {
        apply(endless_lofi_core::Command::Play.encode());
        suspend();
        resume();
        stop();
        assert_eq!(status(), "");
    }
}
