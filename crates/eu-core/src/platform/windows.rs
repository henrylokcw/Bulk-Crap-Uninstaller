//! Native Windows API implementation using `winreg` and `windows-sys`.

use std::path::Path;
use std::process::Command;

use winreg::enums::*;
use winreg::RegKey;

use super::{RegValueEntry, SystemPaths};
use crate::safety::normalize_path;

pub fn is_admin() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

pub fn system_paths() -> SystemPaths {
    let windows_dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
    let program_files_64 = std::env::var("ProgramW6432")
        .or_else(|_| std::env::var("ProgramFiles"))
        .ok()
        .filter(|s| !s.is_empty());
    let program_files_32 = std::env::var("ProgramFiles(x86)")
        .ok()
        .filter(|s| !s.is_empty());
    let appdata_roaming = std::env::var("APPDATA").ok().filter(|s| !s.is_empty());
    let appdata_local = std::env::var("LOCALAPPDATA").ok().filter(|s| !s.is_empty());
    let user_profile = std::env::var("USERPROFILE").ok().filter(|s| !s.is_empty());
    let program_data = std::env::var("ProgramData").ok().filter(|s| !s.is_empty());
    let public_dir = std::env::var("PUBLIC").ok().filter(|s| !s.is_empty());

    let appdata_locallow = user_profile
        .as_ref()
        .map(|u| format!(r"{u}\AppData\LocalLow"))
        .filter(|p| Path::new(p).exists());
    let downloads_dir = user_profile.as_ref().map(|u| format!(r"{u}\Downloads"));
    let user_desktop = user_profile.as_ref().map(|u| format!(r"{u}\Desktop"));
    let common_desktop = public_dir.as_ref().map(|p| format!(r"{p}\Desktop"));

    let user_start_programs = appdata_roaming
        .as_ref()
        .map(|a| format!(r"{a}\Microsoft\Windows\Start Menu\Programs"));
    let common_start_programs = program_data
        .as_ref()
        .map(|p| format!(r"{p}\Microsoft\Windows\Start Menu\Programs"));

    let user_startup = user_start_programs
        .as_ref()
        .map(|p| format!(r"{p}\Startup"));
    let common_startup = common_start_programs
        .as_ref()
        .map(|p| format!(r"{p}\Startup"));

    let self_app_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_string_lossy().into_owned()))
        .unwrap_or_default();

    SystemPaths {
        windows_dir,
        program_files_64,
        program_files_32,
        appdata_roaming,
        appdata_local,
        appdata_locallow,
        program_data,
        user_profile,
        downloads_dir,
        user_desktop,
        common_desktop,
        user_start_programs,
        common_start_programs,
        user_startup,
        common_startup,
        self_app_dir,
    }
}

/// Splits `HKEY_LOCAL_MACHINE\SOFTWARE\...` into `(HKEY, subkey_path)`.
pub fn split_hive_and_subkey(full_path: &str) -> Option<(winreg::HKEY, String)> {
    let norm = normalize_path(full_path);
    let (hive_str, sub) = norm.split_once('\\')?;
    let hive = match hive_str.to_uppercase().as_str() {
        "HKEY_LOCAL_MACHINE" | "HKLM" => HKEY_LOCAL_MACHINE,
        "HKEY_CURRENT_USER" | "HKCU" => HKEY_CURRENT_USER,
        "HKEY_CLASSES_ROOT" | "HKCR" => HKEY_CLASSES_ROOT,
        "HKEY_USERS" | "HKU" => HKEY_USERS,
        _ => return None,
    };
    Some((hive, sub.to_string()))
}

pub fn registry_key_exists(full_path: &str) -> bool {
    let Some((hive, sub)) = split_hive_and_subkey(full_path) else {
        return false;
    };
    let root = RegKey::predef(hive);
    root.open_subkey_with_flags(&sub, KEY_READ | KEY_WOW64_64KEY)
        .or_else(|_| root.open_subkey_with_flags(&sub, KEY_READ))
        .is_ok()
}

