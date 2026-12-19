#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use aimrituals::{APP_NAME, build_app, init_logging, install_panic_hook};
use anyhow::Result;

fn main() -> Result<()> {
    #[cfg(target_os = "windows")]
    // SAFETY: called strictly before `init_logging()` or `build_app()` spawns any background threads.
    // Prevents Edge WebView2 from painting an opaque white backing before HTML/CSS or on visibility toggles.
    unsafe {
        std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "FF0B0812");
    }

    let _log_guard = init_logging()?;
    install_panic_hook();
    tracing::info!("Starting {APP_NAME} v{}", env!("CARGO_PKG_VERSION"));

    let mut app = build_app();
    app.run();

    tracing::info!("{APP_NAME} exited cleanly");
    Ok(())
}
