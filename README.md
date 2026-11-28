<div align="center">
  <img <img src="public/meya-logo.png" alt="Meya Debloat" width="76" /> alt="Meya Debloat" width="76" />
  <h1>Meya Debloat</h1>
  <p><strong>Native Windows 10 & 11 debloater, cleaner, and app manager in a single 5.88 MB portable executable.</strong></p>
  <p>Zero PowerShell scripts. Zero background installers. Full one-click rollback.</p>

  <p>
    <a href="https://github.com/Meyaki2k8/Meya_Debloat/releases/latest">
      <img src="https://img.shields.io/github/v/release/Meyaki2k8/Meya_Debloat?style=flat-square&color=2563EB&label=Download" alt="Download Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20(64--bit)-0E121B?style=flat-square" alt="Windows 10 / 11" />
    <img src="https://img.shields.io/badge/Size-5.88%20MB-0E121B?style=flat-square" alt="Size 5.88 MB" />
    <a href="https://www.virustotal.com/gui/file/69e518d85b683337e4eac4bc1784861d0a761702a2165cf0cf27f0d1ebad64df">
      <img src="https://img.shields.io/badge/VirusTotal-Report-38BDF8?style=flat-square" alt="VirusTotal" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-GPL--3.0-0E121B?style=flat-square" alt="GPL-3.0 License" />
    </a>
  </p>

  <br />
  <img src="assets/preview.png" alt="Meya Debloat Interface" width="100%" />
</div>

---

Most Windows debloaters rely on opaque PowerShell or `.bat` scripts that break system components and leave no clean way back. **Meya Debloat** talks directly to native Windows APIs and the Registry, keeps critical security and gaming components untouched, and snapshots your configuration before changing anything

## Modules

| Module              | What it does                                                                                                                                                                                                                                                                                                               |
| :------------------ | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Debloat**         | **53 tweaks across 6 categories** — Windows Apps, Browsers & OEM, Windows AI (Copilot, Recall, Click to Do, Paint/Notepad AI), Telemetry, System & Updates (mouse acceleration, Fast Startup, GameDVR, auto-reboot), and Clean UI. Includes **Recommended** and **Minimal** presets auto-filtered for your Windows version |
| **App Manager**     | **3-in-1 workspace** — batch-install **18 essential apps** via official Microsoft WinGet sources, uninstall standard Win32 software, or strip preinstalled AppX packages with a built-in whitelist protecting core OS components and WebView2                                                                              |
| **System Cleaner**  | Clears **6 safe categories** (System Temp, Error Logs, Windows Update Cache, DirectX/GPU Shader Cache, Thumbnails, Browser Cache) without touching saved passwords or personal data                                                                                                                                        |
| **Startup Manager** | Reads all 3 Task Manager startup sources (Registry Run 32/64-bit, Startup folders, UWP/AppX tasks) so you can toggle apps on or off without deleting their entries                                                                                                                                                         |
| **Restore**         | Restores any previous state in one click from automatic JSON snapshots, or creates Windows System Restore Points on demand directly through `srclient.dll`                                                                                                                                                                 |

## Safety Guarantees

- **Nothing critical is broken:** Windows Defender, core Windows Update, and game Anti-Cheat services are never disabled or modified
- **No external scripts:** Every Registry edit, service adjustment, and restore point runs natively — no `powershell.exe`, `cmd.exe`, or hidden payloads
- **100% local & auditable:** Every action is written to `%LOCALAPPDATA%\MeyaDebloat\logs\app.log`, and every pre-run snapshot is stored in `%LOCALAPPDATA%\MeyaDebloat\backups\`.
- **Bilingual UI:** Supports English and Vietnamese out of the box

## Download & Verification

Grab `meya-debloat.exe` from the **[Releases](https://github.com/Meyaki2k8/Meya_Debloat/releases/latest)** page and run as Administrator
