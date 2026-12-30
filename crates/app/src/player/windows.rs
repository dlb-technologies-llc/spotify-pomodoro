//! Spotify control on Windows.
//!
//! Play, pause, skip and track details go through the system media controls,
//! the same ones keyboard media keys use. Volume goes through Spotify's own
//! entry in the Windows volume mixer, so nothing else gets quieter.

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::Media::Audio::{
    IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
    MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWMINNOACTIVE;
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

use super::{Backend, Status};

pub struct WindowsBackend {
    manager: SessionManager,
}

/// Whether an entry in the volume mixer belongs to Spotify, going by the name
/// Windows gives it: `<device>|<path of the program>%b<more>`. The program has
/// to be Spotify itself. This app plays sounds too, and has "spotify" both in
/// its own name and in the folder it is installed in.
fn is_spotify(entry: &str) -> bool {
    entry
        .split('|')
        .nth(1)
        .and_then(|program| program.split("%b").next())
        .and_then(|path| path.rsplit('\\').next())
        .is_some_and(|file| file.eq_ignore_ascii_case("spotify.exe"))
}

impl WindowsBackend {
    /// Must be created on the thread that will use it.
    pub fn new() -> Option<Self> {
        // SAFETY: called once on the player thread before any COM use; an
        // "already initialised" result is fine and needs no handling.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let manager = SessionManager::RequestAsync().ok()?.join().ok()?;
        Some(Self { manager })
    }

    /// Spotify's entry in the system media controls, if it is running.
    fn session(&self) -> Option<Session> {
        let sessions = self.manager.GetSessions().ok()?;
        sessions.into_iter().find(|session| {
            session
                .SourceAppUserModelId()
                .is_ok_and(|id| id.to_string_lossy().to_lowercase().contains("spotify"))
        })
    }

    /// Spotify's entry in the volume mixer of the default output device.
    fn mixer(&self) -> Result<Option<ISimpleAudioVolume>> {
        // SAFETY: plain COM calls on interfaces obtained just above, on a
        // thread where COM is initialised. Returned strings are owned and
        // freed by the `windows` crate wrappers.
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for index in 0..sessions.GetCount()? {
                let control: IAudioSessionControl2 = sessions.GetSession(index)?.cast()?;
                let Ok(identifier) = control.GetSessionInstanceIdentifier() else {
                    continue;
                };
                let name = identifier.to_string().unwrap_or_default();
                windows::Win32::System::Com::CoTaskMemFree(Some(identifier.as_ptr().cast()));
                if is_spotify(&name) {
                    return Ok(Some(control.cast()?));
                }
            }
            Ok(None)
        }
    }

    fn volume(&self) -> Option<f32> {
        let mixer = self.mixer().ok()??;
        // SAFETY: `mixer` is a live COM interface.
        unsafe { mixer.GetMasterVolume().ok() }
    }
}

impl Backend for WindowsBackend {
    fn status(&mut self) -> Status {
        let Some(session) = self.session() else {
            return Status::default();
        };
        let playing = session
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
            .is_ok_and(|status| status == PlaybackStatus::Playing);
        let (title, artist) = session
            .TryGetMediaPropertiesAsync()
            .and_then(|operation| operation.join())
            .map(|properties| {
                (
                    properties.Title().unwrap_or_default().to_string_lossy(),
                    properties.Artist().unwrap_or_default().to_string_lossy(),
                )
            })
            .unwrap_or_default();
        Status {
            available: true,
            playing,
            title,
            artist,
            volume: self.volume(),
        }
    }

    fn artwork(&mut self) -> Option<Vec<u8>> {
        let properties = self
            .session()?
            .TryGetMediaPropertiesAsync()
            .ok()?
            .join()
            .ok()?;
        let stream = properties
            .Thumbnail()
            .ok()?
            .OpenReadAsync()
            .ok()?
            .join()
            .ok()?;
        let size = u32::try_from(stream.Size().ok()?).ok()?;
        if size == 0 || size > 16 * 1024 * 1024 {
            return None;
        }
        let reader = DataReader::CreateDataReader(&stream).ok()?;
        reader.LoadAsync(size).ok()?.join().ok()?;
        let mut bytes = vec![0u8; size as usize];
        reader.ReadBytes(&mut bytes).ok()?;
        Some(bytes)
    }

    fn play(&mut self) -> bool {
        self.session()
            .and_then(|session| session.TryPlayAsync().ok()?.join().ok())
            .unwrap_or(false)
    }

    fn pause(&mut self) -> bool {
        self.session()
            .and_then(|session| session.TryPauseAsync().ok()?.join().ok())
            .unwrap_or(false)
    }

    fn next(&mut self) -> bool {
        self.session()
            .and_then(|session| session.TrySkipNextAsync().ok()?.join().ok())
            .unwrap_or(false)
    }

    fn previous(&mut self) -> bool {
        self.session()
            .and_then(|session| session.TrySkipPreviousAsync().ok()?.join().ok())
            .unwrap_or(false)
    }

    fn set_volume(&mut self, volume: f32) -> bool {
        let Ok(Some(mixer)) = self.mixer() else {
            return false;
        };
        // SAFETY: `mixer` is a live COM interface; a null event context is allowed.
        unsafe {
            mixer
                .SetMasterVolume(volume.clamp(0.0, 1.0), std::ptr::null())
                .is_ok()
        }
    }

    fn open_uri(&mut self, uri: &str) -> bool {
        let uri = HSTRING::from(uri);
        // SAFETY: both strings are valid, null-terminated and outlive the call.
        let result = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(uri.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWMINNOACTIVE,
            )
        };
        // ShellExecute reports success with a value above 32.
        result.0 as usize > 32
    }
}

#[cfg(test)]
mod tests {
    use super::is_spotify;

    #[test]
    fn only_spotify_itself_counts_as_spotify_in_the_mixer() {
        let entry = |path: &str| {
            format!(
                "{{0.0.0.00000000}}.{{262d233a-28a0-4e09-a9c1-30beb743ebf4}}|{path}%b{{00000000-0000-0000-0000-000000000000}}|1%b50336"
            )
        };
        for spotify in [
            r"\Device\HarddiskVolume5\Users\me\AppData\Roaming\Spotify\Spotify.exe",
            r"\Device\HarddiskVolume5\Program Files\WindowsApps\SpotifyAB.SpotifyMusic_1.2.3.0_x64__zpdnekdrzrea0\Spotify.exe",
        ] {
            assert!(is_spotify(&entry(spotify)), "{spotify}");
        }
        for other in [
            r"\Device\HarddiskVolume5\Users\me\AppData\Local\SpotifyPomodoro\current\spotify-pomodoro.exe",
            r"\Device\HarddiskVolume5\Users\me\AppData\Roaming\Spotify\SomethingElse.exe",
            "#",
        ] {
            assert!(!is_spotify(&entry(other)), "{other}");
        }
        assert!(!is_spotify(""));
    }
}
