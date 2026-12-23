using EasyUninstaller.WinUI.Interop;
using EasyUninstaller.WinUI.Models;

namespace EasyUninstaller.WinUI.Services;

/// <summary>
/// Shared application state coordinated across pages.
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
    public string LeftoverContextSummary { get; set; } = string.Empty;
    public bool HasActiveLeftoverSession { get; set; }

    public event Action? NavigateToLeftoversRequested;
    public event Action? CloseLeftoversRequested;

    public void Initialize()
    {
        try
        {
            EngineInfo = CoreBridge.GetEngineInfo();
        }
        catch
        {
            EngineInfo = new EngineInfo { Version = "0.4.0", IsAdmin = false };
        }

        try
        {
            Settings = CoreBridge.LoadSettings();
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
            CoreBridge.SaveSettings(Settings);
        }
        catch
        {
            // Keep running even if settings path is temporarily read-only
        }
    }

    public void OpenLeftoversSession()
    {
        HasActiveLeftoverSession = true;
        NavigateToLeftoversRequested?.Invoke();
    }

    public void CloseLeftoversSession()
    {
        HasActiveLeftoverSession = false;
        DetectedLeftovers.Clear();
        LeftoverContextSummary = string.Empty;
        CloseLeftoversRequested?.Invoke();
    }
}
