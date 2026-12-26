//! Registry leftover scanners ported from BCUninstaller:
//! - UninstallerKeySearcher
//! - SoftwareRegKeyScanner (+ VirtualStore & Wow6432Node cross-hive scan)
//! - AppCompatFlagScanner
//! - UserAssistScanner (with ROT13 decoding)
//! - FirewallRuleScanner
//! - RegisteredApplicationsFinder

use std::collections::HashSet;

use crate::confidence::{generate_confidence, records, test_for_similar_names};
use crate::model::{AppEntry, ConfidenceCollection, JunkItem, JunkKind};
use crate::platform::{
    expand_env_vars, list_registry_subkeys, list_registry_values, registry_key_exists,
};
use crate::safety::{
    is_blacklisted_registry_key, normalize_path, path_leaf_name, path_parent, paths_equal,
    sub_path_is_inside_base_path,
};

const SOFTWARE_REG_KEYS: &[&str] = &[
    r"HKEY_LOCAL_MACHINE\SOFTWARE",
    r"HKEY_CURRENT_USER\SOFTWARE",
    r"HKEY_LOCAL_MACHINE\SOFTWARE\Wow6432Node",
    r"HKEY_CURRENT_USER\SOFTWARE\Wow6432Node",
    r"HKEY_CURRENT_USER\SOFTWARE\Classes\VirtualStore\MACHINE\SOFTWARE",
    r"HKEY_CURRENT_USER\SOFTWARE\Classes\VirtualStore\MACHINE\SOFTWARE\Wow6432Node",
    r"HKEY_LOCAL_MACHINE\SOFTWARE\Classes\VirtualStore\MACHINE\SOFTWARE",
    r"HKEY_LOCAL_MACHINE\SOFTWARE\Classes\VirtualStore\MACHINE\SOFTWARE\Wow6432Node",
];

const INSTALL_DIR_VALUE_NAMES: &[&str] = &[
    "InstallDir",
    "Install_Dir",
    "Install Directory",
    "InstDir",
    "ApplicationPath",
    "Install folder",
    "Last Stable Install Path",
    "TARGETDIR",
    "JavaHome",
];

const EXE_PATH_VALUE_NAMES: &[&str] = &["exe64", "exe32", "Executable", "PathToExe", "ExePath"];

const EXE_OR_DIR_VALUE_NAMES: &[&str] = &["Path", "Path64", "pth", "PlayerPath", "AppPath"];

const USER_ASSIST_GUIDS: &[&str] = &[
    "{75048700-EF1F-11D0-9888-006097DEACF9}",
    "{5E6AB780-7743-11CF-A12B-00AA004AE837}",
    "{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}",
    "{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}",
];

pub fn scan_registry_junk(target: &AppEntry, all_apps: &[AppEntry]) -> Vec<JunkItem> {
    let mut results = Vec::new();
    results.extend(scan_uninstaller_key(target));
    results.extend(scan_software_keys(target, all_apps));
    results.extend(scan_appcompat_flags(target));
    results.extend(scan_user_assist(target));
    results.extend(scan_firewall_rules(target));
    results.extend(scan_registered_applications(target));
    results
}

/// 1. UninstallerKeySearcher: checks if the app's own Uninstall key is still lingering
fn scan_uninstaller_key(target: &AppEntry) -> Vec<JunkItem> {
    if target.registry_path.trim().is_empty() || !registry_key_exists(&target.registry_path) {
        return Vec::new();
    }
    let mut conf = ConfidenceCollection::new();
    conf.add(records::is_uninstaller_registry_key());
    vec![JunkItem::new(
        JunkKind::RegistryKey,
        "Uninstaller Registry Key",
        target.registry_path.clone(),
        None,
        target.registry_path.clone(),
        target.display_name.clone(),
        0,
        conf,
    )]
}

/// 2. SoftwareRegKeyScanner
fn scan_software_keys(target: &AppEntry, all_apps: &[AppEntry]) -> Vec<JunkItem> {
    let empty_known = HashSet::new();
    let mut found = Vec::new();

    for &root in SOFTWARE_REG_KEYS {
        if registry_key_exists(root) {
            scan_reg_recursive(root, -1, target, all_apps, &empty_known, &mut found);
        }
    }

    // Cross-hive scan for matching paths (HKLM <-> HKCU <-> Wow6432Node)
    let related = scan_related_keys(&found, target);
    found.extend(related);
    found
}

