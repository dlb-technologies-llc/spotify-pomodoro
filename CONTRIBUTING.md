# Contributing

## Setup

You need [rustup](https://rustup.rs). The compiler version is pinned in `rust-toolchain.toml` and installs itself on first use.

### On Windows

```bash
cargo run -p spotify-pomodoro
```

### From WSL or Linux, building for Windows

The app is built for Windows first, and its sound library does not build on Linux without ALSA headers. Cross-compile instead with [cargo-xwin](https://github.com/rust-cross/cargo-xwin), which needs `clang` and downloads the Microsoft C runtime and Windows SDK on first use (by using it you accept their licence):

```bash
cargo install cargo-xwin --locked
cargo xwin build -p spotify-pomodoro --target x86_64-pc-windows-msvc
```

Under WSL the result runs directly:

```bash
target/x86_64-pc-windows-msvc/debug/spotify-pomodoro.exe
```

## Branches and releases

- **Day-to-day work is committed straight to `staging`.** No feature branches and no pull requests.
- **The only pull request is the release PR**, from `staging` into `main`, opened once the work on `staging` has been approved.
- To cut a release, bump `version` under `[workspace.package]` in `Cargo.toml` and date the entry in `CHANGELOG.md`, on `staging`, before opening the release PR. When it lands on `main`, the publish workflow tags `v<version>`, creates the GitHub release from the changelog and attaches the Windows `.exe`.

There is no CI. The only workflow is `publish.yml`, which runs when `main` changes: it builds the release `.exe` and publishes it. Run the checks below yourself before a release.

## Checks

| Command                                              | What it runs                                    |
| ---------------------------------------------------- | ----------------------------------------------- |
| `cargo fmt --all --check`                            | Formatting                                      |
| `cargo test`                                         | Core and storage tests (run anywhere)           |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lints, on Windows                            |
| `cargo test --workspace`                             | All tests including the app's, on Windows       |

From WSL, the Windows-only checks are:

```bash
cargo xwin clippy -p spotify-pomodoro --target x86_64-pc-windows-msvc --all-targets -- -D warnings
cargo xwin test -p spotify-pomodoro --target x86_64-pc-windows-msvc --no-run   # then run the printed .exe
```

Nothing runs these for you. Renovate opens grouped dependency updates against `staging` on Mondays; iced upgrades wait for approval because its API changes between releases.

### Checking the interface

The app can save a picture of its own window and exit, which is how interface changes are checked without clicking through them:

```bash
spotify-pomodoro.exe --data-dir <scratch folder> --screen settings --screenshot out.png
```

`--screen` takes `timer`, `builder`, `settings` or `stats`; add `--mini` for mini mode. Always pass a scratch `--data-dir` so your real history is not touched. The README screenshots in `assets/screenshots/` are made this way, with "Control Spotify" off so no cover art ends up in the repository.

`spotify-pomodoro.exe --diagnose` checks Spotify control, sound output and audio capture on the machine it runs on.

## Code conventions

- **Rules go in `crates/core`, and it stays free of operating-system calls.** Time comes in as epoch milliseconds; anything that must happen outside (a chime, a database write, a Spotify command) is returned as an `Effect` for the app to carry out. New behaviour there comes with tests.
- **Anything platform-specific goes behind a trait.** Spotify control is `player::Backend`; a new platform is a new implementation of it.
- **`unsafe` only for operating-system calls,** each block with a `// SAFETY:` comment saying why it is sound.
- **Every settings field has a default** (`#[serde(default)]`), so adding one never breaks loading.
- **Schema changes are appended to `MIGRATIONS`** in `crates/store/src/lib.rs`.
- **Tone.** The app is a calm, friendly helper, not an accountability tool. No goals to measure up to, no warnings about streaks, no harsh words. Check every label and number against that.
- Doc comments on public items say what the thing is for. No other comments unless they explain a non-obvious why.
- `cargo fmt` formats; clippy warnings should be fixed before committing.

## Layout

```text
crates/core/src
  timer.rs      the timer state machine
  engine.rs     timer + music rules + settings; returns effects
  music.rs      what Spotify should do on each phase change
  settings.rs   all settings and their defaults
  session.rs    the history records
  stats.rs      statistics and the history list
  export.rs     JSON export and import
  chime.rs      the notes of each chime
crates/store/src
  lib.rs        SQLite: history, key-value settings, import
crates/app/src
  main.rs       command line and window setup
  app/          state, messages, and the three screens
  player/       Spotify control (mod.rs: thread and trait; windows.rs: Windows)
  sound.rs      chimes and ambient sound
  levels.rs     audio capture and spectrum for the visuals
  visual.rs     shader plumbing; visual.wgsl is the shader
  ring.rs       canvas drawing: progress ring, calendar, transport icons
  theme.rs      colours and widget styles
  tray.rs       tray icon and menu
  notify.rs     Windows notifications
```
