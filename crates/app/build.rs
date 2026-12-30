//! Gives the Windows program its icon, name and version, which the Start
//! menu, the taskbar and Task Manager show.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-env-changed=RC_PATH");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let made = winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("ProductName", "Spotify Pomodoro")
        .set("FileDescription", "Spotify Pomodoro")
        .compile();
    if let Err(error) = made {
        // Releases are built on Windows, which has the tool for this. Without
        // it a cross-compiled build still works; it just has no icon.
        if cfg!(windows) {
            panic!("the icon could not be added: {error}");
        }
        println!("cargo:warning=no icon: set RC_PATH to llvm-rc to add it ({error})");
    }
}
