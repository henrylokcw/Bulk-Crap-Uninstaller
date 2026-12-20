//! Path safety guards, blacklists, and normalization ported from BCUninstaller.

use std::collections::HashSet;
use std::path::Path;

/// Directory names that must never be suggested for leftover deletion.
pub const DIRECTORY_NAME_BLACKLIST: &[&str] = &[
    "Microsoft",
    "Microsoft Games",
    "Temp",
    "Programs",
    "Common",
    "Common Files",
    "Clients",
    "Downloads",
    "Desktop",
    "Internet Explorer",
    "Windows",
    "Windows NT",
    "Windows Photo Viewer",
    "Windows Mail",
    "Windows Defender",
    "Windows Media Player",
    "Uninstall Information",
    "Reference Assemblies",
    "InstallShield Installation Information",
    "Installer",
    "winsxs",
    "WindowsApps",
    "DirectX",
    "DirectXRedist",
    "System32",
    "SysWOW64",
];

/// Directory names that are generic and earn a negative confidence score.
pub const QUESTIONABLE_DIRECTORY_NAMES: &[&str] = &[
    "install",
    "settings",
    "config",
    "configuration",
    "users",
    "data",
    "bin",
    "cache",
    "logs",
];

/// Registry key names under SOFTWARE that should always be skipped during scanning.
pub const REGISTRY_KEY_BLACKLIST: &[&str] = &[
    "Microsoft",
    "Wow6432Node",
    "Windows",
    "Classes",
    "Clients",
    "RegisteredApplications",
    "Policies",
];

/// Normalize a Windows/POSIX path for case-insensitive comparison.
pub fn normalize_path(path: &str) -> String {
    let trimmed = path.trim().trim_matches('"').trim();
    let replaced = trimmed.replace('/', "\\");
    let collapsed = collapse_backslashes(&replaced);
    let stripped = collapsed.trim_end_matches('\\');
    if stripped.len() == 2 && stripped.ends_with(':') {
        format!("{stripped}\\")
    } else {
        stripped.to_string()
    }
}

fn collapse_backslashes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_slash = false;
    for (idx, ch) in input.chars().enumerate() {
        if ch == '\\' {
            // Preserve leading UNC double backslash \\server\share
            if idx <= 1 || !prev_slash {
                out.push(ch);
            }
            prev_slash = true;
        } else {
            out.push(ch);
            prev_slash = false;
        }
    }
    out
}

pub fn paths_equal(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    normalize_path(a).eq_ignore_ascii_case(&normalize_path(b))
}

/// Returns true if `sub_path` is inside (or equal to, when `equal_is_inside`) `base_path`.
pub fn sub_path_is_inside_base_path(base_path: &str, sub_path: &str, equal_is_inside: bool) -> bool {
    if base_path.trim().is_empty() || sub_path.trim().is_empty() {
        return false;
    }
    let base = normalize_path(base_path).to_lowercase();
    let sub = normalize_path(sub_path).to_lowercase();
    if base == sub {
        return equal_is_inside;
    }
    let prefix = if base.ends_with('\\') {
        base
    } else {
        format!("{base}\\")
    };
    sub.starts_with(&prefix)
}

