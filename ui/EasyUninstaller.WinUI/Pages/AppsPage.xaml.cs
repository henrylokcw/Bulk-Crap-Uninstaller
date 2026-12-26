using System.Collections.ObjectModel;
using System.Diagnostics;
using System.Text;
using EasyUninstaller.WinUI.Interop;
using EasyUninstaller.WinUI.Models;
using EasyUninstaller.WinUI.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.ApplicationModel.DataTransfer;

namespace EasyUninstaller.WinUI.Pages;

public sealed partial class AppsPage : Page
{
    private readonly ObservableCollection<AppEntry> _visibleApps = new();
    private bool _isBusy;
    private ulong _lastScanMs;
    private AppEntry? _inspectedApp;

    public AppsPage()
    {
        InitializeComponent();
        AppsListView.ItemsSource = _visibleApps;

        var s = AppState.Current.Settings;
        ShowSystemCheck.IsChecked = s.ShowSystemComponents;
        ShowProtectedCheck.IsChecked = s.ShowProtectedApps;
        ShowUpdatesCheck.IsChecked = s.ShowUpdates;

        Loaded += AppsPage_Loaded;
    }

    private async void AppsPage_Loaded(object sender, RoutedEventArgs e)
    {
        UpdateResponsiveLayout(ActualWidth);

        if (AppState.Current.InstalledApps.Count == 0)
        {
            await ScanInstalledAppsAsync();
        }
        else
        {
            ApplyFilterAndSort();
        }
    }

    private void AppsPage_SizeChanged(object sender, SizeChangedEventArgs e)
    {
        UpdateResponsiveLayout(e.NewSize.Width);
    }

    private void UpdateResponsiveLayout(double width)
    {
        if (width <= 0) return;

        bool isNarrow = width < 880;
        if (isNarrow)
        {
            // Move actions below header if super narrow
            if (width < 640)
            {
                Grid.SetRow(PrimaryActionsPanel, 1);
                Grid.SetColumn(PrimaryActionsPanel, 0);
                Grid.SetColumnSpan(PrimaryActionsPanel, 2);
                PrimaryActionsPanel.HorizontalAlignment = HorizontalAlignment.Left;
            }
            else
            {
                Grid.SetRow(PrimaryActionsPanel, 0);
                Grid.SetColumn(PrimaryActionsPanel, 1);
                Grid.SetColumnSpan(PrimaryActionsPanel, 1);
                PrimaryActionsPanel.HorizontalAlignment = HorizontalAlignment.Right;
            }

            // Stack Details card cleanly underneath App List so nothing gets clipped!
            SideDetailsColumn.Width = new GridLength(0);
            MainSplitGrid.ColumnSpacing = 0;
            Grid.SetRow(AppsListCard, 0);
            Grid.SetColumn(AppsListCard, 0);
            Grid.SetColumnSpan(AppsListCard, 2);

            Grid.SetRow(DetailsCard, 1);
            Grid.SetColumn(DetailsCard, 0);
            Grid.SetColumnSpan(DetailsCard, 2);
            DetailsCard.MaxHeight = 250;
        }
        else
        {
            Grid.SetRow(PrimaryActionsPanel, 0);
            Grid.SetColumn(PrimaryActionsPanel, 1);
            Grid.SetColumnSpan(PrimaryActionsPanel, 1);
            PrimaryActionsPanel.HorizontalAlignment = HorizontalAlignment.Right;

            SideDetailsColumn.Width = new GridLength(340);
            MainSplitGrid.ColumnSpacing = 14;
            Grid.SetRow(AppsListCard, 0);
            Grid.SetColumn(AppsListCard, 0);
            Grid.SetColumnSpan(AppsListCard, 1);

            Grid.SetRow(DetailsCard, 0);
            Grid.SetColumn(DetailsCard, 1);
            Grid.SetColumnSpan(DetailsCard, 1);
            DetailsCard.MaxHeight = double.PositiveInfinity;
        }
    }

