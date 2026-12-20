//! Persistent application settings (including Dark/Light/Follow System theme).

use std::fs;
use std::path::{Path, PathBuf};

use crate::model::AppSettings;

pub fn default_settings_path() -> PathBuf {
    // Support portable mode if `portable.flag` exists next to the executable
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("portable.flag").exists() {
                return dir.join("bcu-settings.json");
            }
        }
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata)
                .join("BulkCrapUninstaller")
                .join("settings.json");
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("BulkCrapUninstaller")
            .join("settings.json");
    }

    PathBuf::from("bcu-settings.json")
}

pub fn default_registry_backup_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata)
                .join("BulkCrapUninstaller")
                .join("RegistryBackups");
        }
    }
    PathBuf::from("RegistryBackups")
}

pub fn load_settings() -> AppSettings {
    load_settings_from(&default_settings_path())
}

pub fn load_settings_from(path: &Path) -> AppSettings {
    let mut settings = match fs::read_to_string(path) {
        Ok(content) => serde_json::from_str::<AppSettings>(&content).unwrap_or_default(),
        Err(_) => AppSettings::default(),
    };
    if settings.registry_backup_dir.trim().is_empty() {
        settings.registry_backup_dir = default_registry_backup_dir().to_string_lossy().into_owned();
    }
    settings
}

pub fn save_settings(settings: &AppSettings) -> Result<PathBuf, String> {
    let path = default_settings_path();
    save_settings_to(settings, &path)?;
    Ok(path)
}

pub fn save_settings_to(settings: &AppSettings, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create settings directory: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Failed to serialize settings: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Failed to write settings file: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ThemeMode;

    #[test]
    fn roundtrip_settings_preserves_theme_and_toggles() {
        let dir = std::env::temp_dir().join(format!("bcu_test_{}", uuid::Uuid::new_v4()));
        let path = dir.join("settings.json");
        let mut s = AppSettings::default();
        s.theme = ThemeMode::Dark;
        s.delete_to_recycle_bin = false;
        s.custom_program_files = vec![r"D:\Apps".into()];

        save_settings_to(&s, &path).unwrap();
        let loaded = load_settings_from(&path);
        assert_eq!(loaded.theme, ThemeMode::Dark);
        assert!(!loaded.delete_to_recycle_bin);
        assert_eq!(loaded.custom_program_files, vec![r"D:\Apps".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }
}
