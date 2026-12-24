//! Spotify Pomodoro: a pomodoro timer for the desktop that Spotify follows.

// A release build is a windowed program and must not open a console.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod icon;
mod levels;
mod notify;
mod player;
mod ring;
mod sound;
mod theme;
mod tray;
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

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut options = Options::default();
    let mut index = 0;
    while index < args.len() {
        let value = args.get(index + 1).cloned();
        match (args[index].as_str(), value) {
            ("--player", _) => {
                attach_console();
                std::process::exit(player::cli(&args[index + 1..]));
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
            ("--screen", Some(name)) => {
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

    let icon_size = 64;
    iced::application(move || App::boot(&options), App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .font(include_bytes!("../assets/fonts/DMMono-Light.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/DMMono-Regular.ttf").as_slice())
        .antialiasing(true)
        .exit_on_close_request(false)
        .window(window::Settings {
            size: WINDOW_SIZE,
            min_size: Some(Size::new(380.0, 620.0)),
            icon: window::icon::from_rgba(icon::rgba(icon_size), icon_size, icon_size).ok(),
            ..window::Settings::default()
        })
        .run()
}
