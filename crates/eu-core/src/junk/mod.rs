//! Leftover / Junk detection orchestrator (ported from BCUninstaller JunkManager.cs).

pub mod delete;
pub mod drive;
pub mod misc;
pub mod registry;

use std::collections::{HashMap, HashSet};

use crate::model::{AppEntry, JunkItem, JunkKind, ScanLeftoversRequest};
use crate::platform::{system_paths, SystemPaths};
use crate::safety::{is_known_folder, normalize_path, points_to_self};

pub fn find_leftovers(req: &ScanLeftoversRequest) -> Vec<JunkItem> {
    let paths = system_paths();
    let mut raw = Vec::new();

    for target in &req.targets {
        raw.extend(drive::scan_explicit_locations(target, &req.all_apps, &paths));
        raw.extend(drive::scan_common_drive_junk(
            target,
            &req.all_apps,
            &paths,
            &req.custom_program_files,
        ));
        raw.extend(drive::scan_prefetch_junk(target, &req.all_apps, &paths));
        raw.extend(drive::scan_wer_junk(target, &paths));
        raw.extend(registry::scan_registry_junk(target, &req.all_apps));
        raw.extend(misc::scan_shortcut_junk(target, &req.all_apps, &paths));
        raw.extend(misc::scan_startup_junk(target));
    }

    cleanup_results(raw, &paths)
}

pub fn find_program_files_orphans(
    all_apps: &[AppEntry],
    custom_program_files: &[String],
) -> Vec<JunkItem> {
    let paths = system_paths();
    let raw = drive::scan_program_files_orphans(all_apps, &paths, custom_program_files);
    cleanup_results(raw, &paths)
}

/// Deduplicates leftovers (merging confidence records across scanners),
/// filters prohibited Windows known folders, and filters self-pointing paths.
pub fn cleanup_results(input: Vec<JunkItem>, paths: &SystemPaths) -> Vec<JunkItem> {
    let prohibited: HashSet<String> = paths.known_folders_lower();

    // Group by (app_name_lower, normalized display_name/path + value_name)
    let mut merged_order: Vec<String> = Vec::new();
    let mut merged_map: HashMap<String, JunkItem> = HashMap::new();

    for item in input {
        // Safety filter: never touch prohibited folders or our own binary directory
        if matches!(
            item.kind,
            JunkKind::FileSystemDirectory | JunkKind::FileSystemFile | JunkKind::Shortcut
        ) {
            if is_known_folder(&item.path, &prohibited)
                || points_to_self(&item.path, &paths.self_app_dir)
            {
                continue;
            }
        }

        let key = format!(
            "{}|{}|{}",
            item.app_name.to_lowercase(),
            normalize_path(&item.path).to_lowercase(),
            item.value_name
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
        );

        if let Some(existing) = merged_map.get_mut(&key) {
            existing.confidence.add_range(item.confidence.parts);
            existing.recompute_confidence();
            if existing.size_bytes == 0 {
                existing.size_bytes = item.size_bytes;
            }
        } else {
            merged_order.push(key.clone());
            merged_map.insert(key, item);
        }
    }

    let mut out: Vec<JunkItem> = merged_order
        .into_iter()
        .filter_map(|k| merged_map.remove(&k))
        .collect();

    // Sort highest confidence first, then category, then display name
    out.sort_by(|a, b| {
        b.confidence_score
            .cmp(&a.confidence_score)
            .then_with(|| a.category.cmp(&b.category))
            .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
    });

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::confidence::records;
    use crate::model::{ConfidenceCollection, ConfidenceLevel};

    #[test]
    fn deduplicates_and_merges_confidence_parts() {
        let paths = system_paths();
        let mut c1 = ConfidenceCollection::new();
        c1.add(records::product_name_perfect_match()); // +2

        let mut c2 = ConfidenceCollection::new();
        c2.add(records::explicit_connection()); // +4

        let i1 = JunkItem::new(
            JunkKind::FileSystemDirectory,
            "Files & Folders",
            r"C:\Program Files\DemoApp",
            None,
            r"C:\Program Files\DemoApp",
            "DemoApp",
            1024,
            c1,
        );
        let i2 = JunkItem::new(
            JunkKind::FileSystemDirectory,
            "Install Location",
            r"C:\Program Files\DemoApp\",
            None,
            r"C:\Program Files\DemoApp",
            "DemoApp",
            1024,
            c2,
        );

        let cleaned = cleanup_results(vec![i1, i2], &paths);
        assert_eq!(cleaned.len(), 1);
        assert_eq!(cleaned[0].confidence_score, 6);
        assert_eq!(cleaned[0].confidence_level, ConfidenceLevel::VeryGood);
    }
}
