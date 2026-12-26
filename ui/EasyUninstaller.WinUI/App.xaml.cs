using System.Diagnostics;
using EasyUninstaller.WinUI.Services;
using Microsoft.UI.Xaml;

namespace EasyUninstaller.WinUI;

public partial class App : Application
{
    public static MainWindow? MainWindowInstance { get; private set; }
    private const string ElevatedTaskName = @"\EasyUninstaller\LaunchElevated";

    public App()
    {
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        AppState.Current.Initialize();

        // If installed with the no-UAC Scheduled Task and launched non-elevated,
        // hand off silently to the elevated Scheduled Task so Windows grants full admin with zero UAC prompt.
        var cmdArgs = Environment.GetCommandLineArgs();
        bool skipAutoElevate = cmdArgs.Any(a => a.Equals("--no-elevate", StringComparison.OrdinalIgnoreCase));

        if (!AppState.Current.EngineInfo.IsAdmin && !skipAutoElevate && TryLaunchViaElevatedTask())
        {
            Exit();
            return;
        }

        MainWindowInstance = new MainWindow();
        AppState.Current.Theme.Initialize(MainWindowInstance, AppState.Current.Settings.Theme);
        MainWindowInstance.Activate();
    }

    private static bool TryLaunchViaElevatedTask()
    {
        try
        {
            using var proc = Process.Start(new ProcessStartInfo
            {
                FileName = "schtasks.exe",
                Arguments = $"/Run /TN \"{ElevatedTaskName}\"",
                UseShellExecute = false,
                CreateNoWindow = true,
                RedirectStandardOutput = true,
                RedirectStandardError = true
            });
            if (proc is null) return false;
            if (!proc.WaitForExit(4000)) return false;
            return proc.ExitCode == 0;
        }
        catch
        {
            return false;
        }
    }
}
