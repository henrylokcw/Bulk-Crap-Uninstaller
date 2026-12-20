using System.Diagnostics;
using BulkCrapUninstaller.WinUI.Interop;
using BulkCrapUninstaller.WinUI.Models;
using BulkCrapUninstaller.WinUI.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace BulkCrapUninstaller.WinUI.Pages;

public sealed partial class SettingsPage : Page
{
    private bool _isLoading;
    private UpdateCheckResult? _latestUpdate;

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

    private async void CheckUpdatesButton_Click(object sender, RoutedEventArgs e)
    {
        CheckUpdatesButton.IsEnabled = false;
        InstallUpdateButton.Visibility = Visibility.Collapsed;
        UpdateInfoBar.Severity = InfoBarSeverity.Informational;
        UpdateInfoBar.Title = "Checking GitHub Releases...";
        UpdateInfoBar.Message = $"Contacting github.com/{UpdateService.RepoOwner}/{UpdateService.RepoName}...";
        UpdateInfoBar.IsOpen = true;

        try
        {
            var currentVer = AppState.Current.EngineInfo.Version;
            var result = await UpdateService.CheckForUpdatesAsync(currentVer);
            _latestUpdate = result;

            if (result.IsUpdateAvailable)
            {
                UpdateInfoBar.Severity = InfoBarSeverity.Success;
                UpdateInfoBar.Title = $"Update Available: {result.Release.TagName}";
                UpdateInfoBar.Message = $"A newer version (v{result.LatestVersion}) is available on GitHub Releases (current: v{result.CurrentVersion}).";
                InstallUpdateButtonText.Text = result.InstallerAsset is not null
                    ? $"Download & Install {result.Release.TagName}"
                    : $"Open {result.Release.TagName} Release";
                InstallUpdateButton.Visibility = Visibility.Visible;
            }
            else
            {
                UpdateInfoBar.Severity = InfoBarSeverity.Success;
                UpdateInfoBar.Title = "Up to Date";
                UpdateInfoBar.Message = $"You are already running the latest release (v{result.CurrentVersion}, GitHub latest: {result.Release.TagName}).";
            }
        }
        catch (Exception ex)
        {
            UpdateInfoBar.Severity = InfoBarSeverity.Error;
            UpdateInfoBar.Title = "Update Check Failed";
            UpdateInfoBar.Message = ex.Message;
        }
        finally
        {
            CheckUpdatesButton.IsEnabled = true;
        }
    }

    private async void InstallUpdateButton_Click(object sender, RoutedEventArgs e)
    {
        if (_latestUpdate is null) return;

        if (_latestUpdate.InstallerAsset is null)
        {
            OpenUrl(_latestUpdate.Release.HtmlUrl);
            return;
        }

        CheckUpdatesButton.IsEnabled = false;
        InstallUpdateButton.IsEnabled = false;
        UpdateDownloadProgress.Value = 0;
        UpdateDownloadProgress.Visibility = Visibility.Visible;
        UpdateInfoBar.Severity = InfoBarSeverity.Informational;
        UpdateInfoBar.Title = "Downloading Update...";
        UpdateInfoBar.Message = $"Downloading {_latestUpdate.InstallerAsset.Name} from GitHub Releases...";
        UpdateInfoBar.IsOpen = true;

        try
        {
            var progress = new Progress<double>(pct => UpdateDownloadProgress.Value = pct);
            var downloadedExe = await UpdateService.DownloadAssetAsync(_latestUpdate.InstallerAsset, progress);

            UpdateInfoBar.Severity = InfoBarSeverity.Success;
            UpdateInfoBar.Title = "Launching Installer";
            UpdateInfoBar.Message = $"Downloaded to {downloadedExe}. Starting Setup installer...";

            Process.Start(new ProcessStartInfo
            {
                FileName = downloadedExe,
                UseShellExecute = true
            });
            Application.Current.Exit();
        }
        catch (Exception ex)
        {
            UpdateInfoBar.Severity = InfoBarSeverity.Error;
            UpdateInfoBar.Title = "Update Download Failed";
            UpdateInfoBar.Message = ex.Message;
            CheckUpdatesButton.IsEnabled = true;
            InstallUpdateButton.IsEnabled = true;
            UpdateDownloadProgress.Visibility = Visibility.Collapsed;
        }
    }

