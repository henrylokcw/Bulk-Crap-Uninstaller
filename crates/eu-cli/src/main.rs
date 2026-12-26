//! Standalone CLI for EasyUninstaller (`easyuninstaller-cli`).

use eu_core::model::{
    ConfidenceLevel, DeleteLeftoversRequest, ScanLeftoversRequest, UninstallRequest,
};

fn print_usage() {
    println!(
        "EasyUninstaller CLI v{}\n\
         \n\
         Usage:\n\
           easyuninstaller-cli list [--json] [--filter <query>]\n\
           easyuninstaller-cli uninstall <app-name-substring> [--quiet] [--simulate] [--clean-leftovers]\n\
           easyuninstaller-cli leftovers <app-name-substring> [--delete] [--permanent] [--simulate] [--min-confidence <good|verygood|questionable>]\n\
           easyuninstaller-cli orphans [--json]\n\
           easyuninstaller-cli startup [--json]\n",
        eu_core::ENGINE_VERSION
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print_usage();
        return;
    }

    let settings = eu_core::settings::load_settings();

    match args[0].as_str() {
        "list" => {
            let as_json = args.iter().any(|a| a == "--json");
            let filter = args
                .windows(2)
                .find(|w| w[0] == "--filter")
                .map(|w| w[1].to_lowercase());

            let resp = eu_core::discovery::scan_all_apps(&settings);
            let apps: Vec<_> = resp
                .apps
                .into_iter()
                .filter(|a| {
                    filter.as_ref().is_none_or(|f| {
                        a.display_name.to_lowercase().contains(f)
                            || a.publisher.to_lowercase().contains(f)
                    })
                })
                .collect();

            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&apps).unwrap_or_else(|_| "[]".into())
                );
            } else {
                println!(
                    "Found {} applications in {} ms:\n",
                    apps.len(),
                    resp.scan_duration_ms
                );
                for app in apps {
                    println!(
                        "- {} [{}] ({}) | Quiet: {} | {}",
                        app.display_name,
                        app.display_version,
                        app.uninstaller_kind.display_name(),
                        if app.quiet_uninstall_possible { "Yes" } else { "No" },
                        app.publisher
                    );
                }
            }
        }
        "uninstall" => {
            let Some(query) = args.get(1) else {
                eprintln!("Missing application name query.");
                std::process::exit(1);
            };
            let quiet = args.iter().any(|a| a == "--quiet");
            let simulate = args.iter().any(|a| a == "--simulate");
            let clean_leftovers = args.iter().any(|a| a == "--clean-leftovers");
            let q_lower = query.to_lowercase();

            let resp = eu_core::discovery::scan_all_apps(&settings);
            let matched: Vec<_> = resp
                .apps
                .iter()
                .filter(|a| a.display_name.to_lowercase().contains(&q_lower))
                .cloned()
                .collect();

            if matched.is_empty() {
                eprintln!("No installed application matched '{query}'.");
                std::process::exit(2);
            }

            for app in &matched {
                println!("Uninstalling {}...", app.display_name);
                let result = eu_core::uninstall::run_uninstall(&UninstallRequest {
                    app: app.clone(),
                    prefer_quiet: quiet || settings.prefer_quiet_uninstall,
                    retry_failed_quiet: settings.retry_failed_quiet,
                    auto_kill_stuck_quiet: settings.auto_kill_stuck_quiet,
                    stuck_timeout_seconds: settings.stuck_timeout_seconds,
                    block_browser_popups: settings.block_browser_popups,
                    simulate,
                });
                println!(
                    "  -> {:?}: {} (cmd: {})",
                    result.status, result.message, result.command_executed
                );
            }

            if clean_leftovers {
                let leftovers = eu_core::junk::find_leftovers(&ScanLeftoversRequest {
                    targets: matched,
                    all_apps: resp.apps,
                    custom_program_files: settings.custom_program_files.clone(),
                });
                let safe_items: Vec<_> = leftovers
                    .into_iter()
                    .filter(|j| j.confidence_level >= ConfidenceLevel::Good)
                    .collect();
                println!("Cleaning {} high-confidence leftovers...", safe_items.len());
                let report = eu_core::junk::delete::delete_leftovers(&DeleteLeftoversRequest {
                    items: safe_items,
                    move_to_recycle_bin: settings.delete_to_recycle_bin,
                    backup_registry: settings.backup_registry_before_delete,
                    backup_dir: settings.registry_backup_dir.clone(),
                    simulate,
                });
                println!(
                    "Deleted {}/{} leftovers ({} failed).",
                    report.succeeded, report.total, report.failed
                );
            }
        }
        "leftovers" => {
            let Some(query) = args.get(1) else {
                eprintln!("Missing application name query.");
                std::process::exit(1);
            };
            let do_delete = args.iter().any(|a| a == "--delete");
            let permanent = args.iter().any(|a| a == "--permanent");
            let simulate = args.iter().any(|a| a == "--simulate");
            let min_conf = args
                .windows(2)
                .find(|w| w[0] == "--min-confidence")
                .map(|w| match w[1].to_lowercase().as_str() {
                    "verygood" => ConfidenceLevel::VeryGood,
                    "questionable" => ConfidenceLevel::Questionable,
                    _ => ConfidenceLevel::Good,
                })
                .unwrap_or(ConfidenceLevel::Good);

            let resp = eu_core::discovery::scan_all_apps(&settings);
            let q_lower = query.to_lowercase();
            let targets: Vec<_> = resp
                .apps
                .iter()
                .filter(|a| a.display_name.to_lowercase().contains(&q_lower))
                .cloned()
                .collect();

            let items = eu_core::junk::find_leftovers(&ScanLeftoversRequest {
                targets,
                all_apps: resp.apps,
                custom_program_files: settings.custom_program_files.clone(),
            });

            println!("Detected {} leftover item(s):", items.len());
            for item in &items {
                println!(
                    "- [{} ({:+})] [{}] {}",
                    item.confidence_level.display_name(),
                    item.confidence_score,
                    item.category,
                    item.display_name
                );
            }

            if do_delete {
                let to_delete: Vec<_> = items
                    .into_iter()
                    .filter(|i| i.confidence_level >= min_conf)
                    .collect();
                let report = eu_core::junk::delete::delete_leftovers(&DeleteLeftoversRequest {
                    items: to_delete,
                    move_to_recycle_bin: !permanent,
                    backup_registry: settings.backup_registry_before_delete,
                    backup_dir: settings.registry_backup_dir.clone(),
                    simulate,
                });
                println!(
                    "\nDeletion complete: {}/{} succeeded, {} failed.",
                    report.succeeded, report.total, report.failed
                );
            }
        }
        "orphans" => {
            let as_json = args.iter().any(|a| a == "--json");
            let resp = eu_core::discovery::scan_all_apps(&settings);
            let orphans =
                eu_core::junk::find_program_files_orphans(&resp.apps, &settings.custom_program_files);
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&orphans).unwrap_or_else(|_| "[]".into())
                );
            } else {
                println!("Found {} Program Files orphan candidates:", orphans.len());
                for o in orphans {
                    println!(
                        "- [{} ({:+})] {}",
                        o.confidence_level.display_name(),
                        o.confidence_score,
                        o.display_name
                    );
                }
            }
        }
        "startup" => {
            let as_json = args.iter().any(|a| a == "--json");
            let items = eu_core::startup::list_startup_items();
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".into())
                );
            } else {
                println!("Found {} startup apps:", items.len());
                for item in items {
                    println!(
                        "- [{}] [{}] {}: {}",
                        if item.enabled { "Enabled" } else { "Disabled" },
                        item.source.display_name(),
                        item.display_name,
                        item.command
                    );
                }
            }
        }
        _ => {
            print_usage();
            std::process::exit(1);
        }
    }
}
