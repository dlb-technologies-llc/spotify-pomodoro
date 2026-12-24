//! The application: its state, what each message does, and what it listens to.

mod settings;
mod stats;
mod view;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Local;
use iced::widget::image;
use iced::{Element, Size, Subscription, Task, Theme, event, keyboard, window};
use pomodoro_core::engine::{Effect, Engine};
use pomodoro_core::export::{ExportFile, to_csv};
use pomodoro_core::music::MusicCommand;
use pomodoro_core::settings::{
    AmbientSound, Appearance, BreakMusic, ChimeSound, Playlist, Settings, Visual,
};
use pomodoro_core::stats::{HistoryEntry, Stats, compute_stats, history};
use pomodoro_core::timer::{Phase, Preset, TimerConfig};
use pomodoro_store::{SETTINGS_KEY, Store, TIMER_KEY};

use crate::levels::Levels;
use crate::player::{self, Player};
use crate::sound::Sound;
use crate::theme::Look;
use crate::tray::{Tray, TrayAction};

/// The size the window opens at.
pub const WINDOW_SIZE: Size = Size::new(440.0, 720.0);
const MIN_SIZE: Size = Size::new(380.0, 620.0);
const MINI_SIZE: Size = Size::new(340.0, 92.0);

/// How the app was asked to start.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Where to keep the database. Defaults to the user's app-data folder.
    pub data_dir: Option<PathBuf>,
    pub screen: Screen,
    pub mini: bool,
    /// Save a picture of the window to this file, then exit. For development.
    pub screenshot: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Timer,
    Settings,
    Stats,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Period {
    #[default]
    Today,
    Week,
    Month,
    Year,
    All,
}

impl Period {
    pub const ALL: [Period; 5] = [
        Period::Today,
        Period::Week,
        Period::Month,
        Period::Year,
        Period::All,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Period::Today => "Today",
            Period::Week => "Week",
            Period::Month => "Month",
            Period::Year => "Year",
            Period::All => "All time",
        }
    }
}

/// One edit to the settings.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Preset(Preset),
    FocusMinutes(u32),
    BreakMinutes(u32),
    LongBreakMinutes(u32),
    LongBreakEvery(u32),
    AutoStartBreaks(bool),
    AutoStartFocus(bool),
    DailyGoal(u32),
    Chime(ChimeSound),
    ChimeVolume(f32),
    Ambient(AmbientSound),
    AmbientVolume(f32),
    AmbientFocusOnly(bool),
    MusicEnabled(bool),
    OnBreak(BreakMusic),
    BreakVolume(f32),
    PlayOnStart(bool),
    PauseOnEnd(bool),
    Visual(Visual),
    VisualReacts(bool),
    Appearance(Appearance),
    Notifications(bool),
    CloseToTray(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// The full history as JSON, which can be imported again.
    Json,
    /// One row per pomodoro, for spreadsheets.
    Csv,
    /// A copy of, or a source, database file.
    Database,
}

#[derive(Clone, Debug)]
pub enum Message {
    Tick,
    Frame(Instant),
    Window(Option<window::Id>),
    Resized(Size),
    CloseRequested,
    Key(keyboard::Key),
    Start,
    Skip,
    Stop,
    Reset,
    Go(Screen),
    ToggleMini,
    DragWindow,
    Quit,
    Player(player::Command),
    OpenSpotify,
    LabelChanged(String),
    Change(Change),
    FocusLink(String),
    BreakLink(String),
    TestChime,
    Period(Period),
    DeletePomodoro(String),
    Export(FileKind),
    ExportTo(FileKind, Option<PathBuf>),
    Import(FileKind),
    ImportFrom(FileKind, Option<PathBuf>),
    Screenshot(window::Screenshot),
}

pub struct App {
    engine: Engine,
    store: Store,
    data_file: Option<PathBuf>,
    player: Player,
    player_events: Arc<Mutex<Vec<player::Event>>>,
    sound: Sound,
    levels: Levels,
    tray: Option<Tray>,

    status: player::Status,
    artwork: Option<image::Handle>,
    /// The ambient sound last asked for, to avoid repeating the request.
    ambient: (AmbientSound, f32),

