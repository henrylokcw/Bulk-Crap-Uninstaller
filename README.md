<p align="center">
  <img src="ui/EasyUninstaller.WinUI/Assets/AppIcon.png" alt="EasyUninstaller icon" width="96" height="96" />
</p>

<h1 align="center">EasyUninstaller</h1>

<p align="center">
  A fast, clean Windows 10/11 bulk uninstaller, leftover cleaner, and startup manager with a native WinUI 3 interface.
</p>

<p align="center">
  <a href="https://github.com/henrylokcw/EasyUninstaller/releases/latest">
    <img src="https://img.shields.io/github/v/release/henrylokcw/EasyUninstaller?label=Download&color=0078D4" alt="Latest Release" />
  </a>
  <a href="https://github.com/henrylokcw/EasyUninstaller/actions">
    <img src="https://img.shields.io/github/actions/workflow/status/henrylokcw/EasyUninstaller/ci.yaml?label=Windows%20Build" alt="Windows Build Status" />
  </a>
  <a href="Licence.txt">
    <img src="https://img.shields.io/github/license/henrylokcw/EasyUninstaller" alt="License" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20(x64)-0078D4" alt="Platform Windows 10/11 x64" />
</p>

---

## Download & Install

Get the latest self-contained Windows x64 build from [**GitHub Releases**](https://github.com/henrylokcw/EasyUninstaller/releases/latest) — **no separate .NET Runtime or Windows App SDK installation is required**.

| Package | File | Description |
| :--- | :--- | :--- |
| **Setup Installer** *(Recommended)* | `EasyUninstaller-vX.Y.Z-Setup-x64.exe` | Installs to `Program Files\EasyUninstaller` with Start Menu shortcut and optional one-time admin setup (no UAC prompt on every launch). |
| **Portable Archive** | `EasyUninstaller-vX.Y.Z-win-x64-portable.zip` | Extract all files to a folder before running `EasyUninstaller.exe`. |
| **Command-Line Tool** | `easyuninstaller-cli-vX.Y.Z-win-x64.exe` | Standalone CLI for listing apps, uninstalling, scanning leftovers, and managing startup entries. |

---

## Key Features

- **Unified App Discovery with Real Icons**
  Lists installed software across Windows Registry (64-bit & 32-bit), Microsoft Store / MSIX packages, Steam libraries, Scoop, Chocolatey, Windows Optional Features, Windows Updates, and portable or orphaned `Program Files` folders.
- **Bulk & Quiet Uninstallation**
  Select multiple apps and uninstall them in one batch. Automatically detects MSI, Inno Setup, NSIS, InstallShield, SdbInst, Store, Steam, Scoop, Chocolatey, and PowerShell uninstallers, running silent uninstalls where supported with automatic interactive fallback and optional Windows System Restore points.
- **Uninstaller Website Popup Blocker**
  Stop uninstallers from opening annoying *"Why did you uninstall?"* survey or goodbye websites in your browser. Toggleable right inside the **Confirm Uninstall** dialog and configurable in Settings, without touching your default browser settings or already-open tabs.
- **On-Demand Leftover & Orphan Cleanup**
  After uninstalling apps (or scanning for orphaned `Program Files` folders), the **Leftovers** tab appears automatically to help you review and clean remaining files, `AppData`/`ProgramData` folders, registry keys, broken shortcuts, and startup entries. Items are scored by safety confidence, sent to the Recycle Bin by default, and backed up as `.reg` files before registry removal.
- **Locked File Process Inspector**
  If a leftover file or folder can't be deleted because another program is holding it open, EasyUninstaller identifies the exact locking process(es) via Windows Restart Manager so you can close them and retry deletion in place.
- **Startup Manager (Synced with Task Manager)**
  Shows all Windows startup apps — Registry `Run`/`RunOnce`, Startup folders, and Microsoft Store / Packaged startup tasks — with real app icons and live **Enable / Disable** toggles synced directly with Windows Task Manager.
- **Native Windows 11 Design**
  - Fluent WinUI 3 UI with Mica backdrop and responsive layout for both wide and narrow windows.
  - **Follow System**, **Light**, and **Dark** themes in Settings.
  - **One-time admin permission setup**: Optionally grant elevated launch permission during installation so you don't have to click through UAC every time you open the app.
  - **Built-in Updater & Self-Uninstaller**: Check for and install new GitHub Releases or uninstall EasyUninstaller directly from Settings.

---

## CLI Usage

`easyuninstaller-cli.exe` provides quick terminal access to the core engine:

```powershell
# List detected applications
easyuninstaller-cli.exe list

# Scan for orphaned Program Files folders
easyuninstaller-cli.exe orphans

# List Windows startup entries
easyuninstaller-cli.exe startup
```

---

## Building from Source (Windows 10/11 x64)

### Prerequisites
- [Rust toolchain](https://rustup.rs/) (`x86_64-pc-windows-msvc`)
- [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0)
- [Inno Setup 6](https://jrsoftware.org/isinfo.php) *(optional, for building the Setup installer)*

### Build Steps

```powershell
# 1. Run unit tests and build the native core DLL + CLI
cargo test --workspace
cargo build --workspace --release

# 2. Publish the self-contained WinUI 3 desktop app
dotnet publish ui\EasyUninstaller.WinUI\EasyUninstaller.WinUI.csproj `
  -c Release -r win-x64 --self-contained true `
  -p:Platform=x64 -p:SelfContained=true `
  -p:WindowsPackageType=None -p:WindowsAppSDKSelfContained=true `
  -o dist\EasyUninstaller-win-x64

# 3. Copy native binaries alongside the published app
Copy-Item target\release\eu_core.dll dist\EasyUninstaller-win-x64\ -Force
Copy-Item target\release\easyuninstaller-cli.exe dist\EasyUninstaller-win-x64\ -Force

# 4. (Optional) Compile the Setup installer
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\EasyUninstallerSetup.iss
```

---

## License

Licensed under the **Apache License 2.0** — see [Licence.txt](Licence.txt) and [NOTICE](NOTICE) for details.
