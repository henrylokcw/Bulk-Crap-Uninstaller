using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using BulkCrapUninstaller.WinUI.Models;

namespace BulkCrapUninstaller.WinUI.Interop;

/// <summary>
/// Safe P/Invoke bridge into the native Rust `bcu_core.dll` engine.
/// </summary>
public static class RustCoreBridge
{
    private const string DllName = "bcu_core.dll";

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true,
        Converters = { new JsonStringEnumConverter() }
    };

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern void bcu_free_string(IntPtr ptr);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_engine_info();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_load_settings();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_save_settings(IntPtr settingsJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_scan_apps(IntPtr settingsJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_uninstall_app(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_force_remove_entry(IntPtr appJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_create_restore_point(IntPtr descPtr);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_scan_leftovers(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_scan_program_files_orphans(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_delete_leftovers(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_list_startup_items();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_delete_startup_item(IntPtr itemJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_export_apps(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_find_locking_processes(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_terminate_processes(IntPtr reqJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr bcu_get_self_uninstall_info();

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
            throw new InvalidOperationException("Rust engine returned a null pointer.");
        }

        string rawJson;
        try
        {
            rawJson = Marshal.PtrToStringUTF8(ptr) ?? string.Empty;
        }
        finally
        {
            bcu_free_string(ptr);
        }

        var env = JsonSerializer.Deserialize<FfiEnvelope<T>>(rawJson, JsonOptions)
                  ?? throw new InvalidOperationException("Failed to deserialize Rust engine response.");

        if (!env.Ok)
        {
            throw new InvalidOperationException(env.Error ?? "Unknown Rust engine error.");
        }

        return env.Data!;
    }

    public static EngineInfo GetEngineInfo() => InvokeNoArg<EngineInfo>(bcu_engine_info);
    public static AppSettings LoadSettings() => InvokeNoArg<AppSettings>(bcu_load_settings);
    public static string SaveSettings(AppSettings settings) => InvokeJson<AppSettings, string>(bcu_save_settings, settings);
    public static ScanAppsResponse ScanApps(AppSettings settings) => InvokeJson<AppSettings, ScanAppsResponse>(bcu_scan_apps, settings);
    public static UninstallResult UninstallApp(UninstallRequest req) => InvokeJson<UninstallRequest, UninstallResult>(bcu_uninstall_app, req);
    public static string ForceRemoveEntry(AppEntry app) => InvokeJson<AppEntry, string>(bcu_force_remove_entry, app);
    public static string CreateRestorePoint(string description) => InvokeString<string>(bcu_create_restore_point, description);
    public static List<JunkItem> ScanLeftovers(ScanLeftoversRequest req) => InvokeJson<ScanLeftoversRequest, List<JunkItem>>(bcu_scan_leftovers, req);
    public static List<JunkItem> ScanProgramFilesOrphans(OrphanScanRequest req) => InvokeJson<OrphanScanRequest, List<JunkItem>>(bcu_scan_program_files_orphans, req);
    public static DeleteLeftoversReport DeleteLeftovers(DeleteLeftoversRequest req) => InvokeJson<DeleteLeftoversRequest, DeleteLeftoversReport>(bcu_delete_leftovers, req);
    public static List<StartupItem> ListStartupItems() => InvokeNoArg<List<StartupItem>>(bcu_list_startup_items);
    public static string DeleteStartupItem(StartupItem item) => InvokeJson<StartupItem, string>(bcu_delete_startup_item, item);
    public static string ExportApps(ExportAppsRequest req) => InvokeJson<ExportAppsRequest, string>(bcu_export_apps, req);
    public static List<LockingProcessInfo> FindLockingProcesses(CheckLocksRequest req) => InvokeJson<CheckLocksRequest, List<LockingProcessInfo>>(bcu_find_locking_processes, req);
    public static List<TerminateProcessResult> TerminateProcesses(TerminateProcessesRequest req) => InvokeJson<TerminateProcessesRequest, List<TerminateProcessResult>>(bcu_terminate_processes, req);
    public static SelfUninstallInfo GetSelfUninstallInfo() => InvokeNoArg<SelfUninstallInfo>(bcu_get_self_uninstall_info);
}
