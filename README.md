# Bulk Crap Uninstaller (Rust + WinUI 3 Fork)

A modern fork of [Bulk Crap Uninstaller](https://github.com/BCUninstaller/Bulk-Crap-Uninstaller) (Apache 2.0) that rebuilds the uninstaller engine, application discovery, and leftover detection/deletion pipeline in **Rust**, paired with a native Windows 11 **WinUI 3** interface featuring **Light**, **Dark**, and **Follow System** theming.

## Architecture

- **`crates/bcu-core` (Rust)**: Core uninstaller engine
  - **Multi-source application discovery**: Windows Registry (`HKLM`/`HKCU` 64-bit & `Wow6432Node`), Microsoft Store / UWP (`Appx`), Steam (`libraryfolders.vdf` & `appmanifest_*.acf`), Scoop, Chocolatey (`.nuspec`), Windows Optional Features, Windows Updates, and Orphaned / Portable Program Files directories.
  - **Uninstaller classification & quiet command synthesis**: Automatically identifies MSI, Inno Setup, NSIS, InstallShield, SdbInst, StoreApp, Steam, Scoop, Chocolatey, PowerShell, and `SimpleDelete`, generating quiet/silent commands where supported.
  - **Bulk uninstall execution**: Quiet or interactive mode, automatic interactive fallback on failed quiet uninstalls, stuck-process timeouts, MSI/NSIS exit-code handling, optional Windows System Restore Point creation, force-remove registry entry, and dry-run simulation mode.
  - **Leftover detection & Sift4 confidence scoring**: Port of BCUninstaller's `Sift4` fuzzy matcher, `ConfidenceCollection` (`Very Good`, `Good`, `Questionable`, `Bad`), safety blacklists, and scanners:
    - Filesystem: Install location, Uninstaller location, `AppData` (`Roaming`/`Local`/`LocalLow`/`VirtualStore`), `ProgramData`, Start Menu, Program Files, Prefetch, Windows Error Reporting (WER), and standalone **Program Files Orphans**.
    - Registry: Lingering Uninstall keys, `HKLM`/`HKCU`/`Wow6432Node`/`VirtualStore` `SOFTWARE` keys with cross-hive correlation, `AppCompatFlags`, ROT13-decoded `UserAssist`, Firewall Rules, and `RegisteredApplications`.
    - Shortcuts & Startup: Pure-Rust `.lnk` target parser for Desktop/Start Menu shortcuts and Registry `Run`/`RunOnce` + Startup folder entries.
  - **Safe leftover deletion**: Recycle Bin (`SHFileOperationW` with `FOF_ALLOWUNDO`) or permanent delete, automatic `.reg` backup export before registry deletion, and strict system/known-folder safety guards.
  - **Startup Manager & Export**: Manage Windows startup entries and export app lists to JSON/CSV.
- **`crates/bcu-ffi` (Rust `cdylib` → `bcu_core.dll`)**: Panic-safe C-ABI bridge exposing `bcu-core` to WinUI 3.
- **`crates/bcu-cli` (Rust → `bcu-cli.exe`)**: Standalone CLI supporting `list`, `uninstall`, `leftovers`, `orphans`, and `startup`.
- **`ui/BulkCrapUninstaller.WinUI` (WinUI 3 / Windows App SDK 1.6)**:
  - Native Windows 11 Mica backdrop and custom title bar.
  - **Appearance Settings**: **Follow System** (dynamically tracks Windows theme changes in real time), **Light**, and **Dark** mode.
  - Installed Apps list with search, filtering, details inspector, bulk quiet/interactive uninstall, Leftovers & Orphans review/cleaner, Startup Manager, and Settings.

## Downloading Prebuilt `.exe` (GitHub Actions)

Every push triggers the **Build Windows EXE (Rust + WinUI 3)** GitHub Actions workflow on `windows-latest`, producing downloadable artifacts:

- `BulkCrapUninstaller-Setup-x64-exe`: Single-file **Windows Setup Installer** (`BulkCrapUninstaller-Setup-x64.exe`, built with Inno Setup 6) that installs Bulk Crap Uninstaller with Start Menu / optional Desktop shortcuts and an uninstaller entry.
- `BulkCrapUninstaller-win-x64-zip`: Self-contained portable ZIP containing `BulkCrapUninstaller.exe`, `bcu_core.dll`, and `bcu-cli.exe` (no separate .NET or Windows App SDK installation required).
- `BulkCrapUninstaller-win-x64-portable`: Uncompressed portable folder.
- `bcu-cli-win-x64-exe`: Standalone pure-Rust CLI executable.

## Building Locally (Windows 10/11 x64)

```powershell
# 1. Test and build Rust core + CLI
cargo test --workspace
cargo build --workspace --release

# 2. Publish self-contained WinUI 3 desktop app
dotnet publish ui\BulkCrapUninstaller.WinUI\BulkCrapUninstaller.WinUI.csproj `
  -c Release -r win-x64 -p:Platform=x64 -p:SelfContained=true `
  -p:WindowsPackageType=None -p:WindowsAppSDKSelfContained=true `
  -o dist\BulkCrapUninstaller-win-x64
```

## License

Licensed under the **Apache License 2.0** (see [Licence.txt](Licence.txt) and [NOTICE](NOTICE)). Original Bulk Crap Uninstaller by Marcin Szeniak (Klocman).
