//! Native Rust Steam game discovery factory (parses libraryfolders.vdf and appmanifest_*.acf).

use std::fs;
use std::path::{Path, PathBuf};

use crate::classifier::enrich_entry;
use crate::model::{AppEntry, MachineType, UninstallerType};
use crate::platform::read_registry_string;

pub fn scan_steam_apps() -> Vec<AppEntry> {
    let Some(steam_root) = find_steam_root() else {
        return Vec::new();
    };
    let mut library_paths = vec![steam_root.clone()];

    let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(content) = fs::read_to_string(&vdf_path) {
        for extra in parse_library_folders_vdf(&content) {
            let pb = PathBuf::from(extra);
            if !library_paths.iter().any(|p| p.eq_ignore_ascii_case_path(&pb)) {
                library_paths.push(pb);
            }
        }
    }

    let mut apps = Vec::new();
    for lib in library_paths {
        let steamapps = lib.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else {
            continue;
        };
        for dir_entry in entries.flatten() {
            let path = dir_entry.path();
            let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if fname.starts_with("appmanifest_") && fname.ends_with(".acf") {
                if let Ok(acf_text) = fs::read_to_string(&path) {
                    if let Some(mut app) = parse_appmanifest(&acf_text, &steamapps) {
                        if app.display_icon.is_empty() {
                            if let Some(appid) = app.registry_key_name.strip_prefix("Steam App ") {
                                let icon_jpg = steam_root
                                    .join("appcache")
                                    .join("librarycache")
                                    .join(format!("{appid}_icon.jpg"));
                                if icon_jpg.is_file() {
                                    app.display_icon = icon_jpg.to_string_lossy().into_owned();
                                }
                            }
                        }
                        apps.push(app);
                    }
                }
            }
        }
    }
    apps
}

trait PathEqExt {
    fn eq_ignore_ascii_case_path(&self, other: &Path) -> bool;
}
impl PathEqExt for PathBuf {
    fn eq_ignore_ascii_case_path(&self, other: &Path) -> bool {
        self.to_string_lossy()
            .eq_ignore_ascii_case(&other.to_string_lossy())
    }
}

fn find_steam_root() -> Option<PathBuf> {
    let candidates = [
        read_registry_string(r"HKEY_CURRENT_USER\Software\Valve\Steam", "SteamPath"),
        read_registry_string(r"HKEY_LOCAL_MACHINE\SOFTWARE\Wow6432Node\Valve\Steam", "InstallPath"),
        read_registry_string(r"HKEY_LOCAL_MACHINE\SOFTWARE\Valve\Steam", "InstallPath"),
    ];
    for c in candidates.into_iter().flatten() {
        let p = PathBuf::from(c.replace('/', "\\"));
        if p.exists() {
            return Some(p);
        }
    }
    None
}

pub fn parse_library_folders_vdf(content: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        let tokens = extract_quoted_tokens(trimmed);
        for pair in tokens.windows(2) {
            if pair[0].eq_ignore_ascii_case("path") {
                let unescaped = pair[1].replace("\\\\", "\\");
                if !unescaped.is_empty() {
                    paths.push(unescaped);
                }
            }
        }
    }
    paths
}

pub fn parse_appmanifest(content: &str, steamapps_dir: &Path) -> Option<AppEntry> {
    let mut appid = String::new();
    let mut name = String::new();
    let mut installdir = String::new();
    let mut size_on_disk: u64 = 0;

    for line in content.lines() {
        let tokens = extract_quoted_tokens(line.trim());
        if tokens.len() >= 2 {
            match tokens[0].to_lowercase().as_str() {
                "appid" => appid = tokens[1].clone(),
                "name" => name = tokens[1].clone(),
                "installdir" => installdir = tokens[1].clone(),
                "sizeondisk" => size_on_disk = tokens[1].parse().unwrap_or(0),
                _ => {}
            }
        }
    }

    if appid.is_empty() || name.is_empty() {
        return None;
    }

    let install_location = if !installdir.is_empty() {
        steamapps_dir
            .join("common")
            .join(&installdir)
            .to_string_lossy()
            .into_owned()
    } else {
        String::new()
    };

    let mut entry = AppEntry {
        display_name: name,
        publisher: "Steam".to_string(),
        install_location,
        estimated_size_kb: size_on_disk / 1024,
        uninstall_string: format!("steam://uninstall/{appid}"),
        quiet_uninstall_string: String::new(),
        registry_key_name: format!("Steam App {appid}"),
        uninstaller_kind: UninstallerType::Steam,
        architecture: MachineType::Unknown,
        is_registered: false,
        rating_id: format!("Steam App {appid}"),
        source_factory: "Steam".to_string(),
        about_url: format!("https://store.steampowered.com/app/{appid}/"),
        ..Default::default()
    };
    enrich_entry(&mut entry);
    Some(entry)
}

fn extract_quoted_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '"' {
            let mut tok = String::new();
            while let Some(c) = chars.next() {
                if c == '"' {
                    break;
                }
                if c == '\\' {
                    if let Some(&next) = chars.peek() {
                        if next == '"' || next == '\\' {
                            tok.push(chars.next().unwrap());
                            continue;
                        }
                    }
                }
                tok.push(c);
            }
            tokens.push(tok);
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vdf_and_acf() {
        let vdf = r#"
        "libraryfolders"
        {
            "0" { "path" "C:\\Program Files (x86)\\Steam" }
            "1" { "path" "D:\\SteamLibrary" }
        }
        "#;
        let libs = parse_library_folders_vdf(vdf);
        assert_eq!(libs.len(), 2);
        assert_eq!(libs[1], r"D:\SteamLibrary");

        let acf = r#"
        "AppState"
        {
            "appid" "440"
            "name" "Team Fortress 2"
            "installdir" "Team Fortress 2"
            "SizeOnDisk" "25165824000"
        }
        "#;
        let entry = parse_appmanifest(acf, Path::new(r"D:\SteamLibrary\steamapps")).unwrap();
        assert_eq!(entry.display_name, "Team Fortress 2");
        assert_eq!(entry.uninstall_string, "steam://uninstall/440");
        assert_eq!(entry.uninstaller_kind, UninstallerType::Steam);
    }
}
