using System.ComponentModel;
using System.Runtime.CompilerServices;
using System.Text.Json.Serialization;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;

namespace EasyUninstaller.WinUI.Models;

public enum ThemeMode
{
    System,
    Light,
    Dark
}

public enum ConfidenceLevel
{
    Unknown,
    Bad,
    Questionable,
    Good,
    VeryGood
}

public enum UninstallerType
{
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
    PowerShell
}

public enum MachineType
{
    Unknown,
    X86,
    X64,
    Arm64
}

public enum JunkKind
{
    FileSystemDirectory,
    FileSystemFile,
    RegistryKey,
    RegistryValue,
    Shortcut,
    StartupEntry
}

public enum UninstallStatus
{
    Waiting,
    Uninstalling,
    Completed,
    Skipped,
    Failed,
    RebootRequired
}

public enum StartupSource
{
    RegistryCurrentUserRun,
    RegistryCurrentUserWow64Run,
    RegistryCurrentUserRunOnce,
    RegistryLocalMachineRun,
    RegistryLocalMachineRunOnce,
    RegistryLocalMachineWow64Run,
    StartupFolderUser,
    StartupFolderCommon,
    StoreAppStartupTask
}

public enum ExportFormat
{
    Json,
    Csv
}

public sealed class FfiEnvelope<T>
{
    [JsonPropertyName("ok")]
    public bool Ok { get; set; }

    [JsonPropertyName("data")]
    public T? Data { get; set; }

    [JsonPropertyName("error")]
    public string? Error { get; set; }
}

public sealed class EngineInfo
{
    [JsonPropertyName("version")]
    public string Version { get; set; } = "0.1.0";

    [JsonPropertyName("is_admin")]
    public bool IsAdmin { get; set; }

    [JsonPropertyName("settings_path")]
    public string SettingsPath { get; set; } = string.Empty;
}

public sealed class AppSettings
{
    [JsonPropertyName("theme")]
    public ThemeMode Theme { get; set; } = ThemeMode.System;

    [JsonPropertyName("scan_registry")]
    public bool ScanRegistry { get; set; } = true;

    [JsonPropertyName("scan_store_apps")]
    public bool ScanStoreApps { get; set; } = true;

    [JsonPropertyName("scan_steam")]
    public bool ScanSteam { get; set; } = true;

    [JsonPropertyName("scan_scoop")]
    public bool ScanScoop { get; set; } = true;

    [JsonPropertyName("scan_chocolatey")]
    public bool ScanChocolatey { get; set; } = true;

    [JsonPropertyName("scan_windows_features")]
    public bool ScanWindowsFeatures { get; set; } = false;

    [JsonPropertyName("scan_windows_updates")]
    public bool ScanWindowsUpdates { get; set; } = false;

    [JsonPropertyName("scan_orphaned_directories")]
    public bool ScanOrphanedDirectories { get; set; } = true;

    [JsonPropertyName("custom_program_files")]
    public List<string> CustomProgramFiles { get; set; } = new();

    [JsonPropertyName("prefer_quiet_uninstall")]
    public bool PreferQuietUninstall { get; set; } = true;

    [JsonPropertyName("retry_failed_quiet")]
    public bool RetryFailedQuiet { get; set; } = true;

    [JsonPropertyName("auto_kill_stuck_quiet")]
    public bool AutoKillStuckQuiet { get; set; } = true;

    [JsonPropertyName("stuck_timeout_seconds")]
    public uint StuckTimeoutSeconds { get; set; } = 120;

    [JsonPropertyName("create_restore_point")]
    public bool CreateRestorePoint { get; set; } = false;

    [JsonPropertyName("auto_scan_leftovers")]
    public bool AutoScanLeftovers { get; set; } = true;

    [JsonPropertyName("block_browser_popups")]
    public bool BlockBrowserPopups { get; set; } = true;

    [JsonPropertyName("simulate_only")]
    public bool SimulateOnly { get; set; } = false;

    [JsonPropertyName("delete_to_recycle_bin")]
    public bool DeleteToRecycleBin { get; set; } = true;

