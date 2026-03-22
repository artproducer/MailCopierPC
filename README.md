# MailCopier

MailCopier is a lightweight Windows utility that captures `mailto:` links, copies the recipient address to the clipboard, and confirms the action with a compact on-screen notification.

It is designed for people who frequently need to extract email addresses from websites, profiles, contact pages, or web apps without opening a full mail client.

## Highlights

| Feature | Description |
| --- | --- |
| `mailto:` integration | Registers MailCopier as a handler candidate for `mailto:` links in the current Windows user profile. |
| Instant clipboard copy | Extracts the target email address and copies it directly to the clipboard. |
| Background operation | Runs silently in the background with no taskbar window and no system tray dependency. |
| Auto-start | Starts automatically when the user signs in, so it is always ready. |
| Lightweight feedback | Shows a minimal toast-style confirmation inside the user session. |
| Installer included | Ships with a dedicated setup and uninstaller experience. |

## How It Works

MailCopier runs as a single background instance in the current user session.

When a `mailto:` link is opened:

1. The email address is extracted from the link.
2. The active MailCopier instance receives the address.
3. The address is copied to the Windows clipboard.
4. A small visual confirmation appears on screen.

The app is intentionally built as a user-session background utility so it can interact reliably with the clipboard and provide immediate visual feedback.

## Installation

1. Download `MailCopier-Setup.exe`.
2. Run the installer.
3. If Windows asks which application should open `mailto:` links, choose **MailCopier**.
4. Finish the setup.

After installation, MailCopier is placed in the current user's local application directory and configured to start automatically with Windows.

## Uninstall

You can remove MailCopier in any of these ways:

- Run **Desinstalar MailCopier** from the Start Menu.
- Launch `Uninstaller.exe` from the installation folder.
- Remove it from the Windows installed apps list when available.

## Build From Source

### Requirements

- Windows
- PowerShell
- .NET Framework C# compiler (`csc.exe`)

### Build command

```powershell
powershell -ExecutionPolicy Bypass -File .\build-setup.ps1
```

The build script compiles:

- `MailCopier.exe`
- `Uninstaller.exe`
- `MailCopier-Setup.exe`

## Project Structure

- `MailCopier.cs`: main background application and toast notification UI
- `Installer/MailCopierSetup.cs`: installer UI, registration, shortcuts, and setup flow
- `Installer/MailCopierUninstaller.cs`: uninstall flow and cleanup
- `build-setup.ps1`: local build script
- `icon.png` / `icon.ico`: application branding assets

## Technical Notes

- MailCopier writes its integration data under the current user profile.
- The app registers itself through standard Windows user-level associations and startup keys.
- The runtime is single-instance and forwards incoming launches to the active process.
- The installer and uninstaller are built as native WinForms executables.

## Contributing

Issues and pull requests are welcome if you want to improve the app, the installer flow, or the Windows integration.
