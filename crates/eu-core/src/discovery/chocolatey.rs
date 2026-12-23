//! Native Rust Chocolatey package discovery factory (reads `.nuspec` metadata directly).

use std::fs;
use std::path::{Path, PathBuf};

use crate::classifier::enrich_entry;
use crate::model::{AppEntry, UninstallerType};

pub fn scan_chocolatey_apps() -> Vec<AppEntry> {
    let choco_root = std::env::var("ChocolateyInstall")
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData\chocolatey"));

    let lib_dir = choco_root.join("lib");
    let Ok(entries) = fs::read_dir(&lib_dir) else {
        return Vec::new();
    };

    let choco_exe = if choco_root.join("bin").join("choco.exe").exists() {
        choco_root.join("bin").join("choco.exe")
    } else {
        choco_root.join("choco.exe")
    };
    let choco_bin = choco_exe.to_string_lossy().into_owned();

    let mut apps = Vec::new();
    for dir_entry in entries.flatten() {
        let pkg_dir = dir_entry.path();
        if !pkg_dir.is_dir() {
            continue;
        }
        let Some(pkg_id) = pkg_dir.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let nuspec_path = find_nuspec(&pkg_dir);
        let xml = nuspec_path
            .as_deref()
            .and_then(|p| fs::read_to_string(p).ok())
            .unwrap_or_default();

        let title = extract_xml_tag(&xml, "title")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| pkg_id.to_string());
        let version = extract_xml_tag(&xml, "version").unwrap_or_default();
        let authors = extract_xml_tag(&xml, "authors")
            .or_else(|| extract_xml_tag(&xml, "owners"))
            .unwrap_or_else(|| "Chocolatey".to_string());
        let summary = extract_xml_tag(&xml, "summary")
            .or_else(|| extract_xml_tag(&xml, "description"))
            .unwrap_or_default();
        let about_url = extract_xml_tag(&xml, "projectUrl")
            .or_else(|| extract_xml_tag(&xml, "packageSourceUrl"))
            .unwrap_or_default();

        let cmd = format!("\"{choco_bin}\" uninstall {pkg_id} -y -r");
        let mut entry = AppEntry {
            display_name: title,
            publisher: authors,
            display_version: version,
            comment: summary,
            about_url,
            install_location: pkg_dir.to_string_lossy().into_owned(),
            uninstall_string: cmd.clone(),
            quiet_uninstall_string: cmd,
            uninstaller_kind: UninstallerType::Chocolatey,
            rating_id: format!("Choco {pkg_id}"),
            source_factory: "Chocolatey".to_string(),
            ..Default::default()
        };
        enrich_entry(&mut entry);
        apps.push(entry);
    }

    apps
}

fn find_nuspec(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if p.extension()
            .and_then(|s| s.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("nuspec"))
        {
            return Some(p);
        }
    }
    None
}

pub fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)?;
    let val = xml[start..start + end].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_nuspec_fields() {
        let xml = r#"<metadata><id>git</id><version>2.45.0</version><title>Git</title><authors>Git Dev</authors></metadata>"#;
        assert_eq!(extract_xml_tag(xml, "title").as_deref(), Some("Git"));
        assert_eq!(extract_xml_tag(xml, "version").as_deref(), Some("2.45.0"));
    }
}
