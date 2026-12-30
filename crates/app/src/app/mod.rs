//! The application: its state, what each message does, and what it listens to.

mod settings;
mod stats;
mod ui;
mod view;

use std::cell::Cell;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{Datelike, Local};
use iced::widget::{canvas, image};
use iced::{Element, Size, Subscription, Task, Theme, event, keyboard, window};
use pomodoro_core::engine::{Effect, Engine};
use pomodoro_core::export::ExportFile;
use pomodoro_core::music::MusicCommand;
use pomodoro_core::settings::{
    AmbientSound, Appearance, BreakMusic, ChimeSound, Playlist, Settings, Shortcut, Visual,
};
use pomodoro_core::stats::{Stats, YearStats, compute_stats, year_stats};
use pomodoro_core::timer::{Phase, Preset, TimerConfig};
use pomodoro_store::{SETTINGS_KEY, Store, TIMER_KEY};

use crate::levels::Levels;
use crate::player::{self, Player};
use crate::sound::Sound;
use crate::theme::Look;
use crate::tokens::{motion, size};
use crate::tray::{Tray, TrayAction};
use crate::updates::Updates;

/// The size the window opens at.
pub const WINDOW_SIZE: Size = Size::new(size::WINDOW.0, size::WINDOW.1);
const MIN_SIZE: Size = Size::new(size::WINDOW_MIN.0, size::WINDOW_MIN.1);
const MINI_SIZE: Size = Size::new(size::WINDOW_MINI.0, size::WINDOW_MINI.1);
/// How long a newly chosen screen takes to settle into place.
const ARRIVE: Duration = Duration::from_millis(motion::ARRIVE_MS);
/// How long the volume control trusts the hand over what Spotify reports.
const VOLUME_HOLD: Duration = Duration::from_millis(motion::VOLUME_HOLD_MS);

