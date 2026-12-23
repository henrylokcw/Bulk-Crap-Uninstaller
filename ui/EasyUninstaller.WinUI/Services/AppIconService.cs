using System.Collections.Concurrent;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.WindowsRuntime;
using EasyUninstaller.WinUI.Models;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;

namespace EasyUninstaller.WinUI.Services;

/// <summary>
/// Lazily extracts and caches crisp application icons from .png/.jpg/.ico files
/// or Win32 .exe/.dll icon resources (with full premultiplied BGRA alpha transparency).
/// </summary>
public sealed class AppIconService
{
    public static AppIconService Current { get; } = new();

    private readonly ConcurrentDictionary<string, ImageSource?> _cache = new(StringComparer.OrdinalIgnoreCase);
    private readonly ConcurrentDictionary<string, bool> _inFlight = new(StringComparer.OrdinalIgnoreCase);
    private readonly SemaphoreSlim _extractSemaphore = new(4, 4);

    public void EnsureIconLoaded(AppEntry app, DispatcherQueue dispatcher)
    {
        if (app.AppIcon is not null)
        {
            return;
        }

        var spec = ResolveIconSpec(app);
        if (spec is null)
        {
            return;
        }

        LoadSpecIntoTarget(spec.Value, dispatcher, img => app.AppIcon = img);
    }

    public void EnsureStartupIconLoaded(StartupItem item, DispatcherQueue dispatcher)
    {
        if (item.AppIcon is not null)
        {
            return;
        }

        string candidate = !string.IsNullOrWhiteSpace(item.IconPath) ? item.IconPath : item.ExecutablePath;
        if (string.IsNullOrWhiteSpace(candidate))
        {
            return;
        }

        var parsed = ParseDisplayIcon(candidate);
        if (parsed is null || !File.Exists(parsed.Value.Path))
        {
            return;
        }

        LoadSpecIntoTarget(parsed.Value, dispatcher, img => item.AppIcon = img);
    }

    private void LoadSpecIntoTarget((string Path, int Index) spec, DispatcherQueue dispatcher, Action<ImageSource> assign)
    {
        var cacheKey = $"{spec.Path}|{spec.Index}";
        if (_cache.TryGetValue(cacheKey, out var cached))
        {
            if (cached is not null)
            {
                assign(cached);
            }
            return;
        }

        var ext = Path.GetExtension(spec.Path);
        if (ext.Equals(".png", StringComparison.OrdinalIgnoreCase)
            || ext.Equals(".jpg", StringComparison.OrdinalIgnoreCase)
            || ext.Equals(".jpeg", StringComparison.OrdinalIgnoreCase)
            || ext.Equals(".ico", StringComparison.OrdinalIgnoreCase))
        {
            dispatcher.TryEnqueue(() =>
            {
                try
                {
                    if (_cache.TryGetValue(cacheKey, out var already))
                    {
                        if (already is not null) assign(already);
                        return;
                    }
                    var bmp = new BitmapImage
                    {
                        DecodePixelWidth = 32,
                        UriSource = new Uri(spec.Path)
                    };
                    _cache[cacheKey] = bmp;
                    assign(bmp);
                }
                catch
                {
                    _cache[cacheKey] = null;
                }
            });
            return;
        }

        if (!_inFlight.TryAdd(cacheKey, true))
        {
            return;
        }

        _ = Task.Run(async () =>
        {
            await _extractSemaphore.WaitAsync().ConfigureAwait(false);
            try
            {
                var raw = ExtractIconPixels(spec.Path, spec.Index);
                dispatcher.TryEnqueue(() =>
                {
                    try
                    {
                        if (raw is null)
                        {
                            _cache[cacheKey] = null;
                            return;
                        }
                        var (width, height, bgra) = raw.Value;
                        var wb = new WriteableBitmap(width, height);
                        using (var stream = wb.PixelBuffer.AsStream())
                        {
                            stream.Write(bgra, 0, bgra.Length);
                        }
                        wb.Invalidate();
                        _cache[cacheKey] = wb;
                        assign(wb);
                    }
                    catch
                    {
                        _cache[cacheKey] = null;
                    }
                });
            }
            finally
            {
                _inFlight.TryRemove(cacheKey, out _);
                _extractSemaphore.Release();
            }
        });
    }

    private static (string Path, int Index)? ResolveIconSpec(AppEntry app)
    {
        if (!string.IsNullOrWhiteSpace(app.DisplayIcon))
        {
            var parsed = ParseDisplayIcon(app.DisplayIcon);
            if (parsed is not null && File.Exists(parsed.Value.Path))
            {
                return parsed;
            }
        }

        foreach (var exe in app.SortedExecutables)
        {
            if (!string.IsNullOrWhiteSpace(exe) && File.Exists(exe))
            {
                return (exe, 0);
            }
        }

        if (!string.IsNullOrWhiteSpace(app.UninstallerFullFilename) && File.Exists(app.UninstallerFullFilename))
        {
            return (app.UninstallerFullFilename, 0);
        }

        return null;
    }

