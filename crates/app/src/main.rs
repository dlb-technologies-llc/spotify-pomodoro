//! Spotify Pomodoro: a pomodoro timer for the desktop that Spotify follows.

// A release build is a windowed program and must not open a console.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod icon;
mod instance;
mod levels;
mod notify;
mod player;
mod ring;
mod sound;
mod theme;
mod tokens;
mod tray;
mod updates;
mod visual;

use std::path::PathBuf;

use app::{App, Options, Screen, WINDOW_SIZE};
use iced::{Size, window};

const USAGE: &str = "Spotify Pomodoro

Usage: spotify-pomodoro [options]

  --mini               Start in mini mode
  --data-dir <dir>     Keep the database in this folder
  --player <action>    Run one Spotify action and exit:
                       status, play, pause, next, previous,
                       volume <0-1>, open <link>, art <file>
  --diagnose           Check Spotify control, sound, notifications,
                       audio capture and updates
  --version            Print the version
  --help               Print this help";

/// Lets command-line output reach the terminal the app was started from.
fn attach_console() {
    #[cfg(windows)]
    // SAFETY: attaching to the parent's console has no preconditions; if
    // there is none the call fails and nothing changes.
    unsafe {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Draw with DirectX 12 alone. Left to itself the renderer also starts
/// Vulkan, which costs about 100 MB of memory and is never used: every
/// Windows this app runs on has DirectX 12. Setting `WGPU_BACKEND` yourself
/// still wins.
#[cfg(windows)]
fn choose_graphics_backend() {
    if std::env::var_os("WGPU_BACKEND").is_none() {
        // SAFETY: called first thing in `main`, before any other thread exists.
        unsafe { std::env::set_var("WGPU_BACKEND", "dx12") };
    }
}

#[cfg(not(windows))]
fn choose_graphics_backend() {}

fn main() -> iced::Result {
    let just_updated = updates::startup();
    choose_graphics_backend();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut options = Options::default();
    let mut position = window::Position::default();
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        match (args[index].as_str(), value) {
            ("--player", _) => {
                attach_console();
                std::process::exit(player::cli(&args[index + 1..]));
            }
            ("--diagnose", _) => {
                attach_console();
                println!("Spotify: {:#?}", player::backend().status());
                match sound::check() {
                    Ok(rate) => println!("Sound output: ok ({rate} Hz)"),
                    Err(reason) => println!("Sound output: failed ({reason})"),
                }
                match notify::try_notify("Spotify Pomodoro", "Notifications work.") {
                    Ok(()) => println!("Notifications: ok (one was just shown)"),
                    Err(reason) => println!("Notifications: failed ({reason})"),
                }
                let levels = levels::Levels::spawn();
                levels.set_enabled(true);
                std::thread::sleep(std::time::Duration::from_millis(1200));
                println!(
                    "Audio capture for visuals: {} (current level {:.2})",
                    if levels.is_listening() {
                        "ok"
                    } else {
                        "failed"
                    },
                    levels.get().level
                );
                match updates::check() {
                    Ok(found) => println!("Updates: ok ({found})"),
                    Err(reason) => println!("Updates: failed ({reason})"),
                }
                return Ok(());
            }
            ("--version", _) => {
                attach_console();
                println!("{}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            ("--mini", _) => options.mini = true,
            ("--data-dir", Some(dir)) => {
                options.data_dir = Some(PathBuf::from(dir));
                index += 1;
            }
            ("--screenshot", Some(file)) => {
                options.screenshot = Some(PathBuf::from(file));
                index += 1;
            }
            // For checking the interface: open the window at this spot, in
            // pixels from the main display's corner, so it can be put on
            // another display. Displays above or to the left are negative.
            ("--at", Some(spot)) => {
                if let Some((x, y)) = spot.split_once(',')
                    && let (Ok(x), Ok(y)) = (x.trim().parse(), y.trim().parse())
                {
                    position = window::Position::Specific(iced::Point::new(x, y));
                }
                index += 1;
            }
            ("--screen", Some(name)) => {
                options.builder = name == "builder";
                options.screen = match name.as_str() {
                    "settings" => Screen::Settings,
                    "stats" => Screen::Stats,
                    _ => Screen::Timer,
                };
                index += 1;
            }
            _ => {
                attach_console();
                println!("{USAGE}");
                return Ok(());
            }
        }
        index += 1;
    }

    // Taking a picture of the window is not the app being opened.
    if options.screenshot.is_none() {
        if !instance::claim(options.data_dir.as_deref()) {
            return Ok(());
        }
        // Straight after an update there is nothing left to put in, unless it
        // failed, and then trying again would go round in circles.
        if !just_updated {
            updates::finish(&args);
        }
    }

    let icon_size = 64;
    iced::application(move || App::boot(&options), App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .font(include_bytes!("../assets/fonts/Fredoka-Light.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/Fredoka-Regular.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/Fredoka-Medium.ttf").as_slice())
        .default_font(theme::REGULAR)
        .antialiasing(true)
        .window(window::Settings {
            size: WINDOW_SIZE,
            min_size: Some(Size::new(
                tokens::size::WINDOW_MIN.0,
                tokens::size::WINDOW_MIN.1,
            )),
            icon: window::icon::from_rgba(icon::rgba(icon_size), icon_size, icon_size).ok(),
            position,
            // The app decides: closing hides it in the tray or shuts it down.
            exit_on_close_request: false,
            ..window::Settings::default()
        })
        .run()
}
