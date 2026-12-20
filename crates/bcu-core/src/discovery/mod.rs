//! Multi-source application discovery coordinator with parallel enrichment.

pub mod chocolatey;
pub mod directories;
pub mod registry;
pub mod scoop;
pub mod steam;
pub mod store_apps;
pub mod windows_features;

use rayon::prelude::*;
use std::collections::HashSet;
use std::path::Path;
use std::time::Instant;

use crate::model::{AppEntry, AppSettings, ScanAppsResponse};
use crate::platform::system_paths;
use crate::safety::normalize_path;

/// Scans all enabled application sources in parallel, deduplicates entries,
/// discovers executables, estimates missing sizes, and returns sorted results.
pub fn scan_all_apps(settings: &AppSettings) -> ScanAppsResponse {
    let start = Instant::now();
    let paths = system_paths();
    let mut warnings = Vec::new();

    // Run independent factories concurrently via rayon::join / scope
    let mut all_entries: Vec<AppEntry> = Vec::new();

    let (reg_apps, (store_apps, (steam_apps, (scoop_apps, (choco_apps, (feat_apps, upd_apps)))))) =
        rayon::join(
            || {
                if settings.scan_registry {
                    registry::scan_registry_apps()
                } else {
                    Vec::new()
                }
            },
            || {
                rayon::join(
                    || {
                        if settings.scan_store_apps {
                            store_apps::scan_store_apps()
                        } else {
                            Vec::new()
                        }
                    },
                    || {
                        rayon::join(
                            || {
                                if settings.scan_steam {
                                    steam::scan_steam_apps()
                                } else {
                                    Vec::new()
                                }
                            },
                            || {
                                rayon::join(
                                    || {
                                        if settings.scan_scoop {
                                            scoop::scan_scoop_apps()
                                        } else {
                                            Vec::new()
                                        }
                                    },
                                    || {
                                        rayon::join(
                                            || {
                                                if settings.scan_chocolatey {
                                                    chocolatey::scan_chocolatey_apps()
                                                } else {
                                                    Vec::new()
                                                }
                                            },
                                            || {
                                                rayon::join(
                                                    || {
                                                        if settings.scan_windows_features {
                                                            windows_features::scan_windows_features()
                                                        } else {
                                                            Vec::new()
                                                        }
                                                    },
                                                    || {
                                                        if settings.scan_windows_updates {
                                                            windows_features::scan_windows_updates()
                                                        } else {
                                                            Vec::new()
                                                        }
                                                    },
                                                )
                                            },
                                        )
                                    },
                                )
                            },
                        )
                    },
                )
            },
        );

    all_entries.extend(reg_apps);
    all_entries.extend(store_apps);
    all_entries.extend(steam_apps);
    all_entries.extend(scoop_apps);
    all_entries.extend(choco_apps);
    all_entries.extend(feat_apps);
    all_entries.extend(upd_apps);

    // Deduplicate Steam entries that also appear in Registry (prefer Registry metadata merged with Steam location/size)
    all_entries = deduplicate_entries(all_entries);

    // Scan orphaned Program Files directories after knowing all registered apps
    if settings.scan_orphaned_directories {
        let orphans =
            directories::scan_orphaned_directories(&paths, &settings.custom_program_files, &all_entries);
        all_entries.extend(orphans);
    }

    // Parallel post-enrichment: collect executables & estimate missing sizes
    all_entries.par_iter_mut().for_each(|app| {
        if !app.install_location.is_empty() {
            let loc = Path::new(&app.install_location);
            if loc.is_dir() {
                if app.sorted_executables.is_empty() {
                    app.sorted_executables = directories::find_executables_shallow(loc, 2);
                }
                if app.estimated_size_kb == 0 && !app.is_store_app {
                    app.estimated_size_kb = fast_dir_size_kb(loc, 3, 2500);
                }
            }
        }
    });

    all_entries.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
    });

    if !crate::platform::is_admin() {
        warnings.push(
            "Running without Administrator privileges. Some uninstallers and HKLM leftovers may require elevation."
                .to_string(),
        );
    }

    ScanAppsResponse {
        apps: all_entries,
        scan_duration_ms: start.elapsed().as_millis() as u64,
        warnings,
    }
}

fn deduplicate_entries(entries: Vec<AppEntry>) -> Vec<AppEntry> {
    let mut seen_steam: HashSet<String> = HashSet::new();
    let mut seen_reg: HashSet<String> = HashSet::new();
    let mut out = Vec::with_capacity(entries.len());

    // First pass: collect Steam App IDs already in Registry
    for e in &entries {
        if e.source_factory == "Registry" && e.registry_key_name.starts_with("Steam App ") {
            seen_steam.insert(e.registry_key_name.to_lowercase());
        }
    }

    for mut e in entries {
        if e.source_factory == "Registry" && !e.registry_path.is_empty() {
            let key = normalize_path(&e.registry_path).to_lowercase();
            if !seen_reg.insert(key) {
                continue;
            }
        }
        if e.source_factory == "Steam" && seen_steam.contains(&e.registry_key_name.to_lowercase()) {
            // Merge install_location and size into existing registry entry
            if let Some(existing) = out
                .iter_mut()
                .find(|x: &&mut AppEntry| x.registry_key_name.eq_ignore_ascii_case(&e.registry_key_name))
            {
                if existing.install_location.is_empty() {
                    existing.install_location = std::mem::take(&mut e.install_location);
                }
                if existing.estimated_size_kb == 0 {
                    existing.estimated_size_kb = e.estimated_size_kb;
                }
                if existing.about_url.is_empty() {
                    existing.about_url = std::mem::take(&mut e.about_url);
                }
            }
            continue;
        }
        out.push(e);
    }

    out
}

pub fn fast_dir_size_kb(dir: &Path, max_depth: usize, max_files: usize) -> u64 {
    let mut total_bytes: u64 = 0;
    let mut count = 0usize;
    for entry in walkdir::WalkDir::new(dir)
        .max_depth(max_depth)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                total_bytes = total_bytes.saturating_add(meta.len());
            }
            count += 1;
            if count >= max_files {
                break;
            }
        }
    }
    total_bytes / 1024
}