    [JsonPropertyName("backup_registry_before_delete")]
    public bool BackupRegistryBeforeDelete { get; set; } = true;

    [JsonPropertyName("registry_backup_dir")]
    public string RegistryBackupDir { get; set; } = string.Empty;

    [JsonPropertyName("default_junk_confidence_threshold")]
    public ConfidenceLevel DefaultJunkConfidenceThreshold { get; set; } = ConfidenceLevel.Good;

    [JsonPropertyName("show_system_components")]
    public bool ShowSystemComponents { get; set; } = false;

    [JsonPropertyName("show_protected_apps")]
    public bool ShowProtectedApps { get; set; } = false;

    [JsonPropertyName("show_updates")]
    public bool ShowUpdates { get; set; } = false;
}

public sealed class AppEntry : INotifyPropertyChanged
{
    private bool _isSelected;
    private ImageSource? _appIcon;

    [JsonIgnore]
    public bool IsSelected
    {
        get => _isSelected;
        set
        {
            if (_isSelected != value)
            {
                _isSelected = value;
                OnPropertyChanged();
            }
        }
    }

    [JsonIgnore]
    public ImageSource? AppIcon
    {
        get => _appIcon;
        set
        {
            if (!ReferenceEquals(_appIcon, value))
            {
                _appIcon = value;
                OnPropertyChanged();
                OnPropertyChanged(nameof(FallbackIconVisibility));
            }
        }
    }

    [JsonIgnore]
    public Visibility FallbackIconVisibility => _appIcon is null ? Visibility.Visible : Visibility.Collapsed;