fn scan_reg_recursive(
    key_path: &str,
    level: i32,
    target: &AppEntry,
    all_apps: &[AppEntry],
    known_folders: &HashSet<String>,
    out: &mut Vec<JunkItem>,
) {
    let mut added_here: Vec<(JunkItem, String)> = Vec::new();

    if level >= 0 {
        let key_name = path_leaf_name(key_path);
        let parent_dir = path_parent(key_path);
        let mut conf_parts =
            generate_confidence(&key_name, Some(&parent_dir), level, target, known_folders);

        if !target.install_location.is_empty() && key_values_reference_install(key_path, &target.install_location) {
            conf_parts.push(records::explicit_connection());
        }

        if !conf_parts.is_empty() {
            let mut conf = ConfidenceCollection::new();
            conf.add_range(conf_parts);
            added_here.push((
                JunkItem::new(
                    JunkKind::RegistryKey,
                    "Registry",
                    key_path.to_string(),
                    None,
                    key_path.to_string(),
                    target.display_name.clone(),
                    0,
                    conf,
                ),
                key_name,
            ));
        }
    }

    if level <= 1 {
        for sub_name in list_registry_subkeys(key_path) {
            if is_blacklisted_registry_key(&sub_name) {
                continue;
            }
            let sub_full = format!(r"{key_path}\{sub_name}");
            scan_reg_recursive(&sub_full, level + 1, target, all_apps, known_folders, out);
        }
    }

    test_for_similar_names(target, all_apps, &mut added_here);
    for (item, _) in added_here {
        out.push(item);
    }
}

fn key_values_reference_install(key_path: &str, install_loc: &str) -> bool {
    for val in list_registry_values(key_path) {
        let Some(ref str_val) = val.string_value else {
            continue;
        };
        if str_val.trim().is_empty() {
            continue;
        }
        let expanded = expand_env_vars(str_val);
        if INSTALL_DIR_VALUE_NAMES
            .iter()
            .any(|n| n.eq_ignore_ascii_case(&val.name))
        {
            if sub_path_is_inside_base_path(install_loc, &expanded, true) {
                return true;
            }
        } else if EXE_PATH_VALUE_NAMES
            .iter()
            .any(|n| n.eq_ignore_ascii_case(&val.name))
        {
            if sub_path_is_inside_base_path(install_loc, &path_parent(&expanded), true) {
                return true;
            }
        } else if EXE_OR_DIR_VALUE_NAMES
            .iter()
            .any(|n| n.eq_ignore_ascii_case(&val.name))
            || val.name.is_empty()
        {
            if sub_path_is_inside_base_path(install_loc, &expanded, true)
                || sub_path_is_inside_base_path(install_loc, &path_parent(&expanded), true)
            {
                return true;
            }
        }
    }
    false
}

fn scan_related_keys(found: &[JunkItem], target: &AppEntry) -> Vec<JunkItem> {
    let roots_longest_first = [
        r"HKEY_CURRENT_USER\SOFTWARE\Classes\VirtualStore\MACHINE\SOFTWARE\Wow6432Node",
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Classes\VirtualStore\MACHINE\SOFTWARE\Wow6432Node",
        r"HKEY_CURRENT_USER\SOFTWARE\Classes\VirtualStore\MACHINE\SOFTWARE",
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Classes\VirtualStore\MACHINE\SOFTWARE",
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Wow6432Node",
        r"HKEY_CURRENT_USER\SOFTWARE\Wow6432Node",
        r"HKEY_LOCAL_MACHINE\SOFTWARE",
        r"HKEY_CURRENT_USER\SOFTWARE",
    ];

    let mut extra = Vec::new();
    for item in found {
        let Some(matched_root) = roots_longest_first.iter().find(|r| {
            item.path
                .to_lowercase()
                .starts_with(&format!("{}\\", r.to_lowercase()))
        }) else {
            continue;
        };
        let rel = &item.path[matched_root.len() + 1..];
        for &other_root in SOFTWARE_REG_KEYS {
            if other_root.eq_ignore_ascii_case(matched_root) {
                continue;
            }
            let candidate = format!(r"{other_root}\{rel}");
            if found.iter().any(|x| paths_equal(&x.path, &candidate))
                || extra.iter().any(|x: &JunkItem| paths_equal(&x.path, &candidate))
            {
                continue;
            }
            if registry_key_exists(&candidate) {
                extra.push(JunkItem::new(
                    JunkKind::RegistryKey,
                    "Registry",
                    candidate.clone(),
                    None,
                    candidate,
                    target.display_name.clone(),
                    0,
                    item.confidence.clone(),
                ));
            }
        }
    }
    extra
}

