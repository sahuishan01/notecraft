use crate::core::config::vault_file_path;
use crate::win::utf16;
use serde::{Deserialize, Serialize};
use std::fs;
use windows_sys::Win32::Foundation::{LocalFree, HLOCAL};
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultSession {
    pub server_url: String,
    pub username: String,
    pub token: String,
}

const VAULT_ENTROPY: &[u8] = b"NoteCraftDesktopVaultV1";

pub fn save_vault_session(session: &VaultSession) -> Result<(), String> {
    let json = serde_json::to_vec(session).map_err(|e| e.to_string())?;
    let mut in_bytes = json;
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: in_bytes.len() as u32,
        pbData: in_bytes.as_mut_ptr(),
    };
    let mut entropy_bytes = VAULT_ENTROPY.to_vec();
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy_bytes.len() as u32,
        pbData: entropy_bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let descr = utf16("NoteCraft Desktop Session");

    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            descr.as_ptr(),
            &entropy_blob,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    in_bytes.fill(0);
    if ok == 0 {
        return Err("Windows DPAPI CryptProtectData failed".to_string());
    }

    let protected =
        unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) }.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as HLOCAL);
    }

    let path = vault_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating vault dir: {e}"))?;
    }
    fs::write(path, protected).map_err(|e| format!("Failed saving DPAPI vault: {e}"))
}

pub fn load_vault_session() -> Option<VaultSession> {
    let path = vault_file_path();
    let mut raw = fs::read(path).ok()?;
    if raw.is_empty() {
        return None;
    }

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: raw.len() as u32,
        pbData: raw.as_mut_ptr(),
    };
    let mut entropy_bytes = VAULT_ENTROPY.to_vec();
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: entropy_bytes.len() as u32,
        pbData: entropy_bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            &entropy_blob,
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 || out_blob.pbData.is_null() {
        return None;
    }

    let plain =
        unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) }.to_vec();
    unsafe {
        std::ptr::write_bytes(out_blob.pbData, 0, out_blob.cbData as usize);
        LocalFree(out_blob.pbData as HLOCAL);
    }
    serde_json::from_slice(&plain).ok()
}

pub fn clear_vault_session() {
    let path = vault_file_path();
    let _ = fs::remove_file(path);
}
