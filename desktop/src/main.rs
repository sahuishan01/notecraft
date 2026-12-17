#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    {
        if let Err(err) = notecraft_desktop::win::run_app() {
            notecraft_desktop::win::show_fatal_error(&err);
        }
    }

    #[cfg(not(windows))]
    {
        let cfg_path = notecraft_desktop::core::config::config_file_path();
        let cfg = notecraft_desktop::core::config::load_config_from(&cfg_path);
        println!(
            "notecraft-desktop {} (Pure Win32 GUI target; version_code={}, server={})",
            env!("CARGO_PKG_VERSION"),
            notecraft_desktop::core::models::current_version_code(),
            cfg.server_url
        );
    }
}
