//! The icon in the system tray and its menu.

/// Something chosen from the tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    StartOrSkip,
    Stop,
    ToggleMini,
    Quit,
}

#[cfg(any(windows, target_os = "macos"))]
mod imp {
    use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    use super::TrayAction;

    pub struct Tray {
        icon: TrayIcon,
        items: Vec<(MenuId, TrayAction)>,
        tooltip: String,
    }

    impl Tray {
        /// Must be called on the main thread, once the event loop exists.
        pub fn new() -> Option<Self> {
            let menu = Menu::new();
            let mut items = Vec::new();
            let mut add = |label: &str, action: TrayAction| {
                let item = MenuItem::new(label, true, None);
                items.push((item.id().clone(), action));
                menu.append(&item).ok()
            };
            add("Show", TrayAction::Show)?;
            add("Mini mode", TrayAction::ToggleMini)?;
            menu.append(&PredefinedMenuItem::separator()).ok()?;
            add("Start or move on", TrayAction::StartOrSkip)?;
            add("Wrap up", TrayAction::Stop)?;
            menu.append(&PredefinedMenuItem::separator()).ok()?;
            add("Quit", TrayAction::Quit)?;

            let size = 32;
            let icon = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_tooltip("Spotify Pomodoro")
                .with_icon(Icon::from_rgba(crate::icon::rgba(size), size, size).ok()?)
                .build()
                .ok()?;
            Some(Self {
                icon,
                items,
                tooltip: String::new(),
            })
        }

        /// Everything chosen since the last call.
        pub fn poll(&self) -> Vec<TrayAction> {
            let mut actions = Vec::new();
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                if let Some((_, action)) = self.items.iter().find(|(id, _)| *id == event.id) {
                    actions.push(*action);
                }
            }
            while let Ok(event) = TrayIconEvent::receiver().try_recv() {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                ) {
                    actions.push(TrayAction::Show);
                }
            }
            actions
        }

        /// Sets the text shown when the pointer rests on the icon.
        pub fn set_tooltip(&mut self, tooltip: &str) {
            if self.tooltip != tooltip {
                let _ = self.icon.set_tooltip(Some(tooltip));
                self.tooltip = tooltip.to_string();
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    use super::TrayAction;

    /// There is no tray on this platform yet.
    pub struct Tray;

    impl Tray {
        pub fn new() -> Option<Self> {
            None
        }

        pub fn poll(&self) -> Vec<TrayAction> {
            Vec::new()
        }

        pub fn set_tooltip(&mut self, _tooltip: &str) {}
    }
}

pub use imp::Tray;
