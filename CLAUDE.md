# Spotify Pomodoro

A native desktop pomodoro timer in Rust (iced) that controls the local Spotify app. Windows first. See `README.md` for what it does and `CONTRIBUTING.md` for layout, checks and conventions.

## Workflow

- Work goes to `staging`: commit straight to it. A pull request into `staging` is also fine.
- `main` is only for publishing. The only way in is a pull request from `staging`, merged with a merge commit (never squash or rebase). Merging it runs `publish.yml`, which builds and publishes the release, and every installed copy updates itself to it. Don't open that pull request, bump the version or merge it unprompted.
- Nothing runs automatically on `staging`; run the checks below yourself.
- Use conventional commit subjects (`feat:`, `fix:`, `docs:`, `chore:`).
- User-visible changes get a line in `CHANGELOG.md` under `[Unreleased]`.

## Build and check

The repo usually lives in WSL, and the app targets Windows, so cross-compile with cargo-xwin:

```bash
cargo test                                                                            # core + store, runs on Linux
cargo fmt --all
cargo xwin clippy -p spotify-pomodoro --target x86_64-pc-windows-msvc --all-targets -- -D warnings
cargo xwin build  -p spotify-pomodoro --target x86_64-pc-windows-msvc
cargo xwin test   -p spotify-pomodoro --target x86_64-pc-windows-msvc --no-run        # then run the printed .exe
```

`cargo build -p spotify-pomodoro` for Linux fails here (no ALSA headers); that is expected. The `.exe` under `target/x86_64-pc-windows-msvc/` runs directly from WSL.

## Checking interface changes

Look at what you changed. The app saves a picture of its window and exits:

```bash
D=/mnt/c/Users/<user>/AppData/Local/Temp/pomo-dev; mkdir -p $D; W=$(wslpath -w $D)
target/x86_64-pc-windows-msvc/debug/spotify-pomodoro.exe --data-dir "$W" --screen stats --screenshot "$W\\out.png"
```

- `--screen timer|builder|settings|stats`, or `--mini`.
- `--at X,Y` opens the window at that spot, so it can go on a display the owner is not working on.
- Always pass a scratch `--data-dir` on the Windows drive. Never point it at the real data in `%APPDATA%\dlb\Spotify Pomodoro`.
- To show a particular state, write to the scratch database's `kv` table (`settings`, `timer`) before launching.

`--diagnose` checks Spotify control, sound, notifications and audio capture on the real machine.

## Take care with the owner's Spotify

The Windows backend controls whatever Spotify is really doing on this PC. Reading status is harmless. Play, pause, skip, volume and opening a playlist link change what the owner hears, so don't run those as tests without asking. App tests boot with "Control Spotify" off for this reason; keep new tests that way.

## Architecture rules

- `crates/core` has the rules and makes no operating-system calls. Actions return `Vec<Effect>`; the app carries them out. Put new behaviour there, with tests.
- `crates/store` is the only place that touches SQLite. Nobody else uses the app yet, so backwards compatibility is not required.
- `crates/app` is iced. Platform-specific code sits behind `player::Backend`; only `player/windows.rs`, `notify.rs`, `instance.rs` and the tray are Windows-specific.
- Every settings field needs a serde default so older saved settings still load.
- iced is pinned at 0.14 and its API changes between releases. Check the crate source in `~/.cargo/registry` before assuming an API exists.

## Design system

- `crates/app/src/tokens.rs` holds every colour, font, size, radius and timing, like CSS variables in `:root`. It is the only place such a value is written. To change how the app looks, change it there.
- `theme.rs` turns tokens into widget styles; `app/ui.rs` turns styles into controls (button, field, switch, row, card).
- Screens only arrange `ui` controls. No hex colours, pixel sizes, font choices or bare `button(...)` in a screen; add a token or a `ui` control instead.
- The feel is anime-cute but restrained: soft, rounded, no mascots. Motion only answers an action.

## Tone

The app is a cute, calm, friendly helper, not an accountability tool. No goal counters ("0 of 8 today"), no streak warnings, no judgemental or harsh wording; "Wrap up", not "End". Don't use sliders for entering numbers such as minutes. Don't add features nobody asked for.

## Decisions already made

- iced, not GPUI or Tauri: pure Rust, and it lets us run our own shaders for the visuals.
- Control the local Spotify app; a Spotify login must stay optional. No librespot dependency.
- No web UI and no server.
- Velopack makes the installer and does the updates, from GitHub releases. The crate and `vpk` stay pinned to the same exact version. Never open an installed test copy without a scratch `--data-dir`; see "Checking the installer and updates" in `CONTRIBUTING.md`.
- A Windows Widgets-board widget is out of scope; mini mode covers it.
