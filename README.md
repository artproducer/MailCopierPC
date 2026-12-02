# MailCopier

MailCopier is a lightweight native Windows utility built with **Rust** and **egui** (`eframe`) that captures `mailto:` links, copies the recipient address to the clipboard, and confirms the action with a compact on-screen toast notification.

It is designed for people who frequently need to extract email addresses from websites, profiles, contact pages, or web apps without opening a full mail client.

## Highlights

| Feature | Description |
| --- | --- |
| `mailto:` integration | Registers MailCopier as a handler candidate for `mailto:` links in the current Windows user profile. |
| Instant clipboard copy | Extracts the target email address and copies it directly to the Windows clipboard. |
| Background operation | Runs silently in the background with no taskbar window and no system tray dependency. |
| Auto-start | Starts automatically when the user signs in, so it is always ready. |
| Lightweight egui feedback | Shows a smooth, non-focus-stealing rounded toast notification with hover-to-pause and click-to-dismiss. |
| Installer included | Ships with a dedicated Rust + egui setup and uninstaller experience. |

## How It Works

MailCopier runs as a single background instance in the current user session.

When a `mailto:` link is opened:

1. The email address is parsed and URL-decoded from the link.
2. The active MailCopier instance receives the address over a local Windows Named Pipe.
3. The address is copied to the Windows clipboard via native Win32 APIs.
4. A small floating egui toast confirmation appears on screen without stealing window focus.

## Installation

1. Download `MailCopier-Setup.exe`.
2. Run the installer.
3. If Windows asks which application should open `mailto:` links, choose **MailCopier**.
4. Finish the setup.

After installation, MailCopier is placed in `%LOCALAPPDATA%\MailCopier` and configured to start automatically with Windows.

## Uninstall

You can remove MailCopier in any of these ways:

- Run **Desinstalar MailCopier** from the Start Menu.
- Launch `Uninstaller.exe` from the installation folder.
- Remove it from the Windows installed apps list.

## Build From Source

### Requirements

- Windows (x86_64 MSVC toolchain)
- Rust & Cargo (`rustup.rs`, Rust 1.95+)
- PowerShell

### Build command

```powershell
powershell -ExecutionPolicy Bypass -File .\build-setup.ps1
```

The build script compiles in release mode:

- `MailCopier.exe`
- `Uninstaller.exe`
- `MailCopier-Setup.exe` (embeds compressed `MailCopier.exe`, `Uninstaller.exe`, and branding assets)

You can also run unit tests with:

```powershell
cargo test
```

## Project Structure

- `Cargo.toml`: Rust workspace manifest
- `crates/common`: shared Windows integration (Registry, COM `.lnk` shortcuts, shell notifications, process management) and egui theme/assets
- `crates/mailcopier`: main background single-instance daemon, Named Pipe IPC, clipboard writer, `mailto:` parser, and floating egui toast UI
- `crates/uninstaller`: egui uninstaller UI and profile/folder cleanup
- `crates/setup`: egui installer UI, gzip payload embedding, registration, and shortcut creation
- `build-setup.ps1`: local release build script
- `icon.png` / `icon.ico`: application branding assets

## Technical Notes

- MailCopier writes its integration data under `HKEY_CURRENT_USER` (no administrator privileges required).
- Single-instance enforcement and IPC use a Win32 Named Mutex (`MailCopier_SingleInstance_Mutex`) and Named Pipe (`MailCopier_IPC_Pipe`).
- All three executables (`MailCopier.exe`, `Uninstaller.exe`, `MailCopier-Setup.exe`) are compiled as native Windows GUI binaries (`windows_subsystem = "windows"`) using Rust + `eframe`/`egui` (`glow` backend).

## Contributing

Issues and pull requests are welcome if you want to improve the app, the installer flow, or the Windows integration.
