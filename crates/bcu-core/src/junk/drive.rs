//! Filesystem / drive leftover scanners ported from BCUninstaller:
//! - InstallLocationScanner
//! - UninstallerLocationScanner
//! - CommonDriveJunkScanner
//! - PrefetchScanner
//! - WerScanner
//! - ProgramFilesOrphansScanner

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use crate::confidence::{generate_confidence, records, test_for_similar_names};
use crate::model::{AppEntry, ConfidenceCollection, ConfidenceRecord, JunkItem, JunkKind, UninstallerType};
use crate::platform::SystemPaths;
use crate::safety::{
    check_if_dir_is_still_used, is_known_folder, is_questionable_directory_name,
    is_system_directory, normalize_path, path_leaf_name, paths_equal,
};

fn other_install_locations(target: &AppEntry, all_apps: &[AppEntry]) -> Vec<String> {
    all_apps
        .iter()
        .filter(|a| a.id != target.id && !a.install_location.trim().is_empty())
        .map(|a| a.install_location.clone())
        .collect()
}

pub fn dir_size_bytes_capped(path: &Path, max_files: usize) -> u64 {
    if path.is_file() {
        return path.metadata().map(|m| m.len()).unwrap_or(0);
    }
    let mut total = 0u64;
    let mut count = 0usize;
    for e in walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        if e.file_type().is_file() {
            total = total.saturating_add(e.metadata().map(|m| m.len()).unwrap_or(0));
            count += 1;
            if count >= max_files {
                break;
            }
        }
    }
    total
}

/// 1. InstallLocationScanner & 2. UninstallerLocationScanner
pub fn scan_explicit_locations(
    target: &AppEntry,
    all_apps: &[AppEntry],
    paths: &SystemPaths,
) -> Vec<JunkItem> {
    let mut out = Vec::new();
    let others = other_install_locations(target, all_apps);

    for (loc, label) in [
        (&target.install_location, "Install Location"),
        (&target.uninstaller_location, "Uninstaller Location"),
    ] {
        if loc.trim().is_empty() {
            continue;
        }
        let norm = normalize_path(loc);
        let p = Path::new(&norm);
        if !p.exists() || !p.is_dir() {
            continue;
        }
        if is_system_directory(&norm, &paths.windows_dir, paths.downloads_dir.as_deref()) {
            continue;
        }
        let mut conf = ConfidenceCollection::new();
        conf.add(records::explicit_connection());
        if check_if_dir_is_still_used(&norm, &others) {
            conf.add(records::directory_still_used());
        }
        if target.uninstaller_kind == UninstallerType::StoreApp {
            conf.add(records::is_store_app());
        }
        let size = dir_size_bytes_capped(p, 5000);
        out.push(JunkItem::new(
            JunkKind::FileSystemDirectory,
            label,
            norm.clone(),
            None,
            norm,
            target.display_name.clone(),
            size,
            conf,
        ));
    }

    // Additional junk paths registered by factories (e.g. Scoop global dir)
    for extra in &target.additional_junk_paths {
        let norm = normalize_path(extra);
        let p = Path::new(&norm);
        if p.exists()
            && !is_system_directory(&norm, &paths.windows_dir, paths.downloads_dir.as_deref())
        {
            let mut conf = ConfidenceCollection::new();
            conf.add(records::explicit_connection());
            conf.add_raw(4);
            let kind = if p.is_dir() {
                JunkKind::FileSystemDirectory
            } else {
                JunkKind::FileSystemFile
            };
            let size = dir_size_bytes_capped(p, 2000);
            out.push(JunkItem::new(
                kind,
                "Factory Explicit Leftover",
                norm.clone(),
                None,
                norm,
                target.display_name.clone(),
                size,
                conf,
            ));
        }
    }

    out
}

