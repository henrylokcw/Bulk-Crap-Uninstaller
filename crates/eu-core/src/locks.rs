//! Native Windows file-lock detection using the Restart Manager API (`rstrtmgr.dll`),
//! process termination helper, and self-uninstaller discovery.

use std::collections::HashMap;
use std::path::Path;

use crate::model::{LockingProcessInfo, SelfUninstallInfo, TerminateProcessResult};
use crate::settings::default_settings_path;

/// Finds all Windows processes currently holding open handles to any of the given
/// files or files inside the given directories.
pub fn find_locking_processes_for_paths(paths: &[String]) -> Vec<LockingProcessInfo> {
    let mut by_pid: HashMap<u32, LockingProcessInfo> = HashMap::new();

    for path_str in paths {
        let p = Path::new(path_str);
        if !p.exists() {
            continue;
        }
        let target_files = collect_files_to_probe(p, 200);
        if target_files.is_empty() {
            continue;
        }
        for proc_info in query_restart_manager(&target_files, path_str) {
            by_pid
                .entry(proc_info.pid)
                .and_modify(|existing| {
                    for lp in &proc_info.locked_paths {
                        if !existing.locked_paths.contains(lp) {
                            existing.locked_paths.push(lp.clone());
                        }
                    }
                })
                .or_insert(proc_info);
        }
    }

    let mut list: Vec<LockingProcessInfo> = by_pid.into_values().collect();
    list.sort_by(|a, b| {
        a.is_critical
            .cmp(&b.is_critical)
            .then_with(|| a.app_name.to_lowercase().cmp(&b.app_name.to_lowercase()))
            .then_with(|| a.pid.cmp(&b.pid))
    });
    list
}

fn collect_files_to_probe(path: &Path, limit: usize) -> Vec<String> {
    if path.is_file() {
        return vec![path.to_string_lossy().into_owned()];
    }
    if !path.is_dir() {
        return Vec::new();
    }

    let mut priority = Vec::new();
    let mut regular = Vec::new();

    for entry in walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let s = entry.path().to_string_lossy().into_owned();
        let ext = entry
            .path()
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if matches!(
            ext.as_str(),
            "exe" | "dll" | "sys" | "ocx" | "db" | "sqlite" | "ldb" | "log" | "lock" | "dat"
        ) {
            priority.push(s);
        } else {
            regular.push(s);
        }
        if priority.len() + regular.len() >= limit * 2 {
            break;
        }
    }

    priority.extend(regular);
    priority.truncate(limit);
    priority
}

#[cfg(windows)]
fn query_restart_manager(file_paths: &[String], display_root: &str) -> Vec<LockingProcessInfo> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_MORE_DATA};
    use windows_sys::Win32::System::RestartManager::{
        RmConsole, RmCritical, RmEndSession, RmExplorer, RmGetList, RmMainWindow, RmOtherWindow,
        RmRegisterResources, RmService, RmStartSession, RM_PROCESS_INFO,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let mut session_handle: u32 = 0;
    let mut session_key: [u16; 64] = [0; 64];

    let start_err = unsafe { RmStartSession(&mut session_handle, 0, session_key.as_mut_ptr()) };
    if start_err != 0 {
        return Vec::new();
    }

    let result = (|| {
        let wide_paths: Vec<Vec<u16>> = file_paths
            .iter()
            .map(|p| OsStr::new(p).encode_wide().chain(std::iter::once(0)).collect())
            .collect();
        let ptrs: Vec<*const u16> = wide_paths.iter().map(|w| w.as_ptr()).collect();

        let reg_err = unsafe {
            RmRegisterResources(
                session_handle,
                ptrs.len() as u32,
                ptrs.as_ptr(),
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
            )
        };
        if reg_err != 0 {
            return Vec::new();
        }

        let mut needed: u32 = 0;
        let mut count: u32 = 0;
        let mut reboot_reasons: u32 = 0;

        let first = unsafe {
            RmGetList(
                session_handle,
                &mut needed,
                &mut count,
                std::ptr::null_mut(),
                &mut reboot_reasons,
            )
        };

        if first != ERROR_MORE_DATA || needed == 0 {
            return Vec::new();
        }

        let mut infos: Vec<RM_PROCESS_INFO> = vec![unsafe { std::mem::zeroed() }; needed as usize];
        count = needed;
        let second = unsafe {
            RmGetList(
                session_handle,
                &mut needed,
                &mut count,
                infos.as_mut_ptr(),
                &mut reboot_reasons,
            )
        };
        if second != 0 {
            return Vec::new();
        }

        let self_pid = std::process::id();
        let mut out = Vec::new();

        for info in infos.into_iter().take(count as usize) {
            let pid = info.Process.dwProcessId;
            if pid == 0 || pid == self_pid {
                continue;
            }
            let app_name = utf16_slice_to_string(&info.strAppName);
            let service_name = utf16_slice_to_string(&info.strServiceShortName);
            let (app_type, is_critical) = match info.ApplicationType {
                x if x == RmMainWindow => ("Desktop App", false),
                x if x == RmOtherWindow => ("Background Window", false),
                x if x == RmService => ("Windows Service", false),
                x if x == RmExplorer => ("Windows Explorer", true),
                x if x == RmConsole => ("Console Process", false),
                x if x == RmCritical => ("Critical System Process", true),
                _ => ("Process", false),
            };

            let mut exe_path = String::new();
            let proc_handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if !proc_handle.is_null() {
                let mut buf = vec![0u16; 1024];
                let mut len = buf.len() as u32;
                let ok = unsafe {
                    QueryFullProcessImageNameW(proc_handle, 0, buf.as_mut_ptr(), &mut len)
                };
                if ok != 0 && len > 0 {
                    exe_path = String::from_utf16_lossy(&buf[..len as usize]);
                }
                unsafe {
                    CloseHandle(proc_handle);
                }
            }

            let display_app = if !app_name.is_empty() {
                app_name
            } else if !exe_path.is_empty() {
                Path::new(&exe_path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Unknown Process")
                    .to_string()
            } else {
                format!("PID {pid}")
            };

            out.push(LockingProcessInfo {
                pid,
                app_name: display_app,
                service_name,
                executable_path: exe_path,
                app_type: app_type.to_string(),
                is_critical,
                locked_paths: vec![display_root.to_string()],
            });
        }
        out
    })();

    unsafe {
        RmEndSession(session_handle);
    }

    result
}

#[cfg(windows)]
fn utf16_slice_to_string(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end]).trim().to_string()
}

