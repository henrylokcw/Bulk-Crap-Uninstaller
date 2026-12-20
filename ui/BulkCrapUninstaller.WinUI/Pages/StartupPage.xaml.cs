using System.Collections.ObjectModel;
using System.Diagnostics;
using BulkCrapUninstaller.WinUI.Interop;
using BulkCrapUninstaller.WinUI.Models;
using BulkCrapUninstaller.WinUI.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace BulkCrapUninstaller.WinUI.Pages;

public sealed partial class StartupPage : Page
{
    private readonly ObservableCollection<StartupItem> _visibleItems = new();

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
        try
        {
            var items = await Task.Run(RustCoreBridge.ListStartupItems);
            AppState.Current.StartupItems = items;
            ApplyFilter();
        }
        catch (Exception ex)
        {
            ShowBanner(InfoBarSeverity.Error, "Load Failed", ex.Message);
        }
    }

    private void ApplyFilter()
    {
        var query = (SearchBox.Text ?? string.Empty).Trim();
        _visibleItems.Clear();
        foreach (var item in AppState.Current.StartupItems)
        {
            if (string.IsNullOrEmpty(query)
                || item.Name.Contains(query, StringComparison.OrdinalIgnoreCase)
                || item.Command.Contains(query, StringComparison.OrdinalIgnoreCase)
                || item.SourceLabel.Contains(query, StringComparison.OrdinalIgnoreCase))
            {
                _visibleItems.Add(item);
            }
        }
        SubtitleText.Text = $"{_visibleItems.Count} startup entry(s) detected by Rust engine.";
    }

    private void SearchBox_TextChanged(object sender, TextChangedEventArgs e) => ApplyFilter();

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
            ShowBanner(InfoBarSeverity.Warning, "Not Found", $"Could not open folder for '{item.Name}'.");
        }
    }

    private async void DeleteSelected_Click(object sender, RoutedEventArgs e)
    {
        if (StartupListView.SelectedItem is not StartupItem item)
        {
            ShowBanner(InfoBarSeverity.Informational, "No Selection", "Select a startup entry to delete.");
            return;
        }

        var dlg = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "Delete Startup Entry",
            Content = $"Remove startup item '{item.Name}' from {item.SourceLabel}?",
            PrimaryButtonText = "Delete",
            CloseButtonText = "Cancel"
        };
        if (await dlg.ShowAsync() != ContentDialogResult.Primary) return;

        try
        {
            var msg = await Task.Run(() => RustCoreBridge.DeleteStartupItem(item));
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
