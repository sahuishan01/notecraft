use crate::core::models::{AppUpdateCheck, DesktopError};
use crate::win::http::download_file_verified;
use crate::win::utf16;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub fn download_and_launch_installer(
    server_url: &str,
    bearer_token: Option<&str>,
    update: &AppUpdateCheck,
) -> Result<(), DesktopError> {
    let base = server_url.trim_end_matches('/');
    let url = if update.download_path.starts_with("https://") {
        update.download_path.clone()
    } else {
        format!("{base}{}", update.download_path)
    };
    let dest = std::env::temp_dir().join(format!(
        "notecraft-desktop-setup-{}.exe",
        update.latest_version_name.replace(['/', '\\', ' '], "_")
    ));

    download_file_verified(&url, bearer_token, &dest, &update.sha256)?;

    let op = utf16("open");
    let file_w = utf16(&dest.to_string_lossy());
    let params_w = utf16("/SILENT /CLOSEAPPLICATIONS /RESTARTAPPLICATIONS");
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file_w.as_ptr(),
            params_w.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (rc as isize) <= 32 {
        return Err(DesktopError::Network(
            "Failed to launch verified NoteCraft Desktop installer".into(),
        ));
    }
    Ok(())
}
