//! Uninstaller execution engine with quiet mode, exit-code interpretation, stuck-process
//! timeout, fallback retry, SimpleDelete support, and optional website popup blocking.

use std::path::Path;
#[cfg(windows)]
use std::process::Command;
use std::process::Stdio;
use std::time::{Duration, Instant};

use crate::browser_guard::BrowserPopupGuard;
use crate::classifier::parse_command_line;
use crate::model::{
    AppEntry, UninstallRequest, UninstallResult, UninstallStatus, UninstallerType,
};
use crate::platform::{
    create_system_restore_point, delete_registry_key, move_to_recycle_bin, registry_key_exists,
    system_paths,
};
use crate::safety::{is_known_folder, is_system_directory, points_to_self};

/// Executes the uninstaller for a single application with quiet mode, exit-code
/// interpretation, stuck-process timeout, fallback retry, SimpleDelete, and optional
/// website popup blocking.
pub fn run_uninstall(req: &UninstallRequest) -> UninstallResult {
    let start = Instant::now();
    let app = &req.app;

    // If registered app's key is already gone, mark completed
    if app.is_registered
        && !app.registry_path.is_empty()
        && !req.simulate
        && !registry_key_exists(&app.registry_path)
    {
        return UninstallResult {
            app_id: app.id.clone(),
            app_name: app.display_name.clone(),
            status: UninstallStatus::Completed,
            exit_code: Some(0),
            command_executed: String::new(),
            message: "Application already appears to be uninstalled (registry entry missing)."
                .to_string(),
            used_quiet: false,
            duration_ms: start.elapsed().as_millis() as u64,
            blocked_popups: Vec::new(),
        };
    }

    // Handle SimpleDelete (orphaned / portable folders with no native uninstaller)
    if app.uninstaller_kind == UninstallerType::SimpleDelete
        && app.uninstall_string.trim().is_empty()
        && app.quiet_uninstall_string.trim().is_empty()
    {
        return run_simple_delete(app, req.simulate, start);
    }

    let want_quiet = req.prefer_quiet && app.quiet_uninstall_possible;
    let first_cmd = if want_quiet && !app.quiet_uninstall_string.trim().is_empty() {
        app.quiet_uninstall_string.clone()
    } else if !app.uninstall_string.trim().is_empty() {
        app.uninstall_string.clone()
    } else {
        app.quiet_uninstall_string.clone()
    };

    if first_cmd.trim().is_empty() {
        return UninstallResult {
            app_id: app.id.clone(),
            app_name: app.display_name.clone(),
            status: UninstallStatus::Failed,
            exit_code: None,
            command_executed: String::new(),
            message: "No valid uninstall command is available for this application.".to_string(),
            used_quiet: false,
            duration_ms: start.elapsed().as_millis() as u64,
            blocked_popups: Vec::new(),
        };
    }

    if req.simulate {
        return UninstallResult {
            app_id: app.id.clone(),
            app_name: app.display_name.clone(),
            status: UninstallStatus::Completed,
            exit_code: Some(0),
            command_executed: first_cmd,
            message: if req.block_browser_popups {
                "[Simulation] Uninstall command would be executed (website popups blocked)."
                    .to_string()
            } else {
                "[Simulation] Uninstall command would be executed.".to_string()
            },
            used_quiet: want_quiet,
            duration_ms: start.elapsed().as_millis() as u64,
            blocked_popups: Vec::new(),
        };
    }

    let timeout = if want_quiet && req.auto_kill_stuck_quiet && req.stuck_timeout_seconds > 0 {
        Some(Duration::from_secs(req.stuck_timeout_seconds as u64))
    } else {
        None
    };

    let mut result = execute_command_for_app(
        app,
        &first_cmd,
        want_quiet,
        timeout,
        req.block_browser_popups,
        start,
    );

    // Retry interactively if quiet uninstall failed and retry_failed_quiet is enabled
    if result.status == UninstallStatus::Failed
        && want_quiet
        && req.retry_failed_quiet
        && !app.uninstall_string.trim().is_empty()
        && app.uninstall_string != first_cmd
    {
        let prior_blocked = std::mem::take(&mut result.blocked_popups);
        let mut fallback = execute_command_for_app(
            app,
            &app.uninstall_string,
            false,
            None,
            req.block_browser_popups,
            start,
        );
        for b in prior_blocked {
            if !fallback.blocked_popups.contains(&b) {
                fallback.blocked_popups.push(b);
            }
        }
        result = fallback;
    }

    result
}