/// Returns the last component of a Windows or POSIX path.
pub fn path_leaf_name(path: &str) -> String {
    let norm = normalize_path(path);
    norm.rsplit('\\')
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Returns the parent directory string of a Windows or POSIX path.
pub fn path_parent(path: &str) -> String {
    let norm = normalize_path(path);
    match norm.rfind('\\') {
        Some(idx) if idx > 0 => norm[..idx].to_string(),
        _ => String::new(),
    }
}

pub fn is_blacklisted_directory_name(name: &str) -> bool {
    DIRECTORY_NAME_BLACKLIST
        .iter()
        .any(|b| b.eq_ignore_ascii_case(name))
}

pub fn is_questionable_directory_name(name: &str) -> bool {
    QUESTIONABLE_DIRECTORY_NAMES
        .iter()
        .any(|q| q.eq_ignore_ascii_case(name))
}

pub fn is_blacklisted_registry_key(name: &str) -> bool {
    REGISTRY_KEY_BLACKLIST
        .iter()
        .any(|b| b.eq_ignore_ascii_case(name))
}

/// Checks if a directory is a protected Windows system folder or blacklisted directory.
pub fn is_system_directory(
    dir_path: &str,
    windows_dir: &str,
    downloads_dir: Option<&str>,
) -> bool {
    if dir_path.trim().is_empty() {
        return true;
    }
    let norm = normalize_path(dir_path);
    // Protect drive roots like C:\
    if norm.len() <= 3 && norm.ends_with(":\\") {
        return true;
    }
    if !windows_dir.is_empty() && sub_path_is_inside_base_path(windows_dir, &norm, true) {
        return true;
    }
    if let Some(dl) = downloads_dir {
        if !dl.is_empty() && sub_path_is_inside_base_path(dl, &norm, true) {
            return true;
        }
    }
    let leaf = path_leaf_name(&norm);
    if is_blacklisted_directory_name(&leaf) {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(meta) = std::fs::metadata(Path::new(&norm)) {
            const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
            if (meta.file_attributes() & FILE_ATTRIBUTE_SYSTEM) != 0 {
                return true;
            }
        }
    }
    let _ = Path::new(&norm);
    false
}

/// Checks if `dir` is inside a known folder set.
pub fn is_known_folder(path: &str, known_folders: &HashSet<String>) -> bool {
    if path.trim().is_empty() {
        return false;
    }
    known_folders.contains(&normalize_path(path).to_lowercase())
}

/// Returns true if `location` is still used by another installed application.
pub fn check_if_dir_is_still_used(location: &str, other_install_locations: &[String]) -> bool {
    if location.trim().is_empty() {
        return false;
    }
    let loc_norm = normalize_path(location).to_lowercase();
    other_install_locations.iter().any(|other| {
        if other.trim().is_empty() {
            return false;
        }
        let other_norm = normalize_path(other).to_lowercase();
        other_norm == loc_norm || other_norm.starts_with(&format!("{loc_norm}\\"))
    })
}

/// Returns true if `candidate` points to our own application directory.
pub fn points_to_self(candidate: &str, self_app_dir: &str) -> bool {
    if self_app_dir.trim().is_empty() || candidate.trim().is_empty() {
        return false;
    }
    sub_path_is_inside_base_path(self_app_dir, candidate, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_and_compare_paths() {
        assert_eq!(
            normalize_path(r#""C:/Program Files/MyApp/""#),
            r"C:\Program Files\MyApp"
        );
        assert!(paths_equal(
            r"C:\Program Files\App\",
            r"c:/program files/app"
        ));
    }

    #[test]
    fn sub_path_checks_respect_boundaries() {
        assert!(sub_path_is_inside_base_path(
            r"C:\Program Files\Foo",
            r"C:\Program Files\Foo\bin\app.exe",
            true
        ));
        assert!(!sub_path_is_inside_base_path(
            r"C:\Program Files\Foo",
            r"C:\Program Files\FooBar\app.exe",
            true
        ));
    }

    #[test]
    fn system_directory_protection_works() {
        assert!(is_system_directory(
            r"C:\Windows\System32",
            r"C:\Windows",
            None
        ));
        assert!(is_system_directory(r"C:\", r"C:\Windows", None));
        assert!(is_system_directory(
            r"C:\Program Files\Microsoft",
            r"C:\Windows",
            None
        ));
        assert!(!is_system_directory(
            r"C:\Program Files\MyCustomApp",
            r"C:\Windows",
            None
        ));
    }

    #[test]
    fn dir_still_used_detection() {
        let others = vec![r"C:\Program Files\Acme\Suite\ToolB".to_string()];
        assert!(check_if_dir_is_still_used(
            r"C:\Program Files\Acme",
            &others
        ));
        assert!(!check_if_dir_is_still_used(
            r"C:\Program Files\Other",
            &others
        ));
    }
}
