//! Real-time blocker for uninstaller website popups ("Why did you uninstall?" survey pages).
//!
//! Uses a two-layer non-invasive Windows strategy that never modifies the user's registry,
//! default browser settings, or already-open browser windows:
//! 1. Assigns the uninstaller process tree to a Windows Job Object linked to an I/O Completion
//!    Port (`JOB_OBJECT_MSG_NEW_PROCESS`), intercepting child browser / URL-launcher spawns
//!    within sub-millisecond latency.
//! 2. Runs a fast baseline-diff monitor for out-of-tree launches (such as MSI `msiserver`
//!    custom actions, COM/DCOM `ShellExecute`, or orphaned temp-uninstaller helpers) and keeps
//!    watching briefly after the uninstaller exits to catch trailing goodbye pages.

use std::path::Path;

/// Context describing the currently running uninstaller so we never block the uninstaller
/// itself or legitimate self-uninstall helper executables.
#[derive(Debug, Clone, Default)]
pub struct PopupGuardContext {
    pub root_pid: u32,
    pub self_pid: u32,
    pub app_install_location: String,
    pub app_uninstaller_location: String,
}

const KNOWN_BROWSERS: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "opera_gx.exe",
    "vivaldi.exe",
    "iexplore.exe",
    "arc.exe",
    "zen.exe",
    "waterfox.exe",
    "librewolf.exe",
    "floorp.exe",
    "thorium.exe",
    "chromium.exe",
    "yandex.exe",
    "browser.exe",
    "seamonkey.exe",
    "palemoon.exe",
    "maxthon.exe",
    "tor.exe",
    "duckduckgo.exe",
    "comet.exe",
    "dia.exe",
    "iron.exe",
    "epic.exe",
    "cent.exe",
    "slimjet.exe",
    "midori.exe",
    "whale.exe",
    "qqbrowser.exe",
    "360chrome.exe",
    "360se.exe",
    "sogouexplorer.exe",
    "ucbrowser.exe",
    "avgbrowser.exe",
    "avastbrowser.exe",
    "ccleanerbrowser.exe",
];

const SUSPICIOUS_OUT_OF_TREE_PARENTS: &[&str] = &[
    "msiexec.exe",
    "rundll32.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "wscript.exe",
    "cscript.exe",
    "mshta.exe",
    "svchost.exe",
    "dllhost.exe",
    "runtimebroker.exe",
    "openwith.exe",
];

pub fn is_known_browser_exe(exe_name_lower: &str) -> bool {
    KNOWN_BROWSERS.contains(&exe_name_lower)
}

/// Extracts the first `http://` or `https://` URL found inside a process command line.
pub fn extract_http_url(cmd_line: &str) -> Option<String> {
    let lower = cmd_line.to_ascii_lowercase();
    let start = lower
        .find("https://")
        .into_iter()
        .chain(lower.find("http://"))
        .min()?;

    let rest = &cmd_line[start..];
    let end = rest
        .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | ')' | '`' | ';'))
        .unwrap_or(rest.len());
    let candidate = rest[..end].trim_end_matches(|c: char| matches!(c, ',' | '.'));
    if candidate.len() > "http://".len() {
        Some(candidate.to_string())
    } else {
        None
    }
}

fn has_explicit_uninstall_switch(cmd_lower: &str) -> bool {
    // Only consider explicit CLI flags (not words inside URLs).
    cmd_lower.split_whitespace().any(|tok| {
        let t = tok.trim_matches(|c| c == '"' || c == '\'');
        t == "--uninstall"
            || t == "/uninstall"
            || t == "-uninstall"
            || t.starts_with("--uninstall=")
            || t == "--force-uninstall"
            || t == "/x"
    })
}

fn normalize_dir_prefix(dir: &str) -> Option<String> {
    let trimmed = dir.trim().trim_matches('"').trim_end_matches(['\\', '/']);
    if trimmed.len() < 4 {
        return None;
    }
    Some(trimmed.replace('/', "\\").to_ascii_lowercase())
}

