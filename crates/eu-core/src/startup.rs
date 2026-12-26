//! Complete Windows Startup Apps Manager matching Windows Task Manager:
//! - HKCU / HKLM Run & Wow6432Node Run (+ Explorer\StartupApproved\Run & Run32 state)
//! - HKCU / HKLM RunOnce
//! - User & All-Users Startup folders (+ Explorer\StartupApproved\StartupFolder state)
//! - Packaged / Microsoft Store / MSIX Startup Tasks (AppModel\SystemAppData\<PFN>\<TaskId>)
//! - Real Enable / Disable toggling synced directly with Windows Task Manager

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::classifier::parse_command_line;
#[cfg(windows)]
use crate::discovery::store_apps::resolve_appx_logo_path;
use crate::lnk::resolve_lnk_target;
use crate::model::{StartupItem, StartupSource};
use crate::platform::{
    delete_registry_value, expand_env_vars, list_registry_subkeys, list_registry_values,
    move_to_recycle_bin, read_registry_binary, read_registry_u32, system_paths,
    write_registry_binary, write_registry_u32,
};

struct StartupRegSpec {
    reg_path: &'static str,
    approved_key: &'static str,
    source: StartupSource,
}

const STARTUP_REG_LOCATIONS: &[StartupRegSpec] = &[
    StartupRegSpec {
        reg_path: r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        approved_key: r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        source: StartupSource::RegistryCurrentUserRun,
    },
    StartupRegSpec {
        reg_path: r"HKEY_CURRENT_USER\SOFTWARE\Wow6432Node\Microsoft\Windows\CurrentVersion\Run",
        approved_key: r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
        source: StartupSource::RegistryCurrentUserWow64Run,
    },
    StartupRegSpec {
        reg_path: r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
        approved_key: "",
        source: StartupSource::RegistryCurrentUserRunOnce,
    },
    StartupRegSpec {
        reg_path: r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        approved_key: r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        source: StartupSource::RegistryLocalMachineRun,
    },
    StartupRegSpec {
        reg_path: r"HKEY_LOCAL_MACHINE\SOFTWARE\Wow6432Node\Microsoft\Windows\CurrentVersion\Run",
        approved_key: r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
        source: StartupSource::RegistryLocalMachineWow64Run,
    },
    StartupRegSpec {
        reg_path: r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
        approved_key: "",
        source: StartupSource::RegistryLocalMachineRunOnce,
    },
];

const USER_STARTUP_APPROVED_FOLDER: &str =
    r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";
const COMMON_STARTUP_APPROVED_FOLDER: &str =
    r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";
const SYSTEM_APP_DATA_ROOT: &str =
    r"HKEY_CURRENT_USER\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

/// Checks the Windows `StartupApproved` binary entry to determine if a startup item is enabled.
/// In Windows 10/11, an even first byte (`0x02`, `0x06`, `0x00`) means Enabled;
/// an odd first byte (`0x03`, `0x07`, `0x01`, `0x05`) means Disabled.
pub fn is_approved_enabled(approved_key: &str, value_name: &str) -> bool {
    if approved_key.is_empty() {
        return true;
    }
    let Some(bytes) = read_registry_binary(approved_key, value_name) else {
        return true;
    };
    if bytes.is_empty() {
        return true;
    }
    // Even byte => Enabled, Odd byte => Disabled
    (bytes[0] & 1) == 0
}

