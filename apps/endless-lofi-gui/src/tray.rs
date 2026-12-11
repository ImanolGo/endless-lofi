//! The tray icon and its menu: what plays, play/pause, next, the moods,
//! show the window, quit. Built once the window exists; where there is no
//! tray (GNOME without its extension), the app goes on without one.

use dioxus::desktop::trayicon::menu::{
    CheckMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};
use dioxus::desktop::trayicon::{Icon, TrayIcon, TrayIconBuilder};
use endless_lofi_core::Mood;
use endless_lofi_ui::status::Status;
use endless_lofi_ui::Event;

/// What a menu entry asks for.
pub enum Pick {
    Event(Event),
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
    now: MenuItem,
    toggle: MenuItem,
    next: MenuItem,
    moods: Vec<CheckMenuItem>,
    show: MenuItem,
    quit: MenuItem,
}

impl Tray {
    pub fn new(icon: Icon) -> Result<Self, String> {
        let now = MenuItem::new("Not playing", false, None);
        let toggle = MenuItem::new("Play", true, None);
        let next = MenuItem::new("Next track", true, None);
        let moods: Vec<CheckMenuItem> = Mood::ALL
            .iter()
            .map(|m| CheckMenuItem::new(m.name(), true, false, None))
            .collect();
        let mood_menu = Submenu::new("Mood", true);
        for m in &moods {
            mood_menu.append(m).map_err(|e| e.to_string())?;
        }
        let show = MenuItem::new("Show window", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let menu = Menu::new();
        menu.append_items(&[
            &now,
            &PredefinedMenuItem::separator(),
            &toggle,
            &next,
            &mood_menu,
            &PredefinedMenuItem::separator(),
            &show,
            &quit,
        ])
        .map_err(|e| e.to_string())?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("endless-lofi")
            .with_icon(icon)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Tray {
            icon,
            now,
            toggle,
            next,
            moods,
            show,
            quit,
        })
    }

    /// The entry a menu event names.
    pub fn pick(&self, id: &MenuId) -> Option<Pick> {
        if id == self.toggle.id() {
            Some(Pick::Event(Event::MediaToggle))
        } else if id == self.next.id() {
            Some(Pick::Event(Event::MediaNext))
        } else if id == self.show.id() {
            Some(Pick::Event(Event::Raise))
        } else if id == self.quit.id() {
            Some(Pick::Quit)
        } else {
            let i = self.moods.iter().position(|m| id == m.id())?;
            // A check item ticks itself when clicked; `choose` puts the
            // ticks right.
            Some(Pick::Event(Event::Mood(Mood::ALL[i])))
        }
    }

    /// Tick the chosen mood. It starts with the next track, so the status
    /// still names the old one for a while.
    pub fn choose(&self, mood: Mood) {
        for (m, item) in Mood::ALL.iter().zip(&self.moods) {
            item.set_checked(*m == mood);
        }
    }

    pub fn show(&self, st: &Status) {
        let line = if st.playing {
            st.title()
        } else {
            "Paused".to_string()
        };
        self.now.set_text(&line);
        self.toggle
            .set_text(if st.playing { "Pause" } else { "Play" });
        let _ = self
            .icon
            .set_tooltip(Some(format!("endless-lofi · {line}")));
    }
}
