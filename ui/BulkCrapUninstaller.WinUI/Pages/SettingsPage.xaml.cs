using BulkCrapUninstaller.WinUI.Models;
using BulkCrapUninstaller.WinUI.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace BulkCrapUninstaller.WinUI.Pages;

public sealed partial class SettingsPage : Page
{
    private bool _isLoading;

    public SettingsPage()
    {
        InitializeComponent();
        LoadFromState();
    }

    private void LoadFromState()
    {
        _isLoading = true;
        var s = AppState.Current.Settings;
        var info = AppState.Current.EngineInfo;

        ThemeRadioButtons.SelectedIndex = s.Theme switch
        {
            ThemeMode.Light => 1,
            ThemeMode.Dark => 2,
            _ => 0
        };

        ScanRegistryToggle.IsOn = s.ScanRegistry;
        ScanStoreToggle.IsOn = s.ScanStoreApps;
        ScanSteamToggle.IsOn = s.ScanSteam;
        ScanScoopToggle.IsOn = s.ScanScoop;
        ScanChocoToggle.IsOn = s.ScanChocolatey;
        ScanOrphansToggle.IsOn = s.ScanOrphanedDirectories;
        ScanWinFeaturesToggle.IsOn = s.ScanWindowsFeatures;
        ScanWinUpdatesToggle.IsOn = s.ScanWindowsUpdates;
        CustomDirsBox.Text = string.Join(Environment.NewLine, s.CustomProgramFiles);

        PreferQuietToggle.IsOn = s.PreferQuietUninstall;
        RetryFailedQuietToggle.IsOn = s.RetryFailedQuiet;
        AutoKillStuckToggle.IsOn = s.AutoKillStuckQuiet;
        StuckTimeoutBox.Value = s.StuckTimeoutSeconds;
        RestorePointToggle.IsOn = s.CreateRestorePoint;
        AutoScanLeftoversToggle.IsOn = s.AutoScanLeftovers;
        SimulateOnlyToggle.IsOn = s.SimulateOnly;

        RecycleBinToggle.IsOn = s.DeleteToRecycleBin;
        BackupRegToggle.IsOn = s.BackupRegistryBeforeDelete;
        BackupDirBox.Text = s.RegistryBackupDir;

        ConfidenceThresholdCombo.SelectedIndex = s.DefaultJunkConfidenceThreshold switch
        {
            ConfidenceLevel.VeryGood => 0,
            ConfidenceLevel.Questionable => 2,
            _ => 1
        };

        AboutEngineText.Text =
            $"Bulk Crap Uninstaller (Rust Core v{info.Version} + WinUI 3) — Privilege: {(info.IsAdmin ? "Administrator" : "Standard User")}";
        SettingsPathText.Text = $"Settings file: {info.SettingsPath}";
        ElevateButton.Visibility = info.IsAdmin ? Visibility.Collapsed : Visibility.Visible;

        _isLoading = false;
    }

