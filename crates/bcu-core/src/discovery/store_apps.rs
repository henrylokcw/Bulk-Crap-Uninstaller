//! Microsoft Store / UWP / Appx application discovery factory.

use serde::Deserialize;
#[cfg(windows)]
use std::process::Command;

use crate::classifier::enrich_entry;
use crate::model::{AppEntry, MachineType, UninstallerType};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawAppxPackage {
    name: Option<String>,
    package_full_name: Option<String>,
    publisher: Option<String>,
    version: Option<String>,
    install_location: Option<String>,
    non_removable: Option<bool>,
    is_framework: Option<bool>,
    architecture: Option<serde_json::Value>,
}

pub fn scan_store_apps() -> Vec<AppEntry> {
    #[cfg(not(windows))]
    {
        Vec::new()
    }
    #[cfg(windows)]
    {
        let script = "Get-AppxPackage | Select-Object Name,PackageFullName,Publisher,Version,InstallLocation,NonRemovable,IsFramework,Architecture | ConvertTo-Json -Compress";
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
        parse_appx_json(&stdout)
    }
}

pub fn parse_appx_json(json_str: &str) -> Vec<AppEntry> {
    let trimmed = json_str.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let packages: Vec<RawAppxPackage> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).unwrap_or_default()
    } else if trimmed.starts_with('{') {
        serde_json::from_str::<RawAppxPackage>(trimmed)
            .map(|p| vec![p])
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut apps = Vec::new();
    for pkg in packages {
        if pkg.is_framework.unwrap_or(false) {
            continue;
        }
        let Some(full_name) = pkg.package_full_name.filter(|s| !s.is_empty()) else {
            continue;
        };
        let raw_name = pkg.name.unwrap_or_else(|| full_name.clone());
        let display_name = prettify_store_name(&raw_name);
        let publisher = clean_publisher_cn(pkg.publisher.as_deref().unwrap_or(""));
        let non_removable = pkg.non_removable.unwrap_or(false);
        let arch = match pkg.architecture.as_ref().and_then(|v| v.as_u64()) {
            Some(0) => MachineType::X86,
            Some(9) => MachineType::X64,
            Some(12) => MachineType::Arm64,
            _ => MachineType::Unknown,
        };

        let escaped = full_name.replace('\'', "''");
        let cmd = format!(
            "powershell.exe -NoProfile -NonInteractive -Command \"Remove-AppxPackage -Package '{escaped}'\""
        );

        let mut entry = AppEntry {
            display_name,
            publisher,
            display_version: pkg.version.unwrap_or_default(),
            install_location: pkg.install_location.unwrap_or_default(),
            uninstall_string: cmd.clone(),
            quiet_uninstall_string: cmd,
            registry_key_name: full_name.clone(),
            uninstaller_kind: UninstallerType::StoreApp,
            architecture: arch,
            is_protected: non_removable,
            system_component: non_removable,
            is_store_app: true,
            rating_id: raw_name,
            source_factory: "Microsoft Store".to_string(),
            ..Default::default()
        };
        enrich_entry(&mut entry);
        apps.push(entry);
    }
    apps
}

fn prettify_store_name(raw: &str) -> String {
    if let Some(after_dot) = raw.rsplit('.').next() {
        if after_dot.len() >= 3 && !raw.starts_with("Microsoft.Windows") {
            return after_dot.to_string();
        }
    }
    raw.to_string()
}

fn clean_publisher_cn(raw: &str) -> String {
    for part in raw.split(',') {
        let p = part.trim();
        if let Some(rest) = p.strip_prefix("CN=") {
            return rest.trim().to_string();
        }
    }
    raw.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_appx_json_and_skips_frameworks() {
        let sample = r#"[
            {"Name":"Microsoft.WindowsCalculator","PackageFullName":"Microsoft.WindowsCalculator_11.2405.0.0_x64__8wekyb3d8bbwe","Publisher":"CN=Microsoft Corporation, O=Microsoft","Version":"11.2405.0.0","InstallLocation":"C:\\Program Files\\WindowsApps\\Calc","NonRemovable":false,"IsFramework":false,"Architecture":9},
            {"Name":"Microsoft.VCLibs","PackageFullName":"Microsoft.VCLibs_14.0","Publisher":"CN=Microsoft","Version":"14.0","InstallLocation":"","NonRemovable":false,"IsFramework":true,"Architecture":9}
        ]"#;
        let apps = parse_appx_json(sample);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].publisher, "Microsoft Corporation");
        assert!(apps[0].is_store_app);
        assert_eq!(apps[0].architecture, MachineType::X64);
    }
}