fn run_simple_delete(app: &AppEntry, simulate: bool, start: Instant) -> UninstallResult {
    let paths = system_paths();
    let known = paths.known_folders_lower();
    let loc = app.install_location.trim();

    if loc.is_empty()
        || is_known_folder(loc, &known)
        || is_system_directory(loc, &paths.windows_dir, paths.downloads_dir.as_deref())
        || points_to_self(loc, &paths.self_app_dir)
    {
        return UninstallResult {
            app_id: app.id.clone(),
            app_name: app.display_name.clone(),
            status: UninstallStatus::Failed,
            exit_code: None,
            command_executed: format!("SimpleDelete \"{loc}\""),
            message: "Refused SimpleDelete: target location is empty or a protected folder."
                .to_string(),
            used_quiet: true,
            duration_ms: start.elapsed().as_millis() as u64,
            blocked_popups: Vec::new(),
        };
    }

    if simulate {
        return UninstallResult {
            app_id: app.id.clone(),
            app_name: app.display_name.clone(),
            status: UninstallStatus::Completed,
            exit_code: Some(0),
            command_executed: format!("SimpleDelete \"{loc}\""),
            message: format!("[Simulation] Would move '{loc}' to Recycle Bin."),
            used_quiet: true,
            duration_ms: start.elapsed().as_millis() as u64,
            blocked_popups: Vec::new(),
        };
    }

    let p = Path::new(loc);
    if !p.exists() {
        return UninstallResult {
            app_id: app.id.clone(),
            app_name: app.display_name.clone(),
            status: UninstallStatus::Completed,
            exit_code: Some(0),
            command_executed: format!("SimpleDelete \"{loc}\""),
            message: "Directory was already removed.".to_string(),
            used_quiet: true,
            duration_ms: start.elapsed().as_millis() as u64,
            blocked_popups: Vec::new(),
        };
    }

    match move_to_recycle_bin(p) {
        Ok(()) => UninstallResult {
            app_id: app.id.clone(),
            app_name: app.display_name.clone(),
            status: UninstallStatus::Completed,
            exit_code: Some(0),
            command_executed: format!("SimpleDelete \"{loc}\""),
            message: format!("Moved '{loc}' to Recycle Bin."),
            used_quiet: true,
            duration_ms: start.elapsed().as_millis() as u64,
            blocked_popups: Vec::new(),
        },
        Err(err) => UninstallResult {
            app_id: app.id.clone(),
            app_name: app.display_name.clone(),
            status: UninstallStatus::Failed,
            exit_code: Some(1),
            command_executed: format!("SimpleDelete \"{loc}\""),
            message: err,
            used_quiet: true,
            duration_ms: start.elapsed().as_millis() as u64,
            blocked_popups: Vec::new(),
        },
    }
}