/// 3. AppCompatFlagScanner
fn scan_appcompat_flags(target: &AppEntry) -> Vec<JunkItem> {
    if target.install_location.trim().is_empty() {
        return Vec::new();
    }
    let keys = [
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers",
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Compatibility Assistant\Store",
        r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers",
        r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Compatibility Assistant\Store",
    ];
    let mut out = Vec::new();
    for key_path in keys {
        for val in list_registry_values(key_path) {
            if sub_path_is_inside_base_path(&target.install_location, &val.name, true) {
                let mut conf = ConfidenceCollection::new();
                conf.add(records::explicit_connection());
                out.push(JunkItem::new(
                    JunkKind::RegistryValue,
                    "AppCompat Flags",
                    key_path.to_string(),
                    Some(val.name.clone()),
                    format!(r"{key_path} => {}", val.name),
                    target.display_name.clone(),
                    0,
                    conf,
                ));
            }
        }
    }
    out
}

/// 4. UserAssistScanner (ROT13-encoded execution history in HKCU)
fn scan_user_assist(target: &AppEntry) -> Vec<JunkItem> {
    if target.install_location.trim().is_empty() {
        return Vec::new();
    }
    let install_lower = normalize_path(&target.install_location).to_lowercase();
    let mut out = Vec::new();

    for guid in USER_ASSIST_GUIDS {
        let key_path = format!(
            r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{guid}\Count"
        );
        for val in list_registry_values(&key_path) {
            let decoded = rot13(&val.name);
            let decoded_lower = normalize_path(&decoded).to_lowercase();
            if decoded_lower.starts_with(&install_lower)
                || (!target.display_name_trimmed.is_empty()
                    && target.display_name_trimmed.len() > 4
                    && decoded_lower.contains(&format!(
                        "\\{}\\",
                        target.display_name_trimmed.to_lowercase()
                    )))
            {
                let mut conf = ConfidenceCollection::new();
                conf.add(records::explicit_connection());
                out.push(JunkItem::new(
                    JunkKind::RegistryValue,
                    "UserAssist",
                    key_path.clone(),
                    Some(val.name.clone()),
                    format!(r"{key_path} => {decoded}"),
                    target.display_name.clone(),
                    0,
                    conf,
                ));
            }
        }
    }
    out
}

/// 5. FirewallRuleScanner
fn scan_firewall_rules(target: &AppEntry) -> Vec<JunkItem> {
    if target.install_location.trim().is_empty() {
        return Vec::new();
    }
    const FW_KEY: &str = r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules";
    let mut out = Vec::new();
    for val in list_registry_values(FW_KEY) {
        let Some(ref raw) = val.string_value else {
            continue;
        };
        let lower = raw.to_lowercase();
        let Some(idx) = lower.find("|app=") else {
            continue;
        };
        let start = idx + 5;
        let rest = &raw[start..];
        let end = rest.find('|').unwrap_or(rest.len());
        let app_path = expand_env_vars(&rest[..end]);
        if sub_path_is_inside_base_path(&target.install_location, &app_path, true) {
            let mut conf = ConfidenceCollection::new();
            conf.add(records::explicit_connection());
            out.push(JunkItem::new(
                JunkKind::RegistryValue,
                "Windows Firewall Rules",
                FW_KEY.to_string(),
                Some(val.name.clone()),
                format!(r"{FW_KEY} => {} ({app_path})", val.name),
                target.display_name.clone(),
                0,
                conf,
            ));
        }
    }
    out
}

/// 6. RegisteredApplicationsFinder
fn scan_registered_applications(target: &AppEntry) -> Vec<JunkItem> {
    let empty_known = HashSet::new();
    let keys = [
        r"HKEY_LOCAL_MACHINE\SOFTWARE\RegisteredApplications",
        r"HKEY_CURRENT_USER\SOFTWARE\RegisteredApplications",
    ];
    let mut out = Vec::new();
    for key_path in keys {
        for val in list_registry_values(key_path) {
            let conf_parts = generate_confidence(&val.name, None, 0, target, &empty_known);
            if !conf_parts.is_empty() {
                let mut conf = ConfidenceCollection::new();
                conf.add_range(conf_parts);
                out.push(JunkItem::new(
                    JunkKind::RegistryValue,
                    "Registered Applications",
                    key_path.to_string(),
                    Some(val.name.clone()),
                    format!(r"{key_path} => {}", val.name),
                    target.display_name.clone(),
                    0,
                    conf,
                ));
            }
        }
    }
    out
}

pub fn rot13(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            'a'..='z' => (((c as u8 - b'a') + 13) % 26 + b'a') as char,
            'A'..='Z' => (((c as u8 - b'A') + 13) % 26 + b'A') as char,
            _ => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rot13_roundtrip_matches_userassist() {
        let encoded = rot13(r"C:\Program Files\MyApp\app.exe");
        assert_eq!(rot13(&encoded), r"C:\Program Files\MyApp\app.exe");
    }
}
