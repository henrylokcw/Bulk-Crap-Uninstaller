//! Windows Registry application discovery factory (HKLM & HKCU, 64-bit & Wow6432Node).

use crate::classifier::{detect_uninstaller_type, enrich_entry, extract_guid};
use crate::model::{AppEntry, MachineType, UninstallerType};
use crate::platform::{
    list_registry_subkeys, list_registry_values, read_registry_string, read_registry_u32,
};

const UNINSTALL_ROOTS: &[(&str, MachineType)] = &[
    (
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        MachineType::X64,
    ),
    (
        r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        MachineType::X64,
    ),
    (
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Wow6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        MachineType::X86,
    ),
    (
        r"HKEY_CURRENT_USER\SOFTWARE\Wow6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        MachineType::X86,
    ),
];

pub fn scan_registry_apps() -> Vec<AppEntry> {
    let mut results = Vec::new();
    for &(root_path, arch) in UNINSTALL_ROOTS {
        for subkey_name in list_registry_subkeys(root_path) {
            let full_path = format!(r"{root_path}\{subkey_name}");
            if let Some(entry) = parse_registry_app(&full_path, &subkey_name, arch) {
                results.push(entry);
            }
        }
    }
    results
}

fn parse_registry_app(full_path: &str, key_name: &str, arch: MachineType) -> Option<AppEntry> {
    let values = list_registry_values(full_path);

    let display_name = read_registry_string(full_path, "DisplayName").unwrap_or_default();
    let publisher = read_registry_string(full_path, "Publisher").unwrap_or_default();

    let quiet_uninstall = read_fuzzy_value(full_path, &values, "QuietUninstallString");
    let uninstall = read_fuzzy_value(full_path, &values, "UninstallString")
        .or_else(|| quiet_uninstall.clone())
        .unwrap_or_default();
    let quiet_uninstall = quiet_uninstall.unwrap_or_default();

    // Skip empty/meaningless keys (same guard as BCUninstaller RegistryFactory)
    if display_name.trim().is_empty()
        && publisher.trim().is_empty()
        && uninstall.trim().is_empty()
        && quiet_uninstall.trim().is_empty()
    {
        return None;
    }

    let comment = read_registry_string(full_path, "Comments")
        .or_else(|| read_registry_string(full_path, "Comment"))
        .unwrap_or_default();
    let display_version = read_registry_string(full_path, "DisplayVersion").unwrap_or_default();
    let parent_key_name = read_registry_string(full_path, "ParentKeyName").unwrap_or_default();
    let modify_path = read_registry_string(full_path, "ModifyPath").unwrap_or_default();
    let install_location = read_registry_string(full_path, "InstallLocation").unwrap_or_default();
    let install_source = read_registry_string(full_path, "InstallSource").unwrap_or_default();
    let display_icon = read_registry_string(full_path, "DisplayIcon").unwrap_or_default();
    let about_url = ["URLInfoAbout", "URLUpdateInfo", "HelpLink"]
        .iter()
        .find_map(|k| read_registry_string(full_path, k).filter(|s| s.contains('.')))
        .unwrap_or_default();

    let system_component = read_registry_u32(full_path, "SystemComponent").unwrap_or(0) != 0;
    let is_protected = read_registry_u32(full_path, "NoRemove").unwrap_or(0) != 0;
    let is_windows_installer = read_registry_u32(full_path, "WindowsInstaller").unwrap_or(0) != 0;
    let estimated_size_kb = read_registry_u32(full_path, "EstimatedSize").unwrap_or(0) as u64;

    let install_date = read_registry_string(full_path, "InstallDate")
        .and_then(|s| parse_install_date(&s));

    let release_type = read_registry_string(full_path, "ReleaseType").unwrap_or_default();
    let is_update = !parent_key_name.is_empty()
        || release_type.to_lowercase().contains("update")
        || release_type.to_lowercase().contains("hotfix")
        || is_kb_name(key_name);

    let bundle_provider_key = read_registry_string(full_path, "BundleProviderKey")
        .and_then(|s| extract_guid(&s))
        .or_else(|| extract_guid(key_name))
        .or_else(|| extract_guid(&uninstall));

    let has_inno_values = values.iter().any(|v| v.name.contains("Inno Setup:"));
    let uninstaller_kind = if is_windows_installer {
        UninstallerType::Msiexec
    } else if has_inno_values {
        UninstallerType::InnoSetup
    } else if key_name.starts_with("Steam App ") {
        UninstallerType::Steam
    } else {
        detect_uninstaller_type(&uninstall)
    };

    let mut entry = AppEntry {
        display_name,
        publisher,
        display_version,
        comment,
        about_url,
        install_location,
        install_source,
        install_date,
        estimated_size_kb,
        uninstall_string: uninstall,
        quiet_uninstall_string: quiet_uninstall,
        modify_path,
        display_icon,
        registry_path: full_path.to_string(),
        registry_key_name: key_name.to_string(),
        parent_key_name,
        bundle_provider_key,
        uninstaller_kind,
        architecture: arch,
        is_registered: true,
        is_protected,
        system_component,
        is_update,
        rating_id: key_name.to_string(),
        source_factory: "Registry".to_string(),
        ..Default::default()
    };

    enrich_entry(&mut entry);
    Some(entry)
}

fn read_fuzzy_value(
    full_path: &str,
    values: &[crate::platform::RegValueEntry],
    prefix: &str,
) -> Option<String> {
    if let Some(exact) = read_registry_string(full_path, prefix).filter(|s| !s.trim().is_empty()) {
        return Some(exact);
    }
    let prefix_lower = prefix.to_lowercase();
    values.iter().find_map(|v| {
        if v.name.to_lowercase().starts_with(&prefix_lower) {
            v.string_value.clone().filter(|s| !s.trim().is_empty())
        } else {
            None
        }
    })
}

pub fn parse_install_date(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 8 {
        return None;
    }
    let y: u32 = digits[0..4].parse().ok()?;
    let m: u32 = digits[4..6].parse().ok()?;
    let d: u32 = digits[6..8].parse().ok()?;
    if (1990..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
        return Some(format!("{y:04}-{m:02}-{d:02}"));
    }
    // Fallback for YYYYDDMM
    if (1990..=2100).contains(&y) && (1..=12).contains(&d) && (1..=31).contains(&m) {
        return Some(format!("{y:04}-{d:02}-{m:02}"));
    }
    None
}

fn is_kb_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() > 6
        && name.starts_with("KB")
        && bytes[2].is_ascii_digit()
        && bytes[bytes.len() - 1].is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_and_swapped_install_dates() {
        assert_eq!(parse_install_date("20250419").as_deref(), Some("2025-04-19"));
        assert_eq!(parse_install_date("20252803").as_deref(), Some("2025-03-28"));
        assert_eq!(parse_install_date("invalid"), None);
    }
}
