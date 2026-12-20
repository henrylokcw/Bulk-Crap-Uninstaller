//! Uninstaller classification, command-line parsing, quiet uninstall synthesis,
//! and display name/version cleanup ported from BCUninstaller.

use once_cell::sync::Lazy;
use regex::Regex;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use crate::model::{AppEntry, UninstallerType};
use crate::safety::{normalize_path, path_parent};

static GUID_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\{?[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\}?").unwrap()
});

static INNO_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)^unins\d{3}$").unwrap());

static VERSION_SUFFIX_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\s*(?:v(?:er(?:sion)?)?\.?\s*)?\d+(?:\.\d+){1,3}(?:\s*(?:\(?(?:x86|x64|64-?bit|32-?bit|arm64)\)?))?\s*$")
        .unwrap()
});

static CORP_SUFFIX_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)[,\s]+(?:inc\.?|llc\.?|ltd\.?|corp(?:oration)?\.?|co\.?|gmbh|s\.a\.|b\.v\.|pty\.?)\s*$")
        .unwrap()
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedCommand {
    pub executable: String,
    pub arguments: String,
}

/// Parses a Windows uninstall command string into `(executable, arguments)`.
pub fn parse_command_line(cmd: &str) -> Option<ParsedCommand> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = rest.find('"') {
            let exe = rest[..end_quote].trim().to_string();
            let args = rest[end_quote + 1..].trim().to_string();
            return Some(ParsedCommand {
                executable: exe,
                arguments: args,
            });
        }
    }

    // Handle unquoted paths containing spaces by finding `.exe` / `.msi` / `.bat` / `.cmd` / `.ps1`
    let lower = trimmed.to_lowercase();
    for ext in [".exe", ".msi", ".bat", ".cmd", ".ps1", ".com"] {
        if let Some(idx) = lower.find(ext) {
            let end = idx + ext.len();
            let boundary_ok = end == trimmed.len()
                || trimmed.as_bytes()[end].is_ascii_whitespace()
                || trimmed.as_bytes()[end] == b'"';
            if boundary_ok {
                let exe = trimmed[..end].trim().trim_matches('"').to_string();
                let args = trimmed[end..].trim().to_string();
                return Some(ParsedCommand {
                    executable: exe,
                    arguments: args,
                });
            }
        }
    }

    // Fallback: split on first whitespace
    match trimmed.split_once(char::is_whitespace) {
        Some((exe, args)) => Some(ParsedCommand {
            executable: exe.trim().to_string(),
            arguments: args.trim().to_string(),
        }),
        None => Some(ParsedCommand {
            executable: trimmed.to_string(),
            arguments: String::new(),
        }),
    }
}

pub fn extract_guid(input: &str) -> Option<String> {
    GUID_RE.find(input).map(|m| {
        let raw = m.as_str().trim_matches('{').trim_matches('}');
        format!("{{{}}}", raw.to_uppercase())
    })
}

pub fn path_points_to_msiexec(cmd: &str) -> bool {
    let lower = cmd.to_lowercase();
    lower.contains("msiexec.exe") || lower.starts_with("msiexec ") || lower == "msiexec"
}

pub fn detect_uninstaller_type(uninstall_string: &str) -> UninstallerType {
    if uninstall_string.trim().is_empty() {
        return UninstallerType::Unknown;
    }
    let lower = uninstall_string.to_lowercase();

    if path_points_to_msiexec(uninstall_string)
        || (lower.contains(r"\package cache\{") && lower.contains("}\\") && lower.contains(".exe"))
    {
        return UninstallerType::Msiexec;
    }

    if lower.contains("sdbinst") && lower.contains(".sdb") {
        return UninstallerType::SdbInst;
    }

    if lower.contains(r"installshield installation information\{") {
        return UninstallerType::InstallShield;
    }

    if lower.contains("powershell.exe") || lower.contains("pwsh.exe") || lower.contains(".ps1") {
        return UninstallerType::PowerShell;
    }

    if lower.starts_with("steam://") || lower.contains("steam.exe") {
        return UninstallerType::Steam;
    }

    if let Some(parsed) = parse_command_line(uninstall_string) {
        let path = Path::new(&parsed.executable);
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            if INNO_RE.is_match(stem) {
                let dat_path = path.with_extension("dat");
                if dat_path.exists() {
                    return UninstallerType::InnoSetup;
                }
            }
        }
        if path.is_file() && binary_contains_nsis_signature(path) {
            return UninstallerType::Nsis;
        }
    }

    UninstallerType::Unknown
}

