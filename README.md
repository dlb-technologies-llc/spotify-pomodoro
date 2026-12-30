# Spotify Pomodoro

A calm, friendly pomodoro timer for your desktop that Spotify follows. It runs locally, needs no account, and controls the Spotify app already on your PC. It keeps you company; it doesn't keep score.

<p>
  <img src="assets/screenshots/timer.png" alt="The timer during a focus phase, dark theme" width="270">
  <img src="assets/screenshots/break-light.png" alt="The timer during a break, light theme" width="270">
  <img src="assets/screenshots/stats.png" alt="The stats screen with today's totals and a calendar of the year" width="270">
</p>

Version 3 is a complete rewrite in Rust. Versions 1 and 2 were a self-hosted web app; that code is in the git history up to `v2.1.0`.

## What it does

- **Timer.** Short (15/3), Classic (25/5), Long (50/10), or Custom, which opens a small builder for your own rhythm. A long break comes every few rounds. A phase that reaches zero keeps counting up as overtime until you move on, unless you turn on auto-start.
- **Spotify follows the timer.** Starting a pomodoro presses play. On a break the music can keep playing, fade down, pause, or switch playlist; back in focus it undoes that. The panel at the bottom shows the track and cover, with previous, play/pause, next and volume.
- **Sound of its own.** Three chimes, and built-in ambient sound (rain, brown noise, pink noise, vinyl crackle) that can play only while you focus.
- **Visuals.** A slow, calm animated background: Aurora, Waves, Ripples, Stars, or Bars that rise with whatever your PC is playing. Or none.
- **Mini mode.** One always-on-top line with the clock, the track name drifting past, play or pause, and the main button. Drag it anywhere.
- **Tray.** Closing the window keeps the timer running in the tray. Windows shows a notification when a phase ends.
- **Stats.** Today in a sentence, each year as a calendar of small squares like a GitHub profile, and a short list of what the year held. No goals, no targets.
- **Your data stays yours.** Everything is in one file on your PC. Save a copy whenever you like and bring it back in later.

## Install

Windows 10 or 11, 64-bit.

Download [SpotifyPomodoro-win-Setup.exe](https://github.com/dlb-technologies-llc/spotify-pomodoro/releases/latest/download/SpotifyPomodoro-win-Setup.exe) and run it. It installs just for you, without asking for administrator rights, adds the app to the Start menu, and opens it. Windows may warn that it is from an unknown publisher because the file is not signed.

After that the app keeps itself up to date. It downloads a new version quietly and puts it in once you close the app, or the next time you open it; if you'd rather not wait, **Settings → The app** has a Restart button. It never interrupts a session.

To remove the app, use **Settings → Apps** in Windows. Your history stays where it is; see [Your data](#your-data).

To build it yourself, see [CONTRIBUTING.md](CONTRIBUTING.md). Work happens on the `staging` branch; `main` is the latest release.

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
| S     | Wrap up                                  |
| M     | Mini mode on or off                      |
| P     | Play or pause Spotify                    |
| N     | Next track                               |
| Esc   | Back to the timer, or leave mini mode    |

These are the defaults; change any of them under **Settings → Shortcuts** (Esc stays as it is). Shortcuts work when the window has focus and you are not typing in a field.

## Your data

History and settings are kept in `%APPDATA%\dlb\Spotify Pomodoro\data\pomodoro.db`. Settings shows the exact path.

**Settings → Your history** has two buttons. **Save a copy** writes everything to a JSON file. **Bring in a copy** reads one back; it only adds what is missing and never overwrites.

The app has no telemetry. An installed copy asks GitHub for the list of releases when it opens and every few hours after that, to see whether there is a new version. That is the only thing it goes online for itself.

## Command line

```text
spotify-pomodoro [options]

  --mini               Start in mini mode
  --data-dir <dir>     Keep the database in this folder
  --diagnose           Check Spotify control, sound, notifications,
                       audio capture and updates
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
- Importing history from the old web version.
- Picking playlists from a list, and guaranteed playlist switching (needs the optional Spotify login).
- A Windows Widgets-board widget. Mini mode covers that need for now.

## License

MIT. The typeface is [Fredoka](https://github.com/hafontia/Fredoka-One), under the SIL Open Font License (`crates/app/assets/fonts/OFL-Fredoka.txt`).
