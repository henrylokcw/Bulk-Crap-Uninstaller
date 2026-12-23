//! Leftover confidence scoring ported faithfully from BCUninstaller
//! (ConfidenceRecords.cs & ConfidenceGenerators.cs).

use std::collections::HashSet;

use crate::model::{AppEntry, ConfidenceRecord, JunkItem};
use crate::safety::{is_known_folder, path_leaf_name};
use crate::sift4;

pub mod records {
    use crate::model::ConfidenceRecord;

    pub fn company_name_did_not_match() -> ConfidenceRecord {
        ConfidenceRecord::new(-2, "Publisher name did not match parent folder")
    }
    pub fn company_name_match() -> ConfidenceRecord {
        ConfidenceRecord::new(4, "Parent folder matches application publisher")
    }
    pub fn all_subdirs_matched() -> ConfidenceRecord {
        ConfidenceRecord::new(4, "All subdirectories matched and folder has no other files")
    }
    pub fn directory_still_used() -> ConfidenceRecord {
        ConfidenceRecord::new(-7, "Directory is still used by another installed application")
    }
    pub fn explicit_connection() -> ConfidenceRecord {
        ConfidenceRecord::new(4, "Explicitly referenced by application install/uninstall data")
    }
    pub fn item_name_equals_company_name() -> ConfidenceRecord {
        ConfidenceRecord::new(-2, "Item name matches publisher name (may contain other apps)")
    }
    pub fn product_name_dodgy_match() -> ConfidenceRecord {
        ConfidenceRecord::new(-2, "Weak or partial match to application name")
    }
    pub fn product_name_perfect_match() -> ConfidenceRecord {
        ConfidenceRecord::new(2, "Strong match to application name")
    }
    pub fn questionable_directory_name() -> ConfidenceRecord {
        ConfidenceRecord::new(-3, "Generic or questionable directory name")
    }
    pub fn is_uninstaller_registry_key() -> ConfidenceRecord {
        ConfidenceRecord::new(20, "Application's own uninstaller registry key")
    }
    pub fn is_store_app() -> ConfidenceRecord {
        ConfidenceRecord::new(-10, "Protected Microsoft Store / WindowsApps location")
    }
    pub fn is_empty_folder() -> ConfidenceRecord {
        ConfidenceRecord::new(4, "Empty directory")
    }
    pub fn executables_are_present() -> ConfidenceRecord {
        ConfidenceRecord::new(-4, "Directory still contains executable files")
    }
    pub fn files_are_present() -> ConfidenceRecord {
        ConfidenceRecord::new(0, "Directory contains non-executable files")
    }
    pub fn many_files_are_present() -> ConfidenceRecord {
        ConfidenceRecord::new(-2, "Directory contains more than 100 files")
    }
    pub fn program_name_is_still_used() -> ConfidenceRecord {
        ConfidenceRecord::new(-4, "Folder name matches another installed application")
    }
    pub fn folder_has_no_subdirectories() -> ConfidenceRecord {
        ConfidenceRecord::new(2, "Folder has no subdirectories")
    }
    pub fn publisher_is_still_used() -> ConfidenceRecord {
        ConfidenceRecord::new(-4, "Folder matches publisher of another installed application")
    }
    pub fn used_by_similar_named_app() -> ConfidenceRecord {
        ConfidenceRecord::new(-2, "Could belong to a similarly named application")
    }
    pub fn directly_inside_known_folder() -> ConfidenceRecord {
        ConfidenceRecord::new(-1, "Located directly inside a Windows known folder")
    }
}

/// Returns `None` if match failed, `Some(0)` for exact match, higher for worse match.
pub fn match_string_to_product_name(app: &AppEntry, candidate: &str) -> Option<i32> {
    let product_name = app.display_name_trimmed.to_lowercase();
    let str_clean = candidate.replace('_', " ").to_lowercase();
    let str_clean = str_clean.trim();

    let lowest_len = product_name.chars().count().min(str_clean.chars().count());
    if lowest_len <= 4 {
        return None;
    }

    let result = sift4::simplest_distance(&product_name, str_clean, 1);
    if result <= 1 {
        return Some(result as i32);
    }

    let publisher = app.publisher_trimmed.to_lowercase();
    if publisher.chars().count() > 4 && product_name.contains(&publisher) {
        let trimmed_product = product_name.replace(&publisher, "");
        let trimmed_product = trimmed_product.trim();
        if trimmed_product.chars().count() <= 4 {
            return None;
        }
        let trimmed_result = sift4::simplest_distance(trimmed_product, str_clean, 1);
        if trimmed_result <= 1 {
            return Some(trimmed_result as i32);
        }
    }

    let dir_to_name = str_clean.contains(&product_name);
    let name_to_dir = product_name.contains(str_clean);
    if dir_to_name || name_to_dir {
        return Some(2);
    }

    if result < lowest_len / 3 {
        return Some(result as i32);
    }

    None
}

