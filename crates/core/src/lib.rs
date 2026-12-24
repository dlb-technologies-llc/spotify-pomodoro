//! The rules of the app: timing, what the music does, and statistics.
//!
//! Nothing here talks to the operating system. Time is passed in as
//! milliseconds since the Unix epoch, and anything that must happen outside
//! (a chime, a database write, a Spotify command) is returned as an
//! [`engine::Effect`] for the app to carry out.

pub mod chime;
pub mod engine;
pub mod export;
pub mod music;
pub mod session;
pub mod settings;
pub mod stats;
pub mod timer;
