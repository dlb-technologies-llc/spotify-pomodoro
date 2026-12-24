//! Desktop notifications for the end of a phase.

/// Shows a notification. Does nothing where that is not supported.
pub fn notify(title: &str, body: &str) {
    let _ = try_notify(title, body);
}

/// Shows a notification and reports why it could not be shown, if so.
pub fn try_notify(title: &str, body: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::toast(title, body).map_err(|error| error.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = (title, body);
        Err("not supported on this system".into())
    }
}

#[cfg(windows)]
mod windows {
    use std::sync::Once;

    use ::windows::Data::Xml::Dom::XmlDocument;
    use ::windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use ::windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    use ::windows::core::{HSTRING, Result, w};

    /// The identity Windows files this app's notifications under.
    const APP_ID: &str = "DLB.SpotifyPomodoro";

    /// Windows only shows notifications from apps it knows by name. An app
    /// without an installer can introduce itself with one registry value
    /// under the current user.
    fn register() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            let name: Vec<u16> = "Spotify Pomodoro\0".encode_utf16().collect();
            // SAFETY: the key and value names are valid constant strings, and
            // `name` is a null-terminated buffer whose byte length is passed.
            unsafe {
                let _ = RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    w!("Software\\Classes\\AppUserModelId\\DLB.SpotifyPomodoro"),
                    w!("DisplayName"),
                    REG_SZ.0,
                    Some(name.as_ptr().cast()),
                    (name.len() * 2) as u32,
                );
            }
        });
    }

    fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    pub fn toast(title: &str, body: &str) -> Result<()> {
        register();
        let xml = XmlDocument::new()?;
        xml.LoadXml(&HSTRING::from(format!(
            "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual><audio silent=\"true\"/></toast>",
            escape(title),
            escape(body)
        )))?;
        let toast = ToastNotification::CreateToastNotification(&xml)?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
    }
}