pub fn list_startup_items() -> Vec<StartupItem> {
    let mut items = Vec::new();

    // 1. Registry Run, Wow6432Node Run, and RunOnce entries
    for spec in STARTUP_REG_LOCATIONS {
        for val in list_registry_values(spec.reg_path) {
            if val.name.trim().is_empty() {
                continue;
            }
            let raw_cmd = val.string_value.unwrap_or_default();
            let expanded = expand_env_vars(&raw_cmd);
            let exe = parse_command_line(&expanded)
                .map(|p| p.executable)
                .unwrap_or_default();
            let enabled = is_approved_enabled(spec.approved_key, &val.name);

            items.push(StartupItem {
                id: format!("{}|{}", spec.reg_path, val.name),
                name: val.name.clone(),
                display_name: val.name,
                publisher: String::new(),
                command: expanded,
                executable_path: exe.clone(),
                icon_path: exe,
                location: spec.reg_path.to_string(),
                startup_approved_key: spec.approved_key.to_string(),
                source: spec.source,
                enabled,
                can_delete: true,
            });
        }
    }

    // 2. User & All Users Startup folders
    let paths = system_paths();
    for (folder_opt, approved_key, source) in [
        (
            paths.user_startup.as_deref(),
            USER_STARTUP_APPROVED_FOLDER,
            StartupSource::StartupFolderUser,
        ),
        (
            paths.common_startup.as_deref(),
            COMMON_STARTUP_APPROVED_FOLDER,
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
            let display_name = Path::new(fname)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(fname)
                .to_string();
            let enabled = is_approved_enabled(approved_key, fname);

            items.push(StartupItem {
                id: full_str.clone(),
                name: fname.to_string(),
                display_name,
                publisher: String::new(),
                command: target.clone(),
                executable_path: target.clone(),
                icon_path: target,
                location: full_str,
                startup_approved_key: approved_key.to_string(),
                source,
                enabled,
                can_delete: true,
            });
        }
    }

    // 3. Packaged / Microsoft Store / MSIX Startup Tasks (matching Windows Task Manager)
    items.extend(scan_packaged_startup_tasks());

    items.sort_by(|a, b| {
        let na = if a.display_name.is_empty() {
            &a.name
        } else {
            &a.display_name
        };
        let nb = if b.display_name.is_empty() {
            &b.name
        } else {
            &b.display_name
        };
        na.to_lowercase().cmp(&nb.to_lowercase())
    });

    items
}

#[derive(Debug, Clone)]
struct AppxPackageMeta {
    display_name: String,
    publisher: String,
    install_location: String,
    icon_path: String,
}

fn scan_packaged_startup_tasks() -> Vec<StartupItem> {
    let pfn_subkeys = list_registry_subkeys(SYSTEM_APP_DATA_ROOT);
    if pfn_subkeys.is_empty() {
        return Vec::new();
    }

    let appx_map = load_appx_package_family_metadata();
    let mut out = Vec::new();

    for pfn in pfn_subkeys {
        let pfn_path = format!(r"{SYSTEM_APP_DATA_ROOT}\{pfn}");
        for task_id in list_registry_subkeys(&pfn_path) {
            let task_key = format!(r"{pfn_path}\{task_id}");
            // Windows Task Manager only lists subkeys that contain a `State` DWORD value
            let Some(state) = read_registry_u32(&task_key, "State") else {
                continue;
            };
            // State: 2 = Enabled, 4 = EnabledByPolicy, 0/1/3/5 = Disabled
            let enabled = state == 2 || state == 4;

            let meta = appx_map.get(&pfn.to_lowercase());
            let display_name = meta
                .map(|m| m.display_name.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| prettify_pfn(&pfn, &task_id));
            let publisher = meta.map(|m| m.publisher.clone()).unwrap_or_default();
            let install_location = meta.map(|m| m.install_location.clone()).unwrap_or_default();
            let icon_path = meta.map(|m| m.icon_path.clone()).unwrap_or_default();

            out.push(StartupItem {
                id: task_key.clone(),
                name: task_id.clone(),
                display_name,
                publisher,
                command: format!("Packaged Startup Task: {task_id} ({pfn})"),
                executable_path: install_location,
                icon_path,
                location: task_key.clone(),
                startup_approved_key: task_key,
                source: StartupSource::StoreAppStartupTask,
                enabled,
                can_delete: false,
            });
        }
    }

    out
}

fn prettify_pfn(pfn: &str, task_id: &str) -> String {
    let base = pfn.split('_').next().unwrap_or(pfn);
    let short = base.rsplit('.').next().unwrap_or(base);
    if !short.is_empty() && short.len() >= 3 {
        short.to_string()
    } else if !task_id.is_empty() {
        task_id.to_string()
    } else {
        base.to_string()
    }
}

