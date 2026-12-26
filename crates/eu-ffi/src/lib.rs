//! C-ABI FFI bridge (`eu_core.dll`) exposing `eu-core` to the EasyUninstaller desktop UI.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::catch_unwind;

use eu_core::model::{
    AppEntry, AppSettings, CheckLocksRequest, DeleteLeftoversRequest, ExportAppsRequest,
    ScanLeftoversRequest, SetStartupEnabledRequest, StartupItem, TerminateProcessesRequest,
    UninstallRequest,
};
use serde::Serialize;

#[derive(Serialize)]
struct FfiEnvelope<T: Serialize> {
    ok: bool,
    data: Option<T>,
    error: Option<String>,
}

fn to_c_string(s: String) -> *mut c_char {
    let sanitized = s.replace('\0', "");
    CString::new(sanitized)
        .unwrap_or_else(|_| {
            CString::new("{\"ok\":false,\"error\":\"FFI string encoding error\"}").unwrap()
        })
        .into_raw()
}

fn ok_json<T: Serialize>(data: T) -> *mut c_char {
    let env = FfiEnvelope {
        ok: true,
        data: Some(data),
        error: None,
    };
    let json = serde_json::to_string(&env)
        .unwrap_or_else(|e| format!(r#"{{"ok":false,"error":"Serialization error: {e}"}}"#));
    to_c_string(json)
}

fn err_json(msg: impl Into<String>) -> *mut c_char {
    let env: FfiEnvelope<()> = FfiEnvelope {
        ok: false,
        data: None,
        error: Some(msg.into()),
    };
    let json = serde_json::to_string(&env)
        .unwrap_or_else(|_| r#"{"ok":false,"error":"Unknown FFI error"}"#.to_string());
    to_c_string(json)
}

unsafe fn read_c_str(ptr: *const c_char) -> Result<String, String> {
    if ptr.is_null() {
        return Err("Null string pointer passed to FFI".to_string());
    }
    CStr::from_ptr(ptr)
        .to_str()
        .map(|s| s.to_string())
        .map_err(|e| format!("Invalid UTF-8 passed to FFI: {e}"))
}

fn run_guarded<F>(f: F) -> *mut c_char
where
    F: FnOnce() -> *mut c_char + std::panic::UnwindSafe,
{
    match catch_unwind(f) {
        Ok(ptr) => ptr,
        Err(_) => err_json("Unexpected panic inside core library"),
    }
}

#[no_mangle]
pub unsafe extern "C" fn eu_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = CString::from_raw(ptr);
    }
}

#[no_mangle]
pub extern "C" fn eu_engine_info() -> *mut c_char {
    #[derive(Serialize)]
    struct Info {
        version: &'static str,
        is_admin: bool,
        settings_path: String,
    }
    run_guarded(|| {
        ok_json(Info {
            version: eu_core::ENGINE_VERSION,
            is_admin: eu_core::platform::is_admin(),
            settings_path: eu_core::settings::default_settings_path()
                .to_string_lossy()
                .into_owned(),
        })
    })
}

#[no_mangle]
pub extern "C" fn eu_load_settings() -> *mut c_char {
    run_guarded(|| ok_json(eu_core::settings::load_settings()))
}

#[no_mangle]
pub unsafe extern "C" fn eu_save_settings(settings_json: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let raw = match read_c_str(settings_json) {
            Ok(s) => s,
            Err(e) => return err_json(e),
        };
        let settings: AppSettings = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid settings JSON: {e}")),
        };
        match eu_core::settings::save_settings(&settings) {
            Ok(path) => ok_json(path.to_string_lossy().into_owned()),
            Err(e) => err_json(e),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn eu_scan_apps(settings_json: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let settings: AppSettings = if settings_json.is_null() {
            eu_core::settings::load_settings()
        } else {
            match read_c_str(settings_json)
                .and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
            {
                Ok(v) => v,
                Err(e) => return err_json(format!("Invalid settings JSON: {e}")),
            }
        };
        let resp = eu_core::discovery::scan_all_apps(&settings);
        ok_json(resp)
    })
}

#[no_mangle]
pub unsafe extern "C" fn eu_uninstall_app(req_json: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let raw = match read_c_str(req_json) {
            Ok(s) => s,
            Err(e) => return err_json(e),
        };
        let req: UninstallRequest = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid uninstall request JSON: {e}")),
        };
        let res = eu_core::uninstall::run_uninstall(&req);
        ok_json(res)
    })
}

