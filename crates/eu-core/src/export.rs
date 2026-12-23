//! Export installed applications to JSON or CSV.

use std::fs;

use crate::model::{ExportAppsRequest, ExportFormat};

pub fn export_apps(req: &ExportAppsRequest) -> Result<String, String> {
    match req.format {
        ExportFormat::Json => {
            let json = serde_json::to_string_pretty(&req.apps)
                .map_err(|e| format!("Failed to serialize apps JSON: {e}"))?;
            fs::write(&req.output_path, json)
                .map_err(|e| format!("Failed to write '{}': {e}", req.output_path))?;
        }
        ExportFormat::Csv => {
            let mut out = String::from(
                "DisplayName,Publisher,Version,EstimatedSizeKB,InstallDate,UninstallerType,QuietSupported,InstallLocation,RegistryPath\n",
            );
            for a in &req.apps {
                out.push_str(&format!(
                    "{},{},{},{},{},{},{},{},{}\n",
                    csv_escape(&a.display_name),
                    csv_escape(&a.publisher),
                    csv_escape(&a.display_version),
                    a.estimated_size_kb,
                    csv_escape(a.install_date.as_deref().unwrap_or("")),
                    csv_escape(a.uninstaller_kind.display_name()),
                    a.quiet_uninstall_possible,
                    csv_escape(&a.install_location),
                    csv_escape(&a.registry_path),
                ));
            }
            fs::write(&req.output_path, out)
                .map_err(|e| format!("Failed to write '{}': {e}", req.output_path))?;
        }
    }
    Ok(format!(
        "Exported {} applications to '{}'.",
        req.apps.len(),
        req.output_path
    ))
}

fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}