fn binary_contains_nsis_signature(path: &Path) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let mut reader = BufReader::new(file);
    let mut buf = Vec::new();
    // Limit scan to first 2 MB for speed
    let mut total = 0usize;
    while total < 2 * 1024 * 1024 {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) => break,
            Ok(n) => {
                total += n;
                if buf.windows(8).any(|w| w == b"Nullsoft") {
                    return true;
                }
            }
            Err(_) => break,
        }
    }
    false
}

/// Cleans display names by stripping trailing version numbers and architecture suffixes
/// for accurate leftover matching (matches BCUninstaller's DisplayNameTrimmed).
pub fn trim_display_name(name: &str) -> String {
    let mut s = name.trim().to_string();
    loop {
        let cleaned = VERSION_SUFFIX_RE.replace(&s, "").trim().to_string();
        if cleaned == s || cleaned.is_empty() {
            break;
        }
        s = cleaned;
    }
    s.trim_matches(|c: char| c == '-' || c == ' ' || c == '.').to_string()
}

pub fn trim_publisher(publisher: &str) -> String {
    let mut s = publisher.trim().to_string();
    loop {
        let cleaned = CORP_SUFFIX_RE.replace(&s, "").trim().to_string();
        if cleaned == s || cleaned.is_empty() {
            break;
        }
        s = cleaned;
    }
    s.trim_matches(|c: char| c == ',' || c == '.' || c == ' ').to_string()
}

pub fn cleanup_display_version(version: &str) -> String {
    let v = version.trim().trim_start_matches(['v', 'V', ' ']);
    v.to_string()
}

