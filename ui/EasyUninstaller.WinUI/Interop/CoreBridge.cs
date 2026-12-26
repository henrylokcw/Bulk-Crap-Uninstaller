using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using EasyUninstaller.WinUI.Models;

namespace EasyUninstaller.WinUI.Interop;

/// <summary>
/// Safe P/Invoke bridge into the native `eu_core.dll` library.
/// </summary>
public static class CoreBridge
{
    private const string DllName = "eu_core.dll";

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true,
        Converters = { new JsonStringEnumConverter() }
    };

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern void eu_free_string(IntPtr ptr);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_engine_info();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_load_settings();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_save_settings(IntPtr settingsJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_scan_apps(IntPtr settingsJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_uninstall_app(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_force_remove_entry(IntPtr appJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_create_restore_point(IntPtr descPtr);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_scan_leftovers(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_scan_program_files_orphans(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_delete_leftovers(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_list_startup_items();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_set_startup_enabled(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_delete_startup_item(IntPtr itemJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_export_apps(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_find_locking_processes(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_terminate_processes(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr eu_get_self_uninstall_info();

    private static T InvokeNoArg<T>(Func<IntPtr> nativeCall)
    {
        var ptr = nativeCall();
        return ReadAndFreeEnvelope<T>(ptr);
    }

    private static T InvokeJson<TReq, T>(Func<IntPtr, IntPtr> nativeCall, TReq payload)
    {
        var json = JsonSerializer.Serialize(payload, JsonOptions);
        return InvokeString<T>(nativeCall, json);
    }

    private static T InvokeString<T>(Func<IntPtr, IntPtr> nativeCall, string input)
    {
        var bytes = Encoding.UTF8.GetBytes(input + "\0");
        var inPtr = Marshal.AllocHGlobal(bytes.Length);
        try
        {
            Marshal.Copy(bytes, 0, inPtr, bytes.Length);
            var outPtr = nativeCall(inPtr);
            return ReadAndFreeEnvelope<T>(outPtr);
        }
        finally
        {
            Marshal.FreeHGlobal(inPtr);
        }
    }

    private static T ReadAndFreeEnvelope<T>(IntPtr ptr)
    {
        if (ptr == IntPtr.Zero)
        {
            throw new InvalidOperationException("Core library returned a null pointer.");
        }

        string rawJson;
        try
        {
            rawJson = Marshal.PtrToStringUTF8(ptr) ?? string.Empty;
        }
        finally
        {
            eu_free_string(ptr);
        }

        var env = JsonSerializer.Deserialize<FfiEnvelope<T>>(rawJson, JsonOptions)
                  ?? throw new InvalidOperationException("Failed to deserialize core response.");

        if (!env.Ok)
        {
            throw new InvalidOperationException(env.Error ?? "Unknown core error.");
        }

        return env.Data!;
    }

    public static EngineInfo GetEngineInfo() => InvokeNoArg<EngineInfo>(eu_engine_info);
    public static AppSettings LoadSettings() => InvokeNoArg<AppSettings>(eu_load_settings);
    public static string SaveSettings(AppSettings settings) => InvokeJson<AppSettings, string>(eu_save_settings, settings);
    public static ScanAppsResponse ScanApps(AppSettings settings) => InvokeJson<AppSettings, ScanAppsResponse>(eu_scan_apps, settings);
    public static UninstallResult UninstallApp(UninstallRequest req) => InvokeJson<UninstallRequest, UninstallResult>(eu_uninstall_app, req);
    public static string ForceRemoveEntry(AppEntry app) => InvokeJson<AppEntry, string>(eu_force_remove_entry, app);
    public static string CreateRestorePoint(string description) => InvokeString<string>(eu_create_restore_point, description);
    public static List<JunkItem> ScanLeftovers(ScanLeftoversRequest req) => InvokeJson<ScanLeftoversRequest, List<JunkItem>>(eu_scan_leftovers, req);
    public static List<JunkItem> ScanProgramFilesOrphans(OrphanScanRequest req) => InvokeJson<OrphanScanRequest, List<JunkItem>>(eu_scan_program_files_orphans, req);
    public static DeleteLeftoversReport DeleteLeftovers(DeleteLeftoversRequest req) => InvokeJson<DeleteLeftoversRequest, DeleteLeftoversReport>(eu_delete_leftovers, req);
    public static List<StartupItem> ListStartupItems() => InvokeNoArg<List<StartupItem>>(eu_list_startup_items);
    public static string SetStartupEnabled(SetStartupEnabledRequest req) => InvokeJson<SetStartupEnabledRequest, string>(eu_set_startup_enabled, req);
    public static string DeleteStartupItem(StartupItem item) => InvokeJson<StartupItem, string>(eu_delete_startup_item, item);
    public static string ExportApps(ExportAppsRequest req) => InvokeJson<ExportAppsRequest, string>(eu_export_apps, req);
    public static List<LockingProcessInfo> FindLockingProcesses(CheckLocksRequest req) => InvokeJson<CheckLocksRequest, List<LockingProcessInfo>>(eu_find_locking_processes, req);
    public static List<TerminateProcessResult> TerminateProcesses(TerminateProcessesRequest req) => InvokeJson<TerminateProcessesRequest, List<TerminateProcessResult>>(eu_terminate_processes, req);
    public static SelfUninstallInfo GetSelfUninstallInfo() => InvokeNoArg<SelfUninstallInfo>(eu_get_self_uninstall_info);
}
