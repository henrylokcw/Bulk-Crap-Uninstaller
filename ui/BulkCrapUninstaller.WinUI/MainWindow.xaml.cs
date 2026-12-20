using System.Diagnostics;
using BulkCrapUninstaller.WinUI.Pages;
using BulkCrapUninstaller.WinUI.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Graphics;

namespace BulkCrapUninstaller.WinUI;

public sealed partial class MainWindow : Window
{
    public MainWindow()
    {
        InitializeComponent();

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);

        try
        {
            AppWindow.Resize(new SizeInt32(1320, 840));
        }
        catch
        {
            // Ignore resize failures on restricted displays
        }

        var info = AppState.Current.EngineInfo;
        EngineBadgeText.Text = $"Rust Core v{info.Version}";

        if (info.IsAdmin)
        {
            AdminBadgeText.Text = "Administrator";
            ElevationInfoBar.IsOpen = false;
        }
        else
        {
            AdminBadgeText.Text = "Standard User";
            ElevationInfoBar.IsOpen = true;
        }

        AppState.Current.NavigateToLeftoversRequested += OnNavigateToLeftoversRequested;

        // Navigate to Installed Apps initially
        NavView.SelectedItem = NavView.MenuItems[0];
        ContentFrame.Navigate(typeof(AppsPage));
    }

    public void UpdateLeftoversBadge(int count)
    {
        if (count > 0)
        {
            LeftoversBadge.Value = count;
            LeftoversBadge.Visibility = Visibility.Visible;
        }
        else
        {
            LeftoversBadge.Value = 0;
            LeftoversBadge.Visibility = Visibility.Collapsed;
        }
    }

    private void OnNavigateToLeftoversRequested()
    {
        UpdateLeftoversBadge(AppState.Current.DetectedLeftovers.Count);
        NavView.SelectedItem = LeftoversNavItem;
        ContentFrame.Navigate(typeof(LeftoversPage));
    }

    private void NavView_SelectionChanged(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if (args.IsSettingsSelected)
        {
            ContentFrame.Navigate(typeof(SettingsPage));
            return;
        }

        if (args.SelectedItemContainer is NavigationViewItem item && item.Tag is string tag)
        {
            switch (tag)
            {
                case "apps":
                    ContentFrame.Navigate(typeof(AppsPage));
                    break;
                case "leftovers":
                    ContentFrame.Navigate(typeof(LeftoversPage));
                    break;
                case "startup":
                    ContentFrame.Navigate(typeof(StartupPage));
                    break;
            }
        }
    }

    private void RestartAsAdmin_Click(object sender, RoutedEventArgs e)
    {
        TryRestartElevated();
    }

    public static void TryRestartElevated()
    {
        try
        {
            var exePath = Environment.ProcessPath;
            if (string.IsNullOrWhiteSpace(exePath)) return;

            Process.Start(new ProcessStartInfo
            {
                FileName = exePath,
                UseShellExecute = true,
                Verb = "runas"
            });
            Application.Current.Exit();
        }
        catch
        {
            // User declined UAC prompt
        }
    }
}