fn execute_command_for_app(
    app: &AppEntry,
    cmd_line: &str,
    used_quiet: bool,
    timeout: Option<Duration>,
    block_browser_popups: bool,
    start: Instant,
) -> UninstallResult {
    // Handle steam:// protocol URI
    if cmd_line.to_lowercase().starts_with("steam://") {
        #[cfg(windows)]
        {
            let status = Command::new("cmd.exe")
                .args(["/C", "start", "", cmd_line])
                .status();
            return match status {
                Ok(s) if s.success() => UninstallResult {
                    app_id: app.id.clone(),
                    app_name: app.display_name.clone(),
                    status: UninstallStatus::Completed,
                    exit_code: Some(0),
                    command_executed: cmd_line.to_string(),
                    message: "Launched Steam uninstall dialog.".to_string(),
                    used_quiet: false,
                    duration_ms: start.elapsed().as_millis() as u64,
                    blocked_popups: Vec::new(),
                },
                Ok(s) => UninstallResult {
                    app_id: app.id.clone(),
                    app_name: app.display_name.clone(),
                    status: UninstallStatus::Failed,
                    exit_code: s.code(),
                    command_executed: cmd_line.to_string(),
                    message: "Steam uninstall launcher returned an error.".to_string(),
                    used_quiet: false,
                    duration_ms: start.elapsed().as_millis() as u64,
                    blocked_popups: Vec::new(),
                },
                Err(e) => UninstallResult {
                    app_id: app.id.clone(),
                    app_name: app.display_name.clone(),
                    status: UninstallStatus::Failed,
                    exit_code: None,
                    command_executed: cmd_line.to_string(),
                    message: format!("Failed to launch Steam: {e}"),
                    used_quiet: false,
                    duration_ms: start.elapsed().as_millis() as u64,
                    blocked_popups: Vec::new(),
                },
            };
        }
        #[cfg(not(windows))]
        {
            return UninstallResult {
                app_id: app.id.clone(),
                app_name: app.display_name.clone(),
                status: UninstallStatus::Failed,
                exit_code: None,
                command_executed: cmd_line.to_string(),
                message: "Uninstall execution is only supported on Windows.".to_string(),
                used_quiet: false,
                duration_ms: start.elapsed().as_millis() as u64,
                blocked_popups: Vec::new(),
            };
        }
    }

    // Start the browser popup guard BEFORE spawning so the baseline PID snapshot
    // excludes any browser processes launched by the uninstaller.
    let guard = if block_browser_popups {
        Some(BrowserPopupGuard::start(
            &app.install_location,
            &app.uninstaller_location,
        ))
    } else {
        None
    };

    let spawn_result = spawn_windows_command(cmd_line);
    let mut child = match spawn_result {
        Ok(c) => c,
        Err(err) => {
            if let Some(g) = guard {
                let _ = g.finish(Duration::ZERO);
            }
            return UninstallResult {
                app_id: app.id.clone(),
                app_name: app.display_name.clone(),
                status: UninstallStatus::Failed,
                exit_code: None,
                command_executed: cmd_line.to_string(),
                message: err,
                used_quiet,
                duration_ms: start.elapsed().as_millis() as u64,
                blocked_popups: Vec::new(),
            };
        }
    };

    if let Some(ref g) = guard {
        g.attach_child(&child);
    }

    let wait_start = Instant::now();
    let exit_status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => {
                if let Some(limit) = timeout {
                    if wait_start.elapsed() >= limit {
                        let _ = child.kill();
                        let _ = child.wait();
                        let blocked_popups = guard
                            .map(|g| g.finish(Duration::from_millis(200)))
                            .unwrap_or_default();
                        return UninstallResult {
                            app_id: app.id.clone(),
                            app_name: app.display_name.clone(),
                            status: UninstallStatus::Failed,
                            exit_code: None,
                            command_executed: cmd_line.to_string(),
                            message: format!(
                                "Quiet uninstaller timed out after {} seconds and was terminated.",
                                limit.as_secs()
                            ),
                            used_quiet,
                            duration_ms: start.elapsed().as_millis() as u64,
                            blocked_popups,
                        };
                    }
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(e) => break Err(e.to_string()),
        }
    };

    // Keep guarding briefly after exit so Inno/NSIS/MSI post-exit survey websites get caught too.
    let blocked_popups = guard
        .map(|g| g.finish(Duration::from_millis(1200)))
        .unwrap_or_default();

    match exit_status {
        Ok(status) => {
            let code = status.code().unwrap_or(0);
            let (st, mut msg) = interpret_exit_code(app.uninstaller_kind, code);
            if !blocked_popups.is_empty() {
                let n = blocked_popups.len();
                msg.push_str(&format!(
                    " Blocked {n} website popup{}.",
                    if n == 1 { "" } else { "s" }
                ));
            }
            UninstallResult {
                app_id: app.id.clone(),
                app_name: app.display_name.clone(),
                status: st,
                exit_code: Some(code),
                command_executed: cmd_line.to_string(),
                message: msg,
                used_quiet,
                duration_ms: start.elapsed().as_millis() as u64,
                blocked_popups,
            }
        }
        Err(err) => UninstallResult {
            app_id: app.id.clone(),
            app_name: app.display_name.clone(),
            status: UninstallStatus::Failed,
            exit_code: None,
            command_executed: cmd_line.to_string(),
            message: format!("Error waiting for uninstaller process: {err}"),
            used_quiet,
            duration_ms: start.elapsed().as_millis() as u64,
            blocked_popups,
        },
    }
}

fn spawn_windows_command(cmd_line: &str) -> Result<std::process::Child, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Some(parsed) = parse_command_line(cmd_line) {
            let mut cmd = Command::new(&parsed.executable);
            if !parsed.arguments.is_empty() {
                cmd.raw_arg(&parsed.arguments);
            }
            cmd.stdin(Stdio::null());
            if let Ok(child) = cmd.spawn() {
                return Ok(child);
            }
        }
        // Fallback via cmd.exe /C for complex shell commands or env-var paths
        let mut fallback = Command::new("cmd.exe");
        fallback.raw_arg(format!("/C {cmd_line}")).stdin(Stdio::null());
        fallback
            .spawn()
            .map_err(|e| format!("Failed to start uninstaller command '{cmd_line}': {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = (parse_command_line(cmd_line), Stdio::null());
        Err("Running Windows uninstallers is only supported on Windows.".to_string())
    }
}