    private void ThemeRadioButtons_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_isLoading) return;

        var mode = ThemeRadioButtons.SelectedIndex switch
        {
            1 => ThemeMode.Light,
            2 => ThemeMode.Dark,
            _ => ThemeMode.System
        };

        AppState.Current.Settings.Theme = mode;
        AppState.Current.Theme.ApplyTheme(mode);
        AppState.Current.SaveSettings();
    }

    private void SettingChanged(object sender, RoutedEventArgs e)
    {
        if (_isLoading) return;

        var s = AppState.Current.Settings;
        s.ScanRegistry = ScanRegistryToggle.IsOn;
        s.ScanStoreApps = ScanStoreToggle.IsOn;
        s.ScanSteam = ScanSteamToggle.IsOn;
        s.ScanScoop = ScanScoopToggle.IsOn;
        s.ScanChocolatey = ScanChocoToggle.IsOn;
        s.ScanOrphanedDirectories = ScanOrphansToggle.IsOn;
        s.ScanWindowsFeatures = ScanWinFeaturesToggle.IsOn;
        s.ScanWindowsUpdates = ScanWinUpdatesToggle.IsOn;

        s.PreferQuietUninstall = PreferQuietToggle.IsOn;
        s.RetryFailedQuiet = RetryFailedQuietToggle.IsOn;
        s.AutoKillStuckQuiet = AutoKillStuckToggle.IsOn;
        s.CreateRestorePoint = RestorePointToggle.IsOn;
        s.AutoScanLeftovers = AutoScanLeftoversToggle.IsOn;
        s.SimulateOnly = SimulateOnlyToggle.IsOn;

        s.DeleteToRecycleBin = RecycleBinToggle.IsOn;
        s.BackupRegistryBeforeDelete = BackupRegToggle.IsOn;

        AppState.Current.SaveSettings();
    }

    private void StuckTimeoutBox_ValueChanged(NumberBox sender, NumberBoxValueChangedEventArgs args)
    {
        if (_isLoading || double.IsNaN(args.NewValue)) return;
        AppState.Current.Settings.StuckTimeoutSeconds = (uint)Math.Clamp(args.NewValue, 15, 3600);
        AppState.Current.SaveSettings();
    }

    private void ConfidenceThresholdCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_isLoading) return;
        AppState.Current.Settings.DefaultJunkConfidenceThreshold = ConfidenceThresholdCombo.SelectedIndex switch
        {
            0 => ConfidenceLevel.VeryGood,
            2 => ConfidenceLevel.Questionable,
            _ => ConfidenceLevel.Good
        };
        AppState.Current.SaveSettings();
    }

    private void CustomDirsBox_LostFocus(object sender, RoutedEventArgs e)
    {
        if (_isLoading) return;
        var dirs = CustomDirsBox.Text
            .Split(new[] { '\r', '\n', ';' }, StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .ToList();
        AppState.Current.Settings.CustomProgramFiles = dirs;
        AppState.Current.SaveSettings();
    }

    private void BackupDirBox_LostFocus(object sender, RoutedEventArgs e)
    {
        if (_isLoading) return;
        AppState.Current.Settings.RegistryBackupDir = BackupDirBox.Text.Trim();
        AppState.Current.SaveSettings();
    }

    private void ElevateButton_Click(object sender, RoutedEventArgs e)
    {
        MainWindow.TryRestartElevated();
    }

    private void ResetDefaults_Click(object sender, RoutedEventArgs e)
    {
        var defaults = new AppSettings();
        var s = AppState.Current.Settings;
        s.Theme = defaults.Theme;
        s.ScanRegistry = defaults.ScanRegistry;
        s.ScanStoreApps = defaults.ScanStoreApps;
        s.ScanSteam = defaults.ScanSteam;
        s.ScanScoop = defaults.ScanScoop;
        s.ScanChocolatey = defaults.ScanChocolatey;
        s.ScanWindowsFeatures = defaults.ScanWindowsFeatures;
        s.ScanWindowsUpdates = defaults.ScanWindowsUpdates;
        s.ScanOrphanedDirectories = defaults.ScanOrphanedDirectories;
        s.CustomProgramFiles = defaults.CustomProgramFiles;
        s.PreferQuietUninstall = defaults.PreferQuietUninstall;
        s.RetryFailedQuiet = defaults.RetryFailedQuiet;
        s.AutoKillStuckQuiet = defaults.AutoKillStuckQuiet;
        s.StuckTimeoutSeconds = defaults.StuckTimeoutSeconds;
        s.CreateRestorePoint = defaults.CreateRestorePoint;
        s.AutoScanLeftovers = defaults.AutoScanLeftovers;
        s.SimulateOnly = defaults.SimulateOnly;
        s.DeleteToRecycleBin = defaults.DeleteToRecycleBin;
        s.BackupRegistryBeforeDelete = defaults.BackupRegistryBeforeDelete;
        s.DefaultJunkConfidenceThreshold = defaults.DefaultJunkConfidenceThreshold;

        AppState.Current.Theme.ApplyTheme(s.Theme);
        AppState.Current.SaveSettings();
        LoadFromState();
    }
}