fn is_inside_app_dirs(exe_path: &str, ctx: &PopupGuardContext) -> bool {
    let exe_norm = exe_path.trim().replace('/', "\\").to_ascii_lowercase();
    if exe_norm.is_empty() {
        return false;
    }
    for dir in [&ctx.app_install_location, &ctx.app_uninstaller_location] {
        if let Some(prefix) = normalize_dir_prefix(dir) {
            if exe_norm.starts_with(&prefix)
                && exe_norm.as_bytes().get(prefix.len()) == Some(&b'\\')
            {
                return true;
            }
        }
    }
    false
}

/// Decides whether a parent process looks like an uninstaller or OS shell broker that may
/// spawn a survey webpage on behalf of an uninstaller (e.g., MSI custom action or temp helper).
pub fn is_suspicious_parent(
    parent_exe_name_lower: &str,
    parent_exe_path: &str,
    parent_exited: bool,
    ctx: &PopupGuardContext,
) -> bool {
    if parent_exited {
        return true;
    }
    if SUSPICIOUS_OUT_OF_TREE_PARENTS.contains(&parent_exe_name_lower) {
        return true;
    }
    if parent_exe_name_lower.contains("unins")
        || parent_exe_name_lower.contains("setup")
        || parent_exe_name_lower.contains("install")
        || parent_exe_name_lower == "au_.exe"
        || parent_exe_name_lower.starts_with("_iu")
    {
        return true;
    }
    if is_inside_app_dirs(parent_exe_path, ctx) {
        return true;
    }
    let path_lower = parent_exe_path.replace('/', "\\").to_ascii_lowercase();
    path_lower.contains("\\appdata\\local\\temp\\") || path_lower.contains("\\windows\\temp\\")
}

