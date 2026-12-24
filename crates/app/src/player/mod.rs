//! Control of the music player already running on this computer.
//!
//! All operating-system calls for music live behind [`Backend`]. A worker
//! thread owns the backend, carries out [`Command`]s and reports what is
//! playing, so the interface never waits on the system.

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pomodoro_core::music::MusicCommand;

#[cfg(windows)]
mod windows;

/// What the player is doing right now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    /// Spotify is open and visible to the system's media controls.
    pub available: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    /// Spotify's own volume, from 0 to 1, when it has an audio session.
    pub volume: Option<f32>,
}

/// A request to the player thread.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Music(MusicCommand),
    TogglePlay,
    Next,
    Previous,
    SetVolume(f32),
}

/// The operations a platform must provide.
pub trait Backend {
    fn status(&mut self) -> Status;
    /// Cover art for the current track, as encoded image bytes.
    fn artwork(&mut self) -> Option<Vec<u8>>;
    fn play(&mut self) -> bool;
    fn pause(&mut self) -> bool;
    fn next(&mut self) -> bool;
    fn previous(&mut self) -> bool;
    fn set_volume(&mut self, volume: f32) -> bool;
    /// Asks Spotify to open a `spotify:` URI, starting it if needed.
    fn open_uri(&mut self, uri: &str) -> bool;
}

/// Used where there is no player integration. Reports nothing playing.
pub struct NoBackend;

impl Backend for NoBackend {
    fn status(&mut self) -> Status {
        Status::default()
    }
    fn artwork(&mut self) -> Option<Vec<u8>> {
        None
    }
    fn play(&mut self) -> bool {
        false
    }
    fn pause(&mut self) -> bool {
        false
    }
    fn next(&mut self) -> bool {
        false
    }
    fn previous(&mut self) -> bool {
        false
    }
    fn set_volume(&mut self, _volume: f32) -> bool {
        false
    }
    fn open_uri(&mut self, _uri: &str) -> bool {
        false
    }
}

/// Creates the backend for this operating system.
pub fn backend() -> Box<dyn Backend> {
    #[cfg(windows)]
    if let Some(backend) = windows::WindowsBackend::new() {
        return Box::new(backend);
    }
    Box::new(NoBackend)
}

/// News from the player thread.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Status(Status),
    /// Cover art for the track now playing, or `None` when it has none.
    Artwork(Option<Vec<u8>>),
}

/// A handle for sending commands to the player thread.
#[derive(Clone, Debug)]
pub struct Player {
    commands: mpsc::Sender<Command>,
}

impl Player {
    /// Starts the player thread. `on_event` is called from that thread
    /// whenever the status or artwork changes.
    pub fn spawn(on_event: impl Fn(Event) + Send + 'static) -> Self {
        let (commands, inbox) = mpsc::channel();
        thread::Builder::new()
            .name("player".into())
            .spawn(move || run(&inbox, &on_event))
            .expect("the player thread can start");
        Self { commands }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }
}

const POLL: Duration = Duration::from_millis(400);
const FADE: Duration = Duration::from_millis(1200);
const FADE_STEPS: u32 = 24;

/// Moves the volume smoothly from where it is to `target`.
fn fade(backend: &mut dyn Backend, from: f32, target: f32) {
    for step in 1..=FADE_STEPS {
        let t = step as f32 / FADE_STEPS as f32;
        // Ease in and out so the change is not abrupt at either end.
        let eased = t * t * (3.0 - 2.0 * t);
        backend.set_volume(from + (target - from) * eased);
        thread::sleep(FADE / FADE_STEPS);
    }
}

fn run(inbox: &mpsc::Receiver<Command>, on_event: &dyn Fn(Event)) {
    let mut backend = backend();
    let mut last = None::<Status>;
    let mut last_track = None::<(String, String)>;
    let mut volume_before_duck = None::<f32>;
    let mut next_poll = Instant::now();

    loop {
        let wait = next_poll.saturating_duration_since(Instant::now());
        match inbox.recv_timeout(wait) {
            Ok(command) => {
                match command {
                    Command::Music(MusicCommand::Pause) => {
                        backend.pause();
                    }
                    Command::Music(MusicCommand::Resume) => {
                        backend.play();
                    }
                    Command::Music(MusicCommand::StartPlaylist(uri)) => {
                        backend.open_uri(&uri);
                    }
                    Command::Music(MusicCommand::Duck(share)) => {
                        if let Some(current) = backend.status().volume {
                            volume_before_duck.get_or_insert(current);
                            fade(backend.as_mut(), current, current * share.clamp(0.0, 1.0));
                        }
                    }
                    Command::Music(MusicCommand::Restore) => {
                        if let Some(target) = volume_before_duck.take() {
                            let current = backend.status().volume.unwrap_or(target);
                            fade(backend.as_mut(), current, target);
                        }
                    }
                    Command::TogglePlay => {
                        if backend.status().playing {
                            backend.pause();
                        } else {
                            backend.play();
                        }
                    }
                    Command::Next => {
                        backend.next();
                    }
                    Command::Previous => {
                        backend.previous();
                    }
                    Command::SetVolume(volume) => {
                        backend.set_volume(volume.clamp(0.0, 1.0));
                    }
                }
                // Report the result of the command soon, once Spotify has reacted.
                next_poll = Instant::now() + Duration::from_millis(150);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                next_poll = Instant::now() + POLL;
                let status = backend.status();
                let track = (status.title.clone(), status.artist.clone());
                if last.as_ref() != Some(&status) {
                    on_event(Event::Status(status.clone()));
                    last = Some(status);
                }
                if last_track.as_ref() != Some(&track) {
                    on_event(Event::Artwork(if track.0.is_empty() {
                        None
                    } else {
                        backend.artwork()
                    }));
                    last_track = Some(track);
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // The app is closing. Leave the volume as the user had it.
                if let Some(target) = volume_before_duck.take() {
                    backend.set_volume(target);
                }
                return;
            }
        }
    }
}

/// Runs one player action from the command line and prints the result.
/// For checking the integration by hand: `--player status`, `play`, `pause`,
/// `next`, `previous`, `volume 0.5`, `open <link>`, `art <file>`.
pub fn cli(args: &[String]) -> i32 {
    let mut backend = backend();
    let ok = match args {
        [action] if action == "status" => {
            println!("{:#?}", backend.status());
            true
        }
        [action] if action == "play" => backend.play(),
        [action] if action == "pause" => backend.pause(),
        [action] if action == "next" => backend.next(),
        [action] if action == "previous" => backend.previous(),
        [action, value] if action == "volume" => value
            .parse()
            .is_ok_and(|volume: f32| backend.set_volume(volume.clamp(0.0, 1.0))),
        [action, link] if action == "open" => {
            match pomodoro_core::settings::Playlist::parse(link) {
                Some(playlist) => backend.open_uri(&playlist.uri),
                None => false,
            }
        }
        [action, path] if action == "art" => backend
            .artwork()
            .is_some_and(|bytes| std::fs::write(path, bytes).is_ok()),
        _ => {
            eprintln!(
                "usage: --player status|play|pause|next|previous|volume <0-1>|open <link>|art <file>"
            );
            return 2;
        }
    };
    println!("{}", if ok { "ok" } else { "failed" });
    i32::from(!ok)
}