    [JsonIgnore]
    public string FallbackIconGlyph => UninstallerKind switch
    {
        UninstallerType.StoreApp => "\uE719",
        UninstallerType.Steam => "\uE7FC",
        UninstallerType.Msiexec => "\uE7B8",
        UninstallerType.SimpleDelete => "\uE8B7",
        UninstallerType.WindowsFeature or UninstallerType.WindowsUpdate => "\uE770",
        UninstallerType.Scoop or UninstallerType.Chocolatey or UninstallerType.PowerShell => "\uE756",
        _ => "\uE71D"
    };

    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("display_name")] public string DisplayName { get; set; } = string.Empty;
    [JsonPropertyName("display_name_trimmed")] public string DisplayNameTrimmed { get; set; } = string.Empty;
    [JsonPropertyName("publisher")] public string Publisher { get; set; } = string.Empty;
    [JsonPropertyName("publisher_trimmed")] public string PublisherTrimmed { get; set; } = string.Empty;
    [JsonPropertyName("display_version")] public string DisplayVersion { get; set; } = string.Empty;
    [JsonPropertyName("comment")] public string Comment { get; set; } = string.Empty;
    [JsonPropertyName("about_url")] public string AboutUrl { get; set; } = string.Empty;
    [JsonPropertyName("install_location")] public string InstallLocation { get; set; } = string.Empty;
    [JsonPropertyName("install_source")] public string InstallSource { get; set; } = string.Empty;
    [JsonPropertyName("install_date")] public string? InstallDate { get; set; }
    [JsonPropertyName("estimated_size_kb")] public ulong EstimatedSizeKb { get; set; }
    [JsonPropertyName("uninstall_string")] public string UninstallString { get; set; } = string.Empty;
    [JsonPropertyName("quiet_uninstall_string")] public string QuietUninstallString { get; set; } = string.Empty;
    [JsonPropertyName("modify_path")] public string ModifyPath { get; set; } = string.Empty;
    [JsonPropertyName("display_icon")] public string DisplayIcon { get; set; } = string.Empty;
    [JsonPropertyName("registry_path")] public string RegistryPath { get; set; } = string.Empty;
    [JsonPropertyName("registry_key_name")] public string RegistryKeyName { get; set; } = string.Empty;
    [JsonPropertyName("parent_key_name")] public string ParentKeyName { get; set; } = string.Empty;
    [JsonPropertyName("bundle_provider_key")] public string? BundleProviderKey { get; set; }
    [JsonPropertyName("uninstaller_kind")] public UninstallerType UninstallerKind { get; set; }
    [JsonPropertyName("architecture")] public MachineType Architecture { get; set; }
    [JsonPropertyName("is_registered")] public bool IsRegistered { get; set; }
    [JsonPropertyName("is_protected")] public bool IsProtected { get; set; }
    [JsonPropertyName("system_component")] public bool SystemComponent { get; set; }
    [JsonPropertyName("is_update")] public bool IsUpdate { get; set; }
    [JsonPropertyName("is_orphaned")] public bool IsOrphaned { get; set; }
    [JsonPropertyName("is_store_app")] public bool IsStoreApp { get; set; }
    [JsonPropertyName("quiet_uninstall_possible")] public bool QuietUninstallPossible { get; set; }
    [JsonPropertyName("uninstall_possible")] public bool UninstallPossible { get; set; }
    [JsonPropertyName("uninstaller_full_filename")] public string UninstallerFullFilename { get; set; } = string.Empty;
    [JsonPropertyName("uninstaller_location")] public string UninstallerLocation { get; set; } = string.Empty;
    [JsonPropertyName("sorted_executables")] public List<string> SortedExecutables { get; set; } = new();
    [JsonPropertyName("rating_id")] public string RatingId { get; set; } = string.Empty;
    [JsonPropertyName("source_factory")] public string SourceFactory { get; set; } = string.Empty;
    [JsonPropertyName("additional_junk_paths")] public List<string> AdditionalJunkPaths { get; set; } = new();

    [JsonIgnore]
    public string FormattedSize => FormatSizeKb(EstimatedSizeKb);

    [JsonIgnore]
    public string SubtitleLine
    {
        get
        {
            var parts = new List<string>();
            if (!string.IsNullOrWhiteSpace(Publisher)) parts.Add(Publisher);
            if (!string.IsNullOrWhiteSpace(DisplayVersion)) parts.Add($"v{DisplayVersion}");
            if (!string.IsNullOrWhiteSpace(InstallDate)) parts.Add(InstallDate);
            return parts.Count > 0 ? string.Join("  •  ", parts) : SourceFactory;
        }
    }

    [JsonIgnore]
    public string KindLabel => UninstallerKind switch
    {
        UninstallerType.Msiexec => "MSI",
        UninstallerType.InnoSetup => "Inno Setup",
        UninstallerType.Nsis => "NSIS",
        UninstallerType.StoreApp => "Store",
        UninstallerType.SimpleDelete => "Orphan",
        UninstallerType.WindowsFeature => "Feature",
        UninstallerType.WindowsUpdate => "Update",
        _ => UninstallerKind.ToString()
    };

    [JsonIgnore]
    public string QuietBadge => QuietUninstallPossible ? "Quiet" : "Interactive";

    public static string FormatSizeKb(ulong kb)
    {
        if (kb == 0) return "—";
        if (kb < 1024) return $"{kb} KB";
        double mb = kb / 1024.0;
        if (mb < 1024.0) return $"{mb:0.0} MB";
        return $"{mb / 1024.0:0.00} GB";
    }

    public event PropertyChangedEventHandler? PropertyChanged;
    private void OnPropertyChanged([CallerMemberName] string? name = null) =>
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
}

public sealed class ScanAppsResponse
{
    [JsonPropertyName("apps")] public List<AppEntry> Apps { get; set; } = new();
    [JsonPropertyName("scan_duration_ms")] public ulong ScanDurationMs { get; set; }
    [JsonPropertyName("warnings")] public List<string> Warnings { get; set; } = new();
}

public sealed class ConfidenceRecord
{
    [JsonPropertyName("change")] public int Change { get; set; }
    [JsonPropertyName("reason")] public string Reason { get; set; } = string.Empty;
}

public sealed class ConfidenceCollection
{
    [JsonPropertyName("parts")] public List<ConfidenceRecord> Parts { get; set; } = new();
}

public sealed class JunkItem : INotifyPropertyChanged
{
    private bool _isSelected;

