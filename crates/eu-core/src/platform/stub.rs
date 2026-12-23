//! Non-Windows stub implementation so bcu-core compiles and runs unit tests on Linux/macOS.

use std::path::Path;

use super::{RegValueEntry, SystemPaths};

pub fn is_admin() -> bool {
    false
}

pub fn system_paths() -> SystemPaths {
    SystemPaths {
        windows_dir: r"C:\Windows".to_string(),
        program_files_64: Some(r"C:\Program Files".to_string()),
        program_files_32: Some(r"C:\Program Files (x86)".to_string()),
        appdata_roaming: None,
        appdata_local: None,
        appdata_locallow: None,
        program_data: None,
        user_profile: None,
        downloads_dir: None,
        user_desktop: None,
        common_desktop: None,
        user_start_programs: None,
        common_start_programs: None,
        user_startup: None,
        common_startup: None,
        self_app_dir: String::new(),
    }
}

pub fn registry_key_exists(_full_path: &str) -> bool {
    false
}

pub fn list_registry_subkeys(_full_path: &str) -> Vec<String> {
    Vec::new()
}

pub fn list_registry_values(_full_path: &str) -> Vec<RegValueEntry> {
    Vec::new()
}

pub fn read_registry_string(_full_path: &str, _value_name: &str) -> Option<String> {
    None
}

pub fn read_registry_u32(_full_path: &str, _value_name: &str) -> Option<u32> {
    None
}

pub fn read_registry_binary(_full_path: &str, _value_name: &str) -> Option<Vec<u8>> {
    None
}

pub fn write_registry_binary(_full_path: &str, _value_name: &str, _bytes: &[u8]) -> Result<(), String> {
    Err("Registry writes are only supported on Windows".to_string())
}

pub fn write_registry_u32(_full_path: &str, _value_name: &str, _value: u32) -> Result<(), String> {
    Err("Registry writes are only supported on Windows".to_string())
}

pub fn backup_registry_key(_full_path: &str, _backup_file: &Path) -> Result<(), String> {
    Err("Registry backup is only supported on Windows".to_string())
}

pub fn delete_registry_key(_full_path: &str) -> Result<(), String> {
    Err("Registry deletion is only supported on Windows".to_string())
}

pub fn delete_registry_value(_full_path: &str, _value_name: &str) -> Result<(), String> {
    Err("Registry value deletion is only supported on Windows".to_string())
}

pub fn move_to_recycle_bin(path: &Path) -> Result<(), String> {
    if path.is_dir() {
        std::fs::remove_dir_all(path).map_err(|e| e.to_string())
    } else {
        std::fs::remove_file(path).map_err(|e| e.to_string())
    }
}

pub fn expand_env_vars(input: &str) -> String {
    input.to_string()
}

pub fn create_system_restore_point(_description: &str) -> Result<String, String> {
    Err("System Restore Points are only supported on Windows".to_string())
}
