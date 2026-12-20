//! Windows Startup Entries manager (Registry Run/RunOnce + Startup folders) in Rust.

use std::fs;
use std::path::Path;

use crate::classifier::parse_command_line;
use crate::lnk::resolve_lnk_target;
use crate::model::{StartupItem, StartupSource};
use crate::platform::{
    delete_registry_value, expand_env_vars, list_registry_values, move_to_recycle_bin, system_paths,
};

const STARTUP_REG_LOCATIONS: &[(&str, StartupSource)] = &[
    (
        r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        StartupSource::RegistryCurrentUserRun,
    ),
    (
        r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
        StartupSource::RegistryCurrentUserRunOnce,
    ),
    (
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        StartupSource::RegistryLocalMachineRun,
    ),
    (
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
        StartupSource::RegistryLocalMachineRunOnce,
    ),
    (
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Wow6432Node\Microsoft\Windows\CurrentVersion\Run",
        StartupSource::RegistryLocalMachineWow64Run,
    ),
];

pub fn list_startup_items() -> Vec<StartupItem> {
    let mut items = Vec::new();

    // 1. Registry Run & RunOnce entries
    for &(reg_path, source) in STARTUP_REG_LOCATIONS {
        for val in list_registry_values(reg_path) {
            if val.name.trim().is_empty() {
                continue;
            }
            let raw_cmd = val.string_value.unwrap_or_default();
            let expanded = expand_env_vars(&raw_cmd);
            let exe = parse_command_line(&expanded)
                .map(|p| p.executable)
                .unwrap_or_default();

            items.push(StartupItem {
                id: format!("{reg_path}|{}", val.name),
                name: val.name,
                command: expanded,
                executable_path: exe,
                location: reg_path.to_string(),
                source,
                enabled: true,
            });
        }
    }

    // 2. User & Common Startup folders
    let paths = system_paths();
    for (folder_opt, source) in [
        (paths.user_startup.as_deref(), StartupSource::StartupFolderUser),
        (
            paths.common_startup.as_deref(),
            StartupSource::StartupFolderCommon,
        ),
    ] {
        let Some(folder) = folder_opt else {
            continue;
        };
        let Ok(entries) = fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(fname) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if fname.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let full_str = p.to_string_lossy().into_owned();
            let target = if fname.to_lowercase().ends_with(".lnk") {
                resolve_lnk_target(&p).unwrap_or_else(|| full_str.clone())
            } else {
                full_str.clone()
            };
            items.push(StartupItem {
                id: full_str.clone(),
                name: fname.to_string(),
                command: target.clone(),
                executable_path: target,
                location: full_str,
                source,
                enabled: true,
            });
        }
    }

    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    items
}

pub fn delete_startup_item(item: &StartupItem) -> Result<String, String> {
    if item.location.starts_with("HKEY_") {
        delete_registry_value(&item.location, &item.name)?;
        Ok(format!(
            "Deleted startup registry value '{}' from {}.",
            item.name, item.location
        ))
    } else {
        let p = Path::new(&item.location);
        if !p.exists() {
            return Ok("Startup file was already removed.".to_string());
        }
        move_to_recycle_bin(p)?;
        Ok(format!("Moved startup shortcut '{}' to Recycle Bin.", item.name))
    }
}
