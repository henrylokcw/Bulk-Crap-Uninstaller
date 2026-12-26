using System.Diagnostics;
using EasyUninstaller.WinUI.Pages;
using EasyUninstaller.WinUI.Services;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Graphics;

namespace EasyUninstaller.WinUI;

public sealed partial class MainWindow : Window
{
    public MainWindow()
    {
        InitializeComponent();

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);

        try
        {
            var iconPath = Path.Combine(AppContext.BaseDirectory, "Assets", "AppIcon.ico");
            if (File.Exists(iconPath))
            {
                AppWindow.SetIcon(iconPath);
            }
            AppWindow.Resize(new SizeInt32(1280, 820));
        }
        catch
        {
            // Ignore icon/resize failures on restricted displays
        }

        ElevationInfoBar.IsOpen = !AppState.Current.EngineInfo.IsAdmin;

        AppState.Current.NavigateToLeftoversRequested += OnNavigateToLeftoversRequested;
        AppState.Current.CloseLeftoversRequested += OnCloseLeftoversRequested;

        NavView.SelectedItem = AppsNavItem;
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
        LeftoversNavItem.Visibility = Visibility.Visible;
        UpdateLeftoversBadge(AppState.Current.DetectedLeftovers.Count);
        NavView.SelectedItem = LeftoversNavItem;
        ContentFrame.Navigate(typeof(LeftoversPage));
    }

    private void OnCloseLeftoversRequested()
    {
        UpdateLeftoversBadge(0);
        LeftoversNavItem.Visibility = Visibility.Collapsed;
        NavView.SelectedItem = AppsNavItem;
        ContentFrame.Navigate(typeof(AppsPage));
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
                Arguments = "--no-elevate",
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
