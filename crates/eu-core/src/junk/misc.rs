//! Miscellaneous leftover scanners: ShortcutJunkScanner (.lnk) & StartupJunkScanner.

use std::collections::HashSet;
use std::path::Path;

use crate::confidence::{generate_confidence, records};
use crate::lnk::resolve_lnk_target;
use crate::model::{AppEntry, ConfidenceCollection, JunkItem, JunkKind, UninstallerType};
use crate::platform::SystemPaths;
use crate::safety::{normalize_path, paths_equal, sub_path_is_inside_base_path};
use crate::startup::list_startup_items;

/// Scans Desktop & Start Menu `.lnk` shortcuts pointing to the target app.
pub fn scan_shortcut_junk(
    target: &AppEntry,
    all_apps: &[AppEntry],
    paths: &SystemPaths,
) -> Vec<JunkItem> {
    let mut shortcut_files = Vec::new();
    for (dir_opt, max_depth) in [
        (paths.user_start_programs.as_deref(), 5usize),
        (paths.common_start_programs.as_deref(), 5usize),
        (paths.user_desktop.as_deref(), 1usize),
        (paths.common_desktop.as_deref(), 1usize),
    ] {
        if let Some(dir) = dir_opt {
            for e in walkdir::WalkDir::new(dir)
                .max_depth(max_depth)
                .follow_links(false)
                .into_iter()
                .flatten()
            {
                if e.file_type().is_file()
                    && e.path()
                        .extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
                {
                    shortcut_files.push(e.path().to_path_buf());
                }
            }
        }
    }

    let empty_known = HashSet::new();
    let other_locations: Vec<String> = all_apps
        .iter()
        .filter(|a| a.id != target.id && !a.install_location.is_empty())
        .map(|a| a.install_location.clone())
        .collect();

    let mut out = Vec::new();
    for lnk_path in shortcut_files {
        let Some(lnk_target) = resolve_lnk_target(&lnk_path) else {
            continue;
        };
        if sub_path_is_inside_base_path(&paths.windows_dir, &lnk_target, true)
            || (!paths.self_app_dir.is_empty()
                && sub_path_is_inside_base_path(&paths.self_app_dir, &lnk_target, true))
        {
            continue;
        }

        let mut matched = false;
        let mut conf = ConfidenceCollection::new();

        if !target.install_location.is_empty()
            && sub_path_is_inside_base_path(&target.install_location, &lnk_target, true)
        {
            matched = true;
            conf.add(records::explicit_connection());
            if other_locations
                .iter()
                .any(|o| paths_equal(o, &target.install_location))
            {
                conf.add(records::directory_still_used());
            }
        } else if target.uninstaller_kind == UninstallerType::Steam {
            let digits: String = target
                .registry_key_name
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty()
                && lnk_target.contains(&digits)
                && lnk_target.to_lowercase().contains("steam")
            {
                matched = true;
                conf.add(records::explicit_connection());
            }
        } else if !target.uninstaller_full_filename.is_empty()
            && paths_equal(&lnk_target, &target.uninstaller_full_filename)
        {
            matched = true;
            conf.add(records::explicit_connection());
        }

        if matched {
            if let Some(stem) = lnk_path.file_stem().and_then(|s| s.to_str()) {
                conf.add_range(generate_confidence(stem, None, 0, target, &empty_known));
            }
            if !conf.is_empty() {
                let path_str = normalize_path(&lnk_path.to_string_lossy());
                let size = Path::new(&path_str).metadata().map(|m| m.len()).unwrap_or(0);
                out.push(JunkItem::new(
                    JunkKind::Shortcut,
                    "Shortcuts",
                    path_str.clone(),
                    None,
                    format!("{path_str} -> {lnk_target}"),
                    target.display_name.clone(),
                    size,
                    conf,
                ));
            }
        }
    }

    out
}

/// Scans Windows startup entries referencing the target application's install folder or executable.
pub fn scan_startup_junk(target: &AppEntry) -> Vec<JunkItem> {
    if target.install_location.trim().is_empty() {
        return Vec::new();
    }
    let items = list_startup_items();
    let mut out = Vec::new();

    for item in items {
        let exe_match = !item.executable_path.is_empty()
            && sub_path_is_inside_base_path(&target.install_location, &item.executable_path, true);
        let cmd_match = item
            .command
            .to_lowercase()
            .contains(&target.install_location.to_lowercase());

        if exe_match || cmd_match {
            let mut conf = ConfidenceCollection::new();
            conf.add(records::explicit_connection());
            let (kind, value_name) = if item.location.starts_with("HKEY_") {
                (JunkKind::StartupEntry, Some(item.name.clone()))
            } else {
                (JunkKind::FileSystemFile, None)
            };
            out.push(JunkItem::new(
                kind,
                "Startup Entries",
                item.location.clone(),
                value_name,
                format!("{} ({}) => {}", item.name, item.source.display_name(), item.command),
                target.display_name.clone(),
                0,
                conf,
            ));
        }
    }

    out
}