    private static (string Path, int Index)? ParseDisplayIcon(string raw)
    {
        var expanded = Environment.ExpandEnvironmentVariables(raw.Trim());
        if (string.IsNullOrWhiteSpace(expanded))
        {
            return null;
        }

        int index = 0;
        string pathPart = expanded;

        int lastComma = expanded.LastIndexOf(',');
        if (lastComma > 0 && lastComma < expanded.Length - 1)
        {
            var afterComma = expanded[(lastComma + 1)..].Trim().Trim('"');
            if (int.TryParse(afterComma, out var parsedIdx))
            {
                index = parsedIdx;
                pathPart = expanded[..lastComma];
            }
        }

        pathPart = pathPart.Trim().Trim('"').Trim();
        if (string.IsNullOrWhiteSpace(pathPart))
        {
            return null;
        }

        return (pathPart, index);
    }

    private static (int Width, int Height, byte[] Bgra)? ExtractIconPixels(string filePath, int iconIndex)
    {
        IntPtr hIcon = IntPtr.Zero;
        try
        {
            var largeIcons = new IntPtr[1];
            uint extracted = ExtractIconExW(filePath, iconIndex, largeIcons, null, 1);
            if (extracted > 0 && largeIcons[0] != IntPtr.Zero)
            {
                hIcon = largeIcons[0];
            }
            else
            {
                var shfi = new SHFILEINFOW();
                IntPtr res = SHGetFileInfoW(
                    filePath,
                    0,
                    ref shfi,
                    (uint)Marshal.SizeOf<SHFILEINFOW>(),
                    SHGFI_ICON | SHGFI_LARGEICON);
                if (res != IntPtr.Zero && shfi.hIcon != IntPtr.Zero)
                {
                    hIcon = shfi.hIcon;
                }
            }

            if (hIcon == IntPtr.Zero)
            {
                return null;
            }

            return ConvertHIconToBgra(hIcon);
        }
        catch
        {
            return null;
        }
        finally
        {
            if (hIcon != IntPtr.Zero)
            {
                DestroyIcon(hIcon);
            }
        }
    }

    private static (int Width, int Height, byte[] Bgra)? ConvertHIconToBgra(IntPtr hIcon)
    {
        if (!GetIconInfo(hIcon, out var iconInfo))
        {
            return null;
        }

        IntPtr screenDc = IntPtr.Zero;
        try
        {
            IntPtr targetBmp = iconInfo.hbmColor != IntPtr.Zero ? iconInfo.hbmColor : iconInfo.hbmMask;
            if (targetBmp == IntPtr.Zero)
            {
                return null;
            }

            var bmp = new BITMAP();
            if (GetObjectW(targetBmp, Marshal.SizeOf<BITMAP>(), ref bmp) == 0)
            {
                return null;
            }

            int width = bmp.bmWidth;
            int height = iconInfo.hbmColor != IntPtr.Zero ? bmp.bmHeight : bmp.bmHeight / 2;
            if (width <= 0 || height <= 0 || width > 256 || height > 256)
            {
                return null;
            }

            screenDc = GetDC(IntPtr.Zero);
            if (screenDc == IntPtr.Zero)
            {
                return null;
            }

            var bmi = new BITMAPINFOHEADER
            {
                biSize = (uint)Marshal.SizeOf<BITMAPINFOHEADER>(),
                biWidth = width,
                biHeight = -height, // top-down DIB
                biPlanes = 1,
                biBitCount = 32,
                biCompression = BI_RGB
            };

            byte[] pixels = new byte[width * height * 4];
            if (iconInfo.hbmColor != IntPtr.Zero)
            {
                if (GetDIBits(screenDc, iconInfo.hbmColor, 0, (uint)height, pixels, ref bmi, DIB_RGB_COLORS) == 0)
                {
                    return null;
                }

                // Check whether the icon contains a real alpha channel
                bool hasAlpha = false;
                for (int i = 3; i < pixels.Length; i += 4)
                {
                    if (pixels[i] != 0)
                    {
                        hasAlpha = true;
                        break;
                    }
                }

                if (!hasAlpha && iconInfo.hbmMask != IntPtr.Zero)
                {
                    byte[] maskPixels = new byte[width * height * 4];
                    var maskBmi = bmi;
                    if (GetDIBits(screenDc, iconInfo.hbmMask, 0, (uint)height, maskPixels, ref maskBmi, DIB_RGB_COLORS) != 0)
                    {
                        for (int i = 0; i < pixels.Length; i += 4)
                        {
                            // In AND mask, black (0) = opaque, white (255) = transparent
                            pixels[i + 3] = maskPixels[i] == 0 ? (byte)255 : (byte)0;
                        }
                    }
                    else
                    {
                        for (int i = 3; i < pixels.Length; i += 4)
                        {
                            pixels[i] = 255;
                        }
                    }
                }
            }
            else
            {
                // Monochrome icon stored solely in hbmMask
                byte[] maskFull = new byte[width * (height * 2) * 4];
                var monoBmi = bmi;
                monoBmi.biHeight = -(height * 2);
                if (GetDIBits(screenDc, iconInfo.hbmMask, 0, (uint)(height * 2), maskFull, ref monoBmi, DIB_RGB_COLORS) == 0)
                {
                    return null;
                }
                int xorOffset = width * height * 4;
                for (int i = 0; i < pixels.Length; i += 4)
                {
                    bool transparent = maskFull[i] != 0;
                    byte color = maskFull[xorOffset + i];
                    pixels[i] = color;
                    pixels[i + 1] = color;
                    pixels[i + 2] = color;
                    pixels[i + 3] = transparent ? (byte)0 : (byte)255;
                }
            }

            // Premultiply RGB by Alpha for WinUI 3 WriteableBitmap (BGRA8 premultiplied)
            for (int i = 0; i < pixels.Length; i += 4)
            {
                byte a = pixels[i + 3];
                if (a == 0)
                {
                    pixels[i] = 0;
                    pixels[i + 1] = 0;
                    pixels[i + 2] = 0;
                }
                else if (a < 255)
                {
                    pixels[i] = (byte)((pixels[i] * a) / 255);
                    pixels[i + 1] = (byte)((pixels[i + 1] * a) / 255);
                    pixels[i + 2] = (byte)((pixels[i + 2] * a) / 255);
                }
            }

            return (width, height, pixels);
        }
        finally
        {
            if (screenDc != IntPtr.Zero) ReleaseDC(IntPtr.Zero, screenDc);
            if (iconInfo.hbmColor != IntPtr.Zero) DeleteObject(iconInfo.hbmColor);
            if (iconInfo.hbmMask != IntPtr.Zero) DeleteObject(iconInfo.hbmMask);
        }
    }

