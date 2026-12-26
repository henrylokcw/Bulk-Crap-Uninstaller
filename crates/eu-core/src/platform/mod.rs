//! Platform-specific OS operations (Windows native implementation + non-Windows stub for unit testing).

use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct SystemPaths {
    pub windows_dir: String,
    pub program_files_64: Option<String>,
    pub program_files_32: Option<String>,
    pub appdata_roaming: Option<String>,
    pub appdata_local: Option<String>,
    pub appdata_locallow: Option<String>,
    pub program_data: Option<String>,
    pub user_profile: Option<String>,
    pub downloads_dir: Option<String>,
    pub user_desktop: Option<String>,
    pub common_desktop: Option<String>,
    pub user_start_programs: Option<String>,
    pub common_start_programs: Option<String>,
    pub user_startup: Option<String>,
    pub common_startup: Option<String>,
    pub self_app_dir: String,
}

impl SystemPaths {
    pub fn known_folders_lower(&self) -> HashSet<String> {
        let mut set = HashSet::new();
        let candidates = [
            Some(self.windows_dir.as_str()),
            self.program_files_64.as_deref(),
            self.program_files_32.as_deref(),
            self.appdata_roaming.as_deref(),
            self.appdata_local.as_deref(),
            self.appdata_locallow.as_deref(),
            self.program_data.as_deref(),
            self.user_profile.as_deref(),
            self.downloads_dir.as_deref(),
            self.user_desktop.as_deref(),
            self.common_desktop.as_deref(),
            self.user_start_programs.as_deref(),
            self.common_start_programs.as_deref(),
            self.user_startup.as_deref(),
            self.common_startup.as_deref(),
        ];
        for c in candidates.into_iter().flatten() {
            if !c.trim().is_empty() {
                set.insert(crate::safety::normalize_path(c).to_lowercase());
            }
        }
        set
    }

    pub fn junk_search_dirs(&self, custom_program_files: &[String]) -> Vec<String> {
        let mut dirs = Vec::new();
        for p in [
            self.user_start_programs.as_ref(),
            self.common_start_programs.as_ref(),
            self.appdata_roaming.as_ref(),
            self.program_data.as_ref(),
            self.appdata_local.as_ref(),
            self.appdata_locallow.as_ref(),
            self.program_files_64.as_ref(),
            self.program_files_32.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if !p.is_empty() {
                dirs.push(p.clone());
            }
        }

        // VirtualStore subdirectories under %LOCALAPPDATA%\VirtualStore
        if let Some(local) = &self.appdata_local {
            let vs = std::path::Path::new(local).join("VirtualStore");
            if let Ok(entries) = std::fs::read_dir(vs) {
                for entry in entries.flatten() {
                    if entry.path().is_dir() {
                        dirs.push(entry.path().to_string_lossy().into_owned());
                    }
                }
            }
        }

        for custom in custom_program_files {
            if !custom.trim().is_empty() {
                dirs.push(custom.clone());
            }
        }

        // Deduplicate case-insensitively
        let mut seen = HashSet::new();
        dirs.retain(|d| {
            let key = crate::safety::normalize_path(d).to_lowercase();
            seen.insert(key)
        });
        dirs
    }

    pub fn all_program_files_dirs(&self, custom_program_files: &[String]) -> Vec<String> {
        let mut dirs = Vec::new();
        if let Some(p) = &self.program_files_64 {
            dirs.push(p.clone());
        }
        if let Some(p) = &self.program_files_32 {
            dirs.push(p.clone());
        }
        if let Some(roaming) = &self.appdata_roaming {
            dirs.push(format!(r"{roaming}\Programs"));
        }
        if let Some(local) = &self.appdata_local {
            dirs.push(format!(r"{local}\Programs"));
        }
        if let Some(pd) = &self.program_data {
            dirs.push(format!(r"{pd}\Programs"));
        }
        for custom in custom_program_files {
            if !custom.trim().is_empty() {
                dirs.push(custom.clone());
            }
        }
        let mut seen = HashSet::new();
        dirs.retain(|d| {
            let key = crate::safety::normalize_path(d).to_lowercase();
            seen.insert(key)
        });
        dirs
    }
}

#[derive(Debug, Clone)]
pub struct RegValueEntry {
    pub name: String,
    pub string_value: Option<String>,
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
mod stub;
#[cfg(not(windows))]
pub use stub::*;