/// Interprets Windows/MSI/NSIS uninstaller exit codes.
pub fn interpret_exit_code(kind: UninstallerType, code: i32) -> (UninstallStatus, String) {
    match code {
        0 => (UninstallStatus::Completed, "Uninstalled successfully.".to_string()),
        3010 => (
            UninstallStatus::RebootRequired,
            "Uninstalled successfully; a system restart is required to finish cleanup.".to_string(),
        ),
        1602 if kind == UninstallerType::Msiexec => (
            UninstallStatus::Skipped,
            "Uninstall was cancelled by the user (MSI 1602).".to_string(),
        ),
        1605 if kind == UninstallerType::Msiexec => (
            UninstallStatus::Completed,
            "MSI product is already uninstalled (MSI 1605).".to_string(),
        ),
        1 | 2 if kind == UninstallerType::Nsis => (
            UninstallStatus::Skipped,
            format!("NSIS uninstaller was aborted by user (code {code})."),
        ),
        1627 if kind == UninstallerType::Nsis => (
            UninstallStatus::Completed,
            "NSIS uninstaller finished cleanly (code 1627).".to_string(),
        ),
        -1073741510 => (
            UninstallStatus::Skipped,
            "Uninstaller was terminated by user (0xC000013A).".to_string(),
        ),
        2 => (
            UninstallStatus::Failed,
            "Exit code 2: The system cannot find the file specified.".to_string(),
        ),
        3 => (
            UninstallStatus::Failed,
            "Exit code 3: The system cannot find the path specified.".to_string(),
        ),
        5 => (
            UninstallStatus::Failed,
            "Exit code 5: Access denied. Try running as Administrator.".to_string(),
        ),
        9009 => (
            UninstallStatus::Failed,
            "Exit code 9009: Uninstaller executable was not found.".to_string(),
        ),
        -2147024846 => (
            UninstallStatus::Failed,
            "0x80070032: This app is part of Windows and cannot be uninstalled per-user."
                .to_string(),
        ),
        other => (
            UninstallStatus::Failed,
            format!("Uninstaller exited with error code {other}."),
        ),
    }
}

/// Force-removes a broken/orphaned uninstaller entry directly from the Windows Registry.
pub fn force_remove_registry_entry(app: &AppEntry) -> Result<String, String> {
    if app.registry_path.trim().is_empty() {
        return Err("This application does not have an Uninstall registry key.".to_string());
    }
    delete_registry_key(&app.registry_path)?;
    Ok(format!("Removed registry entry '{}'.", app.registry_path))
}

pub fn create_restore_point(description: &str) -> Result<String, String> {
    let desc = if description.trim().is_empty() {
        "EasyUninstaller - Before Uninstall"
    } else {
        description
    };
    create_system_restore_point(desc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interprets_msi_and_nsis_exit_codes() {
        assert_eq!(
            interpret_exit_code(UninstallerType::Msiexec, 1602).0,
            UninstallStatus::Skipped
        );
        assert_eq!(
            interpret_exit_code(UninstallerType::Msiexec, 3010).0,
            UninstallStatus::RebootRequired
        );
        assert_eq!(
            interpret_exit_code(UninstallerType::Nsis, 1627).0,
            UninstallStatus::Completed
        );
        assert_eq!(
            interpret_exit_code(UninstallerType::Unknown, 5).0,
            UninstallStatus::Failed
        );
    }

    #[test]
    fn simulation_uninstall_does_not_execute_command() {
        let app = AppEntry {
            display_name: "Demo".into(),
            uninstall_string: "msiexec /x {00000000-0000-0000-0000-000000000000}".into(),
            quiet_uninstall_string:
                "msiexec /x {00000000-0000-0000-0000-000000000000} /qn /norestart".into(),
            quiet_uninstall_possible: true,
            ..Default::default()
        };
        let res = run_uninstall(&UninstallRequest {
            app,
            prefer_quiet: true,
            retry_failed_quiet: true,
            auto_kill_stuck_quiet: true,
            stuck_timeout_seconds: 60,
            block_browser_popups: true,
            simulate: true,
        });
        assert_eq!(res.status, UninstallStatus::Completed);
        assert!(res.used_quiet);
        assert!(res.message.contains("Simulation"));
        assert!(res.blocked_popups.is_empty());
    }
}
