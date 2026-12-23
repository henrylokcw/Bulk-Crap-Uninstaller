//! Windows Optional Features & Windows Updates discovery factories.

use serde::Deserialize;
#[cfg(windows)]
use std::process::Command;

use crate::classifier::enrich_entry;
use crate::model::{AppEntry, UninstallerType};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawWinFeature {
    feature_name: Option<String>,
    display_name: Option<String>,
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawHotFix {
    #[serde(rename = "HotFixID")]
    hot_fix_id: Option<String>,
    description: Option<String>,
}

pub fn scan_windows_features() -> Vec<AppEntry> {
    #[cfg(not(windows))]
    {
        Vec::new()
    }
    #[cfg(windows)]
    {
        let script = "Get-WindowsOptionalFeature -Online | Where-Object { $_.State -eq 'Enabled' } | Select-Object FeatureName,DisplayName,Description | ConvertTo-Json -Compress";
        let Ok(output) = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
        else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        parse_windows_features_json(&stdout)
    }
}

pub fn parse_windows_features_json(json_str: &str) -> Vec<AppEntry> {
    let trimmed = json_str.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let items: Vec<RawWinFeature> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else if trimmed.starts_with('{') {
        serde_json::from_str::<RawWinFeature>(trimmed)
            .map(|x| vec![x])
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    items
        .into_iter()
        .filter_map(|f| {
            let fname = f.feature_name?.trim().to_string();
            if fname.is_empty() {
                return None;
            }
            let display = f
                .display_name
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| fname.clone());
            let cmd = format!(
                "dism.exe /Online /Disable-Feature /FeatureName:{fname} /NoRestart"
            );
            let mut entry = AppEntry {
                display_name: display,
                publisher: "Microsoft Corporation".to_string(),
                comment: f.description.unwrap_or_default(),
                uninstall_string: cmd.clone(),
                quiet_uninstall_string: cmd,
                registry_key_name: fname.clone(),
                uninstaller_kind: UninstallerType::WindowsFeature,
                system_component: true,
                rating_id: format!("WinFeature {fname}"),
                source_factory: "Windows Features".to_string(),
                ..Default::default()
            };
            enrich_entry(&mut entry);
            Some(entry)
        })
        .collect()
}

pub fn scan_windows_updates() -> Vec<AppEntry> {
    #[cfg(not(windows))]
    {
        Vec::new()
    }
    #[cfg(windows)]
    {
        let script = "Get-HotFix | Select-Object HotFixID,Description,InstalledOn | ConvertTo-Json -Compress";
        let Ok(output) = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
        else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        parse_hotfix_json(&stdout)
    }
}

pub fn parse_hotfix_json(json_str: &str) -> Vec<AppEntry> {
    let trimmed = json_str.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let items: Vec<RawHotFix> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else if trimmed.starts_with('{') {
        serde_json::from_str::<RawHotFix>(trimmed)
            .map(|x| vec![x])
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    items
        .into_iter()
        .filter_map(|hf| {
            let kb = hf.hot_fix_id?.trim().to_string();
            let kb_num = kb
                .strip_prefix("KB")
                .or_else(|| kb.strip_prefix("kb"))
                .unwrap_or(&kb);
            if kb_num.is_empty() {
                return None;
            }
            let desc = hf.description.unwrap_or_else(|| "Windows Update".to_string());
            let mut entry = AppEntry {
                display_name: format!("{desc} ({kb})"),
                publisher: "Microsoft Corporation".to_string(),
                uninstall_string: format!("wusa.exe /uninstall /kb:{kb_num}"),
                quiet_uninstall_string: format!("wusa.exe /uninstall /kb:{kb_num} /quiet /norestart"),
                registry_key_name: kb.clone(),
                uninstaller_kind: UninstallerType::WindowsUpdate,
                is_update: true,
                rating_id: kb,
                source_factory: "Windows Updates".to_string(),
                ..Default::default()
            };
            enrich_entry(&mut entry);
            Some(entry)
        })
        .collect()
}