/// 3. CommonDriveJunkScanner (AppData, ProgramData, Start Menu, Program Files, VirtualStore)
pub fn scan_common_drive_junk(
    target: &AppEntry,
    all_apps: &[AppEntry],
    paths: &SystemPaths,
    custom_program_files: &[String],
) -> Vec<JunkItem> {
    let known = paths.known_folders_lower();
    let others = other_install_locations(target, all_apps);
    let search_dirs = paths.junk_search_dirs(custom_program_files);

    let mut out = Vec::new();
    for root in search_dirs {
        let p = Path::new(&root);
        if p.is_dir() {
            scan_dir_recursive(p, target, all_apps, &others, paths, &known, 0, &mut out);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn scan_dir_recursive(
    directory: &Path,
    target: &AppEntry,
    all_apps: &[AppEntry],
    other_locations: &[String],
    paths: &SystemPaths,
    known_folders: &HashSet<String>,
    level: i32,
    out: &mut Vec<JunkItem>,
) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let parent_str = directory.to_string_lossy().into_owned();
    let mut added_at_level: Vec<(JunkItem, String)> = Vec::new();

    for entry in entries.flatten() {
        let sub_path = entry.path();
        if !sub_path.is_dir() {
            continue;
        }
        let sub_str = normalize_path(&sub_path.to_string_lossy());
        if is_system_directory(&sub_str, &paths.windows_dir, paths.downloads_dir.as_deref()) {
            continue;
        }
        let leaf = path_leaf_name(&sub_str);

        let mut node_opt: Option<JunkItem> = None;
        if !is_known_folder(&sub_str, known_folders) {
            let mut conf_parts =
                generate_confidence(&leaf, Some(&parent_str), level, target, known_folders);
            if conf_parts.iter().any(|c| c.change > 0) {
                if is_questionable_directory_name(&leaf) {
                    conf_parts.push(records::questionable_directory_name());
                }
                let mut conf = ConfidenceCollection::new();
                conf.add_range(conf_parts);
                if check_if_dir_is_still_used(&sub_str, other_locations) {
                    conf.add(records::directory_still_used());
                }
                let size = dir_size_bytes_capped(&sub_path, 3000);
                node_opt = Some(JunkItem::new(
                    JunkKind::FileSystemDirectory,
                    "Files & Folders",
                    sub_str.clone(),
                    None,
                    sub_str.clone(),
                    target.display_name.clone(),
                    size,
                    conf,
                ));
            }
        }

        let mut child_results = Vec::new();
        if level <= 1 {
            scan_dir_recursive(
                &sub_path,
                target,
                all_apps,
                other_locations,
                paths,
                known_folders,
                level + 1,
                &mut child_results,
            );
        }

        if let Some(mut node) = node_opt {
            // Check if folder will be completely empty after child junk removal
            if let Ok(sub_entries) = fs::read_dir(&sub_path) {
                let mut has_files = false;
                let mut sub_dirs = Vec::new();
                for se in sub_entries.flatten() {
                    let sp = se.path();
                    if sp.is_file() {
                        has_files = true;
                    } else if sp.is_dir() {
                        sub_dirs.push(normalize_path(&sp.to_string_lossy()));
                    }
                }
                if !has_files
                    && (sub_dirs.is_empty()
                        || sub_dirs.iter().all(|d| {
                            child_results.iter().any(|c| paths_equal(&c.path, d))
                        }))
                {
                    node.confidence.add(records::all_subdirs_matched());
                    node.recompute_confidence();
                }
            }
            added_at_level.push((node, leaf));
        }

        out.extend(child_results);
    }

    test_for_similar_names(target, all_apps, &mut added_at_level);
    for (item, _) in added_at_level {
        out.push(item);
    }
}

/// 4. PrefetchScanner (`C:\Windows\Prefetch`)
pub fn scan_prefetch_junk(
    target: &AppEntry,
    all_apps: &[AppEntry],
    paths: &SystemPaths,
) -> Vec<JunkItem> {
    if target.sorted_executables.is_empty() {
        return Vec::new();
    }
    let prefetch_dir = Path::new(&paths.windows_dir).join("Prefetch");
    let Ok(entries) = fs::read_dir(&prefetch_dir) else {
        return Vec::new();
    };

    let mut pf_map: HashMap<String, Vec<String>> = HashMap::new();
    for entry in entries.flatten() {
        let p = entry.path();
        let Some(fname) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !fname.to_lowercase().ends_with(".pf") {
            continue;
        }
        if let Some(dash) = fname.rfind('-') {
            let exe_name = fname[..dash].to_lowercase();
            if exe_name.ends_with(".exe") {
                pf_map
                    .entry(exe_name)
                    .or_default()
                    .push(p.to_string_lossy().into_owned());
            }
        }
    }

    let used_by_others: HashSet<String> = all_apps
        .iter()
        .filter(|a| a.id != target.id)
        .flat_map(|a| a.sorted_executables.iter())
        .filter_map(|e| {
            Path::new(e)
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_lowercase())
        })
        .collect();

    let mut out = Vec::new();
    for exe in &target.sorted_executables {
        let Some(exe_name) = Path::new(exe)
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase())
        else {
            continue;
        };
        if let Some(hits) = pf_map.get(&exe_name) {
            for pf_path in hits {
                let mut conf = ConfidenceCollection::new();
                conf.add(records::explicit_connection());
                if used_by_others.contains(&exe_name) {
                    conf.add(records::used_by_similar_named_app());
                }
                let size = Path::new(pf_path).metadata().map(|m| m.len()).unwrap_or(0);
                out.push(JunkItem::new(
                    JunkKind::FileSystemFile,
                    "Prefetch",
                    pf_path.clone(),
                    None,
                    pf_path.clone(),
                    target.display_name.clone(),
                    size,
                    conf,
                ));
            }
        }
    }
    out
}

