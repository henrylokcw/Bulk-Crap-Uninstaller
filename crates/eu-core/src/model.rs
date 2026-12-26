use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UninstallerType {
    Unknown,
    Msiexec,
    InnoSetup,
    Steam,
    Nsis,
    InstallShield,
    SdbInst,
    WindowsFeature,
    WindowsUpdate,
    StoreApp,
    SimpleDelete,
    Chocolatey,
    Scoop,
    Oculus,
    PowerShell,
}

impl UninstallerType {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Msiexec => "MSI (Windows Installer)",
            Self::InnoSetup => "Inno Setup",
            Self::Steam => "Steam",
            Self::Nsis => "NSIS",
            Self::InstallShield => "InstallShield",
            Self::SdbInst => "SdbInst",
            Self::WindowsFeature => "Windows Feature",
            Self::WindowsUpdate => "Windows Update",
            Self::StoreApp => "Microsoft Store App",
            Self::SimpleDelete => "Simple Delete (Orphaned)",
            Self::Chocolatey => "Chocolatey",
            Self::Scoop => "Scoop",
            Self::Oculus => "Oculus",
            Self::PowerShell => "PowerShell",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MachineType {
    Unknown,
    X86,
    X64,
    Arm64,
}

impl Default for MachineType {
    fn default() -> Self {
        Self::Unknown
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppEntry {
    pub id: String,
    pub display_name: String,
    pub display_name_trimmed: String,
    pub publisher: String,
    pub publisher_trimmed: String,
    pub display_version: String,
    pub comment: String,
    pub about_url: String,
    pub install_location: String,
    pub install_source: String,
    pub install_date: Option<String>,
    pub estimated_size_kb: u64,
    pub uninstall_string: String,
    pub quiet_uninstall_string: String,
    pub modify_path: String,
    pub display_icon: String,
    pub registry_path: String,
    pub registry_key_name: String,
    pub parent_key_name: String,
    pub bundle_provider_key: Option<String>,
    pub uninstaller_kind: UninstallerType,
    pub architecture: MachineType,
    pub is_registered: bool,
    pub is_protected: bool,
    pub system_component: bool,
    pub is_update: bool,
    pub is_orphaned: bool,
    pub is_store_app: bool,
    pub quiet_uninstall_possible: bool,
    pub uninstall_possible: bool,
    pub uninstaller_full_filename: String,
    pub uninstaller_location: String,
    pub sorted_executables: Vec<String>,
    pub rating_id: String,
    pub source_factory: String,
    #[serde(default)]
    pub additional_junk_paths: Vec<String>,
}

impl Default for AppEntry {
    fn default() -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            display_name: String::new(),
            display_name_trimmed: String::new(),
            publisher: String::new(),
            publisher_trimmed: String::new(),
            display_version: String::new(),
            comment: String::new(),
            about_url: String::new(),
            install_location: String::new(),
            install_source: String::new(),
            install_date: None,
            estimated_size_kb: 0,
            uninstall_string: String::new(),
            quiet_uninstall_string: String::new(),
            modify_path: String::new(),
            display_icon: String::new(),
            registry_path: String::new(),
            registry_key_name: String::new(),
            parent_key_name: String::new(),
            bundle_provider_key: None,
            uninstaller_kind: UninstallerType::Unknown,
            architecture: MachineType::Unknown,
            is_registered: false,
            is_protected: false,
            system_component: false,
            is_update: false,
            is_orphaned: false,
            is_store_app: false,
            quiet_uninstall_possible: false,
            uninstall_possible: false,
            uninstaller_full_filename: String::new(),
            uninstaller_location: String::new(),
            sorted_executables: Vec::new(),
            rating_id: String::new(),
            source_factory: String::new(),
            additional_junk_paths: Vec::new(),
        }
    }
}

impl AppEntry {
    pub fn has_valid_install_location(&self) -> bool {
        !self.install_location.trim().is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ConfidenceLevel {
    Unknown,
    Bad,
    Questionable,
    Good,
    VeryGood,
}

impl ConfidenceLevel {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Bad => "Bad",
            Self::Questionable => "Questionable",
            Self::Good => "Good",
            Self::VeryGood => "Very Good",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConfidenceRecord {
    pub change: i32,
    pub reason: String,
}

impl ConfidenceRecord {
    pub fn new(change: i32, reason: impl Into<String>) -> Self {
        Self {
            change,
            reason: reason.into(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfidenceCollection {
    pub parts: Vec<ConfidenceRecord>,
}

impl ConfidenceCollection {
    pub fn new() -> Self {
        Self { parts: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    pub fn add(&mut self, record: ConfidenceRecord) {
        if !self.parts.contains(&record) {
            self.parts.push(record);
        }
    }

    pub fn add_raw(&mut self, value: i32) {
        self.parts.push(ConfidenceRecord::new(value, String::new()));
    }

    pub fn add_range(&mut self, records: impl IntoIterator<Item = ConfidenceRecord>) {
        for r in records {
            if !self.parts.contains(&r) {
                self.parts.push(r);
            }
        }
    }

    pub fn raw_score(&self) -> i32 {
        self.parts.iter().map(|r| r.change).sum()
    }

    pub fn level(&self) -> ConfidenceLevel {
        if self.parts.is_empty() {
            return ConfidenceLevel::Unknown;
        }
        let score = self.raw_score();
        if score < 0 {
            ConfidenceLevel::Bad
        } else if score < 2 {
            ConfidenceLevel::Questionable
        } else if score < 5 {
            ConfidenceLevel::Good
        } else {
            ConfidenceLevel::VeryGood
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JunkKind {
    FileSystemDirectory,
    FileSystemFile,
    RegistryKey,
    RegistryValue,
    Shortcut,
    StartupEntry,
}

impl JunkKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::FileSystemDirectory => "Folder",
            Self::FileSystemFile => "File",
            Self::RegistryKey => "Registry Key",
            Self::RegistryValue => "Registry Value",
            Self::Shortcut => "Shortcut",
            Self::StartupEntry => "Startup Entry",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JunkItem {
    pub id: String,
    pub kind: JunkKind,
    pub category: String,
    pub path: String,
    pub value_name: Option<String>,
    pub display_name: String,
    pub app_name: String,
    pub size_bytes: u64,
    pub confidence: ConfidenceCollection,
    pub confidence_level: ConfidenceLevel,
    pub confidence_score: i32,
}

impl JunkItem {
    pub fn new(
        kind: JunkKind,
        category: impl Into<String>,
        path: impl Into<String>,
        value_name: Option<String>,
        display_name: impl Into<String>,
        app_name: impl Into<String>,
        size_bytes: u64,
        confidence: ConfidenceCollection,
    ) -> Self {
        let confidence_level = confidence.level();
        let confidence_score = confidence.raw_score();
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            kind,
            category: category.into(),
            path: path.into(),
            value_name,
            display_name: display_name.into(),
            app_name: app_name.into(),
            size_bytes,
            confidence,
            confidence_level,
            confidence_score,
        }
    }

    pub fn recompute_confidence(&mut self) {
        self.confidence_level = self.confidence.level();
        self.confidence_score = self.confidence.raw_score();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::System
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub scan_registry: bool,
    pub scan_store_apps: bool,
    pub scan_steam: bool,
    pub scan_scoop: bool,
    pub scan_chocolatey: bool,
    pub scan_windows_features: bool,
    pub scan_windows_updates: bool,
    pub scan_orphaned_directories: bool,
    pub custom_program_files: Vec<String>,
    pub prefer_quiet_uninstall: bool,
    pub retry_failed_quiet: bool,
    pub auto_kill_stuck_quiet: bool,
    pub stuck_timeout_seconds: u32,
    pub create_restore_point: bool,
    pub auto_scan_leftovers: bool,
    pub block_browser_popups: bool,
    pub simulate_only: bool,
    pub delete_to_recycle_bin: bool,
    pub backup_registry_before_delete: bool,
    pub registry_backup_dir: String,
    pub default_junk_confidence_threshold: ConfidenceLevel,
    pub show_system_components: bool,
    pub show_protected_apps: bool,
    pub show_updates: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            scan_registry: true,
            scan_store_apps: true,
            scan_steam: true,
            scan_scoop: true,
            scan_chocolatey: true,
            scan_windows_features: false,
            scan_windows_updates: false,
            scan_orphaned_directories: true,
            custom_program_files: Vec::new(),
            prefer_quiet_uninstall: true,
            retry_failed_quiet: true,
            auto_kill_stuck_quiet: true,
            stuck_timeout_seconds: 120,
            create_restore_point: false,
            auto_scan_leftovers: true,
            block_browser_popups: true,
            simulate_only: false,
            delete_to_recycle_bin: true,
            backup_registry_before_delete: true,
            registry_backup_dir: String::new(),
            default_junk_confidence_threshold: ConfidenceLevel::Good,
            show_system_components: false,
            show_protected_apps: false,
            show_updates: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UninstallStatus {
    Waiting,
    Uninstalling,
    Completed,
    Skipped,
    Failed,
    RebootRequired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UninstallRequest {
    pub app: AppEntry,
    pub prefer_quiet: bool,
    pub retry_failed_quiet: bool,
    pub auto_kill_stuck_quiet: bool,
    pub stuck_timeout_seconds: u32,
    #[serde(default = "default_true")]
    pub block_browser_popups: bool,
    pub simulate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UninstallResult {
    pub app_id: String,
    pub app_name: String,
    pub status: UninstallStatus,
    pub exit_code: Option<i32>,
    pub command_executed: String,
    pub message: String,
    pub used_quiet: bool,
    pub duration_ms: u64,
    #[serde(default)]
    pub blocked_popups: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanLeftoversRequest {
    pub targets: Vec<AppEntry>,
    pub all_apps: Vec<AppEntry>,
    #[serde(default)]
    pub custom_program_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteLeftoversRequest {
    pub items: Vec<JunkItem>,
    pub move_to_recycle_bin: bool,
    pub backup_registry: bool,
    pub backup_dir: String,
    pub simulate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockingProcessInfo {
    pub pid: u32,
    pub app_name: String,
    pub service_name: String,
    pub executable_path: String,
    pub app_type: String,
    pub is_critical: bool,
    pub locked_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckLocksRequest {
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminateProcessesRequest {
    pub pids: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminateProcessResult {
    pub pid: u32,
    pub succeeded: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfUninstallInfo {
    pub is_installed: bool,
    pub uninstaller_path: Option<String>,
    pub install_dir: String,
    pub settings_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteItemResult {
    pub item_id: String,
    pub display_name: String,
    pub kind: JunkKind,
    pub succeeded: bool,
    pub message: String,
    pub backup_path: Option<String>,
    #[serde(default)]
    pub locking_processes: Vec<LockingProcessInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteLeftoversReport {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub bytes_freed: u64,
    pub results: Vec<DeleteItemResult>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupSource {
    RegistryCurrentUserRun,
    RegistryCurrentUserWow64Run,
    RegistryCurrentUserRunOnce,
    RegistryLocalMachineRun,
    RegistryLocalMachineRunOnce,
    RegistryLocalMachineWow64Run,
    StartupFolderUser,
    StartupFolderCommon,
    StoreAppStartupTask,
}

impl StartupSource {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::RegistryCurrentUserRun => "Registry (Current User)",
            Self::RegistryCurrentUserWow64Run => "Registry (Current User 32-bit)",
            Self::RegistryCurrentUserRunOnce => "Registry RunOnce (User)",
            Self::RegistryLocalMachineRun => "Registry (All Users)",
            Self::RegistryLocalMachineRunOnce => "Registry RunOnce (Machine)",
            Self::RegistryLocalMachineWow64Run => "Registry (All Users 32-bit)",
            Self::StartupFolderUser => "Startup Folder (User)",
            Self::StartupFolderCommon => "Startup Folder (All Users)",
            Self::StoreAppStartupTask => "Packaged App Startup Task",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub publisher: String,
    pub command: String,
    pub executable_path: String,
    #[serde(default)]
    pub icon_path: String,
    pub location: String,
    #[serde(default)]
    pub startup_approved_key: String,
    pub source: StartupSource,
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub can_delete: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetStartupEnabledRequest {
    pub item: StartupItem,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportFormat {
    Json,
    Csv,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportAppsRequest {
    pub apps: Vec<AppEntry>,
    pub output_path: String,
    pub format: ExportFormat,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanAppsResponse {
    pub apps: Vec<AppEntry>,
    pub scan_duration_ms: u64,
    pub warnings: Vec<String>,
}