pub fn item_name_equals_company_name(app: &AppEntry, item_name: &str) -> bool {
    let publisher = app.publisher_trimmed.to_lowercase();
    if publisher.is_empty() {
        return false;
    }
    let display = app.display_name_trimmed.to_lowercase();
    let item = item_name.to_lowercase();
    publisher != display && publisher.contains(&item)
}

pub fn generate_confidence(
    item_name: &str,
    item_parent_path: Option<&str>,
    level: i32,
    app: &AppEntry,
    known_folders: &HashSet<String>,
) -> Vec<ConfidenceRecord> {
    let Some(similarity) = match_string_to_product_name(app, item_name) else {
        return Vec::new();
    };

    let mut out = Vec::new();

    if similarity < 2 {
        out.push(records::product_name_perfect_match());
    } else {
        out.push(records::product_name_dodgy_match());
    }

    // Base rating according to path depth (0 is best -> +2, depth 1 -> 0, depth 2 -> -2)
    out.push(ConfidenceRecord::new(
        2 - level.abs() * 2,
        format!("Scan depth level {level}"),
    ));

    if item_name_equals_company_name(app, item_name) {
        out.push(records::item_name_equals_company_name());
    }

    if let Some(parent) = item_parent_path {
        if level > 0 {
            let parent_name = path_leaf_name(parent).replace('_', " ").to_lowercase();
            if !parent_name.is_empty()
                && app
                    .publisher_trimmed
                    .to_lowercase()
                    .contains(&parent_name)
            {
                out.push(records::company_name_match());
            }
        }
        if is_known_folder(parent, known_folders) {
            out.push(records::directly_inside_known_folder());
        }
    }

    out
}

/// Checks if other installed apps have similar names to avoid false positives
/// (e.g., `AppX Extended` matching leftovers of `AppX`).
pub fn test_for_similar_names(
    this_app: &AppEntry,
    other_apps: &[AppEntry],
    created_junk: &mut [(JunkItem, String)],
) {
    if created_junk.is_empty() {
        return;
    }
    let this_name_lower = this_app.display_name_trimmed.to_lowercase();
    if this_name_lower.is_empty() {
        return;
    }

    let other_filtered: Vec<String> = other_apps
        .iter()
        .filter(|a| {
            a.id != this_app.id && !a.display_name_trimmed.to_lowercase().contains(&this_name_lower)
        })
        .map(|a| a.display_name_trimmed.to_lowercase())
        .collect();

    let mut penalize_indices: HashSet<usize> = HashSet::new();

    for (idx, (_, item_name)) in created_junk.iter().enumerate() {
        let item_lower = item_name.to_lowercase();
        if other_filtered.iter().any(|o| !item_lower.is_empty() && o.contains(&item_lower)) {
            penalize_indices.insert(idx);
        }
    }

    if created_junk.len() >= 2 {
        let mut related: Vec<(usize, usize)> = created_junk
            .iter()
            .enumerate()
            .filter_map(|(idx, (_, name))| {
                let nl = name.to_lowercase();
                if nl.contains(&this_name_lower) || this_name_lower.contains(&nl) {
                    Some((idx, sift4::simplest_distance(&nl, &this_name_lower, 100)))
                } else {
                    None
                }
            })
            .collect();

        related.sort_by_key(|&(_, dist)| dist);
        for &(idx, _) in related.iter().skip(1) {
            penalize_indices.insert(idx);
        }
    }

    for idx in penalize_indices {
        created_junk[idx]
            .0
            .confidence
            .add(records::used_by_similar_named_app());
        created_junk[idx].0.recompute_confidence();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ConfidenceCollection, ConfidenceLevel};

    fn sample_app() -> AppEntry {
        AppEntry {
            display_name: "Mozilla Firefox 128.0".into(),
            display_name_trimmed: "Mozilla Firefox".into(),
            publisher: "Mozilla Corporation".into(),
            publisher_trimmed: "Mozilla".into(),
            ..Default::default()
        }
    }

    #[test]
    fn perfect_match_with_publisher_parent_is_very_good() {
        let app = sample_app();
        let known = HashSet::new();
        let parts = generate_confidence(
            "Firefox",
            Some(r"C:\Users\Test\AppData\Roaming\Mozilla"),
            1,
            &app,
            &known,
        );
        let mut coll = ConfidenceCollection::new();
        coll.add_range(parts);
        // ProductNamePerfectMatch (+2) + level 1 (0) + CompanyNameMatch (+4) = 6 => VeryGood
        assert_eq!(coll.level(), ConfidenceLevel::VeryGood);
    }

    #[test]
    fn short_names_do_not_match() {
        let app = sample_app();
        assert_eq!(match_string_to_product_name(&app, "app"), None);
    }
}