#[cfg(not(windows))]
fn query_restart_manager(_file_paths: &[String], _display_root: &str) -> Vec<LockingProcessInfo> {
    Vec::new()
}

/// Terminates the specified process IDs (refusing to terminate self or PID 0/4).
pub fn terminate_processes(pids: &[u32]) -> Vec<TerminateProcessResult> {
    let self_pid = std::process::id();
    let mut results = Vec::with_capacity(pids.len());

    for &pid in pids {
        if pid == 0 || pid == 4 || pid == self_pid {
            results.push(TerminateProcessResult {
                pid,
                succeeded: false,
                message: "Refused to terminate protected system or self process.".to_string(),
            });
            continue;
        }
        results.push(terminate_single_process(pid));
    }

    // Give Windows a brief moment to close released file handles before retry delete
    if results.iter().any(|r| r.succeeded) {
        std::thread::sleep(std::time::Duration::from_millis(350));
    }

    results
}

#[cfg(windows)]
fn terminate_single_process(pid: u32) -> TerminateProcessResult {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, TerminateProcess, PROCESS_TERMINATE,
    };

    let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
    if handle.is_null() {
        return TerminateProcessResult {
            pid,
            succeeded: false,
            message: format!("Could not open PID {pid} (may require Administrator privileges or already exited)."),
        };
    }

    let ok = unsafe { TerminateProcess(handle, 1) };
    unsafe {
        CloseHandle(handle);
    }

    if ok != 0 {
        TerminateProcessResult {
            pid,
            succeeded: true,
            message: format!("Terminated process PID {pid}."),
        }
    } else {
        TerminateProcessResult {
            pid,
            succeeded: false,
            message: format!("Failed to terminate process PID {pid}."),
        }
    }
}

#[cfg(not(windows))]
fn terminate_single_process(pid: u32) -> TerminateProcessResult {
    TerminateProcessResult {
        pid,
        succeeded: false,
        message: "Process termination is only supported on Windows.".to_string(),
    }
}

/// Locates Bulk Crap Uninstaller's own Inno Setup uninstaller (`unins000.exe`) or registry uninstall string.
pub fn get_self_uninstall_info() -> SelfUninstallInfo {
    let install_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_string_lossy().into_owned()))
        .unwrap_or_default();

    let settings_dir = default_settings_path()
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();

    // 1. Check Inno Setup unins000.exe (or unins*.exe) right next to our executable
    let mut uninstaller_path: Option<String> = None;
    if !install_dir.is_empty() {
        let candidate = Path::new(&install_dir).join("unins000.exe");
        if candidate.is_file() {
            uninstaller_path = Some(candidate.to_string_lossy().into_owned());
        } else if let Ok(entries) = std::fs::read_dir(&install_dir) {
            for e in entries.flatten() {
                let p = e.path();
                if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                    let lower = name.to_lowercase();
                    if lower.starts_with("unins") && lower.ends_with(".exe") && p.is_file() {
                        uninstaller_path = Some(p.to_string_lossy().into_owned());
                        break;
                    }
                }
            }
        }
    }

    // 2. Fallback: check Inno Setup Uninstall registry keys for EasyUninstaller (and legacy upgrade)
    if uninstaller_path.is_none() {
        const APP_ID_KEYS: &[&str] = &[
            r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{A7E4B219-6D31-4C8A-9E15-2B8F4C9D1A63}_is1",
            r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{A7E4B219-6D31-4C8A-9E15-2B8F4C9D1A63}_is1",
            r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{D3F9E4A2-8C12-4F55-9A3B-7F2E1A0C6B44}_is1",
            r"HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{D3F9E4A2-8C12-4F55-9A3B-7F2E1A0C6B44}_is1",
        ];
        for key in APP_ID_KEYS {
            if let Some(raw) = crate::platform::read_registry_string(key, "UninstallString") {
                if let Some(parsed) = crate::classifier::parse_command_line(&raw) {
                    if Path::new(&parsed.executable).is_file() {
                        uninstaller_path = Some(parsed.executable);
                        break;
                    }
                }
            }
        }
    }

    SelfUninstallInfo {
        is_installed: uninstaller_path.is_some(),
        uninstaller_path,
        install_dir,
        settings_dir,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_to_terminate_system_or_self_pids() {
        let res = terminate_processes(&[0, 4, std::process::id()]);
        assert_eq!(res.len(), 3);
        assert!(res.iter().all(|r| !r.succeeded));
    }

    #[test]
    fn self_uninstall_info_populates_paths() {
        let info = get_self_uninstall_info();
        assert!(!info.install_dir.is_empty());
    }
}