    screen: Screen,
    mini: bool,
    hidden: bool,
    window: Option<window::Id>,
    normal_size: Size,
    started: Instant,
    now: Instant,

    label: String,
    focus_link: String,
    break_link: String,
    notice: Option<(String, Instant)>,

    stats: Stats,
    history: Vec<HistoryEntry>,
    period: Period,

    screenshot: Option<PathBuf>,
    start_mini: bool,
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

impl App {
    pub fn boot(options: &Options) -> (Self, Task<Message>) {
        let data_file = options
            .data_dir
            .clone()
            .or_else(|| {
                directories::ProjectDirs::from("dev", "dlb", "Spotify Pomodoro")
                    .map(|dirs| dirs.data_dir().to_path_buf())
            })
            .and_then(|dir| {
                std::fs::create_dir_all(&dir)
                    .ok()
                    .map(|()| dir.join("pomodoro.db"))
            });
        let opened = data_file.as_ref().and_then(|path| Store::open(path).ok());
        let on_disk = opened.is_some();
        let store = opened
            .or_else(|| Store::open_in_memory().ok())
            .expect("an in-memory database can always be opened");

        let settings: Settings = store
            .get::<Settings>(SETTINGS_KEY)
            .unwrap_or_default()
            .clamped();
        let engine = Engine::new(settings.clone(), store.get(TIMER_KEY));

        let player_events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&player_events);
        let player = Player::spawn(move |event| {
            if let Ok(mut events) = sink.lock() {
                events.push(event);
            }
        });
        let levels = Levels::spawn();
        levels.set_enabled(settings.visual != Visual::Off && settings.visual_reacts_to_audio);

        let link = |playlist: &Option<Playlist>| {
            playlist.as_ref().map(|p| p.uri.clone()).unwrap_or_default()
        };
        let now = Instant::now();
        let mut app = Self {
            label: store.label().unwrap_or_default().to_string(),
            focus_link: link(&settings.music.focus_playlist),
            break_link: link(&settings.music.break_playlist),
            engine,
            store,
            data_file: on_disk.then_some(data_file).flatten(),
            player,
            player_events,
            sound: Sound::spawn(),
            levels,
            tray: None,
            status: player::Status::default(),
            artwork: None,
            ambient: (AmbientSound::Off, 0.0),
            screen: options.screen,
            mini: false,
            hidden: false,
            window: None,
            normal_size: WINDOW_SIZE,
            started: now,
            now,
            notice: None,
            stats: Stats::default(),
            history: Vec::new(),
            period: Period::default(),
            screenshot: options.screenshot.clone(),
            start_mini: options.mini,
        };
        if !on_disk {
            app.notify_user("Could not open the data file. Nothing will be saved this time.");
        }
        app.refresh_stats();
        app.sync_ambient();
        (app, window::oldest().map(Message::Window))
    }

    pub fn title(&self) -> String {
        let state = self.engine.state();
        if state.phase == Phase::Idle {
            "Spotify Pomodoro".into()
        } else {
            format!("{} · {}", state.display_time(), state.phase.label())
        }
    }

    pub fn look(&self) -> Look {
        Look::new(self.engine.settings().appearance, self.engine.state().phase)
    }

    pub fn theme(&self) -> Theme {
        self.look().theme()
    }

    fn settings(&self) -> &Settings {
        self.engine.settings()
    }

    /// Seconds since the app started, for animations.
    fn time(&self) -> f32 {
        self.now.duration_since(self.started).as_secs_f32()
    }