    private void OpenReleasesButton_Click(object sender, RoutedEventArgs e)
    {
        OpenUrl(_latestUpdate?.Release.HtmlUrl ?? UpdateService.ReleasesPageUrl);
    }

    private async void UninstallSelfButton_Click(object sender, RoutedEventArgs e)
    {
        SelfUninstallInfo info;
        try
        {
            info = await Task.Run(RustCoreBridge.GetSelfUninstallInfo);
        }
        catch (Exception ex)
        {
            UpdateInfoBar.Severity = InfoBarSeverity.Error;
            UpdateInfoBar.Title = "Uninstall Error";
            UpdateInfoBar.Message = ex.Message;
            UpdateInfoBar.IsOpen = true;
            return;
        }

        if (info.IsInstalled && !string.IsNullOrWhiteSpace(info.UninstallerPath))
        {
            var dlg = new ContentDialog
            {
                XamlRoot = XamlRoot,
                Title = "Uninstall Bulk Crap Uninstaller",
                Content = "This will close Bulk Crap Uninstaller and launch its Windows uninstaller to remove the application from your PC. Continue?",
                PrimaryButtonText = "Uninstall",
                CloseButtonText = "Cancel",
                DefaultButton = ContentDialogButton.Close
            };

            if (await dlg.ShowAsync() != ContentDialogResult.Primary) return;

            try
            {
                Process.Start(new ProcessStartInfo
                {
                    FileName = info.UninstallerPath,
                    UseShellExecute = true
                });
                Application.Current.Exit();
            }
            catch (Exception ex)
            {
                UpdateInfoBar.Severity = InfoBarSeverity.Error;
                UpdateInfoBar.Title = "Could Not Launch Uninstaller";
                UpdateInfoBar.Message = ex.Message;
                UpdateInfoBar.IsOpen = true;
            }
        }
        else
        {
            var removeSettingsCheck = new CheckBox
            {
                Content = $"Also delete saved settings folder ({info.SettingsDir})",
                IsChecked = true
            };
            var panel = new StackPanel { Spacing = 10 };
            panel.Children.Add(new TextBlock
            {
                Text = $"Bulk Crap Uninstaller is running in portable mode from:\n{info.InstallDir}\n\nClick Uninstall to close the app and delete this folder.",
                TextWrapping = TextWrapping.Wrap
            });
            panel.Children.Add(removeSettingsCheck);

            var dlg = new ContentDialog
            {
                XamlRoot = XamlRoot,
                Title = "Uninstall Portable Bulk Crap Uninstaller",
                Content = panel,
                PrimaryButtonText = "Uninstall & Delete Folder",
                CloseButtonText = "Cancel",
                DefaultButton = ContentDialogButton.Close
            };

            if (await dlg.ShowAsync() != ContentDialogResult.Primary) return;

            try
            {
                if (removeSettingsCheck.IsChecked == true
                    && !string.IsNullOrWhiteSpace(info.SettingsDir)
                    && Directory.Exists(info.SettingsDir))
                {
                    Directory.Delete(info.SettingsDir, recursive: true);
                }

                // Schedule clean folder removal 2 seconds after this process exits
                if (!string.IsNullOrWhiteSpace(info.InstallDir) && Directory.Exists(info.InstallDir))
                {
                    var escapedDir = info.InstallDir.Replace("\"", "\"\"");
                    Process.Start(new ProcessStartInfo
                    {
                        FileName = "cmd.exe",
                        Arguments = $"/C timeout /t 2 /nobreak >nul & rmdir /s /q \"{escapedDir}\"",
                        UseShellExecute = false,
                        CreateNoWindow = true
                    });
                }

                Application.Current.Exit();
            }
            catch (Exception ex)
            {
                UpdateInfoBar.Severity = InfoBarSeverity.Error;
                UpdateInfoBar.Title = "Portable Uninstall Failed";
                UpdateInfoBar.Message = ex.Message;
                UpdateInfoBar.IsOpen = true;
            }
        }
    }

    private static void OpenUrl(string url)
    {
        if (string.IsNullOrWhiteSpace(url)) return;
        try
        {
            Process.Start(new ProcessStartInfo(url) { UseShellExecute = true });
        }
        catch
        {
            // Ignore browser launch failures
        }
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
