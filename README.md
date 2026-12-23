# EasyUninstaller

A fast, modern Windows 10/11 bulk uninstaller and leftover cleaner with a native Windows 11 **WinUI 3** interface. Built on a high-performance native core inspired by [Bulk Crap Uninstaller](https://github.com/BCUninstaller/Bulk-Crap-Uninstaller) (Apache 2.0).

## Features

- **Multi-Source App Discovery**
  Detects installed apps across Windows Registry (`HKLM`/`HKCU` 64-bit & 32-bit), Microsoft Store / MSIX packages, Steam libraries, Scoop, Chocolatey, Windows Optional Features, Windows Updates, and portable/orphaned `Program Files` directories — with real application icons.
- **Bulk & Silent Uninstallation**
  Automatically recognizes MSI, Inno Setup, NSIS, InstallShield, SdbInst, Store, Steam, Scoop, Chocolatey, and PowerShell uninstallers. Supports quiet/unattended batch removal, automatic interactive fallback, stuck-process timeouts, optional Windows System Restore points, and force-removing broken registry entries.
- **Smart Leftover & Orphan Cleanup**
  After uninstalling apps, the **Leftovers** tab appears automatically to help you review and clean remaining files, `AppData`/`ProgramData` folders, registry keys (`SOFTWARE`, `VirtualStore`, `AppCompatFlags`, `UserAssist`, Firewall rules), shortcuts, and startup entries — ranked by confidence score and safely sent to the Recycle Bin with automatic `.reg` backups.
- **Locked File Detection**
  When a leftover file cannot be deleted because another program is using it, EasyUninstaller identifies the exact locking process(es) via Windows Restart Manager and lets you end them and retry deletion right from the UI.
- **Startup Manager (Task Manager Parity)**
  Lists all Windows startup apps — including Registry `Run`/`RunOnce`, Startup folders, and Microsoft Store / Packaged startup tasks — with app icons and live **Enable/Disable** toggles synced directly with Windows Task Manager.
- **Native Windows 11 Experience**
  - Clean Fluent UI with Mica backdrop and responsive layout for both wide and narrow windows.
  - **Follow System**, **Light**, and **Dark** theme support in Settings.
  - **One-time admin setup**: The Setup installer optionally configures an elevated Windows Scheduled Task during installation so EasyUninstaller launches with full administrator rights without repeating UAC prompts.
  - **In-app Updates & Self-Uninstall**: Check for and install new GitHub Releases directly from Settings, or uninstall EasyUninstaller cleanly in one click.

## Download

Download the latest self-contained Windows x64 build from [**GitHub Releases**](https://github.com/henrylokcw/EasyUninstaller/releases/latest) — **no separate .NET Runtime or Windows App SDK installation is required**:

- **`EasyUninstaller-vX.Y.Z-Setup-x64.exe`** *(Recommended)* — One-click Windows installer (`Program Files\EasyUninstaller`) with optional no-UAC launch setup and automatic upgrade from older `Bulk Crap Uninstaller` v0.3.0 installs.
- **`EasyUninstaller-vX.Y.Z-win-x64-portable.zip`** — Portable archive; extract all files into a folder before running `EasyUninstaller.exe`.
- **`easyuninstaller-cli-vX.Y.Z-win-x64.exe`** — Standalone command-line tool (`list`, `uninstall`, `leftovers`, `orphans`, `startup`).

## Project Structure

- `crates/eu-core` — Core uninstaller, discovery, leftover detection, file-lock inspection, and Startup Manager library.
- `crates/eu-ffi` — C-ABI native library (`eu_core.dll`) bridging the core engine to the desktop UI.
- `crates/eu-cli` — Standalone CLI (`easyuninstaller-cli.exe`).
- `ui/EasyUninstaller.WinUI` — Native Windows 11 WinUI 3 desktop application (`EasyUninstaller.exe`).
- `installer/` — Inno Setup 6 installer script (`EasyUninstallerSetup.iss`) and setup assets.

## Building Locally (Windows 10/11 x64)

Prerequisites: [Rust](https://rustup.rs/) (`x86_64-pc-windows-msvc`), [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0), and optionally [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
# 1. Run tests and build the native core DLL + CLI
cargo test --workspace
cargo build --workspace --release

# 2. Publish the fully self-contained WinUI 3 app
dotnet publish ui\EasyUninstaller.WinUI\EasyUninstaller.WinUI.csproj `
  -c Release -r win-x64 --self-contained true `
  -p:Platform=x64 -p:SelfContained=true `
  -p:WindowsPackageType=None -p:WindowsAppSDKSelfContained=true `
  -o dist\EasyUninstaller-win-x64

# 3. Copy the core DLL and CLI into the published folder
Copy-Item target\release\eu_core.dll dist\EasyUninstaller-win-x64\ -Force
Copy-Item target\release\easyuninstaller-cli.exe dist\EasyUninstaller-win-x64\ -Force

# 4. (Optional) Build the Windows Setup Installer
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\EasyUninstallerSetup.iss
```

## License

Licensed under the **Apache License 2.0** (see [Licence.txt](Licence.txt) and [NOTICE](NOTICE)). Based on the original [Bulk Crap Uninstaller](https://github.com/BCUninstaller/Bulk-Crap-Uninstaller) by Marcin Szeniak (Klocman).
