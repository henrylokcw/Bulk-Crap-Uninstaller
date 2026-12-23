//! Safe leftover deletion engine:
//! - Recycle Bin deletion (SHFileOperationW FOF_ALLOWUNDO) or permanent deletion
//! - Automatic `.reg` backup export before deleting registry keys/values
//! - Strict safety guards refusing to delete system directories, known folders, or self
//! - Simulation (dry-run) mode

use chrono::Local;
use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{
    DeleteItemResult, DeleteLeftoversReport, DeleteLeftoversRequest, JunkItem, JunkKind,
};
use crate::platform::{
    backup_registry_key, delete_registry_key, delete_registry_value, move_to_recycle_bin,
    system_paths,
};
use crate::safety::{is_known_folder, is_system_directory, points_to_self};
use crate::settings::default_registry_backup_dir;

pub fn delete_leftovers(req: &DeleteLeftoversRequest) -> DeleteLeftoversReport {
    let paths = system_paths();
    let known = paths.known_folders_lower();
    let backup_root = if req.backup_dir.trim().is_empty() {
        default_registry_backup_dir()
    } else {
        PathBuf::from(&req.backup_dir)
    };

    let mut results = Vec::with_capacity(req.items.len());
    let mut succeeded = 0usize;
    let mut failed = 0usize;
    let mut bytes_freed = 0u64;

    for item in &req.items {
        let res = delete_single_item(item, req, &paths, &known, &backup_root);
        if res.succeeded {
            succeeded += 1;
            bytes_freed = bytes_freed.saturating_add(item.size_bytes);
        } else {
            failed += 1;
        }
        results.push(res);
    }

    DeleteLeftoversReport {
        total: req.items.len(),
        succeeded,
        failed,
        bytes_freed,
        results,
    }
}

