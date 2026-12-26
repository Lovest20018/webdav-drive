<div align="center">

<img src="src-tauri/icons/logo.svg" alt="WebDAV Drive logo" width="88" height="88" />

# WebDAV Drive

**A lightweight, modern Windows desktop client for mapping WebDAV folders as network drives.**

[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0f766e?style=flat-square)](https://github.com/Lovest20018/webdav-drive)
[![Stack](https://img.shields.io/badge/Built%20with-Rust%20%2B%20Tauri%202%20%2B%20Vue%203-14b8a6?style=flat-square)](https://github.com/Lovest20018/webdav-drive)
[![Version](https://img.shields.io/badge/Version-3.2.2-2563eb?style=flat-square)](https://github.com/Lovest20018/webdav-drive/releases)
[![License: GPL-3.0-only](https://img.shields.io/badge/License-GPL--3.0--only-059669?style=flat-square)](LICENSE)

[简体中文](README.zh-CN.md)

</div>

WebDAV Drive maps folders from any WebDAV-compatible service to Windows drive letters. It uses a small Rust tray agent for reliable background connections and a Tauri 2 + Vue 3 management window that starts on demand.

## Screenshots

The interface follows the Windows 11 Fluent visual language, with a frameless title bar and light, dark, and system themes.

| Light mode | Dark mode |
| :---: | :---: |
| ![Drive list in light mode](docs/screenshots/en-drives-light.png) | ![Drive list in dark mode](docs/screenshots/en-drives-dark.png) |

| Server editor and folder browser | Settings |
| :---: | :---: |
| ![Server editor](docs/screenshots/en-server-drawer.png) | ![Settings](docs/screenshots/en-settings-light.png) |

## Features

- Map multiple remote folders from one server to separate Windows drive letters.
- Browse a WebDAV directory with `PROPFIND Depth: 1` and add mappings directly from the browser.
- Connect or disconnect all mappings together, with automatic recovery after network changes and sleep.
- Store credentials in Windows Credential Manager. Plain-text passwords are never written to JSON configuration.
- Keep the tray agent running after the management window closes. The UI process exits completely.
- The management window and tray menu follow the Windows display language by default. Chinese systems use Simplified Chinese and other systems use English. In **Settings → Language**, choose **System**, **English** or **简体中文**.
- Use a one-time password for a connection without saving it.

## Architecture

```text
webdav-ui.exe (on demand)       anonymous JSON-lines pipe       webdav-agent.exe (tray)
Tauri 2 + Vue 3                 <──────────────────────────>    Rust + Win32 background service
```

The agent uses Windows WebClient and WNet APIs for the actual network-drive mapping. The release build has a small footprint and does not require an administrator account.

## Requirements

- Windows 10 or Windows 11, x64
- Microsoft Edge WebView2 Runtime
- Windows `WebClient` service

Run the application as a normal user so mapped drives are visible in the same Explorer session.

## Download and use

[Download the Windows installer or portable ZIP](https://github.com/Lovest20018/webdav-drive/releases/latest).

1. Run the installer, or extract the portable ZIP and start `webdav-agent.exe` from the folder containing both executables.
2. Click **Add server** and enter the complete WebDAV root URL supplied by your provider, for example `https://files.example.com/dav`.
3. Enter credentials, browse remote folders, and assign drive letters.
4. Enable **Start with Windows** and **Auto-connect** when needed.

## Build from source

Install Node.js 22+, Rust stable with the MSVC toolchain, Visual Studio C++ Build Tools with the Windows SDK, PowerShell 7, and Inno Setup 6.

```powershell
pwsh -NoProfile -File build.ps1
```

For a new release, change `version` in `package.json` and run `npm run sync-version`. The packaging script also synchronizes versions and writes `release/SHA256SUMS.txt`.

The command builds the Vue frontend, runs Playwright UI tests, runs the Rust release tests, and creates `release/WebDAVDrive-3.2.2-x64-Setup.exe` and `release/WebDAVDrive-3.2.2-x64.zip`.

## Data and privacy

- Configuration is stored in `%LOCALAPPDATA%\WebDAVDrive3\`.
- Passwords are stored by Windows Credential Manager under `WebDAVDrive3/server/`.
- The application stores server and mapping settings locally and does not upload them.
- Uninstalling removes the login startup entry while preserving configuration and credentials.

## License

Copyright © 2026 Lovest20018. Starting with v3.2.1, WebDAV Drive is licensed under the [GNU General Public License version 3 only](LICENSE) (`GPL-3.0-only`). [v3.2.0](https://github.com/Lovest20018/webdav-drive/releases/tag/v3.2.0) remains available under MIT.
