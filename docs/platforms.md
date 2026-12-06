# Platforms, installers and code signing

- Date: 2026-12-06
- Windows is the primary platform and the only one tested on a real machine. Linux and macOS are **not supported releases yet**: the CI workflow in `.github/workflows/ci.yml` builds, tests and bundles them on GitHub runners (it passed for v0.3.0 and v0.3.1), but no one has used Lumen on either system.

## Verification status

| Platform | Compiles | Automated tests | VM-tested | Used on real hardware |
|---|---|---|---|---|
| Windows 11 x64 | Yes (local) | Yes (local, 2026-12-06: Rust 119, UI 40, config 7, e2e run 35, dialog 11, workspace 9, features 22, welcome 12) | No | Yes, by the maintainer (debug and release builds) |
| Ubuntu 24.04 x64 | Yes (CI) | Yes (CI: format, lint, Rust, UI and config tests; no e2e) | No | No |
| macOS (Apple silicon) | Yes (CI) | Yes (CI: format, lint, Rust, UI and config tests; no e2e) | No | No |

There is no Linux or macOS machine, VM, WSL or Docker on the development computer, so nothing for those systems was compiled or run locally.

## Cross-platform audit

| Area | What the code does | Windows | Linux | macOS |
|---|---|---|---|---|
| Data folder | Tauri `app_data_dir()` (`src-tauri/src/main.rs`) | `%APPDATA%\app.lumen.desktop` | `~/.local/share/app.lumen.desktop` | `~/Library/Application Support/app.lumen.desktop` |
| File permissions | `store::write_atomic` sets `0600` on Unix only | Profile folder is per-user | `0600` | `0600` |
| Atomic save | write `*.tmp`, then `fs::rename` over the file | Replaces in place | Same | Same |
| API keys | `keyring` 3 with `windows-native`, `sync-secret-service`, `apple-native` | Credential Manager (tested) | Secret Service over D-Bus: needs a running keyring such as GNOME Keyring or KWallet. Without one, saving a key fails with "Credential store unavailable". **Not yet verified.** | Keychain. **Not yet verified.** |
| Child processes | None in the app. One Windows-only test runs `cmd /C mklink /J`, guarded by `#[cfg(windows)]` | — | — | — |
| Paths | Workspace paths are canonicalized; `\\?\` prefixes are removed for display; paths inside a folder are shown with `/` | Tested | Path tests run, Windows-only cases are refused anyway | Same as Linux |
| Symlinks in workspace folders | Never followed (counted only). The junction test is Windows-only; there is no Unix symlink test yet | Tested | No test | No test |
| Pickers, drag and drop | `tauri-plugin-dialog`, Tauri drag-drop events | Tested (e2e uses debug-only stand-ins for the native pickers) | Not yet verified | Not yet verified |
| Window | `decorations: false` with Lumen's own minimize, maximize and close buttons at the top right | Native-looking | Works with any window manager that allows undecorated windows; not yet verified | Shows Windows-style buttons instead of the traffic lights. Works, but does not look native. A native title bar (`titleBarStyle: "Overlay"`) is the planned fix. |
| Tray icon | Tauri `tray-icon` | Tested | Needs `libayatana-appindicator3`; some desktops (GNOME without an extension) show no tray, and "Keep running in the tray" then hides the window with no icon to restore it. **Risk.** | Menu bar icon; not yet verified |
| Launch at sign-in | `tauri-plugin-autostart` (Registry Run key / XDG autostart / LaunchAgent) | Tested | Not yet verified | Not yet verified |
| Shortcuts | "Mod" means Ctrl, or Cmd on macOS (`ui/src/lib/shortcuts.ts`) | Tested | Ctrl | Cmd; not yet verified on a Mac keyboard |
| Fonts | Geist bundled; fallbacks Segoe UI, `system-ui` | Tested | `system-ui` fallback | `system-ui` fallback |
| Web engine | WebView2 (Chromium) | Tested | WebKitGTK 4.1 | WKWebView |
| CSS anchor positioning (`position-anchor`) for the model, title and context menus | Chromium supports it | Supported | Depends on the WebKitGTK version: older versions place these menus at the popover default position (centre of the window). **Risk, not yet verified.** | Supported from Safari 26 (macOS 26); older macOS versions have the same risk |
| Popover API (`popover`) | Chromium | Supported | WebKitGTK 2.44 or newer | Safari 17 or newer |
| Database | No SQLite yet: settings, chats and memory notes are JSON files (`docs/architecture/database.md` is a plan) | — | — | — |
| Updates | None: Lumen does not update itself | Run the newer installer | Install the newer package | Replace the app |
| End-to-end tests | `e2e/*.mjs` drive WebView2 over its DevTools port and use `cmdkey` | Run locally | Not possible with this harness (WebKitGTK has no DevTools port; it would need WebDriver) | Not possible: Apple's WebDriver does not cover WKWebView in apps |

## Linux build requirements (Ubuntu 24.04)

`libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libdbus-1-dev pkg-config`, plus Node 24 and stable Rust. To run the keyring test headless, start a D-Bus session with an unlocked GNOME Keyring (the CI workflow shows how). Bundles: `.deb`, `.rpm`, `.AppImage`.

## macOS requirements

Xcode command-line tools, Node 24 and stable Rust. Bundles: `.app` and `.dmg`. Without a Developer ID certificate and notarization, Gatekeeper blocks a downloaded app ("cannot be opened because the developer cannot be verified"). Distributing to other people needs an Apple Developer Program membership (USD 99 a year), a Developer ID Application certificate and notarization with `notarytool`. Tauri can sign and notarize from CI secrets (`APPLE_CERTIFICATE`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`).

## The Windows warning

### What it is

| Check (2026-12-06) | Result |
|---|---|
| Authenticode signature of the built `lumen.exe` (`Get-AuthenticodeSignature`) | **NotSigned** |
| Signing configured in `tauri.conf.json` | None (no certificate, no `signCommand`) |
| Executable metadata before this change | Product "Lumen", version 0.2.0, **Company "lumen"**: Tauri fills it from the identifier because `bundle.publisher` was not set |
| NSIS install mode | `currentUser` (Tauri's default): installs to `%LOCALAPPDATA%\Programs`, so the NSIS installer needs no administrator rights and shows no UAC prompt |
| MSI | Installs per machine, so Windows shows a UAC prompt naming an **unknown publisher** |
| Smart App Control on this computer | Off (`VerifiedAndReputablePolicyState` = 0) |
| Release v0.2.0 assets | `Lumen_0.2.0_x64-setup.exe` and `Lumen_0.2.0_x64_en-US.msi`, built by the same unsigned pipeline |

So the warning is almost certainly **Microsoft Defender SmartScreen**. It shows "Windows protected your PC" and "Unknown publisher" for a downloaded file (one with the Mark of the Web) that is unsigned and has no download reputation yet. The MSI adds a UAC prompt with "Unknown publisher". I have not seen the exact dialog the maintainer saw, and the released installers were not downloaded for this check. If the dialog said something else, such as "Smart App Control blocked" or a Defender threat name, it is a different cause and needs its own look.

It is not caused by the installer configuration, and no configuration change removes it. SmartScreen decides on the signature and the reputation of the file or its signer.

### Changed now

- `bundle.publisher`, `copyright`, `license`, `category`, `homepage` and the descriptions are now set in `tauri.conf.json`. Checked on a local release build (2026-12-06): `lumen.exe` shows Company "Mythios" and the copyright; the MSI's Manufacturer is "Mythios"; the NSIS installer writes Publisher "Mythios" to the Installed apps entry. The NSIS setup file's own Properties have no Company line, because Tauri's installer template does not set it. All three files are still **NotSigned**. This does not change SmartScreen.
- `installMode: "currentUser"` is now explicit. It is what every release so far used, so upgrades keep replacing the same installation.
- `scripts/release-config.test.mjs` (`npm run test:config`) fails if the versions disagree, the identifier or install mode changes, an icon is missing, or signing material or a fixed certificate shows up in the repository.

### Code-signing options

| Option | Cost (check current prices) | Who can get it | Effect on SmartScreen |
|---|---|---|---|
| Unsigned, with published SHA-256 sums (today) | Free | Anyone | Warning on every new release until each file builds reputation, which may never happen for small downloads |
| **SignPath Foundation** (free signing for open-source projects) | Free | OSI-licensed projects with a public repository and fully automated builds from it. The certificate is issued to SignPath Foundation, so the publisher shown is "SignPath Foundation". MFA is required for team members, and the project must publish their attribution text. Subject to their review. | Signed. Reputation comes from the Foundation's certificate. Warnings usually stop soon after signing starts, but no one can guarantee it |
| Microsoft Artifact Signing (formerly Trusted Signing) | About USD 10 a month (Basic) | Organizations in a limited list of countries; **individuals only in the USA and Canada** | Signed with a Microsoft-managed identity. Reputation still builds over time |
| OV code-signing certificate from a CA | Usually a few hundred USD a year, plus a hardware token or cloud HSM, which CAs now require | Individuals or organizations after identity validation | Signed. Reputation is tied to the certificate and builds over time |
| EV certificate | Higher | Registered organizations only | Since 2024, EV no longer gives instant SmartScreen reputation |
| Microsoft Store (MSIX) | Free individual developer account | Anyone who passes Store review | Microsoft signs Store packages, so there is no SmartScreen warning for Store installs. It needs an MSIX build and Store listing work, and Tauri does not produce MSIX directly |
| Self-signed certificate | — | — | **Not an option for public downloads.** Windows treats it as untrusted, so it removes nothing. |

### Plan

1. **Now (done):** correct the publisher metadata, keep publishing `SHA256SUMS.txt`, and keep the "More info → Run anyway" note with hash checking in `docs/install.md`.
2. **Next:** apply to SignPath Foundation. Lumen is now MIT-licensed and public. It first needs the release build to run in CI from the repository (the workflow here is the starting point, with a release job added later) and a code-signing policy page in the repository.
3. **Then:** sign in CI only, with the signing secret held by the signing service or in GitHub Actions secrets. Local builds stay unsigned. Never commit a certificate or key: `npm run test:config` fails if one appears.
4. **Alternatives** if SignPath declines: Artifact Signing if the maintainer or an organization becomes eligible, an OV certificate if the cost is acceptable, or the Microsoft Store.

Signing does not guarantee that SmartScreen stops warning on day one. It gives reputation something stable to attach to.

## Installer behaviour

| Item | State |
|---|---|
| Name, icon, installer icon | "Lumen"; `icons/icon.ico` for the app and the NSIS installer |
| Install location | NSIS: `%LOCALAPPDATA%\Programs\Lumen`, no administrator rights. MSI: `Program Files`, needs administrator rights |
| Upgrade | Same identifier and install mode, so the NSIS installer replaces the existing installation. Reinstalling over the same version keeps data (tested 2026-12-06); an NSIS update across versions has not been tested by a person yet (see `docs/install.md`) |
| Installer pages | Both installers use the Lintel panel and header and Lumen wording. NSIS: `src-tauri/nsis/` (Tauri `sidebarImage`, `headerImage`, `installerHooks`, custom English strings). MSI: `src-tauri/wix/` (Tauri `bannerPath`, `dialogImagePath` and a replacement `en-US.wxl` that overrides stock WixUI strings). The MSI keeps Tauri's WiX 3 `WixUI_InstallDir` dialog set; only images and text change. Checked page by page on real runs (2026-12-06): NSIS welcome, folder, progress, finish and uninstall; MSI welcome, folder, ready, progress, finish, maintenance, remove and done |
| MSI limits | WixUI uses one closing page for install and removal, so it says "Lumen Setup is complete" rather than "installed". The Launch Lumen checkbox sits on a grey strip drawn by WixUI. The MSI always creates a desktop shortcut for all users (Tauri template). An MSI upgrade from 0.3.0 installed to `Program Files` even though 0.3.0 was in a custom folder (Tauri template behaviour, unchanged here) |
| MSI upgrade | Tested 2026-12-06: the released 0.3.0 MSI, then the 0.3.1 MSI through its GUI. One Installed apps entry remained, at 0.3.1, and `%APPDATA%\app.lumen.desktop` was unchanged |
| Mixing NSIS and MSI | They register separately, so both can end up installed. Documented: use one installer type |
| User data | Settings, chats, memory notes and keys live outside the install folder and are kept on upgrade and uninstall |
| Version | 0.3.1 in all four manifests, checked by `npm run test:config` |