#[no_mangle]
pub unsafe extern "C" fn eu_force_remove_entry(app_json: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let raw = match read_c_str(app_json) {
            Ok(s) => s,
            Err(e) => return err_json(e),
        };
        let app: AppEntry = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid app JSON: {e}")),
        };
        match eu_core::uninstall::force_remove_registry_entry(&app) {
            Ok(msg) => ok_json(msg),
            Err(e) => err_json(e),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn eu_create_restore_point(desc_ptr: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let desc = if desc_ptr.is_null() {
            String::new()
        } else {
            read_c_str(desc_ptr).unwrap_or_default()
        };
        match eu_core::uninstall::create_restore_point(&desc) {
            Ok(msg) => ok_json(msg),
            Err(e) => err_json(e),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn eu_scan_leftovers(req_json: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let raw = match read_c_str(req_json) {
            Ok(s) => s,
            Err(e) => return err_json(e),
        };
        let req: ScanLeftoversRequest = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid leftover scan request JSON: {e}")),
        };
        let items = eu_core::junk::find_leftovers(&req);
        ok_json(items)
    })
}

#[no_mangle]
pub unsafe extern "C" fn eu_scan_program_files_orphans(req_json: *const c_char) -> *mut c_char {
    #[derive(serde::Deserialize)]
    struct OrphanReq {
        all_apps: Vec<AppEntry>,
        #[serde(default)]
        custom_program_files: Vec<String>,
    }
    run_guarded(|| {
        let raw = match read_c_str(req_json) {
            Ok(s) => s,
            Err(e) => return err_json(e),
        };
        let req: OrphanReq = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid orphan scan JSON: {e}")),
        };
        let items = eu_core::junk::find_program_files_orphans(
            &req.all_apps,
            &req.custom_program_files,
        );
        ok_json(items)
    })
}

#[no_mangle]
pub unsafe extern "C" fn eu_delete_leftovers(req_json: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let raw = match read_c_str(req_json) {
            Ok(s) => s,
            Err(e) => return err_json(e),
        };
        let req: DeleteLeftoversRequest = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid delete leftovers JSON: {e}")),
        };
        let report = eu_core::junk::delete::delete_leftovers(&req);
        ok_json(report)
    })
}

#[no_mangle]
pub extern "C" fn eu_list_startup_items() -> *mut c_char {
    run_guarded(|| ok_json(eu_core::startup::list_startup_items()))
}

#[no_mangle]
pub unsafe extern "C" fn eu_set_startup_enabled(req_json: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let raw = match read_c_str(req_json) {
            Ok(s) => s,
            Err(e) => return err_json(e),
        };
        let req: SetStartupEnabledRequest = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid set startup enabled JSON: {e}")),
        };
        match eu_core::startup::set_startup_item_enabled(&req.item, req.enabled) {
            Ok(msg) => ok_json(msg),
            Err(e) => err_json(e),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn eu_delete_startup_item(item_json: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let raw = match read_c_str(item_json) {
            Ok(s) => s,
            Err(e) => return err_json(e),
        };
        let item: StartupItem = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid startup item JSON: {e}")),
        };
        match eu_core::startup::delete_startup_item(&item) {
            Ok(msg) => ok_json(msg),
            Err(e) => err_json(e),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn eu_export_apps(req_json: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let raw = match read_c_str(req_json) {
            Ok(s) => s,
            Err(e) => return err_json(e),
        };
        let req: ExportAppsRequest = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid export request JSON: {e}")),
        };
        match eu_core::export::export_apps(&req) {
            Ok(msg) => ok_json(msg),
            Err(e) => err_json(e),
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn eu_find_locking_processes(req_json: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let raw = match read_c_str(req_json) {
            Ok(s) => s,
            Err(e) => return err_json(e),
        };
        let req: CheckLocksRequest = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid check locks request JSON: {e}")),
        };
        ok_json(eu_core::locks::find_locking_processes_for_paths(&req.paths))
    })
}

#[no_mangle]
pub unsafe extern "C" fn eu_terminate_processes(req_json: *const c_char) -> *mut c_char {
    run_guarded(|| {
        let raw = match read_c_str(req_json) {
            Ok(s) => s,
            Err(e) => return err_json(e),
        };
        let req: TerminateProcessesRequest = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => return err_json(format!("Invalid terminate processes request JSON: {e}")),
        };
        ok_json(eu_core::locks::terminate_processes(&req.pids))
    })
}

#[no_mangle]
pub extern "C" fn eu_get_self_uninstall_info() -> *mut c_char {
    run_guarded(|| ok_json(eu_core::locks::get_self_uninstall_info()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_engine_info_returns_valid_envelope() {
        unsafe {
            let ptr = eu_engine_info();
            assert!(!ptr.is_null());
            let s = CStr::from_ptr(ptr).to_str().unwrap().to_string();
            eu_free_string(ptr);
            let v: serde_json::Value = serde_json::from_str(&s).unwrap();
            assert_eq!(v["ok"], true);
            assert!(v["data"]["version"].is_string());
        }
    }
}