    [JsonIgnore]
    public bool IsSelected
    {
        get => _isSelected;
        set
        {
            if (_isSelected != value)
            {
                _isSelected = value;
                OnPropertyChanged();
            }
        }
    }

    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("kind")] public JunkKind Kind { get; set; }
    [JsonPropertyName("category")] public string Category { get; set; } = string.Empty;
    [JsonPropertyName("path")] public string Path { get; set; } = string.Empty;
    [JsonPropertyName("value_name")] public string? ValueName { get; set; }
    [JsonPropertyName("display_name")] public string DisplayName { get; set; } = string.Empty;
    [JsonPropertyName("app_name")] public string AppName { get; set; } = string.Empty;
    [JsonPropertyName("size_bytes")] public ulong SizeBytes { get; set; }
    [JsonPropertyName("confidence")] public ConfidenceCollection Confidence { get; set; } = new();
    [JsonPropertyName("confidence_level")] public ConfidenceLevel ConfidenceLevel { get; set; }
    [JsonPropertyName("confidence_score")] public int ConfidenceScore { get; set; }

    [JsonIgnore]
    public string ConfidenceLabel => ConfidenceLevel switch
    {
        ConfidenceLevel.VeryGood => $"Very Good ({ConfidenceScore:+#;-#;0})",
        ConfidenceLevel.Good => $"Good ({ConfidenceScore:+#;-#;0})",
        ConfidenceLevel.Questionable => $"Questionable ({ConfidenceScore:+#;-#;0})",
        ConfidenceLevel.Bad => $"Bad ({ConfidenceScore:+#;-#;0})",
        _ => "Unknown"
    };

    [JsonIgnore]
    public string ReasonsSummary => string.Join(" | ",
        Confidence.Parts
            .Where(p => !string.IsNullOrWhiteSpace(p.Reason))
            .Select(p => $"{p.Change:+#;-#;0} {p.Reason}"));

    [JsonIgnore]
    public string MetaLine => string.IsNullOrWhiteSpace(ReasonsSummary)
        ? $"{AppName}  •  {Category}"
        : $"{AppName}  •  {Category}  •  {ReasonsSummary}";

    [JsonIgnore]
    public string FormattedSize => SizeBytes == 0 ? "—" : AppEntry.FormatSizeKb(Math.Max(1, SizeBytes / 1024));

    [JsonIgnore]
    public string KindGlyph => Kind switch
    {
        JunkKind.FileSystemDirectory => "\uE8B7",
        JunkKind.FileSystemFile => "\uE8A5",
        JunkKind.RegistryKey or JunkKind.RegistryValue => "\uE90F",
        JunkKind.Shortcut => "\uE71B",
        JunkKind.StartupEntry => "\uE7E8",
        _ => "\uE8A5"
    };

    public event PropertyChangedEventHandler? PropertyChanged;
    private void OnPropertyChanged([CallerMemberName] string? name = null) =>
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
}

public sealed class UninstallRequest
{
    [JsonPropertyName("app")] public AppEntry App { get; set; } = new();
    [JsonPropertyName("prefer_quiet")] public bool PreferQuiet { get; set; } = true;
    [JsonPropertyName("retry_failed_quiet")] public bool RetryFailedQuiet { get; set; } = true;
    [JsonPropertyName("auto_kill_stuck_quiet")] public bool AutoKillStuckQuiet { get; set; } = true;
    [JsonPropertyName("stuck_timeout_seconds")] public uint StuckTimeoutSeconds { get; set; } = 120;
    [JsonPropertyName("block_browser_popups")] public bool BlockBrowserPopups { get; set; } = true;
    [JsonPropertyName("simulate")] public bool Simulate { get; set; } = false;
}

public sealed class UninstallResult
{
    [JsonPropertyName("app_id")] public string AppId { get; set; } = string.Empty;
    [JsonPropertyName("app_name")] public string AppName { get; set; } = string.Empty;
    [JsonPropertyName("status")] public UninstallStatus Status { get; set; }
    [JsonPropertyName("exit_code")] public int? ExitCode { get; set; }
    [JsonPropertyName("command_executed")] public string CommandExecuted { get; set; } = string.Empty;
    [JsonPropertyName("message")] public string Message { get; set; } = string.Empty;
    [JsonPropertyName("used_quiet")] public bool UsedQuiet { get; set; }
    [JsonPropertyName("duration_ms")] public ulong DurationMs { get; set; }
    [JsonPropertyName("blocked_popups")] public List<string> BlockedPopups { get; set; } = new();
}

