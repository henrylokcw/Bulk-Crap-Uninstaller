using System.Collections.ObjectModel;
using System.Text;
using BulkCrapUninstaller.WinUI.Interop;
using BulkCrapUninstaller.WinUI.Models;
using BulkCrapUninstaller.WinUI.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace BulkCrapUninstaller.WinUI.Pages;

public sealed partial class LeftoversPage : Page
{
    private readonly ObservableCollection<JunkItem> _visibleItems = new();
    private bool _isLoadingOptions;

    public LeftoversPage()
    {
        InitializeComponent();
        LeftoversListView.ItemsSource = _visibleItems;
        Loaded += LeftoversPage_Loaded;
    }

    private void LeftoversPage_Loaded(object sender, RoutedEventArgs e)
    {
        _isLoadingOptions = true;
        var s = AppState.Current.Settings;
        RecycleBinCheck.IsChecked = s.DeleteToRecycleBin;
        BackupRegistryCheck.IsChecked = s.BackupRegistryBeforeDelete;
        SimulateCheck.IsChecked = s.SimulateOnly;
        _isLoadingOptions = false;

        ApplyFilter();
    }

    private void ApplyFilter()
    {
        var query = (SearchBox.Text ?? string.Empty).Trim();
        var catTag = (CategoryCombo.SelectedItem as ComboBoxItem)?.Tag as string ?? "all";

        IEnumerable<JunkItem> items = AppState.Current.DetectedLeftovers;
        items = items.Where(item =>
        {
            bool catOk = catTag switch
            {
                "files" => item.Kind is JunkKind.FileSystemDirectory or JunkKind.FileSystemFile,
                "registry" => item.Kind is JunkKind.RegistryKey or JunkKind.RegistryValue,
                "misc" => item.Kind is JunkKind.Shortcut or JunkKind.StartupEntry,
                "safe" => item.ConfidenceLevel >= ConfidenceLevel.Good,
                _ => true
            };
            if (!catOk) return false;

            if (!string.IsNullOrEmpty(query))
            {
                return item.DisplayName.Contains(query, StringComparison.OrdinalIgnoreCase)
                    || item.AppName.Contains(query, StringComparison.OrdinalIgnoreCase)
                    || item.Category.Contains(query, StringComparison.OrdinalIgnoreCase)
                    || item.ReasonsSummary.Contains(query, StringComparison.OrdinalIgnoreCase);
            }
            return true;
        });

        _visibleItems.Clear();
        foreach (var item in items)
        {
            _visibleItems.Add(item);
        }

        EmptyPlaceholder.Visibility = _visibleItems.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        UpdateSummary();
    }

    private void UpdateSummary()
    {
        var all = AppState.Current.DetectedLeftovers;
        var selected = all.Where(i => i.IsSelected).ToList();
        ulong selBytes = 0;
        foreach (var s in selected) selBytes += s.SizeBytes;

        string sizeStr = selBytes == 0 ? "0 KB" : AppEntry.FormatSizeKb(Math.Max(1, selBytes / 1024));
        SummaryText.Text =
            $"{AppState.Current.LeftoverContextSummary}  •  {all.Count} detected  •  {selected.Count} selected ({sizeStr})";

        App.MainWindowInstance?.UpdateLeftoversBadge(all.Count);
    }