/// Synthesizes quiet uninstall commands and populates derived fields on an `AppEntry`.
pub fn enrich_entry(entry: &mut AppEntry) {
    if entry.display_name.trim().is_empty() && !entry.registry_key_name.is_empty() {
        entry.display_name = entry.registry_key_name.clone();
    }
    entry.display_name_trimmed = trim_display_name(&entry.display_name);
    entry.publisher_trimmed = trim_publisher(&entry.publisher);
    entry.display_version = cleanup_display_version(&entry.display_version);

    if !entry.install_location.is_empty() {
        entry.install_location = normalize_path(&entry.install_location);
    }

    // Determine uninstaller type if still unknown
    if entry.uninstaller_kind == UninstallerType::Unknown {
        let probe = if !entry.uninstall_string.is_empty() {
            entry.uninstall_string.as_str()
        } else {
            entry.quiet_uninstall_string.as_str()
        };
        if !probe.is_empty() {
            entry.uninstaller_kind = detect_uninstaller_type(probe);
        } else if !entry.install_location.is_empty() {
            entry.uninstaller_kind = UninstallerType::SimpleDelete;
        }
    }

    // Extract uninstaller executable & directory
    let primary_cmd = if !entry.uninstall_string.is_empty() {
        entry.uninstall_string.as_str()
    } else {
        entry.quiet_uninstall_string.as_str()
    };
    if let Some(parsed) = parse_command_line(primary_cmd) {
        if parsed.executable.contains('\\') || parsed.executable.contains('/') {
            let norm = normalize_path(&parsed.executable);
            entry.uninstaller_location = path_parent(&norm);
            entry.uninstaller_full_filename = norm;
        }
    }

    // Infer install location from uninstaller location if missing
    if entry.install_location.is_empty()
        && !entry.uninstaller_location.is_empty()
        && !entry.uninstaller_location.to_lowercase().contains(r"\windows\")
        && !entry.uninstaller_location.to_lowercase().contains(r"\package cache\")
        && !entry.uninstaller_location.to_lowercase().contains("installshield installation information")
    {
        entry.install_location = entry.uninstaller_location.clone();
    }

    // Synthesize QuietUninstallString when possible (just like BCUninstaller InfoAdders)
    if entry.quiet_uninstall_string.trim().is_empty() {
        match entry.uninstaller_kind {
            UninstallerType::Msiexec => {
                if let Some(guid) = entry
                    .bundle_provider_key
                    .clone()
                    .or_else(|| extract_guid(&entry.uninstall_string))
                {
                    if path_points_to_msiexec(&entry.uninstall_string)
                        || entry.uninstall_string.is_empty()
                    {
                        entry.quiet_uninstall_string = format!("msiexec.exe /x {guid} /qn /norestart");
                        if entry.uninstall_string.is_empty() {
                            entry.uninstall_string = format!("msiexec.exe /x {guid}");
                        }
                    } else if let Some(parsed) = parse_command_line(&entry.uninstall_string) {
                        // WiX Burn bundle in Package Cache
                        entry.quiet_uninstall_string =
                            format!("\"{}\" /uninstall /quiet /norestart", parsed.executable);
                    }
                }
            }
            UninstallerType::InnoSetup => {
                if let Some(parsed) = parse_command_line(&entry.uninstall_string) {
                    entry.quiet_uninstall_string = format!(
                        "\"{}\" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART",
                        parsed.executable
                    );
                }
            }
            UninstallerType::Nsis => {
                if let Some(parsed) = parse_command_line(&entry.uninstall_string) {
                    entry.quiet_uninstall_string = format!("\"{}\" /S", parsed.executable);
                }
            }
            UninstallerType::StoreApp
            | UninstallerType::Scoop
            | UninstallerType::Chocolatey
            | UninstallerType::WindowsFeature
            | UninstallerType::SimpleDelete => {
                entry.quiet_uninstall_string = entry.uninstall_string.clone();
            }
            _ => {}
        }
    }

    entry.uninstall_possible = !entry.uninstall_string.trim().is_empty()
        || !entry.quiet_uninstall_string.trim().is_empty()
        || (entry.uninstaller_kind == UninstallerType::SimpleDelete
            && !entry.install_location.is_empty());

    entry.quiet_uninstall_possible = !entry.quiet_uninstall_string.trim().is_empty()
        || entry.uninstaller_kind == UninstallerType::SimpleDelete;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_and_unquoted_commands() {
        let p = parse_command_line(r#""C:\Program Files\App\unins000.exe" /SILENT"#).unwrap();
        assert_eq!(p.executable, r"C:\Program Files\App\unins000.exe");
        assert_eq!(p.arguments, "/SILENT");

        let p2 = parse_command_line(r"C:\Program Files\My App\uninstall.exe /S").unwrap();
        assert_eq!(p2.executable, r"C:\Program Files\My App\uninstall.exe");
        assert_eq!(p2.arguments, "/S");
    }

    #[test]
    fn synthesizes_msi_quiet_uninstall_string() {
        let mut entry = AppEntry {
            display_name: "Sample Tool 2.4.1 (64-bit)".into(),
            publisher: "Acme Software, Inc.".into(),
            uninstall_string: "MsiExec.exe /I{12345678-1234-1234-1234-1234567890AB}".into(),
            uninstaller_kind: UninstallerType::Msiexec,
            ..Default::default()
        };
        enrich_entry(&mut entry);
        assert_eq!(entry.display_name_trimmed, "Sample Tool");
        assert_eq!(entry.publisher_trimmed, "Acme Software");
        assert_eq!(
            entry.quiet_uninstall_string,
            "msiexec.exe /x {12345678-1234-1234-1234-1234567890AB} /qn /norestart"
        );
        assert!(entry.quiet_uninstall_possible);
    }

    #[test]
    fn synthesizes_inno_and_nsis_quiet_commands() {
        let mut inno = AppEntry {
            display_name: "TestApp".into(),
            uninstall_string: r#""C:\Program Files\TestApp\unins000.exe""#.into(),
            uninstaller_kind: UninstallerType::InnoSetup,
            ..Default::default()
        };
        enrich_entry(&mut inno);
        assert!(inno.quiet_uninstall_string.contains("/VERYSILENT"));

        let mut nsis = AppEntry {
            display_name: "NsisApp".into(),
            uninstall_string: r#""C:\Program Files\NsisApp\uninstall.exe""#.into(),
            uninstaller_kind: UninstallerType::Nsis,
            ..Default::default()
        };
        enrich_entry(&mut nsis);
        assert_eq!(
            nsis.quiet_uninstall_string,
            r#""C:\Program Files\NsisApp\uninstall.exe" /S"#
        );
    }
}
