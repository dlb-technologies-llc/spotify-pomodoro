# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [3.2.0] - 2026-12-30

### Added

- An installer: it puts the app in the Start menu, needs no administrator rights, and can be removed from Windows' own settings. It replaces the loose `.exe`; history and settings carry over
- The app keeps itself up to date. New versions download quietly and go in when the app is closed or next opened, never during a session. Settings has a button to restart into one straight away
- The program has its own icon

### Changed

- Opening the app while it is already open, or in the tray, shows that window instead of starting a second copy

### Fixed

- The volume control and the fades on breaks always change Spotify's volume. While the app was playing a sound of its own, they could change that instead
- Closing the window now keeps the app in the tray, as the setting says. It used to quit instead
- The app no longer needs the Visual C++ runtime to be on the PC already

## [3.1.0] - 2026-12-24

### Changed

- The app is lighter: the download is about a third smaller (14.7 MB, was 22.6 MB), it uses about 40% less memory, and roughly a third of the processor time it did while a background is moving.
- The background rests while the window is minimised or in the tray.

## [3.0.0] - 2026-12-24

A complete rewrite as a native desktop app in Rust, with a calmer, friendlier feel. The web app, its server and its Docker image are gone; the last web release is 2.1.0.

### Added

- Native Windows app built with iced: one `.exe`, no server, no account, no browser
- Spotify control through Windows itself: play, pause, skip, track, cover art and volume, with no Spotify login and no developer app
- Volume fades use Spotify's own slider in the Windows volume mixer
- "Play when I start" setting
- Custom timer builder on the timer screen, with numbers you can type; your custom rhythm is remembered when you try a preset
- Mini mode: one always-on-top line with the clock, the track name drifting past, play or pause, and the main action
- Tray icon with a menu; closing the window keeps the timer running
- Windows notification when time is up
- Built-in ambient sound: rain, brown noise, pink noise and vinyl crackle, optionally only while focusing
- Animated shader backgrounds that move slowly and never flicker: Aurora, Waves, Ripples, Stars, and Bars that rise with what the PC is playing
- Light and dark colours
- Stats show today in a sentence, each year as a calendar with a year picker, and a short list of what the year held, including extra time past the bell
- One bar of tabs for Timer, Stats and Settings on every screen; screens fade and rise into place and the highlight glides between tabs
- One rounded typeface (Fredoka) and one shared set of controls across the app
- `--diagnose` and `--player` command-line options for checking Spotify control, sound, notifications and audio capture

### Changed

- Gentler wording throughout: "Wrap up" instead of stop, "take your time" instead of overtime, and a quiet note of today's sessions instead of a goal counter
- History and settings are kept in one local SQLite file
- Opening the app never starts the clock; a session left running when it closed is wrapped up and kept
- Playlists are set by pasting a Spotify link instead of choosing from a list, and switching asks the Spotify app to open the link
- Export and import are one JSON file each way
- Keyboard shortcuts can be changed in Settings; by default Space starts or moves on, S wraps up, M toggles mini mode, P plays or pauses, N skips
- Day-to-day work is committed to `staging`; only releases go through a pull request into `main`

### Removed

- The web app, HTTP API, logins, multiple users, security headers and Docker image
- The in-browser Spotify player, the device picker and the playlist browser
- Offline recording and the installable web app, which a local app does not need
- Daily goal, streak warnings, overtime totals, pomodoro labels, restarting a phase, and deleting or editing history
- Weekly summary, focus-per-day chart, weekday-by-hour heatmap and period tabs
- CSV export, automatic backups and the hourly cleanup of unfinished pomodoros
- Importing from the web version: its exports and database are not read
- Telemetry

## [2.1.0] - 2026-10-12

### Added