pub fn list_registry_subkeys(full_path: &str) -> Vec<String> {
    let Some((hive, sub)) = split_hive_and_subkey(full_path) else {
        return Vec::new();
    };
    let root = RegKey::predef(hive);
    let Ok(key) = root
        .open_subkey_with_flags(&sub, KEY_READ | KEY_WOW64_64KEY)
        .or_else(|_| root.open_subkey_with_flags(&sub, KEY_READ))
    else {
        return Vec::new();
    };
    key.enum_keys().filter_map(|k| k.ok()).collect()
}

pub fn list_registry_values(full_path: &str) -> Vec<RegValueEntry> {
    let Some((hive, sub)) = split_hive_and_subkey(full_path) else {
        return Vec::new();
    };
    let root = RegKey::predef(hive);
    let Ok(key) = root
        .open_subkey_with_flags(&sub, KEY_READ | KEY_WOW64_64KEY)
        .or_else(|_| root.open_subkey_with_flags(&sub, KEY_READ))
    else {
        return Vec::new();
    };
    key.enum_values()
        .filter_map(|res| res.ok())
        .map(|(name, val)| {
            let string_value = match val.vtype {
                REG_SZ | REG_EXPAND_SZ => key.get_value::<String, _>(&name).ok(),
                _ => None,
            };
            RegValueEntry { name, string_value }
        })
        .collect()
}

pub fn read_registry_string(full_path: &str, value_name: &str) -> Option<String> {
    let (hive, sub) = split_hive_and_subkey(full_path)?;
    let root = RegKey::predef(hive);
    let key = root
        .open_subkey_with_flags(&sub, KEY_READ | KEY_WOW64_64KEY)
        .or_else(|_| root.open_subkey_with_flags(&sub, KEY_READ))
        .ok()?;
    key.get_value::<String, _>(value_name).ok()
}

pub fn read_registry_u32(full_path: &str, value_name: &str) -> Option<u32> {
    let (hive, sub) = split_hive_and_subkey(full_path)?;
    let root = RegKey::predef(hive);
    let key = root
        .open_subkey_with_flags(&sub, KEY_READ | KEY_WOW64_64KEY)
        .or_else(|_| root.open_subkey_with_flags(&sub, KEY_READ))
        .ok()?;
    if let Ok(v) = key.get_value::<u32, _>(value_name) {
        return Some(v);
    }
    if let Ok(s) = key.get_value::<String, _>(value_name) {
        return s.trim().parse::<u32>().ok();
    }
    None
}

pub fn read_registry_binary(full_path: &str, value_name: &str) -> Option<Vec<u8>> {
    let (hive, sub) = split_hive_and_subkey(full_path)?;
    let root = RegKey::predef(hive);
    let key = root
        .open_subkey_with_flags(&sub, KEY_READ | KEY_WOW64_64KEY)
        .or_else(|_| root.open_subkey_with_flags(&sub, KEY_READ))
        .ok()?;
    key.get_raw_value(value_name).ok().map(|v| v.bytes)
}

pub fn write_registry_binary(full_path: &str, value_name: &str, bytes: &[u8]) -> Result<(), String> {
    let (hive, sub) = split_hive_and_subkey(full_path)
        .ok_or_else(|| format!("Invalid registry path: {full_path}"))?;
    let root = RegKey::predef(hive);
    let (key, _) = root
        .create_subkey_with_flags(&sub, KEY_SET_VALUE | KEY_WOW64_64KEY)
        .or_else(|_| root.create_subkey(&sub))
        .map_err(|e| format!("Failed to open registry key '{full_path}' for writing: {e}"))?;
    let raw = winreg::RegValue {
        bytes: bytes.to_vec(),
        vtype: REG_BINARY,
    };
    key.set_raw_value(value_name, &raw)
        .map_err(|e| format!("Failed to write binary value '{value_name}' in '{full_path}': {e}"))
}

pub fn write_registry_u32(full_path: &str, value_name: &str, value: u32) -> Result<(), String> {
    let (hive, sub) = split_hive_and_subkey(full_path)
        .ok_or_else(|| format!("Invalid registry path: {full_path}"))?;
    let root = RegKey::predef(hive);
    let (key, _) = root
        .create_subkey_with_flags(&sub, KEY_SET_VALUE | KEY_WOW64_64KEY)
        .or_else(|_| root.create_subkey(&sub))
        .map_err(|e| format!("Failed to open registry key '{full_path}' for writing: {e}"))?;
    key.set_value(value_name, &value)
        .map_err(|e| format!("Failed to write DWORD value '{value_name}' in '{full_path}': {e}"))
}