    private const uint SHGFI_ICON = 0x000000100;
    private const uint SHGFI_LARGEICON = 0x000000000;
    private const uint BI_RGB = 0;
    private const uint DIB_RGB_COLORS = 0;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct SHFILEINFOW
    {
        public IntPtr hIcon;
        public int iIcon;
        public uint dwAttributes;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)]
        public string szDisplayName;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 80)]
        public string szTypeName;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct ICONINFO
    {
        [MarshalAs(UnmanagedType.Bool)]
        public bool fIcon;
        public int xHotspot;
        public int yHotspot;
        public IntPtr hbmMask;
        public IntPtr hbmColor;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAP
    {
        public int bmType;
        public int bmWidth;
        public int bmHeight;
        public int bmWidthBytes;
        public ushort bmPlanes;
        public ushort bmBitsPixel;
        public IntPtr bmBits;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BITMAPINFOHEADER
    {
        public uint biSize;
        public int biWidth;
        public int biHeight;
        public ushort biPlanes;
        public ushort biBitCount;
        public uint biCompression;
        public uint biSizeImage;
        public int biXPelsPerMeter;
        public int biYPelsPerMeter;
        public uint biClrUsed;
        public uint biClrImportant;
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern uint ExtractIconExW(
        string lpszFile,
        int nIconIndex,
        [Out] IntPtr[]? phiconLarge,
        [Out] IntPtr[]? phiconSmall,
        uint nIcons);

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr SHGetFileInfoW(
        string pszPath,
        uint dwFileAttributes,
        ref SHFILEINFOW psfi,
        uint cbFileInfo,
        uint uFlags);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetIconInfo(IntPtr hIcon, out ICONINFO piconinfo);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool DestroyIcon(IntPtr hIcon);

    [DllImport("user32.dll")]
    private static extern IntPtr GetDC(IntPtr hWnd);

    [DllImport("user32.dll")]
    private static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);

    [DllImport("gdi32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetObjectW(IntPtr hgdiobj, int cbBuffer, ref BITMAP lpvObject);

    [DllImport("gdi32.dll")]
    private static extern int GetDIBits(
        IntPtr hdc,
        IntPtr hbm,
        uint start,
        uint cLines,
        [Out] byte[] lpvBits,
        ref BITMAPINFOHEADER lpbmi,
        uint usage);

    [DllImport("gdi32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool DeleteObject(IntPtr ho);
}