/// Classifies whether a newly spawned process is an uninstaller website popup that should be
/// terminated immediately. Returns `Some(label)` (the blocked URL or executable name) if it
/// should be blocked, or `None` to allow it.
pub fn classify_popup_process(
    pid: u32,
    exe_path: &str,
    exe_name: &str,
    cmd_line: &str,
    is_in_job_tree: bool,
    parent_is_suspicious: bool,
    ctx: &PopupGuardContext,
) -> Option<String> {
    if pid == 0 || pid == 4 || pid == ctx.self_pid || pid == ctx.root_pid {
        return None;
    }

    let name_lower = if !exe_name.is_empty() {
        exe_name.to_ascii_lowercase()
    } else {
        Path::new(exe_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
    };

    if name_lower.is_empty() {
        return None;
    }

    let cmd_lower = cmd_line.to_ascii_lowercase();
    let extracted_url = extract_http_url(cmd_line);

    // 1. Known web browsers
    if is_known_browser_exe(&name_lower) {
        if let Some(url) = extracted_url {
            if is_in_job_tree || parent_is_suspicious {
                return Some(url);
            }
            return None;
        }

        if is_in_job_tree {
            // Browser launched directly by the uninstaller tree with a URL-like arg or no uninstall flag.
            if cmd_lower.contains("--single-argument")
                || cmd_lower.contains("www.")
                || cmd_lower.contains(".html")
                || cmd_lower.contains(".htm")
            {
                return Some(name_lower);
            }
            if !is_inside_app_dirs(exe_path, ctx) && !has_explicit_uninstall_switch(&cmd_lower) {
                return Some(name_lower);
            }
        }
        return None;
    }

    // 2. Windows URL protocol / shell launchers used by uninstallers to open survey sites
    if name_lower == "rundll32.exe" {
        if (is_in_job_tree || parent_is_suspicious)
            && (cmd_lower.contains("url.dll")
                || cmd_lower.contains("fileprotocolhandler")
                || extracted_url.is_some())
        {
            return Some(extracted_url.unwrap_or_else(|| "rundll32 url.dll".to_string()));
        }
        return None;
    }

    if matches!(
        name_lower.as_str(),
        "explorer.exe" | "openwith.exe" | "mshta.exe"
    ) {
        if (is_in_job_tree || parent_is_suspicious) && extracted_url.is_some() {
            return extracted_url;
        }
        return None;
    }

    if name_lower == "cmd.exe" && is_in_job_tree {
        if let Some(url) = extracted_url {
            if cmd_lower.contains("start ") || cmd_lower.contains("start\t") {
                return Some(url);
            }
        }
        return None;
    }

    if matches!(name_lower.as_str(), "powershell.exe" | "pwsh.exe") && is_in_job_tree {
        if let Some(url) = extracted_url {
            if cmd_lower.contains("start-process")
                || cmd_lower.contains("start ")
                || cmd_lower.contains("explorer")
                || cmd_lower.contains("shellexecute")
            {
                return Some(url);
            }
        }
        return None;
    }

    if matches!(name_lower.as_str(), "wscript.exe" | "cscript.exe") && is_in_job_tree {
        if let Some(url) = extracted_url {
            return Some(url);
        }
        return None;
    }

    None
}

// ---------------------------------------------------------------------------
// Platform implementation
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod platform_impl {
    use super::*;
    use std::collections::{HashMap, HashSet};
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::IO::{
        CreateIoCompletionPort, GetQueuedCompletionStatus, PostQueuedCompletionStatus, OVERLAPPED,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectAssociateCompletionPortInformation,
        SetInformationJobObject, JOBOBJECT_ASSOCIATE_COMPLETION_PORT,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };

    const JOB_OBJECT_MSG_NEW_PROCESS: u32 = 6;
    const COMPLETION_KEY_JOB: usize = 1;
    const COMPLETION_KEY_SHUTDOWN: usize = 2;
    const PROCESS_COMMAND_LINE_INFORMATION: u32 = 60;

    #[repr(C)]
    struct UnicodeString {
        length: u16,
        maximum_length: u16,
        buffer: *mut u16,
    }

    type NtQueryInformationProcessFn = unsafe extern "system" fn(
        process_handle: HANDLE,
        process_information_class: u32,
        process_information: *mut core::ffi::c_void,
        process_information_length: u32,
        return_length: *mut u32,
    ) -> i32;

    struct SendHandle(HANDLE);
    unsafe impl Send for SendHandle {}
    impl SendHandle {
        fn raw(&self) -> HANDLE {
            self.0
        }
    }

    pub struct BrowserPopupGuard {
        job: HANDLE,
        iocp: HANDLE,
        stop: Arc<AtomicBool>,
        blocked: Arc<Mutex<Vec<String>>>,
        ctx: Arc<Mutex<PopupGuardContext>>,
        tracked_pids: Arc<Mutex<HashSet<u32>>>,
        iocp_thread: Option<JoinHandle<()>>,
        poll_thread: Option<JoinHandle<()>>,
    }

    impl BrowserPopupGuard {
        pub fn start(app_install_location: &str, app_uninstaller_location: &str) -> Self {
            let baseline = snapshot_processes();
            let baseline_pids: HashSet<u32> = baseline.keys().copied().collect();

            let ctx = Arc::new(Mutex::new(PopupGuardContext {
                root_pid: 0,
                self_pid: std::process::id(),
                app_install_location: app_install_location.to_string(),
                app_uninstaller_location: app_uninstaller_location.to_string(),
            }));
            let stop = Arc::new(AtomicBool::new(false));
            let blocked = Arc::new(Mutex::new(Vec::<String>::new()));
            let tracked_pids = Arc::new(Mutex::new(HashSet::<u32>::new()));

            let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            let iocp = if !job.is_null() {
                let port =
                    unsafe { CreateIoCompletionPort(INVALID_HANDLE_VALUE, std::ptr::null_mut(), 0, 1) };
                if !port.is_null() {
                    let assoc = JOBOBJECT_ASSOCIATE_COMPLETION_PORT {
                        CompletionKey: COMPLETION_KEY_JOB as *mut core::ffi::c_void,
                        CompletionPort: port,
                    };
                    let ok = unsafe {
                        SetInformationJobObject(
                            job,
                            JobObjectAssociateCompletionPortInformation,
                            &assoc as *const _ as *const core::ffi::c_void,
                            std::mem::size_of::<JOBOBJECT_ASSOCIATE_COMPLETION_PORT>() as u32,
                        )
                    };
                    if ok != 0 {
                        port
                    } else {
                        unsafe { CloseHandle(port) };
                        std::ptr::null_mut()
                    }
                } else {
                    std::ptr::null_mut()
                }
            } else {
                std::ptr::null_mut()
            };

            let iocp_thread = if !iocp.is_null() {
                let iocp_send = SendHandle(iocp);
                let stop_c = Arc::clone(&stop);
                let blocked_c = Arc::clone(&blocked);
                let ctx_c = Arc::clone(&ctx);
                let tracked_c = Arc::clone(&tracked_pids);
                Some(std::thread::spawn(move || {
                    let port = iocp_send.raw();
                    let mut seen_job_pids = HashSet::<u32>::new();
                    while !stop_c.load(Ordering::Relaxed) {
                        let mut msg_id: u32 = 0;
                        let mut key: usize = 0;
                        let mut overlapped: *mut OVERLAPPED = std::ptr::null_mut();
                        let ok = unsafe {
                            GetQueuedCompletionStatus(
                                port,
                                &mut msg_id,
                                &mut key,
                                &mut overlapped,
                                50,
                            )
                        };
                        if ok == 0 {
                            continue;
                        }
                        if key == COMPLETION_KEY_SHUTDOWN {
                            break;
                        }
                        if key == COMPLETION_KEY_JOB && msg_id == JOB_OBJECT_MSG_NEW_PROCESS {
                            let child_pid = overlapped as usize as u32;
                            if child_pid != 0 && seen_job_pids.insert(child_pid) {
                                if let Ok(mut set) = tracked_c.lock() {
                                    set.insert(child_pid);
                                }
                                inspect_and_maybe_terminate(
                                    child_pid,
                                    true,
                                    true,
                                    &ctx_c,
                                    &blocked_c,
                                );
                            }
                        }
                    }
                }))
            } else {
                None
            };

            let poll_thread = {
                let stop_c = Arc::clone(&stop);
                let blocked_c = Arc::clone(&blocked);
                let ctx_c = Arc::clone(&ctx);
                let tracked_c = Arc::clone(&tracked_pids);
                Some(std::thread::spawn(move || {
                    let mut seen = baseline_pids;
                    while !stop_c.load(Ordering::Relaxed) {
                        let snap = snapshot_processes();
                        let tracked_snapshot = tracked_c
                            .lock()
                            .map(|g| g.clone())
                            .unwrap_or_default();

                        // Propagate tracked tree via parent PIDs in case a child escaped the Job Object
                        let mut newly_tracked = Vec::new();
                        for (&pid, info) in &snap {
                            if !seen.contains(&pid) && tracked_snapshot.contains(&info.parent_pid) {
                                newly_tracked.push(pid);
                            }
                        }
                        if !newly_tracked.is_empty() {
                            if let Ok(mut set) = tracked_c.lock() {
                                for p in &newly_tracked {
                                    set.insert(*p);
                                }
                            }
                        }

                        for (&pid, info) in &snap {
                            if !seen.insert(pid) {
                                continue;
                            }
                            let name_lower = info.exe_name.to_ascii_lowercase();
                            let is_in_tree = tracked_snapshot.contains(&pid)
                                || tracked_snapshot.contains(&info.parent_pid);

                            let quick_candidate = is_known_browser_exe(&name_lower)
                                || matches!(
                                    name_lower.as_str(),
                                    "rundll32.exe"
                                        | "explorer.exe"
                                        | "openwith.exe"
                                        | "mshta.exe"
                                        | "cmd.exe"
                                        | "powershell.exe"
                                        | "pwsh.exe"
                                        | "wscript.exe"
                                        | "cscript.exe"
                                );
                            if !quick_candidate {
                                continue;
                            }

                            let parent_suspicious = if is_in_tree {
                                true
                            } else if let Some(parent_info) = snap.get(&info.parent_pid) {
                                let parent_path = query_process_image_path_by_pid(info.parent_pid)
                                    .unwrap_or_default();
                                let ctx_guard =
                                    ctx_c.lock().map(|g| g.clone()).unwrap_or_default();
                                is_suspicious_parent(
                                    &parent_info.exe_name.to_ascii_lowercase(),
                                    &parent_path,
                                    false,
                                    &ctx_guard,
                                )
                            } else {
                                // Parent already exited (common for Inno/NSIS/temp goodbye popups)
                                true
                            };

                            if is_in_tree || parent_suspicious {
                                inspect_and_maybe_terminate(
                                    pid,
                                    is_in_tree,
                                    parent_suspicious,
                                    &ctx_c,
                                    &blocked_c,
                                );
                            }
                        }

                        std::thread::sleep(Duration::from_millis(20));
                    }
                }))
            };

            Self {
                job,
                iocp,
                stop,
                blocked,
                ctx,
                tracked_pids,
                iocp_thread,
                poll_thread,
            }
        }

        pub fn attach_child(&self, child: &std::process::Child) {
            let pid = child.id();
            if let Ok(mut guard) = self.ctx.lock() {
                guard.root_pid = pid;
            }
            if let Ok(mut set) = self.tracked_pids.lock() {
                set.insert(pid);
            }
            if !self.job.is_null() {
                let raw = child.as_raw_handle() as HANDLE;
                unsafe {
                    let _ = AssignProcessToJobObject(self.job, raw);
                }
            }
        }

        /// Keeps monitoring for a short grace window after the uninstaller exits to catch
        /// trailing survey pages spawned right at exit, then shuts down cleanly and returns
        /// the list of blocked popup targets.
        pub fn finish(mut self, grace: Duration) -> Vec<String> {
            let deadline = Instant::now() + grace;
            while Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(50));
            }
            self.shutdown();
            self.blocked
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default()
        }

        fn shutdown(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if !self.iocp.is_null() {
                unsafe {
                    let _ = PostQueuedCompletionStatus(
                        self.iocp,
                        0,
                        COMPLETION_KEY_SHUTDOWN,
                        std::ptr::null_mut(),
                    );
                }
            }
            if let Some(t) = self.iocp_thread.take() {
                let _ = t.join();
            }
            if let Some(t) = self.poll_thread.take() {
                let _ = t.join();
            }
            if !self.iocp.is_null() {
                unsafe { CloseHandle(self.iocp) };
                self.iocp = std::ptr::null_mut();
            }
            if !self.job.is_null() {
                unsafe { CloseHandle(self.job) };
                self.job = std::ptr::null_mut();
            }
        }
    }

    impl Drop for BrowserPopupGuard {
        fn drop(&mut self) {
            self.shutdown();
        }
    }

    struct SnapProc {
        parent_pid: u32,
        exe_name: String,
    }

    fn snapshot_processes() -> HashMap<u32, SnapProc> {
        let mut map = HashMap::new();
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap.is_null() || snap == INVALID_HANDLE_VALUE {
            return map;
        }

        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                map.insert(
                    entry.th32ProcessID,
                    SnapProc {
                        parent_pid: entry.th32ParentProcessID,
                        exe_name,
                    },
                );
                if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                    break;
                }
            }
        }

        unsafe { CloseHandle(snap) };
        map
    }

    fn inspect_and_maybe_terminate(
        pid: u32,
        is_in_job_tree: bool,
        parent_is_suspicious: bool,
        ctx_lock: &Arc<Mutex<PopupGuardContext>>,
        blocked_lock: &Arc<Mutex<Vec<String>>>,
    ) {
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
                0,
                pid,
            )
        };
        if handle.is_null() {
            return;
        }

        let exe_path = query_process_image_path(handle).unwrap_or_default();
        let exe_name = Path::new(&exe_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let cmd_line = query_process_command_line(handle).unwrap_or_default();
        let ctx = ctx_lock.lock().map(|g| g.clone()).unwrap_or_default();

        if let Some(label) = classify_popup_process(
            pid,
            &exe_path,
            &exe_name,
            &cmd_line,
            is_in_job_tree,
            parent_is_suspicious,
            &ctx,
        ) {
            let ok = unsafe { TerminateProcess(handle, 1) };
            if ok != 0 {
                if let Ok(mut list) = blocked_lock.lock() {
                    if !list.contains(&label) {
                        list.push(label);
                    }
                }
            }
        }

        unsafe { CloseHandle(handle) };
    }

    fn query_process_image_path_by_pid(pid: u32) -> Option<String> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return None;
        }
        let path = query_process_image_path(handle);
        unsafe { CloseHandle(handle) };
        path
    }

    fn query_process_image_path(handle: HANDLE) -> Option<String> {
        let mut buf = vec![0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) };
        if ok != 0 && size > 0 {
            Some(String::from_utf16_lossy(&buf[..size as usize]))
        } else {
            None
        }
    }

    fn query_process_command_line(handle: HANDLE) -> Option<String> {
        let ntdll_wide: Vec<u16> = OsStr::new("ntdll.dll")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let module = unsafe { GetModuleHandleW(ntdll_wide.as_ptr()) };
        if module.is_null() {
            return None;
        }
        let proc_addr =
            unsafe { GetProcAddress(module, b"NtQueryInformationProcess\0".as_ptr()) }?;
        let nt_query: NtQueryInformationProcessFn = unsafe { std::mem::transmute(proc_addr) };

        let mut buf = vec![0u8; 4096];
        let mut ret_len: u32 = 0;
        let mut status = unsafe {
            nt_query(
                handle,
                PROCESS_COMMAND_LINE_INFORMATION,
                buf.as_mut_ptr() as *mut core::ffi::c_void,
                buf.len() as u32,
                &mut ret_len,
            )
        };

        if status < 0 && ret_len > buf.len() as u32 && ret_len <= 131_072 {
            buf.resize(ret_len as usize, 0);
            status = unsafe {
                nt_query(
                    handle,
                    PROCESS_COMMAND_LINE_INFORMATION,
                    buf.as_mut_ptr() as *mut core::ffi::c_void,
                    buf.len() as u32,
                    &mut ret_len,
                )
            };
        }

        if status < 0 || buf.len() < std::mem::size_of::<UnicodeString>() {
            return None;
        }

        let us = unsafe { &*(buf.as_ptr() as *const UnicodeString) };
        if us.buffer.is_null() || us.length == 0 {
            return None;
        }

        let buf_start = buf.as_ptr() as usize;
        let buf_end = buf_start + buf.len();
        let str_start = us.buffer as usize;
        let byte_len = us.length as usize;
        if str_start < buf_start || str_start.saturating_add(byte_len) > buf_end {
            return None;
        }

        let slice = unsafe { std::slice::from_raw_parts(us.buffer, byte_len / 2) };
        Some(String::from_utf16_lossy(slice))
    }
}

