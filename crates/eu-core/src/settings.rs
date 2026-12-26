//! Persistent application settings (including Dark/Light/Follow System theme)
//! with automatic migration from legacy BulkCrapUninstaller settings on upgrade.

use std::fs;
use std::path::{Path, PathBuf};

use crate::model::AppSettings;

pub fn default_settings_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("portable.flag").exists() {
                return dir.join("easyuninstaller-settings.json");
            }
        }
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata)
                .join("EasyUninstaller")
                .join("settings.json");
        }
    }

    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("EasyUninstaller")
            .join("settings.json");
    }

    PathBuf::from("easyuninstaller-settings.json")
}

fn legacy_settings_path() -> Option<PathBuf> {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return Some(
                PathBuf::from(appdata)
                    .join("BulkCrapUninstaller")
                    .join("settings.json"),
            );
        }
    }
    None
}

pub fn default_registry_backup_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata)
                .join("EasyUninstaller")
                .join("RegistryBackups");
        }
    }
    PathBuf::from("RegistryBackups")
}

pub fn load_settings() -> AppSettings {
    let target = default_settings_path();
    // Seamlessly migrate settings from earlier BCUninstaller builds on first launch
    if !target.exists() {
        if let Some(legacy) = legacy_settings_path() {
            if legacy.exists() {
                let mut migrated = load_settings_from(&legacy);
                migrated.registry_backup_dir =
                    default_registry_backup_dir().to_string_lossy().into_owned();
                let _ = save_settings_to(&migrated, &target);
                return migrated;
            }
        }
    }
    load_settings_from(&target)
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
        let dir = std::env::temp_dir().join(format!("eu_test_{}", uuid::Uuid::new_v4()));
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
