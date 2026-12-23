using System.Collections.ObjectModel;
using System.Diagnostics;
using EasyUninstaller.WinUI.Interop;
using EasyUninstaller.WinUI.Models;
using EasyUninstaller.WinUI.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace EasyUninstaller.WinUI.Pages;

public sealed partial class StartupPage : Page
{
    private readonly ObservableCollection<StartupItem> _visibleItems = new();
    private bool _suppressToggleEvents;

    public StartupPage()
    {
        InitializeComponent();
        StartupListView.ItemsSource = _visibleItems;
        Loaded += StartupPage_Loaded;
    }

    private async void StartupPage_Loaded(object sender, RoutedEventArgs e)
    {
        await LoadStartupItemsAsync();
    }

    private async Task LoadStartupItemsAsync()
    {
        LoadingOverlay.Visibility = Visibility.Visible;
        try
        {
            var items = await Task.Run(CoreBridge.ListStartupItems);
            AppState.Current.StartupItems = items;
            ApplyFilter();
        }
        catch (Exception ex)
        {
            ShowBanner(InfoBarSeverity.Error, "Load Failed", ex.Message);
        }
        finally
        {
            LoadingOverlay.Visibility = Visibility.Collapsed;
        }
    }

    private void ApplyFilter()
    {
        _suppressToggleEvents = true;
        var query = (SearchBox.Text ?? string.Empty).Trim();
        var statusTag = (StatusFilterCombo.SelectedItem as ComboBoxItem)?.Tag as string ?? "all";

        _visibleItems.Clear();
        foreach (var item in AppState.Current.StartupItems)
        {
            if (statusTag == "enabled" && !item.Enabled) continue;
            if (statusTag == "disabled" && item.Enabled) continue;

            if (string.IsNullOrEmpty(query)
                || item.EffectiveName.Contains(query, StringComparison.OrdinalIgnoreCase)
                || item.Publisher.Contains(query, StringComparison.OrdinalIgnoreCase)
                || item.Command.Contains(query, StringComparison.OrdinalIgnoreCase)
                || item.SourceLabel.Contains(query, StringComparison.OrdinalIgnoreCase))
            {
                _visibleItems.Add(item);
            }
        }

        int total = AppState.Current.StartupItems.Count;
        int enabledCount = AppState.Current.StartupItems.Count(i => i.Enabled);
        int disabledCount = total - enabledCount;
        SubtitleText.Text = $"{_visibleItems.Count} shown ({total} total  •  {enabledCount} enabled  •  {disabledCount} disabled)";
        _suppressToggleEvents = false;
    }

    private void StartupListView_ContainerContentChanging(ListViewBase sender, ContainerContentChangingEventArgs args)
    {
        if (!args.InRecycleQueue && args.Item is StartupItem item)
        {
            AppIconService.Current.EnsureStartupIconLoaded(item, DispatcherQueue);
        }
    }

    private async void StartupToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressToggleEvents) return;
        if (sender is not ToggleSwitch ts || ts.DataContext is not StartupItem item) return;

        bool targetState = ts.IsOn;
        if (item.Enabled == targetState) return;

        ts.IsEnabled = false;
        try
        {
            var msg = await Task.Run(() => CoreBridge.SetStartupEnabled(new SetStartupEnabledRequest
            {
                Item = item,
                Enabled = targetState
            }));
            item.Enabled = targetState;
            UpdateSubtitleCounts();
            ShowBanner(InfoBarSeverity.Success, targetState ? "Startup Enabled" : "Startup Disabled", msg);
        }
        catch (Exception ex)
        {
            _suppressToggleEvents = true;
            ts.IsOn = item.Enabled;
            _suppressToggleEvents = false;
            ShowBanner(InfoBarSeverity.Error, "Could Not Change Startup State", ex.Message);
        }
        finally
        {
            ts.IsEnabled = true;
        }
    }

    private void UpdateSubtitleCounts()
    {
        int total = AppState.Current.StartupItems.Count;
        int enabledCount = AppState.Current.StartupItems.Count(i => i.Enabled);
        int disabledCount = total - enabledCount;
        SubtitleText.Text = $"{_visibleItems.Count} shown ({total} total  •  {enabledCount} enabled  •  {disabledCount} disabled)";
    }

    private void SearchBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        if (!IsLoaded) return;
        ApplyFilter();
    }

    private void StatusFilterCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (!IsLoaded) return;
        ApplyFilter();
    }

    private async void Refresh_Click(object sender, RoutedEventArgs e) => await LoadStartupItemsAsync();

    private void OpenLocation_Click(object sender, RoutedEventArgs e)
    {
        if (StartupListView.SelectedItem is not StartupItem item) return;
        var target = !string.IsNullOrWhiteSpace(item.ExecutablePath) ? item.ExecutablePath : item.Location;
        var dir = File.Exists(target) ? Path.GetDirectoryName(target) : target;
        if (!string.IsNullOrWhiteSpace(dir) && Directory.Exists(dir))
        {
            Process.Start(new ProcessStartInfo("explorer.exe", $"\"{dir}\"") { UseShellExecute = true });
        }
        else
        {
            ShowBanner(InfoBarSeverity.Warning, "Not Found", $"Could not open folder for '{item.EffectiveName}'.");
        }
    }

    private async void DeleteSelected_Click(object sender, RoutedEventArgs e)
    {
        if (StartupListView.SelectedItem is not StartupItem item)
        {
            ShowBanner(InfoBarSeverity.Informational, "No Selection", "Select a startup entry to delete.");
            return;
        }

        if (!item.CanDelete)
        {
            ShowBanner(InfoBarSeverity.Informational, "Packaged Startup App", "Packaged Windows app startup tasks cannot be deleted directly — use the Enabled/Disabled toggle switch instead.");
            return;
        }

        var dlg = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "Delete Startup Entry",
            Content = $"Remove startup item '{item.EffectiveName}' from {item.SourceLabel}?",
            PrimaryButtonText = "Delete",
            CloseButtonText = "Cancel"
        };
        if (await dlg.ShowAsync() != ContentDialogResult.Primary) return;

        try
        {
            var msg = await Task.Run(() => CoreBridge.DeleteStartupItem(item));
            ShowBanner(InfoBarSeverity.Success, "Deleted", msg);
            await LoadStartupItemsAsync();
        }
        catch (Exception ex)
        {
            ShowBanner(InfoBarSeverity.Error, "Delete Failed", ex.Message);
        }
    }

    private void ShowBanner(InfoBarSeverity severity, string title, string message)
    {
        StatusInfoBar.Severity = severity;
        StatusInfoBar.Title = title;
        StatusInfoBar.Message = message;
        StatusInfoBar.IsOpen = true;
    }
}