#[cfg(not(windows))]
mod platform_impl {
    use std::time::Duration;

    pub struct BrowserPopupGuard;

    impl BrowserPopupGuard {
        pub fn start(_app_install_location: &str, _app_uninstaller_location: &str) -> Self {
            Self
        }

        pub fn attach_child(&self, _child: &std::process::Child) {}

        pub fn finish(self, _grace: Duration) -> Vec<String> {
            Vec::new()
        }
    }
}

pub use platform_impl::BrowserPopupGuard;

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ctx() -> PopupGuardContext {
        PopupGuardContext {
            root_pid: 1000,
            self_pid: 500,
            app_install_location: r"C:\Program Files\DemoApp".to_string(),
            app_uninstaller_location: r"C:\Program Files\DemoApp".to_string(),
        }
    }

    #[test]
    fn extracts_survey_urls_from_browser_command_lines() {
        let cmd = r#""C:\Program Files\Google\Chrome\Application\chrome.exe" --single-argument "https://example.com/why-did-you-uninstall?ver=2.0""#;
        assert_eq!(
            extract_http_url(cmd).as_deref(),
            Some("https://example.com/why-did-you-uninstall?ver=2.0")
        );

        let cmd2 = r#"rundll32.exe url.dll,FileProtocolHandler http://vendor.test/goodbye.html"#;
        assert_eq!(
            extract_http_url(cmd2).as_deref(),
            Some("http://vendor.test/goodbye.html")
        );
    }

    #[test]
    fn blocks_browser_launched_by_uninstaller_with_survey_url() {
        let ctx = sample_ctx();
        let blocked = classify_popup_process(
            2001,
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            "msedge.exe",
            r#""C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe" --single-argument https://demoapp.com/uninstall-survey"#,
            true,
            true,
            &ctx,
        );
        assert_eq!(
            blocked.as_deref(),
            Some("https://demoapp.com/uninstall-survey")
        );
    }

    #[test]
    fn blocks_rundll32_and_cmd_start_url_launchers_in_job_tree() {
        let ctx = sample_ctx();
        assert!(classify_popup_process(
            2002,
            r"C:\Windows\System32\rundll32.exe",
            "rundll32.exe",
            r#"rundll32.exe url.dll,FileProtocolHandler https://survey.example.org/bye"#,
            true,
            true,
            &ctx,
        )
        .is_some());

        assert!(classify_popup_process(
            2003,
            r"C:\Windows\System32\cmd.exe",
            "cmd.exe",
            r#"cmd.exe /c start "" "https://survey.example.org/feedback""#,
            true,
            true,
            &ctx,
        )
        .is_some());
    }

    #[test]
    fn allows_legitimate_browser_uninstall_and_unrelated_user_browser() {
        let chrome_ctx = PopupGuardContext {
            root_pid: 1000,
            self_pid: 500,
            app_install_location: r"C:\Program Files\Google\Chrome\Application".to_string(),
            app_uninstaller_location: r"C:\Program Files\Google\Chrome\Application\130\Installer"
                .to_string(),
        };

        // Chrome's own uninstall switch inside its install dir must NOT be blocked
        assert!(classify_popup_process(
            2004,
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            "chrome.exe",
            r#""C:\Program Files\Google\Chrome\Application\chrome.exe" --uninstall"#,
            true,
            true,
            &chrome_ctx,
        )
        .is_none());

        // User opening Chrome manually outside the uninstaller tree with no URL must NOT be blocked
        assert!(classify_popup_process(
            2005,
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            "chrome.exe",
            r#""C:\Program Files\Google\Chrome\Application\chrome.exe""#,
            false,
            false,
            &sample_ctx(),
        )
        .is_none());

        // User clicking a link from Slack (out-of-tree, non-suspicious parent) must NOT be blocked
        assert!(classify_popup_process(
            2006,
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            "chrome.exe",
            r#""C:\Program Files\Google\Chrome\Application\chrome.exe" https://github.com"#,
            false,
            false,
            &sample_ctx(),
        )
        .is_none());
    }

    #[test]
    fn blocks_out_of_tree_msi_custom_action_survey_popup() {
        let ctx = sample_ctx();
        let suspicious = is_suspicious_parent(
            "msiexec.exe",
            r"C:\Windows\System32\msiexec.exe",
            false,
            &ctx,
        );
        assert!(suspicious);

        let blocked = classify_popup_process(
            2007,
            r"C:\Program Files\Mozilla Firefox\firefox.exe",
            "firefox.exe",
            r#""C:\Program Files\Mozilla Firefox\firefox.exe" -osint -url "https://app.example.com/uninstall""#,
            false,
            suspicious,
            &ctx,
        );
        assert_eq!(blocked.as_deref(), Some("https://app.example.com/uninstall"));
    }
}