fn load_appx_package_family_metadata() -> HashMap<String, AppxPackageMeta> {
    #[cfg(not(windows))]
    {
        HashMap::new()
    }
    #[cfg(windows)]
    {
        use serde::Deserialize;
        use std::process::Command;

        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct RawPkg {
            name: Option<String>,
            package_family_name: Option<String>,
            publisher: Option<String>,
            install_location: Option<String>,
        }

        let script = "Get-AppxPackage | Select-Object Name,PackageFamilyName,Publisher,InstallLocation | ConvertTo-Json -Compress";
        let Ok(output) = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
        else {
            return HashMap::new();
        };
        if !output.status.success() {
            return HashMap::new();
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let trimmed = stdout.trim();
        let list: Vec<RawPkg> = if trimmed.starts_with('[') {
            serde_json::from_str(trimmed).unwrap_or_default()
        } else if trimmed.starts_with('{') {
            serde_json::from_str::<RawPkg>(trimmed)
                .map(|x| vec![x])
                .unwrap_or_default()
        } else {
            Vec::new()
        };

        let mut map = HashMap::new();
        for pkg in list {
            let Some(pfn) = pkg.package_family_name.filter(|s| !s.is_empty()) else {
                continue;
            };
            let install_location = pkg.install_location.unwrap_or_default();
            let icon_path = resolve_appx_logo_path(&install_location).unwrap_or_default();
            let manifest_name = read_appx_manifest_display_name(&install_location);
            let fallback_name = pkg
                .name
                .as_deref()
                .map(|n| n.rsplit('.').next().unwrap_or(n).to_string())
                .unwrap_or_else(|| pfn.clone());
            let display_name = manifest_name.unwrap_or(fallback_name);
            let publisher = extract_cn(pkg.publisher.as_deref().unwrap_or(""));

            map.insert(
                pfn.to_lowercase(),
                AppxPackageMeta {
                    display_name,
                    publisher,
                    install_location,
                    icon_path,
                },
            );
        }
        map
    }
}

#[cfg(windows)]
fn read_appx_manifest_display_name(install_location: &str) -> Option<String> {
    if install_location.trim().is_empty() {
        return None;
    }
    let xml = fs::read_to_string(Path::new(install_location).join("AppxManifest.xml")).ok()?;
    let open = "<DisplayName>";
    let close = "</DisplayName>";
    let start = xml.find(open)? + open.len();
    let end = xml[start..].find(close)?;
    let val = xml[start..start + end].trim();
    if val.is_empty() || val.starts_with("ms-resource:") {
        None
    } else {
        Some(val.to_string())
    }
}

#[cfg(windows)]
fn extract_cn(raw: &str) -> String {
    for part in raw.split(',') {
        let p = part.trim();
        if let Some(rest) = p.strip_prefix("CN=") {
            return rest.trim().to_string();
        }
    }
    raw.trim().to_string()
}

/// Enables or disables a startup entry in Windows Task Manager format.
pub fn set_startup_item_enabled(item: &StartupItem, enabled: bool) -> Result<String, String> {
    match item.source {
        StartupSource::StoreAppStartupTask => {
            let state: u32 = if enabled { 2 } else { 0 };
            write_registry_u32(&item.location, "State", state)?;
            if enabled {
                let _ = write_registry_u32(&item.location, "UserEnabledStartupOnce", 1);
            }
            Ok(format!(
                "{} startup task '{}'.",
                if enabled { "Enabled" } else { "Disabled" },
                if item.display_name.is_empty() {
                    &item.name
                } else {
                    &item.display_name
                }
            ))
        }
        _ => {
            if item.startup_approved_key.is_empty() {
                return Err("This startup type (RunOnce) does not support disabling without deletion.".to_string());
            }
            // 12-byte StartupApproved binary format read by Windows Explorer & Task Manager
            let bytes: [u8; 12] = if enabled {
                [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
            } else {
                // Disabled marker (0x03) + non-zero timestamp bytes
                [0x03, 0, 0, 0, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
            };
            write_registry_binary(&item.startup_approved_key, &item.name, &bytes)?;
            Ok(format!(
                "{} '{}'.",
                if enabled { "Enabled" } else { "Disabled" },
                if item.display_name.is_empty() {
                    &item.name
                } else {
                    &item.display_name
                }
            ))
        }
    }
}

pub fn delete_startup_item(item: &StartupItem) -> Result<String, String> {
    if item.source == StartupSource::StoreAppStartupTask {
        return set_startup_item_enabled(item, false);
    }
    if item.location.starts_with("HKEY_") {
        delete_registry_value(&item.location, &item.name)?;
        Ok(format!(
            "Deleted startup entry '{}' from {}.",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prettifies_package_family_names() {
        assert_eq!(
            prettify_pfn("Microsoft.WindowsTerminal_8wekyb3d8bbwe", "StartTask"),
            "WindowsTerminal"
        );
    }
}