    private async Task ScanInstalledAppsAsync()
    {
        if (_isBusy) return;
        _isBusy = true;
        LoadingOverlay.Visibility = Visibility.Visible;
        LoadingText.Text = "Scanning installed applications...";
        SetToolbarEnabled(false);

        try
        {
            var settingsSnapshot = AppState.Current.Settings;
            var resp = await Task.Run(() => CoreBridge.ScanApps(settingsSnapshot));
            AppState.Current.InstalledApps = resp.Apps;
            _lastScanMs = resp.ScanDurationMs;

            ApplyFilterAndSort();
        }
        catch (Exception ex)
        {
            ShowBanner(InfoBarSeverity.Error, "Scan Failed", ex.Message);
        }
        finally
        {
            LoadingOverlay.Visibility = Visibility.Collapsed;
            SetToolbarEnabled(true);
            _isBusy = false;
        }
    }

    private void ApplyFilterAndSort()
    {
        var query = (SearchBox.Text ?? string.Empty).Trim();
        var catTag = (CategoryFilterCombo.SelectedItem as ComboBoxItem)?.Tag as string ?? "all";
        var sortTag = (SortCombo.SelectedItem as ComboBoxItem)?.Tag as string ?? "name";

        bool showSystem = ShowSystemCheck.IsChecked == true;
        bool showProtected = ShowProtectedCheck.IsChecked == true;
        bool showUpdates = ShowUpdatesCheck.IsChecked == true;

        IEnumerable<AppEntry> filtered = AppState.Current.InstalledApps;

        filtered = filtered.Where(a =>
        {
            if (a.SystemComponent && !showSystem && catTag != "sys") return false;
            if (a.IsProtected && !showProtected) return false;
            if (a.IsUpdate && !showUpdates && catTag != "sys") return false;

            bool catMatch = catTag switch
            {
                "quiet" => a.QuietUninstallPossible,
                "registry" => a.SourceFactory == "Registry",
                "store" => a.IsStoreApp,
                "steam" => a.UninstallerKind == UninstallerType.Steam,
                "pkg" => a.UninstallerKind is UninstallerType.Scoop or UninstallerType.Chocolatey,
                "orphan" => a.IsOrphaned || a.UninstallerKind == UninstallerType.SimpleDelete,
                "sys" => a.IsUpdate || a.SystemComponent || a.UninstallerKind is UninstallerType.WindowsFeature or UninstallerType.WindowsUpdate,
                _ => true
            };
            if (!catMatch) return false;

            if (!string.IsNullOrEmpty(query))
            {
                return a.DisplayName.Contains(query, StringComparison.OrdinalIgnoreCase)
                    || a.Publisher.Contains(query, StringComparison.OrdinalIgnoreCase)
                    || a.InstallLocation.Contains(query, StringComparison.OrdinalIgnoreCase)
                    || a.KindLabel.Contains(query, StringComparison.OrdinalIgnoreCase);
            }
            return true;
        });

        filtered = sortTag switch
        {
            "size" => filtered.OrderByDescending(a => a.EstimatedSizeKb).ThenBy(a => a.DisplayName, StringComparer.OrdinalIgnoreCase),
            "publisher" => filtered.OrderBy(a => a.Publisher, StringComparer.OrdinalIgnoreCase).ThenBy(a => a.DisplayName, StringComparer.OrdinalIgnoreCase),
            "date" => filtered.OrderByDescending(a => a.InstallDate ?? string.Empty).ThenBy(a => a.DisplayName, StringComparer.OrdinalIgnoreCase),
            _ => filtered.OrderBy(a => a.DisplayName, StringComparer.OrdinalIgnoreCase)
        };

        _visibleApps.Clear();
        foreach (var app in filtered)
        {
            _visibleApps.Add(app);
        }

        UpdateStats();
    }