- On-screen timer controls sized for touch; keyboard hints hide on touch screens (#59)
- The timer and the sessions being recorded survive reloads and tab closes (#59)
- Countdown in the browser tab title (#59)
- Desktop notification when a phase ends while the app is in the background (#59)
- Screen stays awake while the timer runs (#59)
- Long break every N focus sessions, with cycle dots under the timer (#61)
- Settings panel: custom focus, break, and long-break durations; auto-start; daily goal; chime sound and volume (#61)
- Daily goal progress under the timer, updated as pomodoros complete (#61)
- Optional label per pomodoro, editable while it runs (#61)
- Music follows the pomodoro: focus playlist, and on breaks switch playlist, pause, or fade the volume down; optional pause when a pomodoro ends (#60)
- Now-playing strip with track, artist, art, previous/next, and volume (#60)
- Device picker that moves playback and remembers the device (#60)
- Every playlist loads (paging past 50), with search and pinned favourites; the chosen playlist is remembered (#60)
- Stats History tab: past pomodoros with label editing and deletion (#62)
- Stats Data tab: JSON and CSV export, JSON import (#62)
- Weekly summary, streak-at-risk nudge, focus per day/week chart, weekday × hour heatmap, and average overtime (#62)
- Hourly cleanup completes or removes pomodoros left unfinished for a day (#62)
- Installable app (manifest, icons, service worker); loads offline (#63)
- Recordings made offline are queued and synced in order, with their real times, once back online (#63)
- Toasts for success, info, and error messages (#63)
- First-run walkthrough (#63)
- Screen-reader announcements for phase changes; popovers close on Escape or outside click and return focus; reduced motion is honored (#63)
- Content-Security-Policy and security headers on every response; HSTS over HTTPS (#64)
- Login lockout after repeated failures per address (`AUTH_MAX_ATTEMPTS`, `AUTH_LOCKOUT_SECONDS`, `TRUST_PROXY`) (#64)
- Multiple users with separate data via `AUTH_USERS`; the login username is now editable (#64)
- Automatic SQLite backups with retention, "Back up now" in Stats → Data, and a documented restore (#64)
- `GET /api/ready` checks the database; the Docker healthcheck uses it (#64)
- CI: visual regression snapshots, Lighthouse budgets, CodeQL, and Renovate (#64)

### Changed

- The theme follows the system until you pick one (#63)
- Light-theme colors and faint text meet WCAG AA contrast (#63)
- The timer fits phone screens on one line (#63)
- The current streak stays alive until the end of today instead of resetting to 0 each morning (#62)
- Pages and responses are marked `noindex, nofollow` in addition to `robots.txt` (#64)

### Fixed

- Space and Enter no longer hijack focused buttons and links (#59)

## [2.0.0] - 2026-10-12

### Changed

- Rebuilt on Effect 4.0 (stable): the API is an Effect `HttpApi` shared with a typed browser client, persistence uses Effect SQL on libSQL, and UI state lives in Effect atoms
- Upgraded Astro 7, React 19.3, Vitest 5, TypeScript 6, Tailwind 4.3, Playwright 1.64
- Production image runs on Node 24 (built with Bun); migrations run on startup, no entrypoint script
- Spotify token refresh happens on the server, so images no longer need the client ID at build time
- The OAuth callback hands the token over in the URL fragment instead of the query string
- Stats use the browser's time zone for days, weeks, and streaks
- The timer measures elapsed time from the clock, so throttled background tabs stay accurate
- Browser tracing is only forwarded when `OTEL_COLLECTOR_URL` is set
- CI gates every merge to `main` on lint, typecheck, unit, E2E, live Spotify, and Docker smoke tests; green pushes publish images and new versions are released automatically
- Linting and formatting moved from Biome to oxlint (type-aware) and oxfmt

### Fixed

- Longest streak was computed from unsorted, unpadded date keys
- Contribution graph and stats mixed UTC and local dates
- Completing an unknown pomodoro returned 500 instead of 404
- Login could redirect to another site through the `return` parameter

### Removed

- Drizzle ORM and drizzle-kit (existing databases are adopted as-is)
- Unused components and the `db:*` scripts

## [1.4.0] - 2025-12-15

### Added

- Structured logging using Effect's built-in logging system (#17)
- Configurable log level via `PUBLIC_LOG_LEVEL` environment variable
- Configurable log format via `PUBLIC_LOG_FORMAT` (pretty/json)
- Debug logging for all Effect services (Timer, SessionRepository, SpotifyClient, SpotifyAuth, Auth, AudioNotification)
- Debug logging for all API routes with request context
- `ServerLayer` for API routes combining SessionRepository with logging

### Technical

- Centralized logging configuration in `src/effect/logging.ts`
- `Effect.annotateLogs` for structured log context
- `Effect.withLogSpan` for operation duration tracking
- Pretty logger in development, JSON logger in production (configurable)

## [1.3.0] - 2025-12-11

### Added

- GitHub-style contribution graph showing daily pomodoro activity (#22)
- Year selector to view historical data across multiple years
- Time period tabs: Today, Week, Month, Year, All
- Seed script for testing stats with multi-year data

### Changed

- Stats now show full historical data (removed 365-day limit)
- Consistent calculation across all time periods

## [1.2.0] - 2025-12-11

### Added

- Stop button to end pomodoro without auto-transitioning (#19)

### Changed

- Keybinds updated: B=start break, F=start focus, E=end pomodoro
- Removed timer pause functionality (simpler UX)

## [1.1.0] - 2025-12-11

### Added

- Optional authentication for VPS deployments (#15)
- Login page with lofi aesthetic
- Stateless signed cookie authentication (HMAC-SHA256)
- Auth middleware protecting all routes when enabled
- 13 unit tests for Auth service (60 total)
- Docker convenience scripts (`bun run docker:dev`, `docker:down`, `docker:logs`)
- Playback error toast when Spotify device is unavailable
- robots.txt disallowing all crawlers

### Fixed

- Session recording now uses imperative API calls instead of reactive useEffect, eliminating duplicate entries in React StrictMode
- Stats now count completed pomodoros (after break ends) instead of completed focus sessions
- Environment variables now work in both dev (`import.meta.env`) and Docker production (`process.env`)

### Security

- Timing-safe credential comparison prevents timing attacks
- HttpOnly cookies prevent XSS token theft
- Cookie signature verification prevents tampering

### Configuration

New optional environment variables:

- `AUTH_ENABLED` - Enable authentication (default: false)
- `AUTH_PASSWORD` - Login password (username is always "admin")
- `AUTH_SECRET` - Secret for signing cookies

## [1.0.0] - 2025-12-10

### Added

- Timer presets: Short (15/3), Classic (25/5), Long (50/10)
- Docker Compose deployment for self-hosting
- Health check endpoint (`/api/health`) for container monitoring
- Coolify-compatible deployment
- Server-side OAuth PKCE flow for HTTP compatibility on local networks
- Astro sessions for secure PKCE state management
- PR template with CONTRIBUTING.md checklist

### Changed

- README rewritten for Docker-first deployment with local/HTTPS setup options
- Removed custom timer configuration (replaced with presets)
- Improved timer hint text clarity ("end early", "begin" instead of "skip")
- Switched from better-sqlite3 to libsql for cross-runtime compatibility

### Fixed

- DialogContent accessibility warning (added aria-describedby)
- OAuth flow works on HTTP for localhost/127.0.0.1 (Spotify requirement)

### Technical

- Multi-stage Dockerfile with `oven/bun:1-slim` base
- Production and development compose files
- SQLite persistence via Docker volume
- Server-side PKCE using Node crypto (bypasses browser secure context requirement)
- libsql client for Bun runtime compatibility

## [0.2.0] - 2025-12-10

### Added

- Session statistics dashboard with metrics (pomodoros, focus time, streaks, overtime)
- SQLite database for session persistence (Drizzle ORM)
- End early / skip workflow (removed pause functionality)
- REST API endpoints for session recording
- Unit tests with Vitest and @effect/vitest (49 tests)
- Database management scripts (db:migrate, db:clean, db:studio)

### Changed

- Timer flow: press E to end early, S to skip (no more pause)
- Astro now runs in SSR mode with Node adapter
- Help text shows contextual hints based on timer state

### Technical

- SessionRepository service for database operations
- Automatic session recording on phase transitions
- better-sqlite3 for Node.js compatibility

## [0.1.0] - 2025-12-10

### Fixed

- PKCE challenge not found error on initial Spotify authentication (#7)
- Spotify autoplay not working when Spotify app is already open but paused (#8)
- AudioContext autoplay policy warning in browser console

### Changed

- Development server now runs on port 2500
- AudioContext is lazy-initialized on first timer completion instead of on page load

### Dependencies

- Updated lucide-react

## [0.0.2] - 2025-12-07

### Fixed

- Vinyl record now spins immediately on first play (previously required double click)
- CSS `@import` order warning from PostCSS (moved Google Fonts import to top of file)
- README documentation now uses `127.0.0.1` instead of `localhost` for Spotify redirect URI

### Changed

- New lofi-style favicon (vinyl record with tomato/pomodoro center)

## [0.0.1] - 2025-12-07

### Added

- Pomodoro timer with configurable focus and break durations
- Overtime mode - timer counts up after completion so you decide when to take a break
- Spotify OAuth integration (PKCE flow)
- Playlist selection with auto-shuffle and repeat
- Phase badges (FOCUS/BREAK/OVERTIME) above timer display
- Light/dark theme toggle
- Keyboard controls (Space/Enter to start/pause, R to reset, S to switch phase)
- Audio notification when timer ends
- Lofi aesthetic UI design

### Technical

- Built with Astro, React, Tailwind CSS v4, and shadcn/ui
- State management with Effect-TS services
- Spotify Web API integration for playback control
- JSDoc documentation throughout codebase

[1.4.0]: https://github.com/davidlbowman/spotify-pomodoro/compare/1.3.0...1.4.0
[1.3.0]: https://github.com/davidlbowman/spotify-pomodoro/compare/1.2.0...1.3.0
[1.2.0]: https://github.com/davidlbowman/spotify-pomodoro/compare/1.1.0...1.2.0
[1.1.0]: https://github.com/davidlbowman/spotify-pomodoro/compare/1.0.0...1.1.0
[1.0.0]: https://github.com/davidlbowman/spotify-pomodoro/compare/0.2.0...1.0.0
[0.2.0]: https://github.com/davidlbowman/spotify-pomodoro/compare/0.1.0...0.2.0
[0.1.0]: https://github.com/davidlbowman/spotify-pomodoro/compare/0.0.2...0.1.0
[0.0.2]: https://github.com/davidlbowman/spotify-pomodoro/compare/0.0.1...0.0.2
[0.0.1]: https://github.com/davidlbowman/spotify-pomodoro/releases/tag/0.0.1
