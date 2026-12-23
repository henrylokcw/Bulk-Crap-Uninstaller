//! Orphaned / unregistered directory application discovery factory (BCUninstaller DirectoryFactory).

use std::fs;
use std::path::Path;

use crate::classifier::enrich_entry;
use crate::model::{AppEntry, MachineType, UninstallerType};
use crate::platform::SystemPaths;
use crate::safety::{
    is_known_folder, is_questionable_directory_name, is_system_directory, normalize_path,
    sub_path_is_inside_base_path,
};

/// Scans Program Files & user Programs folders for unregistered/portable applications
/// that contain executables and are not already tracked by any registered uninstaller.
pub fn scan_orphaned_directories(
    paths: &SystemPaths,
    custom_program_files: &[String],
    existing_apps: &[AppEntry],
) -> Vec<AppEntry> {
    let known_folders = paths.known_folders_lower();
    let existing_locations: Vec<String> = existing_apps
        .iter()
        .flat_map(|a| {
            [a.install_location.as_str(), a.uninstaller_location.as_str()]
                .into_iter()
                .filter(|s| !s.trim().is_empty())
                .map(normalize_path)
        })
        .collect();

    let pf_dirs = paths.all_program_files_dirs(custom_program_files);
    let mut results = Vec::new();

    for pf_root in pf_dirs {
        let root_path = Path::new(&pf_root);
        let Ok(entries) = fs::read_dir(root_path) else {
            continue;
        };

        let arch = if paths
            .program_files_32
            .as_deref()
            .is_some_and(|p32| sub_path_is_inside_base_path(p32, &pf_root, true))
        {
            MachineType::X86
        } else if paths
            .program_files_64
            .as_deref()
            .is_some_and(|p64| sub_path_is_inside_base_path(p64, &pf_root, true))
        {
            MachineType::X64
        } else {
            MachineType::Unknown
        };

        for entry in entries.flatten() {
            let sub_path = entry.path();
            if !sub_path.is_dir() {
                continue;
            }
            let sub_str = sub_path.to_string_lossy().into_owned();
            if is_system_directory(&sub_str, &paths.windows_dir, paths.downloads_dir.as_deref())
                || is_known_folder(&sub_str, &known_folders)
            {
                continue;
            }
            let Some(dir_name) = sub_path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if is_questionable_directory_name(dir_name) {
                continue;
            }

            // Skip if any registered app already points inside, covers, or matches this folder by name
            let already_known = existing_locations.iter().any(|loc| {
                sub_path_is_inside_base_path(&sub_str, loc, true)
                    || sub_path_is_inside_base_path(loc, &sub_str, true)
            }) || existing_apps.iter().any(|a| {
                !a.display_name_trimmed.is_empty()
                    && (a.display_name_trimmed.eq_ignore_ascii_case(dir_name)
                        || a.display_name.eq_ignore_ascii_case(dir_name))
            });
            if already_known {
                continue;
            }

            let executables = find_executables_shallow(&sub_path, 2);
            if executables.is_empty() {
                continue;
            }

            let best_icon = executables.first().cloned().unwrap_or_default();
            let mut app = AppEntry {
                display_name: dir_name.to_string(),
                publisher: String::new(),
                install_location: sub_str,
                display_icon: best_icon,
                uninstaller_kind: UninstallerType::SimpleDelete,
                architecture: arch,
                is_registered: false,
                is_orphaned: true,
                sorted_executables: executables,
                rating_id: format!("Orphan {dir_name}"),
                source_factory: "Orphaned Directory".to_string(),
                ..Default::default()
            };
            enrich_entry(&mut app);
            results.push(app);
        }
    }

    results
}

pub fn find_executables_shallow(dir: &Path, max_depth: usize) -> Vec<String> {
    let mut exes = Vec::new();
    for entry in walkdir::WalkDir::new(dir)
        .max_depth(max_depth)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        if entry.file_type().is_file() {
            if let Some(ext) = entry.path().extension().and_then(|s| s.to_str()) {
                if ext.eq_ignore_ascii_case("exe") {
                    exes.push(entry.path().to_string_lossy().into_owned());
                    if exes.len() >= 16 {
                        break;
                    }
                }
            }
        }
    }
    exes
}
