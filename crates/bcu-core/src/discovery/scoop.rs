//! Native Rust Scoop package discovery factory.

use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

use crate::classifier::enrich_entry;
use crate::model::{AppEntry, MachineType, UninstallerType};

#[derive(Debug, Deserialize)]
struct ScoopConfig {
    root_path: Option<String>,
    global_path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ScoopManifest {
    version: Option<String>,
    description: Option<String>,
    homepage: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ScoopInstall {
    architecture: Option<String>,
    bucket: Option<String>,
}

pub fn scan_scoop_apps() -> Vec<AppEntry> {
    let user_profile = std::env::var("USERPROFILE").unwrap_or_default();
    let program_data = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into());

    let mut user_root = std::env::var("SCOOP")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&user_profile).join("scoop"));

    let mut global_root = std::env::var("SCOOP_GLOBAL")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&program_data).join("scoop"));

    // Respect Scoop config.json overrides
    let config_candidates = [
        user_root.join("config.json"),
        PathBuf::from(&user_profile)
            .join(".config")
            .join("scoop")
            .join("config.json"),
    ];
    for cfg_path in config_candidates {
        if let Ok(text) = fs::read_to_string(&cfg_path) {
            if let Ok(cfg) = serde_json::from_str::<ScoopConfig>(&text) {
                if let Some(rp) = cfg.root_path.filter(|s| !s.is_empty()) {
                    user_root = PathBuf::from(rp);
                }
                if let Some(gp) = cfg.global_path.filter(|s| !s.is_empty()) {
                    global_root = PathBuf::from(gp);
                }
                break;
            }
        }
    }

    let mut apps = Vec::new();
    scan_scoop_root(&user_root, false, &mut apps);
    scan_scoop_root(&global_root, true, &mut apps);
    apps
}

fn scan_scoop_root(root: &Path, is_global: bool, out: &mut Vec<AppEntry>) {
    let apps_dir = root.join("apps");
    let Ok(entries) = fs::read_dir(&apps_dir) else {
        return;
    };

    for dir_entry in entries.flatten() {
        let app_dir = dir_entry.path();
        if !app_dir.is_dir() {
            continue;
        }
        let Some(name) = app_dir.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.eq_ignore_ascii_case("scoop") {
            continue;
        }

        let current_dir = app_dir.join("current");
        let manifest: Option<ScoopManifest> = fs::read_to_string(current_dir.join("manifest.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());
        let install: Option<ScoopInstall> = fs::read_to_string(current_dir.join("install.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());

        let arch = match install.as_ref().and_then(|i| i.architecture.as_deref()) {
            Some("64bit") => MachineType::X64,
            Some("32bit") => MachineType::X86,
            Some("arm64") => MachineType::Arm64,
            _ => MachineType::Unknown,
        };
        let bucket = install
            .as_ref()
            .and_then(|i| i.bucket.clone())
            .unwrap_or_else(|| "scoop".to_string());

        let global_flag = if is_global { " --global" } else { "" };
        let cmd = format!(
            "powershell.exe -NoProfile -NonInteractive -Command \"scoop uninstall {name}{global_flag}\""
        );

        let mut entry = AppEntry {
            display_name: name.to_string(),
            publisher: format!("Scoop ({bucket})"),
            display_version: manifest
                .as_ref()
                .and_then(|m| m.version.clone())
                .unwrap_or_default(),
            comment: manifest
                .as_ref()
                .and_then(|m| m.description.clone())
                .unwrap_or_default(),
            about_url: manifest
                .as_ref()
                .and_then(|m| m.homepage.clone())
                .unwrap_or_default(),
            install_location: app_dir.to_string_lossy().into_owned(),
            uninstall_string: cmd.clone(),
            quiet_uninstall_string: cmd,
            uninstaller_kind: UninstallerType::Scoop,
            architecture: arch,
            rating_id: format!("Scoop {name}"),
            source_factory: "Scoop".to_string(),
            ..Default::default()
        };
        enrich_entry(&mut entry);
        out.push(entry);
    }
}
