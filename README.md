# Spotify Pomodoro

A pomodoro timer for your desktop that Spotify follows. It runs locally, needs no account, and controls the Spotify app already on your PC.

<p>
  <img src="assets/screenshots/timer.png" alt="The timer during a focus phase, dark theme" width="270">
  <img src="assets/screenshots/break-light.png" alt="The timer during a break, light theme" width="270">
  <img src="assets/screenshots/stats.png" alt="The stats screen with totals, a calendar and history" width="270">
</p>

Version 3 is a complete rewrite in Rust. Versions 1 and 2 were a self-hosted web app; that code is in the git history up to `v2.1.0`.

## What it does

- **Timer.** Short (15/3), Classic (25/5), Long (50/10) or your own durations, with a long break every few focus phases. A phase that reaches zero keeps counting up as overtime until you move on, unless you turn on auto-start.
- **Spotify follows the timer.** Starting a pomodoro presses play. On a break the music can keep playing, fade down, pause, or switch playlist; back in focus it undoes that. The panel at the bottom shows the track and cover, with previous, play/pause, next and volume.
- **Sound of its own.** Three chimes, and built-in ambient sound (rain, brown noise, pink noise, vinyl crackle) that can play only while you focus.
- **Visuals.** An animated background, with optional rings or bars around the clock that move with whatever your PC is playing.
- **Mini mode.** A small always-on-top strip with the clock and the main button. Drag it anywhere.
- **Tray.** Closing the window keeps the timer running in the tray. Windows shows a notification when a phase ends.
- **Stats.** Totals by day, week, month and year, streaks, a calendar of the last 20 weeks, and a history you can label and delete from.
- **Your data stays yours.** Everything is in one file on your PC. Export it as JSON or CSV, back it up, or import an export or database from the web version.

## Install

Windows 10 or 11, 64-bit.

Download `spotify-pomodoro-<version>-windows-x64.exe` from the [latest release](https://github.com/dlb-technologies-llc/spotify-pomodoro/releases/latest) and run it. There is no installer; put the file wherever you like. Windows may warn that the app is from an unknown publisher because the file is not signed.

To build it yourself, see [CONTRIBUTING.md](CONTRIBUTING.md).

## Spotify

The app talks to the Spotify desktop app through Windows, the same way your keyboard's media keys do. There is no Spotify login and no developer app to set up, and play, pause and skip work on Free and Premium accounts alike.

- **Spotify must be open.** If it isn't, the panel offers a button to open it.
- **Volume** changes Spotify's own slider in the Windows volume mixer, so nothing else gets quieter.
- **Playlists.** In Settings, paste a link copied from Spotify (Share → Copy link) for focus and, if you choose "Switch playlist", for breaks. The app asks Spotify to open that link. Spotify shows the playlist but may not start playing it on its own, so you may need to press play there. Reliable switching needs Spotify's Web API and a login, which this version does not have.
- Turn off "Control Spotify" in Settings to use the app as a plain timer.

## Keyboard

| Key   | Action                                   |
| ----- | ---------------------------------------- |
| Space | Start, or move on to the next phase      |
| S     | End the pomodoro                         |
| R     | Restart the current phase                |
| M     | Mini mode on or off                      |
| P     | Play or pause Spotify                    |
| N     | Next track                               |
| Esc   | Back to the timer, or leave mini mode    |

Shortcuts work when the window has focus and you are not typing in a field.

## Your data

History, settings and the running timer are kept in `%APPDATA%\dlb\Spotify Pomodoro\data\pomodoro.db`. Settings shows the exact path.

To bring history over from the web version, use **Settings → Data**:

- **Import export file** reads a JSON export made by the web version (Stats → Data → Export).
- **Import web version database** reads its `data.db` file directly.

Importing never overwrites: pomodoros already present are skipped.

## Command line

```text
spotify-pomodoro [options]

  --mini               Start in mini mode
  --data-dir <dir>     Keep the database in this folder
  --diagnose           Check Spotify control, sound, notifications
                       and audio capture
  --player <action>    Run one Spotify action and exit:
                       status, play, pause, next, previous,
                       volume <0-1>, open <link>, art <file>
  --version            Print the version
```

`--diagnose` is the first thing to run if music control or the visuals don't work.

## How it's built

Rust, with [iced](https://iced.rs) for the interface. Three crates:

| Crate                  | What it holds                                                                        |
| ---------------------- | ------------------------------------------------------------------------------------ |
| `crates/core`          | The rules: timer, what the music does on each phase change, statistics, export. No operating-system calls, so it is tested on its own. |
| `crates/store`         | SQLite storage for history, settings and the saved timer.                            |
| `crates/app`           | The window, sounds, visuals, tray, and Spotify control. Only `player/windows.rs` is specific to Windows. |

The animated background is a WGSL shader (`crates/app/src/visual.wgsl`).

## Not there yet

- macOS and Linux. The core and storage are portable; Spotify control and the tray need an adapter for each.
- Picking playlists from a list, and guaranteed playlist switching (needs the optional Spotify login).
- A Windows Widgets-board widget. Mini mode covers that need for now.

## License

MIT. The clock digits use [DM Mono](https://github.com/googlefonts/dm-mono), under the SIL Open Font License (`crates/app/assets/fonts/OFL.txt`).
