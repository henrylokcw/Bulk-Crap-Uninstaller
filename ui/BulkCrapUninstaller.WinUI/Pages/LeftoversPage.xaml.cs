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
        SetActionButtonsEnabled(false);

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
            SetActionButtonsEnabled(true);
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
        SetActionButtonsEnabled(false);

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

            // Collect any processes locking files that failed to delete
            var lockedFailures = report.Results
                .Where(r => !r.Succeeded && r.LockingProcesses.Count > 0)
                .ToList();

            if (!simulate && lockedFailures.Count > 0)
            {
                BusyOverlay.Visibility = Visibility.Collapsed;
                SetActionButtonsEnabled(true);

                var uniqueLockers = MergeLockingProcesses(lockedFailures.SelectMany(f => f.LockingProcesses));
                var retryItems = selected
                    .Where(item => lockedFailures.Any(f => f.ItemId == item.Id))
                    .ToList();

                var retryReport = await ShowLockingProcessesDialogAsync(
                    uniqueLockers,
                    retryItems,
                    toRecycle,
                    backupReg);

                if (retryReport is not null)
                {
                    report.Succeeded += retryReport.Succeeded;
                    report.Failed = Math.Max(0, report.Total - report.Succeeded);
                    report.BytesFreed += retryReport.BytesFreed;
                    var retryDeletedIds = retryReport.Results.Where(r => r.Succeeded).Select(r => r.ItemId).ToHashSet();
                    AppState.Current.DetectedLeftovers.RemoveAll(i => retryDeletedIds.Contains(i.Id));
                    ApplyFilter();
                }
            }

            ShowDeletionSummary(report, simulate);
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
            SetActionButtonsEnabled(true);
        }
    }

    private async void CheckFileLocks_Click(object sender, RoutedEventArgs e)
    {
        var fsItems = AppState.Current.DetectedLeftovers
            .Where(i => i.IsSelected && i.Kind is JunkKind.FileSystemDirectory or JunkKind.FileSystemFile or JunkKind.Shortcut)
            .ToList();

        if (fsItems.Count == 0 && LeftoversListView.SelectedItem is JunkItem focused
            && focused.Kind is JunkKind.FileSystemDirectory or JunkKind.FileSystemFile or JunkKind.Shortcut)
        {
            fsItems.Add(focused);
        }

        if (fsItems.Count == 0)
        {
            StatusInfoBar.Severity = InfoBarSeverity.Informational;
            StatusInfoBar.Title = "No Files Selected";
            StatusInfoBar.Message = "Select one or more leftover files or folders to check which programs are using them.";
            StatusInfoBar.IsOpen = true;
            return;
        }

        BusyOverlay.Visibility = Visibility.Visible;
        BusyText.Text = $"Checking which programs are using {fsItems.Count} leftover path(s)...";
        SetActionButtonsEnabled(false);

        try
        {
            var lockers = await Task.Run(() => RustCoreBridge.FindLockingProcesses(new CheckLocksRequest
            {
                Paths = fsItems.Select(i => i.Path).ToList()
            }));

            BusyOverlay.Visibility = Visibility.Collapsed;
            SetActionButtonsEnabled(true);

            if (lockers.Count == 0)
            {
                StatusInfoBar.Severity = InfoBarSeverity.Success;
                StatusInfoBar.Title = "No File Locks Detected";
                StatusInfoBar.Message = $"No running programs or processes are currently holding locks on the {fsItems.Count} checked path(s).";
                StatusInfoBar.IsOpen = true;
                return;
            }

            await ShowLockingProcessesDialogAsync(
                lockers,
                retryItems: null,
                moveToRecycleBin: RecycleBinCheck.IsChecked == true,
                backupRegistry: BackupRegistryCheck.IsChecked == true);
        }
        catch (Exception ex)
        {
            StatusInfoBar.Severity = InfoBarSeverity.Error;
            StatusInfoBar.Title = "Lock Check Failed";
            StatusInfoBar.Message = ex.Message;
            StatusInfoBar.IsOpen = true;
        }
        finally
        {
            BusyOverlay.Visibility = Visibility.Collapsed;
            SetActionButtonsEnabled(true);
        }
    }

    private async Task<DeleteLeftoversReport?> ShowLockingProcessesDialogAsync(
        List<LockingProcessInfo> lockers,
        List<JunkItem>? retryItems,
        bool moveToRecycleBin,
        bool backupRegistry)
    {
        var panel = new StackPanel { Spacing = 10, MinWidth = 460 };
        panel.Children.Add(new TextBlock
        {
            Text = retryItems is not null
                ? "Some leftover files could not be deleted because the following program(s) or process(es) are currently using them:"
                : "The following running program(s) or process(es) are currently holding locks on the selected leftover files:",
            TextWrapping = TextWrapping.Wrap
        });

        var checkBoxes = new List<(CheckBox Box, LockingProcessInfo Proc)>();
        var listPanel = new StackPanel { Spacing = 8 };

        foreach (var proc in lockers)
        {
            var label = $"{proc.AppName}  (PID {proc.Pid} • {proc.AppType})";
            if (!string.IsNullOrWhiteSpace(proc.ServiceName))
            {
                label += $" [Service: {proc.ServiceName}]";
            }
            if (proc.IsCritical)
            {
                label += " — System/Explorer (unchecked for safety)";
            }

            var itemStack = new StackPanel { Spacing = 2 };
            var cb = new CheckBox
            {
                Content = label,
                IsChecked = !proc.IsCritical
            };
            itemStack.Children.Add(cb);

            if (!string.IsNullOrWhiteSpace(proc.ExecutablePath))
            {
                itemStack.Children.Add(new TextBlock
                {
                    Text = $"Executable: {proc.ExecutablePath}",
                    FontSize = 11,
                    Margin = new Thickness(28, 0, 0, 0),
                    TextWrapping = TextWrapping.Wrap,
                    Opacity = 0.75
                });
            }

            if (proc.LockedPaths.Count > 0)
            {
                var lockedList = string.Join(", ", proc.LockedPaths.Take(3));
                if (proc.LockedPaths.Count > 3) lockedList += $" (+{proc.LockedPaths.Count - 3} more)";
                itemStack.Children.Add(new TextBlock
                {
                    Text = $"Using: {lockedList}",
                    FontSize = 11,
                    Margin = new Thickness(28, 0, 0, 0),
                    TextWrapping = TextWrapping.Wrap,
                    Opacity = 0.75
                });
            }

            listPanel.Children.Add(itemStack);
            checkBoxes.Add((cb, proc));
        }

        panel.Children.Add(new ScrollViewer
        {
            MaxHeight = 320,
            Content = listPanel
        });

        var dlg = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "Files In Use — Locking Processes Detected",
            Content = panel,
            PrimaryButtonText = retryItems is not null ? "End Selected & Retry Delete" : "End Selected Processes",
            CloseButtonText = "Close",
            DefaultButton = ContentDialogButton.Close
        };

        if (await dlg.ShowAsync() != ContentDialogResult.Primary)
        {
            return null;
        }

        var pidsToKill = checkBoxes
            .Where(x => x.Box.IsChecked == true)
            .Select(x => x.Proc.Pid)
            .Distinct()
            .ToList();

        if (pidsToKill.Count == 0)
        {
            return null;
        }

        BusyOverlay.Visibility = Visibility.Visible;
        BusyText.Text = retryItems is not null
            ? $"Ending {pidsToKill.Count} locking process(es) and retrying deletion..."
            : $"Ending {pidsToKill.Count} locking process(es)...";
        SetActionButtonsEnabled(false);

        var termResults = await Task.Run(() => RustCoreBridge.TerminateProcesses(new TerminateProcessesRequest
        {
            Pids = pidsToKill
        }));

        int killed = termResults.Count(r => r.Succeeded);

        if (retryItems is null || retryItems.Count == 0)
        {
            StatusInfoBar.Severity = killed == pidsToKill.Count ? InfoBarSeverity.Success : InfoBarSeverity.Warning;
            StatusInfoBar.Title = "Process Termination Complete";
            StatusInfoBar.Message = $"Ended {killed} of {pidsToKill.Count} process(es). You can now delete the leftover files.";
            StatusInfoBar.IsOpen = true;
            return null;
        }

        return await Task.Run(() => RustCoreBridge.DeleteLeftovers(new DeleteLeftoversRequest
        {
            Items = retryItems,
            MoveToRecycleBin = moveToRecycleBin,
            BackupRegistry = backupRegistry,
            BackupDir = AppState.Current.Settings.RegistryBackupDir,
            Simulate = false
        }));
    }

    private static List<LockingProcessInfo> MergeLockingProcesses(IEnumerable<LockingProcessInfo> input)
    {
        var map = new Dictionary<uint, LockingProcessInfo>();
        foreach (var p in input)
        {
            if (map.TryGetValue(p.Pid, out var existing))
            {
                foreach (var lp in p.LockedPaths)
                {
                    if (!existing.LockedPaths.Contains(lp, StringComparer.OrdinalIgnoreCase))
                    {
                        existing.LockedPaths.Add(lp);
                    }
                }
            }
            else
            {
                map[p.Pid] = new LockingProcessInfo
                {
                    Pid = p.Pid,
                    AppName = p.AppName,
                    ServiceName = p.ServiceName,
                    ExecutablePath = p.ExecutablePath,
                    AppType = p.AppType,
                    IsCritical = p.IsCritical,
                    LockedPaths = new List<string>(p.LockedPaths)
                };
            }
        }
        return map.Values.OrderBy(p => p.IsCritical).ThenBy(p => p.AppName, StringComparer.OrdinalIgnoreCase).ToList();
    }

    private void ShowDeletionSummary(DeleteLeftoversReport report, bool simulate)
    {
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

    private void SetActionButtonsEnabled(bool enabled)
    {
        CheckLocksBtn.IsEnabled = enabled;
        ScanOrphansBtn.IsEnabled = enabled;
        DeleteSelectedBtn.IsEnabled = enabled;
    }
}
