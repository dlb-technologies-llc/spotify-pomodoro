//! One copy of the app at a time.
//!
//! The app stays in the tray when its window is closed, so opening it again
//! from the Start menu means "show me the one I have". A second copy would
//! also wrap up the session the first one is timing, and an update closes
//! every copy there is.

use std::path::Path;

/// Takes the place of the one copy that uses this data folder. Returns false
/// if there already is one, which is then asked to show itself.
pub fn claim(data_dir: Option<&Path>) -> bool {
    imp::claim(data_dir)
}

/// Whether the app was opened again since the last call.
pub fn called() -> bool {
    imp::called()
}

#[cfg(windows)]
mod imp {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::path::Path;
    use std::sync::OnceLock;

    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    use windows::core::HSTRING;

    /// A named event: that it exists says a copy is open, and setting it asks
    /// that copy to show itself. Windows removes it when the copy closes,
    /// however it closes. Kept as a number because handles can't be shared
    /// between threads.
    static EVENT: OnceLock<usize> = OnceLock::new();

    pub fn claim(data_dir: Option<&Path>) -> bool {
        let mut name = String::from("Local\\DLB.SpotifyPomodoro");
        if let Some(dir) = data_dir {
            let mut hasher = DefaultHasher::new();
            std::path::absolute(dir)
                .unwrap_or_else(|_| dir.to_path_buf())
                .hash(&mut hasher);
            name.push_str(&format!(".{:016x}", hasher.finish()));
        }
        // SAFETY: the name is a valid string that outlives the call, and the
        // handle is used only while it is open. `GetLastError` directly
        // follows the call it reports on.
        unsafe {
            let Ok(event) = CreateEventW(None, false, false, &HSTRING::from(name)) else {
                return true;
            };
            if GetLastError() == ERROR_ALREADY_EXISTS {
                // Only the program the user just opened may bring a window to
                // the front, so pass that permission on.
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = SetEvent(event);
                return false;
            }
            let _ = EVENT.set(event.0 as usize);
        }
        true
    }

    pub fn called() -> bool {
        EVENT.get().is_some_and(|event| {
            // SAFETY: the event stays open for as long as the app runs, and a
            // wait of zero returns at once.
            unsafe { WaitForSingleObject(HANDLE(*event as *mut _), 0) == WAIT_OBJECT_0 }
        })
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::Path;

    pub fn claim(_data_dir: Option<&Path>) -> bool {
        true
    }

    pub fn called() -> bool {
        false
    }
}