/// 5. WerScanner (Windows Error Reporting archives)
pub fn scan_wer_junk(target: &AppEntry, paths: &SystemPaths) -> Vec<JunkItem> {
    if target.sorted_executables.is_empty() {
        return Vec::new();
    }
    let exe_names: Vec<String> = target
        .sorted_executables
        .iter()
        .filter_map(|e| {
            Path::new(e)
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_lowercase())
        })
        .collect();

    let mut wer_roots = Vec::new();
    for base in [paths.program_data.as_deref(), paths.appdata_local.as_deref()]
        .into_iter()
        .flatten()
    {
        wer_roots.push(Path::new(base).join(r"Microsoft\Windows\WER\ReportArchive"));
        wer_roots.push(Path::new(base).join(r"Microsoft\Windows\WER\ReportQueue"));
    }

    let mut out = Vec::new();
    for root in wer_roots {
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let Some(folder_name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let lower = folder_name.to_lowercase();
            let Some(idx) = lower.find("appcrash_") else {
                continue;
            };
            let after = &lower[idx + "appcrash_".len()..];
            let Some(end_us) = after.find('_') else {
                continue;
            };
            let crashed_exe = &after[..end_us];
            if crashed_exe.len() <= 1 {
                continue;
            }
            if exe_names.iter().any(|e| e.starts_with(crashed_exe)) {
                let mut conf = ConfidenceCollection::new();
                conf.add(records::explicit_connection());
                let size = dir_size_bytes_capped(&p, 200);
                let path_str = p.to_string_lossy().into_owned();
                out.push(JunkItem::new(
                    JunkKind::FileSystemDirectory,
                    "Windows Error Reports",
                    path_str.clone(),
                    None,
                    path_str,
                    target.display_name.clone(),
                    size,
                    conf,
                ));
            }
        }
    }
    out
}

