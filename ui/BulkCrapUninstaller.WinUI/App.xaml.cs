using BulkCrapUninstaller.WinUI.Services;
using Microsoft.UI.Xaml;

namespace BulkCrapUninstaller.WinUI;

public partial class App : Application
{
    public static MainWindow? MainWindowInstance { get; private set; }

    public App()
    {
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        AppState.Current.InitializeFromRustCore();
        MainWindowInstance = new MainWindow();
        AppState.Current.Theme.Initialize(MainWindowInstance, AppState.Current.Settings.Theme);
        MainWindowInstance.Activate();
    }
}
