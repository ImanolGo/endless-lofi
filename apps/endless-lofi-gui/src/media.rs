//! Media keys and the desktop's player controls: MPRIS on Linux (over
//! zbus, so no libdbus), Now Playing on macOS. Windows' controls need the
//! window handle and come later.

use endless_lofi_ui::status::Status;
use endless_lofi_ui::Event;
use futures_channel::mpsc::UnboundedSender;
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};

pub struct Media(MediaControls);

impl Media {
    /// None where the desktop offers no controls (or on Windows, for now).
    pub fn new(events: UnboundedSender<Event>) -> Option<Self> {
        if cfg!(windows) {
            return None;
        }
        let config = PlatformConfig {
            display_name: "endless-lofi",
            dbus_name: "endless_lofi",
            hwnd: None,
        };
        let mut controls = MediaControls::new(config).ok()?;
        controls
            .attach(move |e| {
                let event = match e {
                    MediaControlEvent::Play => Event::MediaPlay,
                    MediaControlEvent::Pause | MediaControlEvent::Stop => Event::MediaPause,
                    MediaControlEvent::Toggle => Event::MediaToggle,
                    MediaControlEvent::Next => Event::MediaNext,
                    MediaControlEvent::Raise => Event::Raise,
                    MediaControlEvent::Quit => Event::Quit,
                    _ => return,
                };
                let _ = events.unbounded_send(event);
            })
            .ok()?;
        Some(Media(controls))
    }

    pub fn show(&mut self, st: &Status) {
        let title = st.title();
        let detail = st.details();
        let _ = self.0.set_metadata(MediaMetadata {
            title: Some(&title),
            artist: Some("endless-lofi"),
            album: Some(&detail),
            ..Default::default()
        });
        let _ = self.0.set_playback(if st.playing {
            MediaPlayback::Playing { progress: None }
        } else {
            MediaPlayback::Paused { progress: None }
        });
    }
}