/// Exports a registry key to a `.reg` file using `reg.exe export`.
pub fn backup_registry_key(full_path: &str, backup_file: &Path) -> Result<(), String> {
    if let Some(parent) = backup_file.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create backup directory: {e}"))?;
    }
    let output = Command::new("reg.exe")
        .args(["export", full_path, &backup_file.to_string_lossy(), "/y"])
        .output()
        .map_err(|e| format!("Failed to run reg.exe export: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("reg.exe export failed: {}", stderr.trim()))
    }
}

pub fn delete_registry_key(full_path: &str) -> Result<(), String> {
    let (hive, sub) =
        split_hive_and_subkey(full_path).ok_or_else(|| format!("Invalid registry path: {full_path}"))?;
    let root = RegKey::predef(hive);
    // Split parent and leaf key so we can open parent with KEY_ALL_ACCESS | KEY_WOW64_64KEY
    if let Some((parent, leaf)) = sub.rsplit_once('\\') {
        let parent_key = root
            .open_subkey_with_flags(parent, KEY_ALL_ACCESS | KEY_WOW64_64KEY)
            .or_else(|_| root.open_subkey_with_flags(parent, KEY_ALL_ACCESS))
            .map_err(|e| format!("Failed to open parent registry key '{parent}': {e}"))?;
        parent_key
            .delete_subkey_all(leaf)
            .map_err(|e| format!("Failed to delete registry key '{full_path}': {e}"))
    } else {
        Err(format!("Refusing to delete top-level hive key: {full_path}"))
    }
}

pub fn delete_registry_value(full_path: &str, value_name: &str) -> Result<(), String> {
    let (hive, sub) =
        split_hive_and_subkey(full_path).ok_or_else(|| format!("Invalid registry path: {full_path}"))?;
    let root = RegKey::predef(hive);
    let key = root
        .open_subkey_with_flags(&sub, KEY_SET_VALUE | KEY_WOW64_64KEY)
        .or_else(|_| root.open_subkey_with_flags(&sub, KEY_SET_VALUE))
        .map_err(|e| format!("Failed to open registry key '{full_path}' for writing: {e}"))?;
    key.delete_value(value_name)
        .map_err(|e| format!("Failed to delete registry value '{value_name}' in '{full_path}': {e}"))
}

/// Moves a file or directory to the Windows Recycle Bin using `SHFileOperationW`.
pub fn move_to_recycle_bin(path: &Path) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE,
        SHFILEOPSTRUCTW,
    };

    let wide: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .chain(std::iter::once(0))
        .collect();

    let mut op = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: wide.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };

    let res = unsafe { SHFileOperationW(&mut op) };
    if res == 0 && op.fAnyOperationsAborted == 0 {
        Ok(())
    } else {
        Err(format!(
            "SHFileOperationW failed moving '{}' to Recycle Bin (code {res})",
            path.display()
        ))
    }
}

pub fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            if let Some(rel_end) = chars[i + 1..].iter().position(|&c| c == '%') {
                let var_name: String = chars[i + 1..i + 1 + rel_end].iter().collect();
                if let Ok(val) = std::env::var(&var_name) {
                    out.push_str(&val);
                    i += rel_end + 2;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn create_system_restore_point(description: &str) -> Result<String, String> {
    let safe_desc = description.replace('\'', "''");
    let script = format!(
        "Checkpoint-Computer -Description '{safe_desc}' -RestorePointType 'APPLICATION_UNINSTALL'"
    );
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|e| format!("Failed to launch PowerShell for Restore Point: {e}"))?;

    if output.status.success() {
        Ok(format!("System Restore Point '{description}' created."))
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!(
            "Could not create restore point (System Protection may be disabled or cooldown active): {}",
            stderr.trim()
        ))
    }
}
