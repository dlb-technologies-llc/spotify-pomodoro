//! Keeping an installed copy up to date.
//!
//! The installer puts [Velopack](https://velopack.io)'s updater beside the
//! app. New versions are looked for among the project's GitHub releases and
//! downloaded quietly. They go in once the app is closed, or the next time it
//! opens, and never while it is in use. A copy that was not installed, such as
//! one built from source, has no updater and skips all of this.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use velopack::sources::{GithubSource, UpdateSource};
use velopack::{Error, UpdateCheck, UpdateManager, VelopackApp, VelopackAsset};

const LOOK_AGAIN: Duration = Duration::from_secs(6 * 60 * 60);
/// Sooner after a failure, which mostly means the PC is not online yet.
const RETRY: Duration = Duration::from_secs(15 * 60);

/// Where new versions come from. A debug build can be pointed at a folder of
/// packages instead, to try an update without publishing one.
fn source() -> Box<dyn UpdateSource> {
    #[cfg(debug_assertions)]
    if let Some(folder) = std::env::var_os("POMODORO_UPDATES") {
        return Box::new(velopack::sources::FileSource::new(folder));
    }
    Box::new(GithubSource::new(env!("CARGO_PKG_REPOSITORY"), None, false))
}

fn manager() -> Result<UpdateManager, Error> {
    UpdateManager::new_boxed(source(), None, None)
}

/// Answers the installer and the updater, which start the app to tell it what
/// they did. Must come first in `main`: for some of those it does not return.
/// Returns whether the updater opened the app, having just tried to update it.
pub fn startup() -> bool {
    let mut updated = false;
    VelopackApp::build()
        // The app does this itself in `finish`, once it knows that no other
        // copy is open.
        .set_auto_apply_on_startup(false)
        .on_restarted(|_| updated = true)
        .run();
    updated
}

/// Puts in a version that was downloaded but had no chance to go in, as when
/// the PC was shut down with the app open. If there is one, this closes the
/// app and opens the new version with the same `args`.
pub fn finish(args: &[String]) {
    if let Ok(manager) = manager()
        && let Some(version) = manager.get_update_pending_restart()
    {
        let _ = manager.apply_updates_and_restart_with_args(version, args);
    }
}

/// Looks for a new version, for `--diagnose`.
pub fn check() -> Result<String, String> {
    let manager = match manager() {
        Ok(manager) => manager,
        Err(Error::NotInstalled(_)) => return Ok("this copy isn't installed".into()),
        Err(error) => return Err(error.to_string()),
    };
    match manager.check_for_updates() {
        Ok(UpdateCheck::UpdateAvailable(update)) => {
            Ok(format!("{} is out", update.TargetFullRelease.Version))
        }
        Ok(_) => Ok("nothing newer".into()),
        Err(error) => Err(error.to_string()),
    }
}

/// Downloads the newest version, unless this is it or it is already here.
fn fetch(manager: &UpdateManager) -> Result<Option<VelopackAsset>, Error> {
    match manager.check_for_updates()? {
        UpdateCheck::UpdateAvailable(update) => {
            manager.download_updates(&update, None)?;
            Ok(Some(update.TargetFullRelease))
        }
        _ => Ok(None),
    }
}

/// Watches for new versions while the app is open.
pub struct Updates {
    manager: Option<UpdateManager>,
    ready: Arc<Mutex<Option<VelopackAsset>>>,
}

impl Updates {
    pub fn watch() -> Self {
        let manager = manager().ok();
        let ready = Arc::new(Mutex::new(None));
        if let Some(manager) = manager.clone() {
            let ready = Arc::clone(&ready);
            let _ = thread::Builder::new()
                .name("updates".into())
                .spawn(move || {
                    loop {
                        let found = fetch(&manager);
                        let wait = if found.is_ok() { LOOK_AGAIN } else { RETRY };
                        if let Ok(Some(version)) = found
                            && let Ok(mut ready) = ready.lock()
                        {
                            *ready = Some(version);
                        }
                        thread::sleep(wait);
                    }
                });
        }
        Self { manager, ready }
    }

    /// The version that is downloaded and waiting to go in.
    pub fn ready(&self) -> Option<String> {
        let ready = self.ready.lock().ok()?;
        ready.as_ref().map(|version| version.Version.clone())
    }

    /// Acts as if this version had just been downloaded.
    #[cfg(test)]
    pub fn pretend(&self, version: &str) {
        *self.ready.lock().unwrap() = Some(VelopackAsset {
            Version: version.into(),
            ..VelopackAsset::default()
        });
    }

    /// Has the waiting version, if any, go in as soon as the app has closed,
    /// and then opens the app again if `reopen` is set.
    pub fn install_after_exit(&self, reopen: bool) {
        if let Some(manager) = &self.manager
            && let Ok(ready) = self.ready.lock()
            && let Some(version) = ready.as_ref()
        {
            let args = std::env::args_os().skip(1);
            let _ = manager.wait_exit_then_apply_updates(version, !reopen, reopen, args);
        }
    }
}
