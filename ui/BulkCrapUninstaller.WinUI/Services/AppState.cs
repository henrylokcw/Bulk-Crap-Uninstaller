using BulkCrapUninstaller.WinUI.Interop;
using BulkCrapUninstaller.WinUI.Models;

namespace BulkCrapUninstaller.WinUI.Services;

/// <summary>
/// Shared application state coordinated across WinUI 3 pages and backed by the Rust engine.
/// </summary>
public sealed class AppState
{
    public static AppState Current { get; } = new();

    public ThemeService Theme { get; } = new();
    public EngineInfo EngineInfo { get; private set; } = new();
    public AppSettings Settings { get; private set; } = new();
    public List<AppEntry> InstalledApps { get; set; } = new();
    public List<JunkItem> DetectedLeftovers { get; set; } = new();
    public List<StartupItem> StartupItems { get; set; } = new();
    public string LeftoverContextSummary { get; set; } = "No leftovers scanned yet.";

    public event Action? NavigateToLeftoversRequested;
    public event Action? AppsRefreshRequested;

    public void InitializeFromRustCore()
    {
        try
        {
            EngineInfo = RustCoreBridge.GetEngineInfo();
        }
        catch
        {
            EngineInfo = new EngineInfo { Version = "0.1.0", IsAdmin = false };
        }

        try
        {
            Settings = RustCoreBridge.LoadSettings();
        }
        catch
        {
            Settings = new AppSettings();
        }
    }

    public void SaveSettings()
    {
        try
        {
            RustCoreBridge.SaveSettings(Settings);
        }
        catch
        {
            // Keep running even if settings path is temporarily read-only
        }
    }

    public void RequestNavigateToLeftovers() => NavigateToLeftoversRequested?.Invoke();
    public void RequestAppsRefresh() => AppsRefreshRequested?.Invoke();
}
