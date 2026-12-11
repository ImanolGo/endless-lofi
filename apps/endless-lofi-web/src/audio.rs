//! Sound in the browser. The engine runs in an AudioWorklet
//! (`static/worklet.js`), which instantiates `engine.wasm`, the C ABI build
//! of `endless-lofi-wasm`, and pulls 128-frame blocks from it. This side
//! creates the audio graph, posts commands to the worklet as
//! `control::Words` and receives its status JSON. Once the music plays, it
//! fetches the sampled instruments (`keys.lofikit`) and hands them to the
//! worklet, which loads them between blocks.
//!
//! The worklet's output goes through a `MediaStreamAudioDestinationNode`
//! into an `<audio>` element, so the browser treats the page as playing
//! media: lock-screen and headset controls through the Media Session, and
//! playback that continues in a background tab. If the element refuses to
//! play, or with `?audio=direct` in the URL, the worklet goes straight to
//! the speakers instead.

use endless_lofi_core::{Command, Mood};
use futures_channel::mpsc::UnboundedSender;
use js_sys::{Array, ArrayBuffer, Object, Promise, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AudioContext, AudioContextOptions, AudioWorkletNode, AudioWorkletNodeOptions, HtmlAudioElement,
    MediaStreamAudioDestinationNode, MessageEvent,
};

use endless_lofi_ui::{Event, Sound};

/// The first half of starting, done inside the tap on the play button:
/// browsers only let audio start from a user gesture.
pub struct Opening {
    ctx: AudioContext,
    media: Option<(MediaStreamAudioDestinationNode, HtmlAudioElement, Promise)>,
}

/// The running audio graph.
pub struct Audio {
    ctx: AudioContext,
    node: AudioWorkletNode,
    element: Option<HtmlAudioElement>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
}

/// Create the context and, unless `direct`, the media element route. Call
/// it from the click handler itself, not after an `await`.
pub fn open(direct: bool) -> Result<Opening, JsValue> {
    crate::web::prefer_playback_session();
    let options = AudioContextOptions::new();
    // Background music: favour a large buffer over low latency.
    options.set_latency_hint(&JsValue::from_str("playback"));
    let ctx = AudioContext::new_with_context_options(&options)?;
    let _ = ctx.resume();
    let media = if direct {
        None
    } else {
        let dest = ctx.create_media_stream_destination()?;
        let element = HtmlAudioElement::new()?;
        element.set_src_object(Some(&dest.stream()));
        let playing = element.play()?;
        Some((dest, element, playing))
    };
    Ok(Opening { ctx, media })
}

impl Opening {
    /// Load the worklet, start the engine with `seed` and `mood`, and route
    /// its output. Status messages go to `events`.
    pub async fn connect(
        self,
        wasm: ArrayBuffer,
        seed: u64,
        mood: Mood,
        events: UnboundedSender<Event>,
    ) -> Result<Audio, JsValue> {
        let Opening { ctx, media } = self;
        JsFuture::from(ctx.audio_worklet()?.add_module("worklet.js")?).await?;

        let processor = Object::new();
        Reflect::set(&processor, &"wasm".into(), &wasm)?;
        Reflect::set(&processor, &"seedHi".into(), &((seed >> 32) as u32).into())?;
        Reflect::set(&processor, &"seedLo".into(), &(seed as u32).into())?;
        let mood_index = Mood::ALL.iter().position(|m| *m == mood).unwrap_or(0) as u32;
        Reflect::set(&processor, &"mood".into(), &mood_index.into())?;
        let options = AudioWorkletNodeOptions::new();
        options.set_number_of_inputs(0);
        options.set_number_of_outputs(1);
        options.set_output_channel_count(&Array::of1(&2.into()));
        options.set_processor_options(Some(&processor));
        let node = AudioWorkletNode::new_with_options(&ctx, "endless-lofi", &options)?;

        let on_message = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
            if let Ok(bytes) = e.data().dyn_into::<Uint8Array>() {
                if let Ok(json) = String::from_utf8(bytes.to_vec()) {
                    let _ = events.unbounded_send(Event::Status(json));
                }
            }
        });
        node.port()?
            .set_onmessage(Some(on_message.as_ref().unchecked_ref()));

        let element = match media {
            Some((dest, element, playing)) => match JsFuture::from(playing).await {
                Ok(_) => {
                    node.connect_with_audio_node(&dest)?;
                    Some(element)
                }
                Err(_) => {
                    node.connect_with_audio_node(&ctx.destination())?;
                    None
                }
            },
            None => {
                node.connect_with_audio_node(&ctx.destination())?;
                None
            }
        };
        Ok(Audio {
            ctx,
            node,
            element,
            _on_message: on_message,
        })
    }
}

impl Audio {
    /// Post a command to the engine.
    pub fn send(&self, command: Command) {
        let w = command.encode();
        let words = Array::of5(
            &w.op.into(),
            &w.a.into(),
            &w.b.into(),
            &(w.x as f64).into(),
            &(w.y as f64).into(),
        );
        if let Ok(port) = self.node.port() {
            let _ = port.post_message(&words);
        }
    }

    /// Fetch the sampled instruments and give them to the worklet, which
    /// loads them a recording at a time between blocks. Until then, and if
    /// the fetch fails, tracks play their synth voices; the notes are the
    /// same.
    pub async fn load_keys(&self) -> Result<(), JsValue> {
        let bytes = crate::web::fetch_bytes("keys.lofikit").await?;
        let message = Object::new();
        Reflect::set(&message, &"keys".into(), &bytes)?;
        // Transferred, not copied.
        self.node
            .port()?
            .post_message_with_transferable(&message, &Array::of1(&bytes))
    }

    /// Tell the worklet whether the page is hidden: it then posts its status
    /// once every two seconds instead of fifteen times a second.
    pub fn set_hidden(&self, hidden: bool) {
        if let Ok(port) = self.node.port() {
            let _ = port.post_message(&JsValue::from_bool(hidden));
        }
    }

    /// Stop the audio clock after a pause has faded, to save battery.
    pub fn suspend(&self) {
        let _ = self.ctx.suspend();
        if let Some(e) = &self.element {
            let _ = e.pause();
        }
    }

    /// Start the clock again. Call it from a user gesture.
    pub fn resume(&self) {
        let _ = self.ctx.resume();
        if let Some(e) = &self.element {
            let _ = e.play();
        }
    }
}

impl Sound for Audio {
    fn send(&self, command: Command) {
        Audio::send(self, command)
    }
    fn resume(&self) {
        Audio::resume(self)
    }
    fn suspend(&self) {
        Audio::suspend(self)
    }
    fn set_hidden(&self, hidden: bool) {
        Audio::set_hidden(self, hidden)
    }
}