    private void SearchBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        if (!IsLoaded) return;
        ApplyFilter();
    }

    private void CategoryCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded) return;
        ApplyFilter();
    }

    private void ItemCheckBox_Click(object sender, RoutedEventArgs e) => UpdateSummary();

    private void SafetyOptionChanged(object sender, RoutedEventArgs e)
    {
        if (_isLoadingOptions) return;
        var s = AppState.Current.Settings;
        s.DeleteToRecycleBin = RecycleBinCheck.IsChecked == true;
        s.BackupRegistryBeforeDelete = BackupRegistryCheck.IsChecked == true;
        s.SimulateOnly = SimulateCheck.IsChecked == true;
        AppState.Current.SaveSettings();
    }

    private void SelectVeryGood_Click(object sender, RoutedEventArgs e)
    {
        foreach (var i in AppState.Current.DetectedLeftovers)
            i.IsSelected = i.ConfidenceLevel == ConfidenceLevel.VeryGood;
        UpdateSummary();
    }

    private void SelectGoodPlus_Click(object sender, RoutedEventArgs e)
    {
        foreach (var i in AppState.Current.DetectedLeftovers)
            i.IsSelected = i.ConfidenceLevel >= ConfidenceLevel.Good;
        UpdateSummary();
    }

    private void SelectAll_Click(object sender, RoutedEventArgs e)
    {
        foreach (var i in _visibleItems) i.IsSelected = true;
        UpdateSummary();
    }

    private void ClearSelection_Click(object sender, RoutedEventArgs e)
    {
        foreach (var i in AppState.Current.DetectedLeftovers) i.IsSelected = false;
        UpdateSummary();
    }

    private async void ScanProgramFilesOrphans_Click(object sender, RoutedEventArgs e)
    {
        BusyOverlay.Visibility = Visibility.Visible;
        BusyText.Text = "Scanning Program Files for orphaned directories via Rust engine...";
        EmptyPlaceholder.Visibility = Visibility.Collapsed;
        ScanOrphansBtn.IsEnabled = false;
        DeleteSelectedBtn.IsEnabled = false;

        try
        {
            var settings = AppState.Current.Settings;
            if (AppState.Current.InstalledApps.Count == 0)
            {
                var appsResp = await Task.Run(() => RustCoreBridge.ScanApps(settings));
                AppState.Current.InstalledApps = appsResp.Apps;
            }

            var req = new OrphanScanRequest
            {
                AllApps = AppState.Current.InstalledApps,
                CustomProgramFiles = settings.CustomProgramFiles
            };
            var orphans = await Task.Run(() => RustCoreBridge.ScanProgramFilesOrphans(req));
            foreach (var o in orphans)
            {
                o.IsSelected = o.ConfidenceLevel >= settings.DefaultJunkConfidenceThreshold;
            }

            AppState.Current.DetectedLeftovers = orphans;
            AppState.Current.LeftoverContextSummary = "Program Files Orphans scan";
            ApplyFilter();

            StatusInfoBar.Severity = InfoBarSeverity.Informational;
            StatusInfoBar.Title = "Orphan Scan Complete";
            StatusInfoBar.Message = $"Found {orphans.Count} candidate orphaned directories across Program Files.";
            StatusInfoBar.IsOpen = true;
        }
        catch (Exception ex)
        {
            StatusInfoBar.Severity = InfoBarSeverity.Error;
            StatusInfoBar.Title = "Orphan Scan Failed";
            StatusInfoBar.Message = ex.Message;
            StatusInfoBar.IsOpen = true;
        }
        finally
        {
            BusyOverlay.Visibility = Visibility.Collapsed;
            ScanOrphansBtn.IsEnabled = true;
            DeleteSelectedBtn.IsEnabled = true;
        }
    }

    private async void DeleteSelected_Click(object sender, RoutedEventArgs e)
    {
        var selected = AppState.Current.DetectedLeftovers.Where(i => i.IsSelected).ToList();
        if (selected.Count == 0)
        {
            StatusInfoBar.Severity = InfoBarSeverity.Informational;
            StatusInfoBar.Title = "Nothing Selected";
            StatusInfoBar.Message = "Select one or more leftover items to delete.";
            StatusInfoBar.IsOpen = true;
            return;
        }

        int riskyCount = selected.Count(i => i.ConfidenceLevel < ConfidenceLevel.Good);
        bool toRecycle = RecycleBinCheck.IsChecked == true;
        bool backupReg = BackupRegistryCheck.IsChecked == true;
        bool simulate = SimulateCheck.IsChecked == true;

        var msg = new StringBuilder();
        msg.AppendLine($"You are about to {(simulate ? "[SIMULATE] delete" : "delete")} {selected.Count} leftover item(s).");
        msg.AppendLine($"• Files & folders: {(toRecycle ? "Move to Recycle Bin" : "PERMANENT DELETE")}");
        msg.AppendLine($"• Registry keys/values: {(backupReg ? "Export .reg backup before deleting" : "Delete without backup")}");
        if (riskyCount > 0)
        {
            msg.AppendLine();
            msg.AppendLine($"Warning: {riskyCount} selected item(s) have Questionable or Bad confidence. Please double-check them before continuing.");
        }

        var confirm = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = simulate ? "Confirm Simulated Cleanup" : "Confirm Leftover Deletion",
            Content = msg.ToString().Trim(),
            PrimaryButtonText = simulate ? "Run Simulation" : "Delete Selected",
            CloseButtonText = "Cancel",
            DefaultButton = ContentDialogButton.Close
        };

        if (await confirm.ShowAsync() != ContentDialogResult.Primary) return;

        BusyOverlay.Visibility = Visibility.Visible;
        BusyText.Text = simulate ? "Simulating leftover deletion..." : "Deleting selected leftovers safely...";
        ScanOrphansBtn.IsEnabled = false;
        DeleteSelectedBtn.IsEnabled = false;

        try
        {
            var req = new DeleteLeftoversRequest
            {
                Items = selected,
                MoveToRecycleBin = toRecycle,
                BackupRegistry = backupReg,
                BackupDir = AppState.Current.Settings.RegistryBackupDir,
                Simulate = simulate
            };

            var report = await Task.Run(() => RustCoreBridge.DeleteLeftovers(req));

            if (!simulate)
            {
                var deletedIds = report.Results.Where(r => r.Succeeded).Select(r => r.ItemId).ToHashSet();
                AppState.Current.DetectedLeftovers.RemoveAll(i => deletedIds.Contains(i.Id));
                ApplyFilter();
            }

            string freed = report.BytesFreed == 0 ? "0 KB" : AppEntry.FormatSizeKb(Math.Max(1, report.BytesFreed / 1024));
            var detail = new StringBuilder();
            detail.AppendLine($"Succeeded: {report.Succeeded} / {report.Total}   •   Failed: {report.Failed}   •   Freed: {freed}");

            var failedItems = report.Results.Where(r => !r.Succeeded).Take(6).ToList();
            if (failedItems.Count > 0)
            {
                detail.AppendLine();
                detail.AppendLine("Failed items:");
                foreach (var f in failedItems)
                {
                    detail.AppendLine($"• {f.DisplayName}: {f.Message}");
                }
            }

            var backedUp = report.Results.Where(r => !string.IsNullOrEmpty(r.BackupPath)).Take(3).ToList();
            if (backedUp.Count > 0)
            {
                detail.AppendLine();
                detail.AppendLine($"Registry backups saved to: {Path.GetDirectoryName(backedUp[0].BackupPath)}");
            }

            StatusInfoBar.Severity = report.Failed > 0 ? InfoBarSeverity.Warning : InfoBarSeverity.Success;
            StatusInfoBar.Title = simulate ? "Simulation Complete" : "Leftover Cleanup Complete";
            StatusInfoBar.Message = detail.ToString().Trim();
            StatusInfoBar.IsOpen = true;
        }
        catch (Exception ex)
        {
            StatusInfoBar.Severity = InfoBarSeverity.Error;
            StatusInfoBar.Title = "Deletion Failed";
            StatusInfoBar.Message = ex.Message;
            StatusInfoBar.IsOpen = true;
        }
        finally
        {
            BusyOverlay.Visibility = Visibility.Collapsed;
            ScanOrphansBtn.IsEnabled = true;
            DeleteSelectedBtn.IsEnabled = true;
        }
    }
}
