# Installing Lumen on Windows

## Requirements

- Windows 10 or 11, 64-bit. Only Windows 11 has been tested.
- Microsoft Edge WebView2. Windows 11 includes it. If it is missing, the installer downloads it, which needs an internet connection.
- An API key for at least one provider, or a local server such as Ollama.

## Choose an installer

Both are on the [Releases page](https://github.com/Mythiosss/Lumen/releases/latest). Use one of them, not both.

| File | Installs for | Admin rights |
|---|---|---|
| `Lumen_<version>_x64-setup.exe` (NSIS) | Your user only | Not needed. Recommended. |
| `Lumen_<version>_x64_en-US.msi` (MSI) | All users on the computer | Needed. Useful for managed installs. |

## Check the download (optional)

The release has a `SHA256SUMS.txt` file. In PowerShell, in the folder with the download:

```powershell
Get-FileHash .\Lumen_0.3.1_x64-setup.exe -Algorithm SHA256
```

The hash must match the line for that file in `SHA256SUMS.txt`. If it doesn't, delete the file and download it again.

## Install

1. Run the installer.
2. The installers are not code-signed yet, so Windows SmartScreen may show "Windows protected your PC".
   Choose **More info**, then **Run anyway**, but only for a file from this repository's Releases page whose hash matches.
   Why this happens and the plan for signing: [platforms.md](platforms.md#the-windows-warning).
3. Follow the steps. Lumen appears in the Start menu.

## First run

Lumen opens Settings on **Connections**. Choose **Add service**, pick a provider, name the account, paste its API key,
choose **Test connection** and **Save**. The README's [Getting started](../README.md#getting-started) has the details.

## Where Lumen keeps things

| What | Where |
|---|---|
| Settings and chats | `%APPDATA%\app.lumen.desktop` (`settings.json`, `conversations.json`) |
| Copies of attached files | `%APPDATA%\app.lumen.desktop\files` |
| API keys | Windows Credential Manager, under entries ending in `app.lumen.desktop` |

## Update

Lumen does not update itself. Download the newer installer of the same type and run it over the installed version.
Settings, chats and keys live outside the install folder, so an update should leave them in place. On 2026-12-06 these were checked on Windows 11 with the data folder unchanged afterwards: the 0.3.0 and 0.3.1 NSIS installers run again over the same version, and the 0.3.1 MSI over the released 0.3.0 MSI. An NSIS update from one version to the next, such as 0.1.0 to 0.2.0, has not been tested by a person yet. Settings from 0.1.0 are upgraded automatically, and a copy of the old file is kept as `settings.backup-v2.json`.

## Uninstall

1. To remove your data and keys too, first open **Settings → Data & Storage → Delete all Lumen data** in Lumen.
2. Uninstall from **Windows Settings → Apps → Installed apps → Lumen**.

Uninstalling may leave `%APPDATA%\app.lumen.desktop` in place. Delete that folder by hand if it remains.
