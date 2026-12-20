<div align="center">

<img src=".github/assets/Neon%20AimRituals%20Gaming%20Emblem.png" alt="aimRituals — Train, Improve, Dominate" width="760">

# AimRituals — Offline iGPU VALORANT Aim Trainer

**AimRituals Aim Trainer is a lightweight, 100% offline Windows 3D FPS aim trainer built for VALORANT players on integrated graphics (iGPU) and potato PCs — created by aaluMotaBhaalu.**  
Single portable `.exe`, instant cold launches, raw Win32 mouse input, `RiotUserSettings.ini` import, and `0.105 m` VALORANT Bot Head precision — zero accounts, zero telemetry, zero bloat.

[Download Latest Release (Windows x64)](https://github.com/Rahulpatel54/aimRituals/releases/latest) · [Official Website](https://rahulpatel54.github.io/aimRituals/) · [Release Notes](RELEASE_NOTES.md)

![AimRituals offline iGPU VALORANT aim trainer dashboard](.github/assets/dashboard.png)

</div>

---

## Why AimRituals?

Most modern aim trainers require gigabytes of disk space, mandatory logins, always-online launchers, and heavy game-engine overhead that stutters or drops frames on budget laptops and integrated GPUs.

**AimRituals** was built to solve that directly:
- **Lightweight Single Executable:** Built natively in Rust with Bevy and Windows Edge WebView2 — audio cues, shaders, and menus are compiled into one standalone `aimrituals.exe` with no external asset packs to manage.
- **Integrated-GPU Performance First:** Uses custom analytical arena and zero-PBR target/viewmodel shaders (`fwidth` anti-aliasing, zero heavy post-processing), optional **50%–100% internal 3D render scaling**, high-resolution Win32 frame pacing, and background throttling (`15 FPS` + WebView2 low-memory coasting).
- **100% Offline & Private:** No accounts, no background network traffic, and no tracking. Profiles, crosshairs, routines, settings, logs, and session history stay locally on your PC under `%APPDATA%\AimRituals\`.
- **True `cm/360` & VALORANT Config Alignment:** Captures unaccelerated raw Win32 mouse input (`WM_INPUT`), supports direct **local VALORANT config import** (`RiotUserSettings.ini`), matches exact `0.07°/count` + `103°` 16:9 FOV scaling, provides **Setup Parity Checks**, and includes a **Bot Head (`0.105 m`)** target preset.

---

## What AimRituals Offers

### 11 Training Modes
Every mode supports **Easy**, **Medium**, **Hard**, and **Custom** tuning (duration, manual target size `0.35x–1.50x` or **VALORANT Bot Head `0.105 m`**, speed, flick angle, target count, Gridshot grid layout, movement patterns, HP time-to-kill, and orb lifetime):

| Category | Modes | Focus |
|---|---|---|
| **Clicking & Precision** | `Static Clicking`, `Gridshot`, `Microshot`, `Reflex Shot`, `Random Chaos` | Target acquisition, micro-adjustments, cadence, reaction timing |
| **Flick & Switching** | `Flick Training`, `Spidershot`, `Target Switching` | Large-angle snaps, center resets, overshoot control, multi-target switches |
| **Tracking & Movement** | `Tracking`, `HP Tracking`, `Strafeshot` | Smooth continuous tracking, directional strafes, Hover / Hold Click TTK |

### Multi-Step Training Routines
Train sequentially with automatic mode transitions, a live pause step banner, and combined + per-step post-run breakdowns under **TRAINING → Training Routines**:
- **5 Curated Routines Included:** *Warm-Up*, *Click Accuracy*, *Speed Training*, *Tracking Focus*, and *Full Workout*.
- **Custom Routine Builder & Sharing:** Card-based stage editor (up to 20 stages) with per-stage mode, difficulty (`Easy/Medium/Hard/Custom`), duration, Target Size slider + **VALORANT Bot Head (`0.105 m`)** toggle, mode options, reorder/duplicate controls, and JSON Import/Export.

### Calibrated Cross-Game Sensitivity
Use **LOADOUT → Sensi Converter** to match your physical `360°` mouse turn distance seamlessly across supported titles:

| Supported Game / Engine Preset | Sensitivity Model | Default Horiz. FOV | Default Sens |
|---|---|---|---|
| **Valorant** | `0.07° / count` linear yaw | `103.0°` | `0.35` |
| **Counter-Strike 2** | `0.022° / count` Source `m_yaw` | `106.26°` | `1.0` |
| **Apex Legends** | `0.022° / count` Source `m_yaw` | `110.0°` | `1.2` |
| **Overwatch 2** | `0.0066° / count` linear yaw | `103.0°` | `4.0` |
| **KovaaK's (Quake/Source)** | `0.022° / count` reference yaw | `103.0°` | `1.0` |
| **Aimlabs (Generic)** | `0.05° / count` base scale | `103.0°` | `0.5` |
| **Roblox (Generic Camera)** | `0.39783° / count` generic scale | `90.0°` | `0.1` |
| **Minecraft (Java Edition)** | Cubic curve `1.2 × (0.003 × sens + 0.2)³` (`0–200%`) | `90.0°` | `50.0` |
| **Generic (Direct cm/360)** | Direct physical `cm/360` input | `103.0°` | `1.0` |

### Hardware Tuning, Audio & Visuals
- **Clean Classic Home & 5-Tab Submenu Shell:** Classic quick-launch Home Screen (`Quick Start`, `Training`, `Loadout & Sens`, `Progress`, `Settings`, `Quit`) plus a 5-tab navigation shell inside `TRAINING`, `LOADOUT` (`Sensitivity`, `Crosshair`, `Arena & Sky`, `Sensi Converter`), `PROGRESS`, and `SETTINGS` (`Display & F3`, `Performance`, `Audio & UI SFX`, `Arena HUD & Arms`, `About & Support`).
- **Hardware Calibration (`Settings -> Performance`):** 5 one-click presets (`Potato` to `Ultra`), internal 3D render scale (`50%–100%`), MSAA/mesh/lighting presets, GPU adapter selector, worker thread count, dismissible **Setup Checks** with 1-click Auto-Fixes, live **60s Performance Diagnostics** graph, and frame-latency control.
- **Zero-Bloat Procedural UI Audio:** Startup-synthesized PCM menu feedback (`Audio & UI SFX` volume + mute toggle) alongside hit/miss/spawn audio — zero external `.wav` asset bloat.
- **Live Analytics & PBs:** Automatic personal-best tracking, overshoot/undershoot/switch efficiency metrics, angular error analytics, F3 corner FPS overlay, and 10-run Progression trend graphs.
- **Analytical Arena Styles & Target Themes:** 4 themes (`Obsidian`, `Graybox Cool`, `Graybox Warm`, `Cyber Violet`), 4 procedural patterns (`Pure Color`, `Grid Tiles`, `Checkerboard`, `Concrete Tiles`), 3 enclosure modes, 5 solid-gradient skies, and **4 Target Color Themes** (`Auto`, `Neon Violet & Cyan`, `Crimson & Cobalt`, `Tactical Amber & Emerald`) for optimal contrast in dark or bright rooms — plus a toggleable left/right-handed low-poly viewmodel.
- **Accessibility & Identity:** **1-Click High-Contrast Crosshair** (`#FFFFFF` + `3 px` black outline, `21:1` edge contrast), `50%–400%` UI scale presets, and embedded multi-size tactical reticle icon (`assets/branding/aimrituals.ico`).

---

## Getting Started (Windows 10 / 11 x64)

### Option 1: Portable ZIP *(Zero Install)*
1. Download `AimRituals-vX.Y.Z-win64-portable.zip` from **Releases**.
2. Extract it to any folder (or a USB drive).
3. Double-click `aimrituals.exe`.

### Option 2: Windows Installer
1. Download and run `aimrituals-setup-vX.Y.Z-win64.exe` from **Releases**.
2. Installs cleanly to your Programs folder with Start Menu shortcuts and an uninstaller.
3. On older **Windows 10** systems missing Microsoft Edge WebView2 Runtime, the installer downloads/installs Microsoft's Evergreen Bootstrapper automatically — and portable builds prompt with a direct link to Microsoft's official WebView2 download if absent.

### Verifying Downloads & Windows SmartScreen
Unsigned executables may trigger **Windows protected your PC (SmartScreen)** on first launch. Verify your file against `SHA256SUMS.txt` before opening:

```powershell
Get-FileHash .\aimrituals.exe -Algorithm SHA256
```

If the hash matches `SHA256SUMS.txt`, click **More info → Run anyway**.

---

## Controls & Keyboard Shortcuts

| Shortcut | Where | Action |
|---|---|---|
| `Esc` | In Arena / Pause / Menus | Pause or resume training; step back out of menu screens or open modals |
| `Left Click` | Ready Gate | Lock in and start the `3-2-1` countdown *(when LMB Ready Gate is enabled)* |
| `F3` | Anywhere *(shown in Arena)* | Cycle corner FPS / frame-time / CPU / RAM / GPU overlay |
| `F11` or `Alt + Enter` | Anywhere | Toggle borderless fullscreen / windowed mode |
| `Alt + 1..4` | In 3D Arena | Switch Arena Theme (`Obsidian`, `Graybox Cool`, `Graybox Warm`, `Cyber Violet`) |
| `Alt + P` | In 3D Arena | Cycle Surface Pattern (`Pure Color`, `Grid Tiles`, `Checkerboard`, `Concrete Tiles`) |
| `Alt + K` | In 3D Arena | Cycle Sky Gradient Preset |
| `Alt + V` | In 3D Arena | Cycle Arena Enclosure (`Open Curb`, `Open Void`, `Enclosed Room`) |

---

## Local Data, Crash Recovery & Support

All user data stays offline under `%APPDATA%\AimRituals\` (older `%APPDATA%\AimForge\` folders migrate automatically on first launch):

| Folder | Contents |
|---|---|
| `settings\` | `app.toml` and `graphics.toml` configuration files |
| `profiles\` | Saved sensitivity profiles (`.json`) |
| `crosshairs\` | Saved crosshair profiles (`.json`) |
| `routines\` | Saved multi-step training routines (`.json`) |
| `sessions\` | Recorded session history & personal bests (`.json`) |
| `logs\` | Daily rolling logs (max 7 kept) + `crash-*.log` panic reports |

If something goes wrong or you want to share diagnostics:
1. Open **Settings → About**.
2. Click **OPEN LOGS FOLDER** or **COPY SYSTEM INFO**.
3. If a previous session ever crashed, AimRituals shows a recovery banner on launch pointing directly to the generated crash log.

---

## Frequently Asked Questions (VALORANT & iGPU Training)

**Is AimRituals safe to use alongside VALORANT and Riot Vanguard?**  
Yes. AimRituals is a standalone offline aim trainer that never hooks, modifies, or interacts with the VALORANT game process or memory. Its optional `RiotUserSettings.ini` import only reads your local configuration file when you click Import.

**How does AimRituals run well on integrated graphics (iGPU) and potato PCs?**  
Instead of heavy game-engine post-processing or browser WebGL overhead, AimRituals uses custom analytical arena shaders, zero-PBR target rendering, `50%–100%` internal 3D render scaling, and a one-click `Potato` preset in **Settings → Performance**.

**Why use AimRituals instead of Aimlabs, KovaaK's, or browser trainers?**  
Aimlabs and KovaaK's require Steam and gigabytes of disk space; browser trainers depend on browser tabs and WebGL scheduling. AimRituals ships as one portable offline Windows executable with native Win32 `WM_INPUT` mouse capture, `103°` VALORANT FOV parity, and `0.105 m` VALORANT Bot Head sizing.

**Can I run AimRituals without installing anything or having internet access?**  
Yes. Extract `AimRituals-vX.Y.Z-win64-portable.zip` to any folder or USB drive and launch `aimrituals.exe` completely offline.

---

## Release Notes & Creator

- **Created By:** aaluMotaBhaalu *(Support optional via **About & Support** inside Settings)*
- **Release Notes:** See [RELEASE_NOTES.md](RELEASE_NOTES.md)
- **License:** Freeware EULA — see [LICENSE](LICENSE)