    private void UpdateStats()
    {
        var selected = AppState.Current.InstalledApps.Where(a => a.IsSelected).ToList();
        ulong totalKb = 0;
        foreach (var a in _visibleApps) totalKb += a.EstimatedSizeKb;

        ulong selKb = 0;
        foreach (var a in selected) selKb += a.EstimatedSizeKb;

        StatsSubtitle.Text =
            $"{_visibleApps.Count} shown ({AppState.Current.InstalledApps.Count} total, {AppEntry.FormatSizeKb(totalKb)})  •  " +
            $"{selected.Count} selected ({AppEntry.FormatSizeKb(selKb)})  •  {_lastScanMs} ms";
    }

    private void SetToolbarEnabled(bool enabled)
    {
        UninstallBtn.IsEnabled = enabled;
        QuietUninstallBtn.IsEnabled = enabled;
        RefreshBtn.IsEnabled = enabled;
    }

    private void ShowBanner(InfoBarSeverity severity, string title, string message)
    {
        StatusInfoBar.Severity = severity;
        StatusInfoBar.Title = title;
        StatusInfoBar.Message = message;
        StatusInfoBar.IsOpen = true;
    }

    private void SearchBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        if (!IsLoaded) return;
        ApplyFilterAndSort();
    }

    private void FilterCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded) return;
        ApplyFilterAndSort();
    }

    private void VisibilityToggle_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded) return;
        var s = AppState.Current.Settings;
        s.ShowSystemComponents = ShowSystemCheck.IsChecked == true;
        s.ShowProtectedApps = ShowProtectedCheck.IsChecked == true;
        s.ShowUpdates = ShowUpdatesCheck.IsChecked == true;
        AppState.Current.SaveSettings();
        ApplyFilterAndSort();
    }

    private void ItemCheckBox_Click(object sender, RoutedEventArgs e) => UpdateStats();

    private void AppsListView_ContainerContentChanging(ListViewBase sender, ContainerContentChangingEventArgs args)
    {
        if (!args.InRecycleQueue && args.Item is AppEntry app)
        {
            AppIconService.Current.EnsureIconLoaded(app, DispatcherQueue);
        }
    }

    private void AppsListView_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_inspectedApp is not null)
        {
            _inspectedApp.PropertyChanged -= InspectedApp_PropertyChanged;
            _inspectedApp = null;
        }

        if (AppsListView.SelectedItem is not AppEntry app)
        {
            DetailEmptyText.Visibility = Visibility.Visible;
            DetailContent.Visibility = Visibility.Collapsed;
            return;
        }

        _inspectedApp = app;
        _inspectedApp.PropertyChanged += InspectedApp_PropertyChanged;
        AppIconService.Current.EnsureIconLoaded(app, DispatcherQueue);

        DetailEmptyText.Visibility = Visibility.Collapsed;
        DetailContent.Visibility = Visibility.Visible;

        DetailAppIconImage.Source = app.AppIcon;
        DetailFallbackGlyph.Glyph = app.FallbackIconGlyph;
        DetailFallbackIconBorder.Visibility = app.FallbackIconVisibility;

        DetailName.Text = app.DisplayName;
        DetailPublisher.Text = string.IsNullOrWhiteSpace(app.Publisher) ? "Unknown publisher" : app.Publisher;
        DetailVersion.Text = string.IsNullOrWhiteSpace(app.DisplayVersion) ? "—" : app.DisplayVersion;
        DetailTypeArch.Text = $"{app.KindLabel} ({app.Architecture})";
        DetailSize.Text = app.FormattedSize;
        DetailDate.Text = string.IsNullOrWhiteSpace(app.InstallDate) ? "—" : app.InstallDate;
        DetailSource.Text = app.SourceFactory + (app.IsProtected ? " • Protected" : "");
        DetailInstallLocation.Text = string.IsNullOrWhiteSpace(app.InstallLocation) ? "—" : app.InstallLocation;
        DetailRegistryPath.Text = string.IsNullOrWhiteSpace(app.RegistryPath) ? "—" : app.RegistryPath;
        DetailUninstallString.Text = string.IsNullOrWhiteSpace(app.UninstallString) ? "—" : app.UninstallString;
        DetailQuietString.Text = string.IsNullOrWhiteSpace(app.QuietUninstallString) ? "Not available" : app.QuietUninstallString;
    }

    private void InspectedApp_PropertyChanged(object? sender, System.ComponentModel.PropertyChangedEventArgs e)
    {
        if (sender is AppEntry app && e.PropertyName == nameof(AppEntry.AppIcon))
        {
            DetailAppIconImage.Source = app.AppIcon;
            DetailFallbackIconBorder.Visibility = app.FallbackIconVisibility;
        }
    }

    private List<AppEntry> GetSelectedAppsOrFocused()
    {
        var checkedApps = AppState.Current.InstalledApps.Where(a => a.IsSelected).ToList();
        if (checkedApps.Count > 0) return checkedApps;
        if (AppsListView.SelectedItem is AppEntry focused) return new List<AppEntry> { focused };
        return new List<AppEntry>();
    }

    private async void UninstallSelected_Click(object sender, RoutedEventArgs e)
    {
        await RunBulkUninstallFlowAsync(forceQuietDefault: false);
    }

    private async void QuietUninstallSelected_Click(object sender, RoutedEventArgs e)
    {
        await RunBulkUninstallFlowAsync(forceQuietDefault: true);
    }

    private async Task RunBulkUninstallFlowAsync(bool forceQuietDefault)
    {
        if (_isBusy) return;
        var targets = GetSelectedAppsOrFocused();
        if (targets.Count == 0)
        {
            ShowBanner(InfoBarSeverity.Informational, "No Selection", "Check one or more applications to uninstall.");
            return;
        }

        var settings = AppState.Current.Settings;
        var quietCheck = new CheckBox { Content = "Prefer quiet (silent) uninstallers where supported", IsChecked = forceQuietDefault || settings.PreferQuietUninstall };
        var retryCheck = new CheckBox { Content = "Retry interactively if quiet uninstaller fails", IsChecked = settings.RetryFailedQuiet };
        var restoreCheck = new CheckBox { Content = "Create Windows System Restore Point before starting", IsChecked = settings.CreateRestorePoint };
        var leftoverCheck = new CheckBox { Content = "Scan and clean leftovers after uninstallation", IsChecked = settings.AutoScanLeftovers };
        var blockWebsitesCheck = new CheckBox { Content = "Block uninstaller website popups (e.g. \"Why did you uninstall?\" pages)", IsChecked = settings.BlockBrowserPopups };
        var simCheck = new CheckBox { Content = "Simulate only (dry run — make no changes)", IsChecked = settings.SimulateOnly };

        var appListPreview = string.Join(Environment.NewLine, targets.Take(8).Select(a => $"• {a.DisplayName} ({a.KindLabel})"));
        if (targets.Count > 8) appListPreview += $"{Environment.NewLine}… and {targets.Count - 8} more.";

        var panel = new StackPanel { Spacing = 8 };
        panel.Children.Add(new TextBlock { Text = $"Ready to uninstall {targets.Count} application(s):", FontWeight = Microsoft.UI.Text.FontWeights.SemiBold });
        panel.Children.Add(new TextBlock { Text = appListPreview, TextWrapping = TextWrapping.Wrap });
        panel.Children.Add(quietCheck);
        panel.Children.Add(retryCheck);
        panel.Children.Add(restoreCheck);
        panel.Children.Add(leftoverCheck);
        panel.Children.Add(blockWebsitesCheck);
        panel.Children.Add(simCheck);

        var confirm = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = forceQuietDefault ? "Confirm Quiet Uninstall" : "Confirm Uninstall",
            Content = panel,
            PrimaryButtonText = "Start Uninstall",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Primary
        };

        if (await confirm.ShowAsync() != ContentDialogResult.Primary)
        {
            return;
        }

        _isBusy = true;
        SetToolbarEnabled(false);
        UninstallProgressBanner.Visibility = Visibility.Visible;
        UninstallProgressBar.Maximum = targets.Count;
        UninstallProgressBar.Value = 0;

        bool preferQuiet = quietCheck.IsChecked == true;
        bool retryQuiet = retryCheck.IsChecked == true;
        bool createRestore = restoreCheck.IsChecked == true;
        bool autoScanLeftovers = leftoverCheck.IsChecked == true;
        bool blockWebsites = blockWebsitesCheck.IsChecked == true;
        bool simulate = simCheck.IsChecked == true;

        var results = new List<UninstallResult>();

        try
        {
            if (createRestore && !simulate)
            {
                UninstallProgressText.Text = "Creating Windows System Restore Point...";
                try
                {
                    await Task.Run(() => CoreBridge.CreateRestorePoint($"EasyUninstaller ({targets.Count} apps)"));
                }
                catch (Exception ex)
                {
                    ShowBanner(InfoBarSeverity.Warning, "Restore Point Skipped", ex.Message);
                }
            }

            for (int i = 0; i < targets.Count; i++)
            {
                var app = targets[i];
                UninstallProgressText.Text = $"Uninstalling {app.DisplayName}...";
                UninstallProgressCount.Text = $"{i + 1} / {targets.Count}";

                var req = new UninstallRequest
                {
                    App = app,
                    PreferQuiet = preferQuiet,
                    RetryFailedQuiet = retryQuiet,
                    AutoKillStuckQuiet = settings.AutoKillStuckQuiet,
                    StuckTimeoutSeconds = settings.StuckTimeoutSeconds,
                    BlockBrowserPopups = blockWebsites,
                    Simulate = simulate
                };

                var res = await Task.Run(() => CoreBridge.UninstallApp(req));
                results.Add(res);
                UninstallProgressBar.Value = i + 1;
            }

            int okCount = results.Count(r => r.Status is UninstallStatus.Completed or UninstallStatus.RebootRequired);
            int skipCount = results.Count(r => r.Status == UninstallStatus.Skipped);
            int failCount = results.Count(r => r.Status == UninstallStatus.Failed);
            int blockedCount = results.Sum(r => r.BlockedPopups.Count);

            if (!simulate)
            {
                var refreshed = await Task.Run(() => CoreBridge.ScanApps(settings));
                AppState.Current.InstalledApps = refreshed.Apps;
                ApplyFilterAndSort();
            }

            // Show the Leftovers menu automatically after apps are uninstalled!
            if (autoScanLeftovers)
            {
                UninstallProgressText.Text = "Scanning for leftover files, registry keys, and shortcuts...";
                var contextLabel = blockedCount > 0
                    ? $"Leftovers after uninstalling {targets.Count} app(s) • Blocked {blockedCount} website popup{(blockedCount == 1 ? "" : "s")}"
                    : $"Leftovers after uninstalling {targets.Count} app(s)";
                await ScanLeftoversForTargetsAsync(targets, contextLabel);
            }
            else
            {
                var summary = new StringBuilder();
                foreach (var r in results)
                {
                    summary.AppendLine($"• {r.AppName}: {r.Status} — {r.Message}");
                }
                var blockedSuffix = blockedCount > 0
                    ? $", {blockedCount} website popup{(blockedCount == 1 ? "" : "s")} blocked"
                    : string.Empty;
                ShowBanner(
                    failCount > 0 ? InfoBarSeverity.Warning : InfoBarSeverity.Success,
                    $"Uninstall Finished ({okCount} completed, {skipCount} skipped, {failCount} failed{blockedSuffix})",
                    summary.ToString().Trim());
            }
        }
        catch (Exception ex)
        {
            ShowBanner(InfoBarSeverity.Error, "Uninstall Error", ex.Message);
        }
        finally
        {
            UninstallProgressBanner.Visibility = Visibility.Collapsed;
            SetToolbarEnabled(true);
            _isBusy = false;
        }
    }

    private async void ScanLeftoversSelected_Click(object sender, RoutedEventArgs e)
    {
        var targets = GetSelectedAppsOrFocused();
        if (targets.Count == 0)
        {
            ShowBanner(InfoBarSeverity.Informational, "No Selection", "Select one or more applications to scan for leftovers.");
            return;
        }
        await ScanLeftoversForTargetsAsync(targets, $"Leftovers for {targets.Count} selected app(s)");
    }

    private async void ScanLeftoversSingle_Click(object sender, RoutedEventArgs e)
    {
        if (AppsListView.SelectedItem is not AppEntry app) return;
        await ScanLeftoversForTargetsAsync(new List<AppEntry> { app }, $"Leftovers for {app.DisplayName}");
    }

    private async void ScanOrphans_Click(object sender, RoutedEventArgs e)
    {
        LoadingOverlay.Visibility = Visibility.Visible;
        LoadingText.Text = "Scanning Program Files for orphaned directories...";
        try
        {
            var settings = AppState.Current.Settings;
            var orphans = await Task.Run(() => CoreBridge.ScanProgramFilesOrphans(new OrphanScanRequest
            {
                AllApps = AppState.Current.InstalledApps,
                CustomProgramFiles = settings.CustomProgramFiles
            }));

            foreach (var o in orphans)
            {
                o.IsSelected = o.ConfidenceLevel >= settings.DefaultJunkConfidenceThreshold;
            }

            AppState.Current.DetectedLeftovers = orphans;
            AppState.Current.LeftoverContextSummary = "Program Files Orphans";
            AppState.Current.OpenLeftoversSession();
        }
        catch (Exception ex)
        {
            ShowBanner(InfoBarSeverity.Error, "Orphan Scan Failed", ex.Message);
        }
        finally
        {
            LoadingOverlay.Visibility = Visibility.Collapsed;
        }
    }

    private async Task ScanLeftoversForTargetsAsync(List<AppEntry> targets, string contextLabel)
    {
        LoadingOverlay.Visibility = Visibility.Visible;
        LoadingText.Text = $"Scanning leftovers for {targets.Count} app(s)...";
        try
        {
            var req = new ScanLeftoversRequest
            {
                Targets = targets,
                AllApps = AppState.Current.InstalledApps,
                CustomProgramFiles = AppState.Current.Settings.CustomProgramFiles
            };
            var leftovers = await Task.Run(() => CoreBridge.ScanLeftovers(req));

            var threshold = AppState.Current.Settings.DefaultJunkConfidenceThreshold;
            foreach (var item in leftovers)
            {
                item.IsSelected = item.ConfidenceLevel >= threshold;
            }

            AppState.Current.DetectedLeftovers = leftovers;
            AppState.Current.LeftoverContextSummary = contextLabel;
            AppState.Current.OpenLeftoversSession();
        }
        catch (Exception ex)
        {
            ShowBanner(InfoBarSeverity.Error, "Leftover Scan Failed", ex.Message);
        }
        finally
        {
            LoadingOverlay.Visibility = Visibility.Collapsed;
        }
    }

    private async void ForceRemoveSelected_Click(object sender, RoutedEventArgs e)
    {
        var targets = GetSelectedAppsOrFocused().Where(a => !string.IsNullOrWhiteSpace(a.RegistryPath)).ToList();
        if (targets.Count == 0)
        {
            ShowBanner(InfoBarSeverity.Informational, "No Registry Entries", "Selected items do not have Uninstall registry keys to remove.");
            return;
        }

        var dlg = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "Force Remove Registry Entries",
            Content = $"Remove {targets.Count} Uninstall registry key(s) directly without running their uninstallers? Files will remain unless cleaned separately.",
            PrimaryButtonText = "Remove Entries",
            CloseButtonText = "Cancel"
        };
        if (await dlg.ShowAsync() != ContentDialogResult.Primary) return;

        int removed = 0;
        var errors = new List<string>();
        foreach (var app in targets)
        {
            try
            {
                await Task.Run(() => CoreBridge.ForceRemoveEntry(app));
                removed++;
            }
            catch (Exception ex)
            {
                errors.Add($"{app.DisplayName}: {ex.Message}");
            }
        }

        await ScanInstalledAppsAsync();
        if (errors.Count > 0)
        {
            ShowBanner(InfoBarSeverity.Warning, $"Removed {removed}/{targets.Count} entries", string.Join(" | ", errors));
        }
        else
        {
            ShowBanner(InfoBarSeverity.Success, "Registry Entries Removed", $"Successfully removed {removed} uninstaller entry(s).");
        }
    }

    private async void Refresh_Click(object sender, RoutedEventArgs e) => await ScanInstalledAppsAsync();

    private void SelectAllVisible_Click(object sender, RoutedEventArgs e)
    {
        foreach (var app in _visibleApps) app.IsSelected = true;
        UpdateStats();
    }

    private void DeselectAll_Click(object sender, RoutedEventArgs e)
    {
        foreach (var app in AppState.Current.InstalledApps) app.IsSelected = false;
        UpdateStats();
    }

    private void InvertSelection_Click(object sender, RoutedEventArgs e)
    {
        foreach (var app in _visibleApps) app.IsSelected = !app.IsSelected;
        UpdateStats();
    }

    private void OpenInstallFolder_Click(object sender, RoutedEventArgs e)
    {
        if (AppsListView.SelectedItem is not AppEntry app || string.IsNullOrWhiteSpace(app.InstallLocation)) return;
        try
        {
            if (Directory.Exists(app.InstallLocation))
            {
                Process.Start(new ProcessStartInfo("explorer.exe", $"\"{app.InstallLocation}\"") { UseShellExecute = true });
            }
            else
            {
                ShowBanner(InfoBarSeverity.Warning, "Folder Not Found", $"Directory does not exist: {app.InstallLocation}");
            }
        }
        catch (Exception ex)
        {
            ShowBanner(InfoBarSeverity.Error, "Cannot Open Folder", ex.Message);
        }
    }

    private void CopyUninstallCommand_Click(object sender, RoutedEventArgs e)
    {
        if (AppsListView.SelectedItem is not AppEntry app) return;
        var cmd = !string.IsNullOrWhiteSpace(app.QuietUninstallString) ? app.QuietUninstallString : app.UninstallString;
        if (string.IsNullOrWhiteSpace(cmd)) return;

        var pkg = new DataPackage();
        pkg.SetText(cmd);
        Clipboard.SetContent(pkg);
        ShowBanner(InfoBarSeverity.Success, "Copied", "Uninstall command copied to clipboard.");
    }

    private async void ExportJson_Click(object sender, RoutedEventArgs e) => await ExportListAsync(ExportFormat.Json);
    private async void ExportCsv_Click(object sender, RoutedEventArgs e) => await ExportListAsync(ExportFormat.Csv);

    private async Task ExportListAsync(ExportFormat format)
    {
        try
        {
            var ext = format == ExportFormat.Json ? "json" : "csv";
            var desktop = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
            var outPath = Path.Combine(desktop, $"EasyUninstaller_Apps_{DateTime.Now:yyyyMMdd_HHmmss}.{ext}");

            var msg = await Task.Run(() => CoreBridge.ExportApps(new ExportAppsRequest
            {
                Apps = _visibleApps.ToList(),
                OutputPath = outPath,
                Format = format
            }));
            ShowBanner(InfoBarSeverity.Success, "Export Complete", msg);
        }
        catch (Exception ex)
        {
            ShowBanner(InfoBarSeverity.Error, "Export Failed", ex.Message);
        }
    }
}
