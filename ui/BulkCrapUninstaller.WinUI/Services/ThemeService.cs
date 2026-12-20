using BulkCrapUninstaller.WinUI.Models;
using Microsoft.UI;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Windows.UI;
using Windows.UI.ViewManagement;

namespace BulkCrapUninstaller.WinUI.Services;

/// <summary>
/// Manages Light, Dark, and Follow System theming across both WinUI 3 XAML content
/// and the Windows 11 AppWindow TitleBar caption buttons, reacting live to OS theme changes.
/// </summary>
public sealed class ThemeService
{
    private readonly UISettings _uiSettings = new();
    private Window? _window;
    private DispatcherQueue? _dispatcherQueue;
    private ThemeMode _currentMode = ThemeMode.System;

    public ThemeMode CurrentMode => _currentMode;

    public event Action<ThemeMode, bool>? ThemeChanged;

    public void Initialize(Window window, ThemeMode initialMode)
    {
        _window = window;
        _dispatcherQueue = window.DispatcherQueue;
        _uiSettings.ColorValuesChanged += OnSystemColorValuesChanged;
        ApplyTheme(initialMode);
    }

    public void ApplyTheme(ThemeMode mode)
    {
        _currentMode = mode;

        if (_window?.Content is FrameworkElement root)
        {
            root.RequestedTheme = mode switch
            {
                ThemeMode.Light => ElementTheme.Light,
                ThemeMode.Dark => ElementTheme.Dark,
                _ => ElementTheme.Default
            };
        }

        bool isDark = ResolveIsDark(mode);
        UpdateTitleBarColors(isDark);
        ThemeChanged?.Invoke(mode, isDark);
    }

    public bool ResolveIsDark(ThemeMode mode)
    {
        return mode switch
        {
            ThemeMode.Dark => true,
            ThemeMode.Light => false,
            _ => IsSystemDarkMode()
        };
    }

    private bool IsSystemDarkMode()
    {
        try
        {
            var bg = _uiSettings.GetColorValue(UIColorType.Background);
            return bg.R < 128 && bg.G < 128 && bg.B < 128;
        }
        catch
        {
            return false;
        }
    }

    private void OnSystemColorValuesChanged(UISettings sender, object args)
    {
        if (_currentMode != ThemeMode.System || _dispatcherQueue is null)
        {
            return;
        }

        _dispatcherQueue.TryEnqueue(() =>
        {
            if (_currentMode == ThemeMode.System)
            {
                ApplyTheme(ThemeMode.System);
            }
        });
    }

    private void UpdateTitleBarColors(bool isDark)
    {
        if (_window is null || !AppWindowTitleBar.IsCustomizationSupported())
        {
            return;
        }

        var titleBar = _window.AppWindow.TitleBar;
        titleBar.ButtonBackgroundColor = Colors.Transparent;
        titleBar.ButtonInactiveBackgroundColor = Colors.Transparent;

        if (isDark)
        {
            titleBar.ButtonForegroundColor = Colors.White;
            titleBar.ButtonHoverForegroundColor = Colors.White;
            titleBar.ButtonHoverBackgroundColor = Color.FromArgb(0x20, 0xFF, 0xFF, 0xFF);
            titleBar.ButtonPressedForegroundColor = Colors.White;
            titleBar.ButtonPressedBackgroundColor = Color.FromArgb(0x33, 0xFF, 0xFF, 0xFF);
            titleBar.ButtonInactiveForegroundColor = Color.FromArgb(0x99, 0xFF, 0xFF, 0xFF);
        }
        else
        {
            titleBar.ButtonForegroundColor = Colors.Black;
            titleBar.ButtonHoverForegroundColor = Colors.Black;
            titleBar.ButtonHoverBackgroundColor = Color.FromArgb(0x14, 0x00, 0x00, 0x00);
            titleBar.ButtonPressedForegroundColor = Colors.Black;
            titleBar.ButtonPressedBackgroundColor = Color.FromArgb(0x26, 0x00, 0x00, 0x00);
            titleBar.ButtonInactiveForegroundColor = Color.FromArgb(0x80, 0x00, 0x00, 0x00);
        }
    }
}