public sealed class ScanLeftoversRequest
{
    [JsonPropertyName("targets")] public List<AppEntry> Targets { get; set; } = new();
    [JsonPropertyName("all_apps")] public List<AppEntry> AllApps { get; set; } = new();
    [JsonPropertyName("custom_program_files")] public List<string> CustomProgramFiles { get; set; } = new();
}

public sealed class OrphanScanRequest
{
    [JsonPropertyName("all_apps")] public List<AppEntry> AllApps { get; set; } = new();
    [JsonPropertyName("custom_program_files")] public List<string> CustomProgramFiles { get; set; } = new();
}

public sealed class DeleteLeftoversRequest
{
    [JsonPropertyName("items")] public List<JunkItem> Items { get; set; } = new();
    [JsonPropertyName("move_to_recycle_bin")] public bool MoveToRecycleBin { get; set; } = true;
    [JsonPropertyName("backup_registry")] public bool BackupRegistry { get; set; } = true;
    [JsonPropertyName("backup_dir")] public string BackupDir { get; set; } = string.Empty;
    [JsonPropertyName("simulate")] public bool Simulate { get; set; } = false;
}

public sealed class LockingProcessInfo
{
    [JsonPropertyName("pid")] public uint Pid { get; set; }
    [JsonPropertyName("app_name")] public string AppName { get; set; } = string.Empty;
    [JsonPropertyName("service_name")] public string ServiceName { get; set; } = string.Empty;
    [JsonPropertyName("executable_path")] public string ExecutablePath { get; set; } = string.Empty;
    [JsonPropertyName("app_type")] public string AppType { get; set; } = string.Empty;
    [JsonPropertyName("is_critical")] public bool IsCritical { get; set; }
    [JsonPropertyName("locked_paths")] public List<string> LockedPaths { get; set; } = new();
}

public sealed class CheckLocksRequest
{
    [JsonPropertyName("paths")] public List<string> Paths { get; set; } = new();
}

public sealed class TerminateProcessesRequest
{
    [JsonPropertyName("pids")] public List<uint> Pids { get; set; } = new();
}

public sealed class TerminateProcessResult
{
    [JsonPropertyName("pid")] public uint Pid { get; set; }
    [JsonPropertyName("succeeded")] public bool Succeeded { get; set; }
    [JsonPropertyName("message")] public string Message { get; set; } = string.Empty;
}

public sealed class SelfUninstallInfo
{
    [JsonPropertyName("is_installed")] public bool IsInstalled { get; set; }
    [JsonPropertyName("uninstaller_path")] public string? UninstallerPath { get; set; }
    [JsonPropertyName("install_dir")] public string InstallDir { get; set; } = string.Empty;
    [JsonPropertyName("settings_dir")] public string SettingsDir { get; set; } = string.Empty;
}

public sealed class DeleteItemResult
{
    [JsonPropertyName("item_id")] public string ItemId { get; set; } = string.Empty;
    [JsonPropertyName("display_name")] public string DisplayName { get; set; } = string.Empty;
    [JsonPropertyName("kind")] public JunkKind Kind { get; set; }
    [JsonPropertyName("succeeded")] public bool Succeeded { get; set; }
    [JsonPropertyName("message")] public string Message { get; set; } = string.Empty;
    [JsonPropertyName("backup_path")] public string? BackupPath { get; set; }
    [JsonPropertyName("locking_processes")] public List<LockingProcessInfo> LockingProcesses { get; set; } = new();
}

public sealed class DeleteLeftoversReport
{
    [JsonPropertyName("total")] public int Total { get; set; }
    [JsonPropertyName("succeeded")] public int Succeeded { get; set; }
    [JsonPropertyName("failed")] public int Failed { get; set; }
    [JsonPropertyName("bytes_freed")] public ulong BytesFreed { get; set; }
    [JsonPropertyName("results")] public List<DeleteItemResult> Results { get; set; } = new();
}