fn delete_single_item(
    item: &JunkItem,
    req: &DeleteLeftoversRequest,
    paths: &crate::platform::SystemPaths,
    known_folders: &std::collections::HashSet<String>,
    backup_root: &Path,
) -> DeleteItemResult {
    match item.kind {
        JunkKind::FileSystemDirectory | JunkKind::FileSystemFile | JunkKind::Shortcut => {
            // Final defense-in-depth safety check before touching disk
            if is_known_folder(&item.path, known_folders)
                || points_to_self(&item.path, &paths.self_app_dir)
                || (item.kind == JunkKind::FileSystemDirectory
                    && is_system_directory(
                        &item.path,
                        &paths.windows_dir,
                        paths.downloads_dir.as_deref(),
                    ))
            {
                return DeleteItemResult {
                    item_id: item.id.clone(),
                    display_name: item.display_name.clone(),
                    kind: item.kind,
                    succeeded: false,
                    message: "Blocked by safety guard: protected system or known directory."
                        .to_string(),
                    backup_path: None,
                    locking_processes: Vec::new(),
                };
            }

            let target_path = Path::new(&item.path);
            if !target_path.exists() {
                return DeleteItemResult {
                    item_id: item.id.clone(),
                    display_name: item.display_name.clone(),
                    kind: item.kind,
                    succeeded: true,
                    message: "Already removed.".to_string(),
                    backup_path: None,
                    locking_processes: Vec::new(),
                };
            }

            if req.simulate {
                return DeleteItemResult {
                    item_id: item.id.clone(),
                    display_name: item.display_name.clone(),
                    kind: item.kind,
                    succeeded: true,
                    message: format!(
                        "[Simulation] Would {} '{}'",
                        if req.move_to_recycle_bin {
                            "move to Recycle Bin"
                        } else {
                            "permanently delete"
                        },
                        item.path
                    ),
                    backup_path: None,
                    locking_processes: Vec::new(),
                };
            }

            let outcome = if req.move_to_recycle_bin {
                move_to_recycle_bin(target_path)
            } else if target_path.is_dir() {
                fs::remove_dir_all(target_path).map_err(|e| e.to_string())
            } else {
                fs::remove_file(target_path).map_err(|e| e.to_string())
            };

            match outcome {
                Ok(()) => DeleteItemResult {
                    item_id: item.id.clone(),
                    display_name: item.display_name.clone(),
                    kind: item.kind,
                    succeeded: true,
                    message: if req.move_to_recycle_bin {
                        "Moved to Recycle Bin.".to_string()
                    } else {
                        "Permanently deleted.".to_string()
                    },
                    backup_path: None,
                    locking_processes: Vec::new(),
                },
                Err(err) => {
                    // Automatically probe which programs/processes are locking this file or folder!
                    let lockers =
                        crate::locks::find_locking_processes_for_paths(&[item.path.clone()]);
                    let msg = if lockers.is_empty() {
                        err
                    } else {
                        let summary: Vec<String> = lockers
                            .iter()
                            .map(|p| format!("{} (PID {})", p.app_name, p.pid))
                            .collect();
                        format!("{err} — In use by: {}", summary.join(", "))
                    };
                    DeleteItemResult {
                        item_id: item.id.clone(),
                        display_name: item.display_name.clone(),
                        kind: item.kind,
                        succeeded: false,
                        message: msg,
                        backup_path: None,
                        locking_processes: lockers,
                    }
                }
            }
        }
        JunkKind::RegistryKey | JunkKind::RegistryValue | JunkKind::StartupEntry => {
            if req.simulate {
                return DeleteItemResult {
                    item_id: item.id.clone(),
                    display_name: item.display_name.clone(),
                    kind: item.kind,
                    succeeded: true,
                    message: format!("[Simulation] Would delete registry entry '{}'", item.display_name),
                    backup_path: None,
                    locking_processes: Vec::new(),
                };
            }

            let mut backup_path = None;
            if req.backup_registry && item.path.starts_with("HKEY_") {
                let ts = Local::now().format("%Y%m%d_%H%M%S");
                let safe_name: String = item
                    .app_name
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .take(40)
                    .collect();
                let short_id = &item.id[..item.id.len().min(8)];
                let file = backup_root.join(format!("{ts}_{safe_name}_{short_id}.reg"));
                if backup_registry_key(&item.path, &file).is_ok() {
                    backup_path = Some(file.to_string_lossy().into_owned());
                }
            }

            let outcome = match item.kind {
                JunkKind::RegistryKey => delete_registry_key(&item.path),
                JunkKind::RegistryValue | JunkKind::StartupEntry => {
                    if let Some(ref val_name) = item.value_name {
                        delete_registry_value(&item.path, val_name)
                    } else {
                        delete_registry_key(&item.path)
                    }
                }
                _ => unreachable!(),
            };

            match outcome {
                Ok(()) => DeleteItemResult {
                    item_id: item.id.clone(),
                    display_name: item.display_name.clone(),
                    kind: item.kind,
                    succeeded: true,
                    message: "Deleted from registry.".to_string(),
                    backup_path,
                    locking_processes: Vec::new(),
                },
                Err(err) => DeleteItemResult {
                    item_id: item.id.clone(),
                    display_name: item.display_name.clone(),
                    kind: item.kind,
                    succeeded: false,
                    message: err,
                    backup_path,
                    locking_processes: Vec::new(),
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ConfidenceCollection;

    #[test]
    fn refuses_to_delete_windows_system_directory() {
        let item = JunkItem::new(
            JunkKind::FileSystemDirectory,
            "Test",
            r"C:\Windows\System32",
            None,
            r"C:\Windows\System32",
            "BadTarget",
            0,
            ConfidenceCollection::new(),
        );
        let req = DeleteLeftoversRequest {
            items: vec![item],
            move_to_recycle_bin: false,
            backup_registry: false,
            backup_dir: String::new(),
            simulate: false,
        };
        let report = delete_leftovers(&req);
        assert_eq!(report.succeeded, 0);
        assert_eq!(report.failed, 1);
        assert!(report.results[0].message.contains("Blocked by safety guard"));
    }

    #[test]
    fn deletes_real_temp_leftover_folder_and_supports_simulation() {
        let tmp = std::env::temp_dir().join(format!("bcu_junk_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        fs::write(tmp.join("leftover.log"), b"hello world").unwrap();

        let item = JunkItem::new(
            JunkKind::FileSystemDirectory,
            "Files & Folders",
            tmp.to_string_lossy().into_owned(),
            None,
            tmp.to_string_lossy().into_owned(),
            "DemoApp",
            11,
            ConfidenceCollection::new(),
        );

        // Simulate first — directory must still exist
        let sim_report = delete_leftovers(&DeleteLeftoversRequest {
            items: vec![item.clone()],
            move_to_recycle_bin: false,
            backup_registry: false,
            backup_dir: String::new(),
            simulate: true,
        });
        assert_eq!(sim_report.succeeded, 1);
        assert!(tmp.exists());

        // Real delete
        let real_report = delete_leftovers(&DeleteLeftoversRequest {
            items: vec![item],
            move_to_recycle_bin: false,
            backup_registry: false,
            backup_dir: String::new(),
            simulate: false,
        });
        assert_eq!(real_report.succeeded, 1);
        assert!(!tmp.exists());
    }
}
