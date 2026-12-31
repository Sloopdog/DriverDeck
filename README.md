# DriverDeck

A portable Windows desktop app written in Rust. See which drivers are installed, check Windows Update for compatible packages, and choose individual updates without opening a browser or creating an account.

![DriverDeck showing the device inventory with fictional sample data](docs/preview.png)

## Get started

1. Open **Releases** on this repository and download **DriverDeck-windows-x64.zip**. The source archives do not contain the app.
2. Extract the ZIP and run **DriverDeck.exe**. No setup program or background service is required.
3. Browse **Devices** or **Issues**. Select a row for the driver provider, installed version, date, and any Windows problem code.
4. Choose **Check for updates** to contact Windows Update. Open **Review** for a package and compare it with possible matches on your PC.
5. If you want the driver, choose **Continue to install**. Approve the Windows administrator prompt if it appears. The installer rechecks the exact package and asks for final confirmation before downloading or installing. Accept license terms only if you agree.

**Requirements** — Windows x64 with DirectX 12 for the interface. Online checks require a working Windows Update service and a network connection. Windows may require an administrator's credentials to install a driver. DriverDeck never asks for an app account.

This initial build is unsigned. Windows may show an unknown-publisher warning. Verify the ZIP against the release's `SHA256SUMS.txt` with PowerShell before running it.

```powershell
Get-FileHash .\DriverDeck-windows-x64.zip -Algorithm SHA256
```

## Understanding the results

- **Devices** covers currently present Plug and Play devices, including virtual devices and devices without a reported driver version. Multiple devices can use identical drivers. An installed driver is not necessarily the latest available.
- **Issues** shows problem codes reported by Windows. A disabled device or hardware fault can also produce a code. A driver change may not fix it.
- **Cached driver updates** can appear after an incomplete online check. These entries come from the Windows Update cache and may be stale. You can inspect them, but installation requires a successful live check.
- **Updates** contains applicable, visible driver packages returned by the PC's configured update service. Company policy, connectivity, and the hardware manufacturer's publication choices affect coverage. Disconnected hardware, unused driver store packages, standalone kernel services, and vendor-only downloads are outside this inventory.
- **Optional** packages can be older than the installed driver. Skip them unless you have a reason to change drivers. Hardware and compatible ID matches are hints. Windows determines applicability and one package can affect multiple devices.
- Save your work before installation. Devices can briefly stop working. Keep power connected for firmware updates. If Windows requires a restart, DriverDeck tells you and leaves restarting to you. If an update causes problems, check the device's **Driver** tab in Device Manager for **Roll Back Driver**.

Press **F5** to check again, **Ctrl+F** to search, or **Esc** to dismiss a dialog or clear a search.

## Privacy and permissions

Inventory is local. DriverDeck has no analytics, advertising, account system, or developer-operated server. It reads device descriptions, class, problem codes, driver metadata, and hardware and compatible IDs into memory. It does not save device reports, read Windows account names for inventory, or upload inventory to GitHub. Avoid posting screenshots or logs with personal information in public issues.

A check uses the [Windows Update Agent search API](https://learn.microsoft.com/en-us/windows/win32/api/wuapi/nf-wuapi-iupdatesearcher-search). Windows can exchange device and system data with Microsoft or your organization's update service and retain logs and downloaded packages under its own policies. The app does not change the configured service or enable automatic installation.

Normal use runs without requesting elevation. For installation a separate copy of the executable receives only an update ID and revision. It verifies eligibility again through Windows Update, presents the actual package name, and uses a single-item update collection. It cannot accept driver URLs, INF paths, or silent-install flags.

## Build and test

Use stable Rust for `x86_64-pc-windows-msvc`, Visual Studio Build Tools with Desktop development with C++, a Windows SDK, and PowerShell. Run these commands from the project directory.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
.\tools\build.ps1
```

The build script remaps local source paths, checks the executable for local identifiers, and writes the portable package and checksum under `dist`. Tests use synthetic data and never install updates. To check installation end to end, use a disposable Windows test machine with a known applicable driver and a recovery plan. Check cancellation, confirmation, version changes after installation, restart handling, and recovery.

DriverDeck is released under the [MIT license](LICENSE). Keep [third-party notices](THIRD-PARTY-NOTICES.txt) with distributed builds. When updating dependencies, review their license files and regenerate the notices with `python tools/notices.py` using Python 3.10 or newer.