    fn notify_user(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    fn refresh_stats(&mut self) {
        if let Ok(records) = self.store.records() {
            self.stats = compute_stats(&records, &Local::now());
            self.history = history(&records);
        }
    }

    /// Starts, changes or stops the ambient sound to match settings and phase.
    fn sync_ambient(&mut self) {
        let settings = self.settings();
        let state = self.engine.state();
        let focusing = state.phase == Phase::Focus && state.running;
        let wanted = if settings.ambient_focus_only && !focusing {
            (AmbientSound::Off, 0.0)
        } else {
            (settings.ambient, settings.ambient_volume)
        };
        if wanted != self.ambient {
            self.sound.ambient(wanted.0, wanted.1);
            self.ambient = wanted;
        }
    }

    /// Carries out what the engine asked for.
    fn run(&mut self, effects: Vec<Effect>) -> Task<Message> {
        let mut recorded = false;
        let mut attention = false;
        for effect in effects {
            match effect {
                Effect::Record(op) => {
                    if self.store.apply(&op, now_ms()).is_err() {
                        self.notify_user("Could not save this session to the history.");
                    }
                    recorded = true;
                }
                Effect::Music(command) => self.player.send(player::Command::Music(command)),
                Effect::Chime => {
                    let settings = self.settings();
                    self.sound.chime(settings.chime, settings.chime_volume);
                }
                Effect::Notify { title, body } => {
                    if self.settings().notifications {
                        crate::notify::notify(title, body);
                    }
                    attention = true;
                }
                Effect::Persist => {
                    let _ = self.store.set(TIMER_KEY, &self.engine.snapshot());
                }
            }
        }
        if recorded {
            self.refresh_stats();
        }
        self.sync_ambient();
        match (attention, self.window) {
            (true, Some(id)) => {
                window::request_user_attention(id, Some(window::UserAttention::Informational))
            }
            _ => Task::none(),
        }
    }

    fn apply(&mut self, change: Change) {
        let mut settings = self.settings().clone();
        let custom = |settings: &mut Settings, edit: &dyn Fn(&mut TimerConfig)| {
            settings.timer.preset = Preset::Custom;
            edit(&mut settings.timer);
        };
        match change {
            Change::Preset(preset) => settings.timer = TimerConfig::preset(preset),
            Change::FocusMinutes(m) => custom(&mut settings, &|t| t.focus_seconds = m * 60),
            Change::BreakMinutes(m) => custom(&mut settings, &|t| t.break_seconds = m * 60),
            Change::LongBreakMinutes(m) => {
                custom(&mut settings, &|t| t.long_break_seconds = m * 60)
            }
            Change::LongBreakEvery(n) => custom(&mut settings, &|t| t.long_break_every = n),
            Change::AutoStartBreaks(on) => settings.auto_start_breaks = on,
            Change::AutoStartFocus(on) => settings.auto_start_focus = on,
            Change::DailyGoal(goal) => settings.daily_goal = goal,
            Change::Chime(chime) => settings.chime = chime,
            Change::ChimeVolume(volume) => settings.chime_volume = volume,
            Change::Ambient(sound) => settings.ambient = sound,
            Change::AmbientVolume(volume) => settings.ambient_volume = volume,
            Change::AmbientFocusOnly(on) => settings.ambient_focus_only = on,
            Change::MusicEnabled(on) => settings.music.enabled = on,
            Change::OnBreak(action) => settings.music.on_break = action,
            Change::BreakVolume(volume) => settings.music.break_volume = volume,
            Change::PlayOnStart(on) => settings.music.play_on_start = on,
            Change::PauseOnEnd(on) => settings.music.pause_on_end = on,
            Change::Visual(visual) => settings.visual = visual,
            Change::VisualReacts(on) => settings.visual_reacts_to_audio = on,
            Change::Appearance(appearance) => settings.appearance = appearance,
            Change::Notifications(on) => settings.notifications = on,
            Change::CloseToTray(on) => settings.close_to_tray = on,
        }
        self.save_settings(settings);
    }

    fn save_settings(&mut self, settings: Settings) {
        self.engine.set_settings(settings);
        let settings = self.engine.settings();
        self.levels
            .set_enabled(settings.visual != Visual::Off && settings.visual_reacts_to_audio);
        if self.store.set(SETTINGS_KEY, settings).is_err() {
            self.notify_user("Could not save the settings.");
        }
        self.sync_ambient();
    }

    /// Handles a pasted playlist link for focus (`true`) or breaks (`false`).
    fn set_link(&mut self, focus: bool, text: String) {
        let playlist = Playlist::parse(&text);
        let mut settings = self.settings().clone();
        let slot = if focus {
            &mut settings.music.focus_playlist
        } else {
            &mut settings.music.break_playlist
        };
        // Keep what was saved while a link is half typed; clear it when emptied.
        if playlist.is_some() || text.trim().is_empty() {
            *slot = playlist;
            self.save_settings(settings);
        }
        if focus {
            self.focus_link = text;
        } else {
            self.break_link = text;
        }
    }

    fn show(&mut self) -> Task<Message> {
        self.hidden = false;
        match self.window {
            Some(id) => Task::batch([
                window::set_mode(id, window::Mode::Windowed),
                window::gain_focus(id),
            ]),
            None => Task::none(),
        }
    }

    fn set_mini(&mut self, mini: bool) -> Task<Message> {
        let Some(id) = self.window else {
            return Task::none();
        };
        if self.mini == mini {
            return Task::none();
        }
        self.mini = mini;
        if mini {
            Task::batch([
                window::set_min_size(id, Some(MINI_SIZE)),
                window::toggle_decorations(id),
                window::set_resizable(id, false),
                window::resize(id, MINI_SIZE),
                window::set_level(id, window::Level::AlwaysOnTop),
            ])
        } else {
            Task::batch([
                window::set_level(id, window::Level::Normal),
                window::toggle_decorations(id),
                window::set_resizable(id, true),
                window::resize(id, self.normal_size),
                window::set_min_size(id, Some(MIN_SIZE)),
            ])
        }
    }

    fn quit(&mut self) -> Task<Message> {
        let _ = self.store.set(TIMER_KEY, &self.engine.snapshot());
        // Do not leave Spotify quiet after the app has gone.
        self.player
            .send(player::Command::Music(MusicCommand::Restore));
        std::thread::sleep(Duration::from_millis(50));
        iced::exit()
    }

    fn start_or_skip(&mut self) -> Task<Message> {
        let state = self.engine.state();
        let effects = if state.running {
            self.engine.skip(now_ms())
        } else {
            self.engine.start(now_ms())
        };
        self.run(effects)
    }

    fn tick(&mut self) -> Task<Message> {
        self.now = Instant::now();
        let mut tasks = vec![];

        let effects = self.engine.tick(now_ms());
        tasks.push(self.run(effects));

        let events: Vec<player::Event> = self
            .player_events
            .lock()
            .map(|mut events| std::mem::take(&mut *events))
            .unwrap_or_default();
        for event in events {
            match event {
                player::Event::Status(status) => self.status = status,
                player::Event::Artwork(bytes) => {
                    self.artwork = bytes.map(image::Handle::from_bytes);
                }
            }
        }

        let actions = self.tray.as_ref().map(Tray::poll).unwrap_or_default();
        for action in actions {
            tasks.push(match action {
                TrayAction::Show => self.show(),
                TrayAction::StartOrSkip => self.start_or_skip(),
                TrayAction::Stop => {
                    let effects = self.engine.stop();
                    self.run(effects)
                }
                TrayAction::ToggleMini => {
                    let show = self.show();
                    let mini = self.set_mini(!self.mini);
                    Task::batch([show, mini])
                }
                TrayAction::Quit => self.quit(),
            });
        }
        let tooltip = self.title();
        if let Some(tray) = &mut self.tray {
            tray.set_tooltip(&tooltip);
        }

        if self
            .notice
            .as_ref()
            .is_some_and(|(_, since)| since.elapsed() > Duration::from_secs(5))
        {
            self.notice = None;
        }

        if let (Some(_), Some(id)) = (&self.screenshot, self.window)
            && self.started.elapsed() > Duration::from_millis(2500)
        {
            tasks.push(window::screenshot(id).map(Message::Screenshot));
        }
        Task::batch(tasks)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => self.tick(),
            Message::Frame(now) => {
                self.now = now;
                Task::none()
            }
            Message::Window(id) => {
                self.window = id;
                // The tray needs the event loop, which exists by now.
                if self.tray.is_none() && self.screenshot.is_none() {
                    self.tray = Tray::new();
                }
                if std::mem::take(&mut self.start_mini) {
                    self.set_mini(true)
                } else {
                    Task::none()
                }
            }
            Message::Resized(size) => {
                if !self.mini && size.width >= MIN_SIZE.width && size.height >= MIN_SIZE.height {
                    self.normal_size = size;
                }
                Task::none()
            }
            Message::CloseRequested => match (self.window, &self.tray) {
                (Some(id), Some(_)) if self.settings().close_to_tray => {
                    self.hidden = true;
                    window::set_mode(id, window::Mode::Hidden)
                }
                _ => self.quit(),
            },
            Message::Key(key) => self.key(&key),
            Message::Start => {
                let effects = self.engine.start(now_ms());
                self.run(effects)
            }
            Message::Skip => {
                let effects = self.engine.skip(now_ms());
                self.run(effects)
            }
            Message::Stop => {
                let effects = self.engine.stop();
                self.run(effects)
            }
            Message::Reset => {
                let effects = self.engine.reset();
                self.run(effects)
            }
            Message::Go(screen) => {
                if screen == Screen::Stats {
                    self.refresh_stats();
                }
                self.screen = screen;
                Task::none()
            }
            Message::ToggleMini => self.set_mini(!self.mini),
            Message::DragWindow => self.window.map_or_else(Task::none, window::drag),
            Message::Quit => self.quit(),
            Message::Player(command) => {
                self.player.send(command);
                Task::none()
            }
            Message::OpenSpotify => {
                self.player
                    .send(player::Command::Music(MusicCommand::StartPlaylist(
                        "spotify:".into(),
                    )));
                Task::none()
            }
            Message::LabelChanged(label) => {
                if self.store.relabel(&label).is_err() {
                    self.notify_user("Could not save the label.");
                }
                self.label = label;
                Task::none()
            }
            Message::Change(change) => {
                self.apply(change);
                Task::none()
            }
            Message::FocusLink(text) => {
                self.set_link(true, text);
                Task::none()
            }
            Message::BreakLink(text) => {
                self.set_link(false, text);
                Task::none()
            }
            Message::TestChime => {
                let settings = self.settings();
                self.sound.chime(settings.chime, settings.chime_volume);
                Task::none()
            }
            Message::Period(period) => {
                self.period = period;
                Task::none()
            }
            Message::DeletePomodoro(id) => {
                if self.store.delete_pomodoro(&id).is_err() {
                    self.notify_user("Could not delete that pomodoro.");
                }
                self.refresh_stats();
                Task::none()
            }
            Message::Export(kind) => {
                let (name, filter, extension) = match kind {
                    FileKind::Json => ("spotify-pomodoro-export.json", "JSON", "json"),
                    FileKind::Csv => ("spotify-pomodoro.csv", "CSV", "csv"),
                    FileKind::Database => ("spotify-pomodoro-backup.db", "Database", "db"),
                };
                Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .set_file_name(name)
                            .add_filter(filter, &[extension])
                            .save_file()
                            .await
                            .map(|file| file.path().to_path_buf())
                    },
                    move |path| Message::ExportTo(kind, path),
                )
            }
            Message::ExportTo(kind, Some(path)) => {
                let result = match kind {
                    FileKind::Json => {
                        self.store
                            .records()
                            .map_err(|e| e.to_string())
                            .and_then(|records| {
                                std::fs::write(&path, ExportFile::new(records, now_ms()).to_json())
                                    .map_err(|e| e.to_string())
                            })
                    }
                    FileKind::Csv => {
                        self.store
                            .records()
                            .map_err(|e| e.to_string())
                            .and_then(|records| {
                                std::fs::write(&path, to_csv(&records)).map_err(|e| e.to_string())
                            })
                    }
                    FileKind::Database => {
                        // The copy must be made into a file that does not exist yet.
                        let _ = std::fs::remove_file(&path);
                        self.store.backup(&path).map_err(|e| e.to_string())
                    }
                };
                self.notify_user(match result {
                    Ok(()) => format!("Saved {}", path.display()),
                    Err(reason) => format!("Could not save the file: {reason}"),
                });
                Task::none()
            }
            Message::Import(kind) => {
                let (filter, extensions): (&str, &[&str]) = match kind {
                    FileKind::Database => ("Database", &["db", "sqlite", "sqlite3"]),
                    _ => ("Export file", &["json"]),
                };
                Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .add_filter(filter, extensions)
                            .pick_file()
                            .await
                            .map(|file| file.path().to_path_buf())
                    },
                    move |path| Message::ImportFrom(kind, path),
                )
            }
            Message::ImportFrom(kind, Some(path)) => {
                let result = match kind {
                    FileKind::Database => {
                        self.store.import_database(&path).map_err(|e| e.to_string())
                    }
                    _ => std::fs::read_to_string(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|text| ExportFile::from_json(&text).map_err(|e| e.to_string()))
                        .and_then(|file| {
                            self.store
                                .import(&file.into_records())
                                .map_err(|e| e.to_string())
                        }),
                };
                self.notify_user(match result {
                    Ok(result) => format!(
                        "Imported {} pomodoros ({} rows already here or unusable)",
                        result.pomodoros, result.skipped
                    ),
                    Err(reason) => format!("Could not import: {reason}"),
                });
                self.refresh_stats();
                Task::none()
            }
            Message::ExportTo(_, None) | Message::ImportFrom(_, None) => Task::none(),
            Message::Screenshot(shot) => {
                if let Some(path) = self.screenshot.take() {
                    let saved = ::image::RgbaImage::from_raw(
                        shot.size.width,
                        shot.size.height,
                        shot.rgba.to_vec(),
                    )
                    .is_some_and(|picture| picture.save(&path).is_ok());
                    if !saved {
                        eprintln!("could not save the screenshot to {}", path.display());
                    }
                }
                iced::exit()
            }
        }
    }

    fn key(&mut self, key: &keyboard::Key) -> Task<Message> {
        use keyboard::key::Named;
        match key.as_ref() {
            keyboard::Key::Named(Named::Space) => self.start_or_skip(),
            keyboard::Key::Named(Named::Escape) => {
                if self.mini {
                    self.set_mini(false)
                } else {
                    self.screen = Screen::Timer;
                    Task::none()
                }
            }
            keyboard::Key::Character("s") => self.update(Message::Stop),
            keyboard::Key::Character("r") => self.update(Message::Reset),
            keyboard::Key::Character("m") => self.update(Message::ToggleMini),
            keyboard::Key::Character("p") => {
                self.update(Message::Player(player::Command::TogglePlay))
            }
            keyboard::Key::Character("n") => self.update(Message::Player(player::Command::Next)),
            _ => Task::none(),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let animated = !self.hidden && !self.mini && self.settings().visual != Visual::Off;
        Subscription::batch([
            iced::time::every(Duration::from_millis(200)).map(|_| Message::Tick),
            if animated {
                window::frames().map(Message::Frame)
            } else {
                Subscription::none()
            },
            window::close_requests().map(|_| Message::CloseRequested),
            window::resize_events().map(|(_, size)| Message::Resized(size)),
            event::listen_with(|event, status, _| match (event, status) {
                // Only keys no text field has used count as shortcuts.
                (
                    iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }),
                    event::Status::Ignored,
                ) if !modifiers.command() && !modifiers.alt() => Some(Message::Key(key)),
                _ => None,
            }),
        ])
    }

    pub fn view(&self) -> Element<'_, Message> {
        if self.mini {
            self.mini_view()
        } else {
            self.full_view()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Boots the app on a scratch database with Spotify control turned off,
    /// so the tests never touch the music that is really playing.
    fn app(name: &str) -> (App, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "spotify-pomodoro-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut settings = Settings::default();
        settings.music.enabled = false;
        settings.notifications = false;
        settings.chime = ChimeSound::None;
        Store::open(dir.join("pomodoro.db"))
            .unwrap()
            .set(SETTINGS_KEY, &settings)
            .unwrap();
        let options = Options {
            data_dir: Some(dir.clone()),
            ..Options::default()
        };
        (App::boot(&options).0, dir)
    }

    #[test]
    fn a_pomodoro_runs_through_the_buttons_and_is_recorded() {
        let (mut app, dir) = app("flow");
        assert_eq!(app.engine.state().phase, Phase::Idle);

        let _ = app.update(Message::LabelChanged("write tests".into()));
        let _ = app.update(Message::Start);
        assert_eq!(app.engine.state().phase, Phase::Focus);
        let _ = app.update(Message::Tick);
        let _ = app.update(Message::Skip);
        assert_eq!(app.engine.state().phase, Phase::Break);
        let _ = app.update(Message::Reset);
        assert!(!app.engine.state().running);
        let _ = app.update(Message::Stop);
        assert_eq!(app.engine.state().phase, Phase::Idle);

        assert_eq!(app.history.len(), 1);
        assert_eq!(app.history[0].label.as_deref(), Some("write tests"));
        assert!(app.history[0].completed_at.is_some());
        assert_eq!(app.stats.today.pomodoros, 1);

        let id = app.history[0].id.clone();
        let _ = app.update(Message::DeletePomodoro(id));
        assert!(app.history.is_empty());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_are_saved_and_survive_a_restart() {
        let (mut app, dir) = app("settings");
        for change in [
            Change::FocusMinutes(40),
            Change::AutoStartBreaks(true),
            Change::Ambient(AmbientSound::Rain),
            Change::Visual(Visual::Bars),
            Change::Appearance(Appearance::Light),
            Change::OnBreak(BreakMusic::Lower),
        ] {
            let _ = app.update(Message::Change(change));
        }
        let _ = app.update(Message::FocusLink(
            "https://open.spotify.com/playlist/37i9dQZF1DX8Uebhn9wzrS".into(),
        ));
        let _ = app.update(Message::BreakLink("not a link".into()));
        assert_eq!(app.engine.state().remaining_seconds, 40 * 60);
        assert_eq!(app.settings().timer.preset, Preset::Custom);
        drop(app);

        let options = Options {
            data_dir: Some(dir.clone()),
            ..Options::default()
        };
        let app = App::boot(&options).0;
        let settings = app.settings();
        assert_eq!(settings.timer.focus_seconds, 40 * 60);
        assert!(settings.auto_start_breaks);
        assert_eq!(settings.ambient, AmbientSound::Rain);
        assert_eq!(settings.appearance, Appearance::Light);
        assert_eq!(
            settings
                .music
                .focus_playlist
                .as_ref()
                .map(|p| p.uri.as_str()),
            Some("spotify:playlist:37i9dQZF1DX8Uebhn9wzrS")
        );
        assert_eq!(settings.music.break_playlist, None);
        assert_eq!(app.focus_link, "spotify:playlist:37i9dQZF1DX8Uebhn9wzrS");
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_running_timer_survives_a_restart() {
        let (mut app, dir) = app("resume");
        let _ = app.update(Message::Start);
        drop(app);
        let options = Options {
            data_dir: Some(dir.clone()),
            ..Options::default()
        };
        let mut app = App::boot(&options).0;
        assert_eq!(app.engine.state().phase, Phase::Focus);
        assert!(app.engine.state().running);
        let _ = app.update(Message::Stop);
        assert_eq!(app.history.len(), 1);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn history_exports_and_imports() {
        let (mut app, dir) = app("export");
        let _ = app.update(Message::Start);
        let _ = app.update(Message::Stop);
        let (json, csv, backup) = (
            dir.join("out.json"),
            dir.join("out.csv"),
            dir.join("backup.db"),
        );
        let _ = app.update(Message::ExportTo(FileKind::Json, Some(json.clone())));
        let _ = app.update(Message::ExportTo(FileKind::Csv, Some(csv.clone())));
        let _ = app.update(Message::ExportTo(FileKind::Database, Some(backup.clone())));
        assert!(std::fs::read_to_string(&csv).unwrap().lines().count() == 2);

        let id = app.history[0].id.clone();
        let _ = app.update(Message::DeletePomodoro(id));
        assert!(app.history.is_empty());
        let _ = app.update(Message::ImportFrom(FileKind::Json, Some(json)));
        assert_eq!(app.history.len(), 1);
        let _ = app.update(Message::ImportFrom(FileKind::Database, Some(backup)));
        assert_eq!(app.history.len(), 1);
        assert!(app.notice.as_ref().unwrap().0.starts_with("Imported 0"));

        // Every screen builds without panicking.
        for screen in [Screen::Timer, Screen::Settings, Screen::Stats] {
            let _ = app.update(Message::Go(screen));
            let _ = app.view();
        }
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }
}