public sealed class StartupItem : INotifyPropertyChanged
{
    private bool _enabled;
    private ImageSource? _appIcon;

    [JsonPropertyName("id")] public string Id { get; set; } = string.Empty;
    [JsonPropertyName("name")] public string Name { get; set; } = string.Empty;
    [JsonPropertyName("display_name")] public string DisplayName { get; set; } = string.Empty;
    [JsonPropertyName("publisher")] public string Publisher { get; set; } = string.Empty;
    [JsonPropertyName("command")] public string Command { get; set; } = string.Empty;
    [JsonPropertyName("executable_path")] public string ExecutablePath { get; set; } = string.Empty;
    [JsonPropertyName("icon_path")] public string IconPath { get; set; } = string.Empty;
    [JsonPropertyName("location")] public string Location { get; set; } = string.Empty;
    [JsonPropertyName("startup_approved_key")] public string StartupApprovedKey { get; set; } = string.Empty;
    [JsonPropertyName("source")] public StartupSource Source { get; set; }
    [JsonPropertyName("can_delete")] public bool CanDelete { get; set; } = true;

    [JsonPropertyName("enabled")]
    public bool Enabled
    {
        get => _enabled;
        set
        {
            if (_enabled != value)
            {
                _enabled = value;
                OnPropertyChanged();
                OnPropertyChanged(nameof(StatusLabel));
            }
        }
    }

    [JsonIgnore]
    public ImageSource? AppIcon
    {
        get => _appIcon;
        set
        {
            if (!ReferenceEquals(_appIcon, value))
            {
                _appIcon = value;
                OnPropertyChanged();
                OnPropertyChanged(nameof(FallbackIconVisibility));
            }
        }
    }

    [JsonIgnore]
    public Visibility FallbackIconVisibility => _appIcon is null ? Visibility.Visible : Visibility.Collapsed;

    [JsonIgnore]
    public string EffectiveName => string.IsNullOrWhiteSpace(DisplayName) ? Name : DisplayName;

    [JsonIgnore]
    public string StatusLabel => Enabled ? "Enabled" : "Disabled";

    [JsonIgnore]
    public string SubtitleLine
    {
        get
        {
            var parts = new List<string>();
            if (!string.IsNullOrWhiteSpace(Publisher)) parts.Add(Publisher);
            parts.Add(SourceLabel);
            return string.Join("  •  ", parts);
        }
    }

    [JsonIgnore]
    public string SourceLabel => Source switch
    {
        StartupSource.RegistryCurrentUserRun => "Registry (User)",
        StartupSource.RegistryCurrentUserWow64Run => "Registry (User 32-bit)",
        StartupSource.RegistryCurrentUserRunOnce => "RunOnce (User)",
        StartupSource.RegistryLocalMachineRun => "Registry (All Users)",
        StartupSource.RegistryLocalMachineRunOnce => "RunOnce (All Users)",
        StartupSource.RegistryLocalMachineWow64Run => "Registry (All Users 32-bit)",
        StartupSource.StartupFolderUser => "Startup Folder (User)",
        StartupSource.StartupFolderCommon => "Startup Folder (All Users)",
        StartupSource.StoreAppStartupTask => "App Startup Task",
        _ => Source.ToString()
    };

    public event PropertyChangedEventHandler? PropertyChanged;
    private void OnPropertyChanged([CallerMemberName] string? name = null) =>
        PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));
}

public sealed class SetStartupEnabledRequest
{
    [JsonPropertyName("item")] public StartupItem Item { get; set; } = new();
    [JsonPropertyName("enabled")] public bool Enabled { get; set; }
}

public sealed class ExportAppsRequest
{
    [JsonPropertyName("apps")] public List<AppEntry> Apps { get; set; } = new();
    [JsonPropertyName("output_path")] public string OutputPath { get; set; } = string.Empty;
    [JsonPropertyName("format")] public ExportFormat Format { get; set; } = ExportFormat.Json;
}