/// How the app was asked to start.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Where to keep the database. Defaults to the user's app-data folder.
    pub data_dir: Option<PathBuf>,
    pub screen: Screen,
    pub mini: bool,
    /// Open the custom timer builder straight away.
    pub builder: bool,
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
    Shortcut(Shortcut, String),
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
    Go(Screen),
    ToggleMini,
    DragWindow,
    Quit,
    /// Close, put in the version that is waiting, and open again.
    Update,
    Player(player::Command),
    OpenSpotify,
    Change(Change),
    FocusLink(String),
    BreakLink(String),
    TestChime,
    /// Wait for the next key press and give it to this shortcut, or stop waiting.
    Rebind(Option<Shortcut>),
    /// Input that needs no action, such as a half-typed number.
    Ignore,
    /// Open or close the custom timer builder on the timer screen.
    Builder(bool),
    /// Show this year on the stats screen.
    Year(i32),
    Export,
    ExportTo(Option<PathBuf>),
    Import,
    ImportFrom(Option<PathBuf>),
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
    updates: Updates,
    /// The new version the settings offer to put in.
    new_version: Option<String>,

    status: player::Status,
    artwork: Option<image::Handle>,
    /// The ambient sound last asked for, to avoid repeating the request.
    ambient: (AmbientSound, f32),

    screen: Screen,
    mini: bool,
    hidden: bool,
    minimised: bool,
    window: Option<window::Id>,
    normal_size: Size,
    started: Instant,
    now: Instant,

    builder: bool,
    focus_link: String,
    break_link: String,
    notice: Option<(String, Instant)>,

    stats: Stats,
    year: i32,
    year_stats: YearStats,
    /// The volume last set by hand, shown until Spotify catches up.
    volume_hold: Option<(f32, Instant)>,
    /// Where the tab highlight set off from, and when, while a screen arrives.
    arrival: Option<(f32, Instant)>,
    /// The shortcut waiting for its new key to be pressed.
    rebinding: Option<Shortcut>,
    /// The stats calendar as last drawn, and what it was drawn from.
    calendar: canvas::Cache,
    calendar_key: Cell<u64>,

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
            builder: options.builder,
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
            updates: Updates::watch(),
            new_version: None,
            status: player::Status::default(),
            artwork: None,
            ambient: (AmbientSound::Off, 0.0),
            screen: options.screen,
            mini: false,
            hidden: false,
            minimised: false,
            window: None,
            normal_size: WINDOW_SIZE,
            started: now,
            now,
            notice: None,
            stats: Stats::default(),
            year: Local::now().year(),
            year_stats: YearStats::default(),
            volume_hold: None,
            arrival: None,
            rebinding: None,
            calendar: canvas::Cache::new(),
            calendar_key: Cell::new(0),
            screenshot: options.screenshot.clone(),
            start_mini: options.mini,
        };
        if !on_disk {
            app.notify_user("Your history can't be saved right now, but the timer still works.");
        }
        // Opening the app never starts the clock: a session left running when
        // the app last closed is wrapped up where it stood. Pictures taken for
        // development keep it, so a running timer can be shown.
        if options.screenshot.is_none() {
            for effect in app.engine.stop() {
                match effect {
                    Effect::Record(op) => {
                        let _ = app.store.apply(&op, now_ms());
                    }
                    Effect::Persist => {
                        let _ = app.store.set(TIMER_KEY, &app.engine.snapshot());
                    }
                    Effect::Music(_) | Effect::Chime | Effect::Notify { .. } => {}
                }
            }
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

    /// The colours for the screen under the tabs, which fades in on arrival.
    fn screen_look(&self) -> Look {
        self.look().faded(self.arrived())
    }

    /// How far the newly chosen screen has settled, from 0 to 1, easing out.
    fn arrived(&self) -> f32 {
        self.arrival.map_or(1.0, |(_, since)| {
            let through =
                self.now.saturating_duration_since(since).as_secs_f32() / ARRIVE.as_secs_f32();
            1.0 - (1.0 - through.min(1.0)).powi(3)
        })
    }

    /// Where the tab highlight is, in tab widths from the left.
    fn tab_position(&self) -> f32 {
        let to = match self.screen {
            Screen::Timer => 0.0,
            Screen::Stats => 1.0,
            Screen::Settings => 2.0,
        };
        self.arrival
            .map_or(to, |(from, _)| from + (to - from) * self.arrived())
    }

    /// Shows `screen`, letting it and the tab highlight glide into place.
    fn go(&mut self, screen: Screen, builder: bool) {
        if screen == self.screen && builder == self.builder {
            return;
        }
        let from = self.tab_position();
        let now = Instant::now();
        self.now = now;
        self.arrival = Some((from, now));
        self.screen = screen;
        self.builder = builder;
        self.rebinding = None;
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
            self.year_stats = year_stats(&records, self.year, &Local);
        }
    }

    /// The kept drawing of the stats calendar, thrown away first if the year,
    /// the day, the colours or the history behind it have changed.
    fn calendar_cache(&self, year: i32, today: chrono::NaiveDate, look: Look) -> &canvas::Cache {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (year, today, look.dark).hash(&mut hasher);
        for colour in [look.text, look.accent] {
            for part in [colour.r, colour.g, colour.b, colour.a] {
                part.to_bits().hash(&mut hasher);
            }
        }
        for day in &self.stats.daily_activity {
            (day.date, day.focus_seconds).hash(&mut hasher);
        }
        let key = hasher.finish();
        if self.calendar_key.replace(key) != key {
            self.calendar.clear();
        }
        &self.calendar
    }

    /// Spotify's volume, preferring a value just set by hand so the control
    /// follows the pointer instead of waiting for Spotify to report back.
    fn volume(&self) -> Option<f32> {
        let reported = self.status.volume?;
        Some(match self.volume_hold {
            Some((held, since)) if since.elapsed() < VOLUME_HOLD => held,
            _ => reported,
        })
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
                        self.notify_user("That session couldn't be saved to your history.");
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
        // Editing a duration switches to Custom and remembers the result, so
        // choosing Custom later brings it back.
        let custom = |settings: &mut Settings, edit: &dyn Fn(&mut TimerConfig)| {
            settings.timer.preset = Preset::Custom;
            edit(&mut settings.timer);
            settings.timer = settings.timer.clamped();
            settings.custom_timer = settings.timer;
        };
        match change {
            Change::Preset(Preset::Custom) => {
                settings.timer = TimerConfig {
                    preset: Preset::Custom,
                    ..settings.custom_timer
                };
            }
            Change::Preset(preset) => settings.timer = TimerConfig::preset(preset),
            Change::FocusMinutes(m) => custom(&mut settings, &|t| t.focus_seconds = m * 60),
            Change::BreakMinutes(m) => custom(&mut settings, &|t| t.break_seconds = m * 60),
            Change::LongBreakMinutes(m) => {
                custom(&mut settings, &|t| t.long_break_seconds = m * 60)
            }
            Change::LongBreakEvery(n) => custom(&mut settings, &|t| t.long_break_every = n),
            Change::AutoStartBreaks(on) => settings.auto_start_breaks = on,
            Change::AutoStartFocus(on) => settings.auto_start_focus = on,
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
            Change::Shortcut(shortcut, key) => settings.shortcuts.bind(shortcut, &key),
        }
        self.save_settings(settings);
    }

    fn save_settings(&mut self, settings: Settings) {
        self.engine.set_settings(settings);
        let settings = self.engine.settings();
        self.levels
            .set_enabled(settings.visual != Visual::Off && settings.visual_reacts_to_audio);
        if self.store.set(SETTINGS_KEY, settings).is_err() {
            self.notify_user("Those settings couldn't be saved.");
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
                window::minimize(id, false),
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

    /// Closes the app. A new version that is waiting goes in afterwards, and
    /// the app then opens again if `reopen` is set.
    fn quit(&mut self, reopen: bool) -> Task<Message> {
        let _ = self.store.set(TIMER_KEY, &self.engine.snapshot());
        // Do not leave Spotify quiet after the app has gone.
        self.player
            .send(player::Command::Music(MusicCommand::Restore));
        std::thread::sleep(Duration::from_millis(50));
        self.updates.install_after_exit(reopen);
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
                TrayAction::Quit => self.quit(false),
            });
        }
        if crate::instance::called() {
            tasks.push(self.show());
        }

        // A new version waits its turn: nothing is said during a session.
        if self.engine.state().phase == Phase::Idle
            && let Some(version) = self.updates.ready()
            && self.new_version.as_ref() != Some(&version)
        {
            self.notify_user(format!("Version {version} is ready for next time."));
            self.new_version = Some(version);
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
                // A minimised window reports no size. Nothing is drawn then.
                self.minimised = size.width < 1.0 || size.height < 1.0;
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
                _ => self.quit(false),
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
            Message::Go(screen) => {
                if screen == Screen::Stats {
                    self.refresh_stats();
                }
                self.go(screen, false);
                Task::none()
            }
            Message::ToggleMini => self.set_mini(!self.mini),
            Message::DragWindow => self.window.map_or_else(Task::none, window::drag),
            Message::Quit => self.quit(false),
            Message::Update => self.quit(true),
            Message::Player(command) => {
                if let player::Command::SetVolume(volume) = command {
                    self.volume_hold = Some((volume, Instant::now()));
                }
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
            Message::Builder(open) => {
                if open {
                    self.apply(Change::Preset(Preset::Custom));
                }
                self.go(self.screen, open);
                Task::none()
            }
            Message::Ignore => Task::none(),
            Message::Rebind(shortcut) => {
                self.rebinding = shortcut;
                Task::none()
            }
            Message::Year(year) => {
                self.year = year;
                self.refresh_stats();
                Task::none()
            }
            Message::Export => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_file_name("spotify-pomodoro.json")
                        .add_filter("Spotify Pomodoro history", &["json"])
                        .save_file()
                        .await
                        .map(|file| file.path().to_path_buf())
                },
                Message::ExportTo,
            ),
            Message::ExportTo(Some(path)) => {
                let result = self
                    .store
                    .records()
                    .map_err(|e| e.to_string())
                    .and_then(|records| {
                        std::fs::write(&path, ExportFile::new(records, now_ms()).to_json())
                            .map_err(|e| e.to_string())
                    });
                self.notify_user(match result {
                    Ok(()) => format!("Saved to {}", path.display()),
                    Err(reason) => format!("That didn't save: {reason}"),
                });
                Task::none()
            }
            Message::Import => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .add_filter("Spotify Pomodoro history", &["json"])
                        .pick_file()
                        .await
                        .map(|file| file.path().to_path_buf())
                },
                Message::ImportFrom,
            ),
            Message::ImportFrom(Some(path)) => {
                let result = std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|text| ExportFile::from_json(&text).map_err(|e| e.to_string()))
                    .and_then(|file| {
                        self.store
                            .import(&file.into_records())
                            .map_err(|e| e.to_string())
                    });
                self.notify_user(match result {
                    Ok(result) if result.pomodoros == 0 => {
                        "Everything in that file was already here.".to_string()
                    }
                    Ok(result) => format!("Brought in {} sessions.", result.pomodoros),
                    Err(reason) => format!("That file didn't import: {reason}"),
                });
                self.refresh_stats();
                Task::none()
            }
            Message::ExportTo(None) | Message::ImportFrom(None) => Task::none(),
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
        let name = match key.as_ref() {
            keyboard::Key::Named(Named::Escape) => {
                return if self.rebinding.take().is_some() {
                    Task::none()
                } else if self.mini {
                    self.set_mini(false)
                } else {
                    self.go(Screen::Timer, false);
                    Task::none()
                };
            }
            keyboard::Key::Named(Named::Space) => "Space".to_string(),
            keyboard::Key::Named(Named::Enter) => "Enter".to_string(),
            keyboard::Key::Character(typed) if typed.chars().count() == 1 => typed.to_uppercase(),
            _ => return Task::none(),
        };
        // A shortcut waiting for its new key takes this one.
        if let Some(shortcut) = self.rebinding.take() {
            self.apply(Change::Shortcut(shortcut, name));
            return Task::none();
        }
        match self.settings().shortcuts.action(&name) {
            Some(Shortcut::StartOrMoveOn) => self.start_or_skip(),
            Some(Shortcut::WrapUp) => self.update(Message::Stop),
            Some(Shortcut::MiniMode) => self.update(Message::ToggleMini),
            Some(Shortcut::PlayPause) => self.update(Message::Player(player::Command::TogglePlay)),
            Some(Shortcut::NextTrack) => self.update(Message::Player(player::Command::Next)),
            None => Task::none(),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        // The background animates itself. The interface is only rebuilt
        // every frame while something in it is moving: a screen settling into
        // place, the gentle pulse of a clock in overtime, or the track name
        // drifting past in mini mode.
        let settling = self
            .arrival
            .is_some_and(|(_, since)| since.elapsed() < ARRIVE);
        let animated = !self.hidden
            && !self.minimised
            && if self.mini {
                self.mini_line().1
            } else {
                settling || (self.screen == Screen::Timer && self.engine.state().is_overtime())
            };
        Subscription::batch([
            iced::time::every(Duration::from_millis(200)).map(|_| Message::Tick),
            if animated {
                // Sixty a second is as smooth as these can look. Following
                // the display instead would do four times the work on a fast one.
                iced::time::every(Duration::from_micros(1_000_000 / motion::FRAMES_PER_SECOND))
                    .map(Message::Frame)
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

        let _ = app.update(Message::Start);
        assert_eq!(app.engine.state().phase, Phase::Focus);
        let _ = app.update(Message::Tick);
        let _ = app.update(Message::Skip);
        assert_eq!(app.engine.state().phase, Phase::Break);
        let _ = app.update(Message::Stop);
        assert_eq!(app.engine.state().phase, Phase::Idle);

        assert_eq!(app.stats.today.pomodoros, 1);
        assert_eq!(app.stats.daily_activity.len(), 1);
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
        // Custom durations come back after trying a named preset.
        let _ = app.update(Message::Change(Change::Preset(Preset::Long)));
        assert_eq!(app.settings().timer.focus_seconds, 50 * 60);
        let _ = app.update(Message::Change(Change::Preset(Preset::Custom)));
        assert_eq!(app.settings().timer.focus_seconds, 40 * 60);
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
    fn opening_the_app_never_starts_the_clock() {
        let (mut app, dir) = app("resume");
        let _ = app.update(Message::Start);
        drop(app);
        let options = Options {
            data_dir: Some(dir.clone()),
            ..Options::default()
        };
        // The session left running was wrapped up and kept.
        let app = App::boot(&options).0;
        assert_eq!(app.engine.state().phase, Phase::Idle);
        assert!(!app.engine.state().running);
        assert_eq!(app.stats.completed_pomodoros, 1);
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_new_version_waits_until_the_session_is_over() {
        let (mut app, dir) = app("update");
        let _ = app.update(Message::Start);
        app.updates.pretend("9.9.9");
        let _ = app.update(Message::Tick);
        assert!(app.notice.is_none());
        assert_eq!(app.new_version, None);

        let _ = app.update(Message::Stop);
        let _ = app.update(Message::Tick);
        assert!(app.notice.as_ref().unwrap().0.contains("9.9.9"));
        assert_eq!(app.new_version.as_deref(), Some("9.9.9"));

        // It is mentioned once, and the settings go on offering it.
        app.notice = None;
        let _ = app.update(Message::Tick);
        assert!(app.notice.is_none());
        let _ = app.update(Message::Go(Screen::Settings));
        let _ = app.view();
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn history_exports_and_imports() {
        let (mut app, dir) = app("export");
        let _ = app.update(Message::Start);
        let _ = app.update(Message::Stop);
        let file = dir.join("out.json");
        let _ = app.update(Message::ExportTo(Some(file.clone())));

        let _ = app.update(Message::ImportFrom(Some(file.clone())));
        assert_eq!(app.stats.completed_pomodoros, 1);
        assert!(app.notice.as_ref().unwrap().0.starts_with("Everything"));
        drop(app);

        // A fresh install takes the file in.
        let (mut fresh, other) = super::tests::app("import");
        let _ = fresh.update(Message::ImportFrom(Some(file)));
        assert_eq!(fresh.stats.completed_pomodoros, 1);

        // Every screen builds without panicking, with the builder open too.
        let _ = fresh.update(Message::Builder(true));
        for screen in [Screen::Timer, Screen::Settings, Screen::Stats] {
            let _ = fresh.update(Message::Go(screen));
            let _ = fresh.view();
        }
        // A shortcut takes the next key pressed, and the old key stops working.
        let _ = fresh.update(Message::Rebind(Some(Shortcut::StartOrMoveOn)));
        let _ = fresh.view();
        let _ = fresh.update(Message::Key(keyboard::Key::Character("g".into())));
        assert_eq!(fresh.settings().shortcuts.start_or_move_on, "G");
        let _ = fresh.update(Message::Key(keyboard::Key::Named(
            keyboard::key::Named::Space,
        )));
        assert_eq!(fresh.engine.state().phase, Phase::Idle);
        let _ = fresh.update(Message::Key(keyboard::Key::Character("g".into())));
        assert_eq!(fresh.engine.state().phase, Phase::Focus);
        let _ = fresh.update(Message::Stop);
        let _ = fresh.update(Message::Year(2020));
        let _ = fresh.view();
        drop(fresh);
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(other);
    }
}