/// 6. ProgramFilesOrphansScanner (standalone orphaned folders scan)
pub fn scan_program_files_orphans(
    all_apps: &[AppEntry],
    paths: &SystemPaths,
    custom_program_files: &[String],
) -> Vec<JunkItem> {
    let known_folders = paths.known_folders_lower();
    let other_locations: Vec<String> = all_apps
        .iter()
        .flat_map(|a| [a.install_location.as_str(), a.uninstaller_location.as_str()])
        .filter(|s| !s.trim().is_empty())
        .map(|s| normalize_path(s).to_lowercase())
        .collect();
    let other_publishers: Vec<String> = all_apps
        .iter()
        .map(|a| a.publisher_trimmed.to_lowercase())
        .filter(|s| s.len() > 3)
        .collect();
    let other_names: Vec<String> = all_apps
        .iter()
        .map(|a| a.display_name_trimmed.to_lowercase())
        .filter(|s| s.len() > 3)
        .collect();

    let mut out = Vec::new();
    for root in paths.all_program_files_dirs(custom_program_files) {
        let p = Path::new(&root);
        if p.is_dir() {
            scan_orphans_recursive(
                p,
                0,
                paths,
                &known_folders,
                &other_locations,
                &other_publishers,
                &other_names,
                &mut out,
            );
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn scan_orphans_recursive(
    parent: &Path,
    level: i32,
    paths: &SystemPaths,
    known_folders: &HashSet<String>,
    other_locations: &[String],
    other_publishers: &[String],
    other_names: &[String],
    out: &mut Vec<JunkItem>,
) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let sub = entry.path();
        if !sub.is_dir() {
            continue;
        }
        let sub_str = normalize_path(&sub.to_string_lossy());
        if is_system_directory(&sub_str, &paths.windows_dir, paths.downloads_dir.as_deref())
            || is_known_folder(&sub_str, known_folders)
        {
            continue;
        }
        let sub_lower = sub_str.to_lowercase();
        if other_locations.iter().any(|loc| {
            sub_lower == *loc
                || sub_lower.starts_with(&format!("{loc}\\"))
                || loc.starts_with(&format!("{sub_lower}\\"))
        }) {
            continue;
        }

        let dir_name = path_leaf_name(&sub_str);
        let dir_name_lower = dir_name.to_lowercase();
        let questionable = is_questionable_directory_name(&dir_name);
        let name_used = other_names
            .iter()
            .any(|n| dir_name_lower.contains(n) || n.contains(&dir_name_lower));

        let mut total_files = 0usize;
        let mut immediate_files = 0usize;
        let mut has_exe = false;
        let mut has_subdirs = false;
        let mut total_bytes = 0u64;

        if let Ok(imm) = fs::read_dir(&sub) {
            for e in imm.flatten() {
                let p = e.path();
                if p.is_file() {
                    immediate_files += 1;
                } else if p.is_dir() {
                    has_subdirs = true;
                }
            }
        }

        for we in walkdir::WalkDir::new(&sub)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            if we.file_type().is_file() {
                total_files += 1;
                total_bytes = total_bytes.saturating_add(we.metadata().map(|m| m.len()).unwrap_or(0));
                if let Some(ext) = we.path().extension().and_then(|s| s.to_str()) {
                    if matches!(
                        ext.to_lowercase().as_str(),
                        "exe" | "dll" | "bat" | "cmd" | "msi" | "com"
                    ) {
                        has_exe = true;
                    }
                }
                if total_files > 1000 {
                    break;
                }
            }
        }

        let base_record = if immediate_files > 0 {
            if has_exe {
                records::executables_are_present()
            } else {
                records::files_are_present()
            }
        } else if total_files == 0 {
            records::is_empty_folder()
        } else {
            if level < 1 && !questionable && !name_used {
                scan_orphans_recursive(
                    &sub,
                    level + 1,
                    paths,
                    known_folders,
                    other_locations,
                    other_publishers,
                    other_names,
                    out,
                );
            }
            if has_exe {
                records::executables_are_present()
            } else {
                records::files_are_present()
            }
        };

        let mut conf = ConfidenceCollection::new();
        conf.add(base_record);
        if other_publishers.iter().any(|p| dir_name_lower.contains(p)) {
            conf.add(records::publisher_is_still_used());
        }
        if name_used {
            conf.add(records::program_name_is_still_used());
        }
        if questionable {
            conf.add(records::questionable_directory_name());
        }
        if total_files > 100 {
            conf.add(records::many_files_are_present());
        }
        if level > 0 {
            conf.add(ConfidenceRecord::new(
                level * -2,
                format!("Subdirectory depth {level}"),
            ));
        }
        if !has_subdirs {
            conf.add(records::folder_has_no_subdirectories());
        }

        out.push(JunkItem::new(
            JunkKind::FileSystemDirectory,
            "Program Files Orphans",
            sub_str.clone(),
            None,
            sub_str,
            "Orphaned Folder".to_string(),
            total_bytes,
            conf,
        ));
    }
}
