use crate::win::utf16;
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "NoteCraftDesktop";

fn current_exe_command() -> Result<String, String> {
    let mut buf = vec![0_u16; 1024];
    let len = unsafe { GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) };
    if len == 0 {
        return Err("Failed to resolve executable path".to_string());
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    Ok(format!("\"{path}\" --tray"))
}

pub fn is_autostart_enabled() -> bool {
    let subkey_w = utf16(RUN_SUBKEY);
    let val_w = utf16(VALUE_NAME);
    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status != 0 || hkey.is_null() {
        return false;
    }
    let mut data_type: u32 = 0;
    let mut size: u32 = 0;
    let q_status = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            std::ptr::null(),
            &mut data_type,
            std::ptr::null_mut(),
            &mut size,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }
    q_status == 0 && size > 2
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let subkey_w = utf16(RUN_SUBKEY);
    let val_w = utf16(VALUE_NAME);
    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            KEY_WRITE,
            &mut hkey,
        )
    };
    if status != 0 || hkey.is_null() {
        return Err(format!("Failed opening HKCU Run registry key (code {status})"));
    }

    let result = if enabled {
        let cmd = current_exe_command()?;
        let cmd_w = utf16(&cmd);
        let byte_len = (cmd_w.len() * std::mem::size_of::<u16>()) as u32;
        let rc = unsafe {
            RegSetValueExW(
                hkey,
                val_w.as_ptr(),
                0,
                REG_SZ,
                cmd_w.as_ptr() as *const u8,
                byte_len,
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("RegSetValueExW failed with code {rc}"))
        }
    } else {
        let rc = unsafe { RegDeleteValueW(hkey, val_w.as_ptr()) };
        if rc == 0 || rc == 2 {
            Ok(())
        } else {
            Err(format!("RegDeleteValueW failed with code {rc}"))
        }
    };

    unsafe {
        RegCloseKey(hkey);
    }
    result
}
