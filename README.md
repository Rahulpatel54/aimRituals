<div align="center">

<img src=".github/assets/Neon%20AimRituals%20Gaming%20Emblem.png" alt="aimRituals — Train, Improve, Dominate" width="760">

# AimRituals — Offline iGPU VALORANT Aim Trainer

**A fast, 100% offline 3D aim trainer for Windows — engineered to run smoothly on low-end laptops, integrated graphics (iGPU), and even alongside live matchmaking queues.**  

[**Download Latest Version**](https://github.com/aaluMotaBhaalu/aimRituals/releases/latest) · [**Official Website**](https://aalumotabhaalu.github.io/aimRituals/) · [**Check for Updates**](https://github.com/aaluMotaBhaalu/aimRituals/releases) · [**Release Notes**](RELEASE_NOTES.md)

![AimRituals offline iGPU VALORANT aim trainer dashboard](.github/assets/dashboard.png)

</div>

---

## Why Players Love AimRituals (Hero Features)

### Warm Up *While* Your Matchmaking Queue Runs in the Background
Most aim trainers eat gigabytes of RAM and heavy GPU resources, forcing you to close them before queuing. **AimRituals** is built differently:
- **Ultra-Low Resource Usage:** Lightweight native Rust rendering, custom analytical shaders, a one-click **Potato** preset, and `50%–100%` 3D render scaling keep CPU, GPU, and RAM usage minimal—even on Intel UHD, Iris Xe, and AMD Vega integrated graphics.
- **Train During Queue Times:** Keep AimRituals open while searching for a VALORANT or CS2 match. The moment your queue pops and you `Alt+Tab` back into your game, AimRituals automatically throttles to **15 FPS** and drops menu UI memory (`WebView2` low-memory coasting), staying quiet in the background until your next queue.
- **100% Offline & Instant Launch:** Boots in under 2 seconds with zero logins, zero launcher updates, and zero network activity.

---

## Download & Run in 30 Seconds (Windows 10 / 11 x64)

Grab either package from [**Latest Releases**](https://github.com/aaluMotaBhaalu/aimRituals/releases/latest):

- **Option A — Portable ZIP *(Zero Install, USB-Ready)*:**
  1. Download `AimRituals-vX.Y.Z-win64-portable.zip` (`~17 MB`).
  2. Extract to any folder (or a USB drive) and double-click `aimrituals.exe`.
- **Option B — Windows Installer *(Start Menu & Shortcut)*:**
  1. Download and run `aimrituals-setup-vX.Y.Z-win64.exe` (`~11 MB`).
  2. Installs cleanly with shortcuts, an uninstaller, and automatic Edge WebView2 check on older Windows 10 PCs.

> **Windows SmartScreen Note:** Because freeware builds are currently unsigned, Windows may show *"Windows protected your PC"* on first launch. You can verify the hash against `SHA256SUMS.txt` (`Get-FileHash .\aimrituals.exe -Algorithm SHA256`), then click **More info → Run anyway**.

---

## Rich Features Built In

### 1. Daily Stats Tracking & Progress Reporting (`PROGRESS`)
Track your daily improvement locally without needing an online account:
- Full **Session History** filtered by mode and date, plus automatic **Personal Best (PB)** tracking.
- Detailed post-run analytics: **Accuracy %**, **Reaction Time**, **Overshoot / Undershoot counts**, **Target Switch Efficiency**, and **10-Run Progression** trend graphs.
- Optional **in-arena performance diagnostics** (`Settings → Display & F3`) showing live FPS (min/avg/max), frame time, CPU, and RAM.

### 2. Sensitivity Finder *(Beta)* & Passive Insights (`LOADOUT → SENS FINDER` / `INSIGHTS`)
Stop guessing your sensitivity blindly:
- **Guided Sensitivity Finder *(Beta)*:** Enter your **Game Genre** (*Tactical FPS: Valorant / CS2*, *Balanced*, or *Tracking FPS*), **Mousepad Width (cm)**, and **Aiming Style** (*Wrist*, *Hybrid*, or *Arm*). Run **Quick Finder (~2 min)** or **Full Finder (~4 min)**—your sensitivity stays hidden during each block so only real speed, accuracy, and stability pick your optimal `cm/360` plateau, which you can apply or save as a new profile in one click.
- **Passive Background Coach & Flick Insights *(Beta)*:** Quietly evaluates your normal sessions (every 5 runs) to reveal **8-direction over/underflick bias**, **distance-band flick accuracy**, and **tracking speed match**, offering optional sensitivity refinements only when you choose to apply them.

### 3. Cross-Game Sensitivity Converter (`LOADOUT → SENSI CONVERTER`)
Convert your physical `cm/360` turn distance seamlessly across **9 supported profiles**:
`Valorant` · `Counter-Strike 2` · `Apex Legends` · `Overwatch 2` · `KovaaK's (Quake/Source)` · `Aimlabs (Generic)` · `Roblox (Generic Camera)` · `Minecraft (Java Edition)` · `Generic (Direct cm/360)`.

### 4. Custom Arena Environment & Crosshair Studio (`LOADOUT`)
- **Crosshair Designer (`LOADOUT → CROSSHAIR`):** Customize 9 reticle styles (`Dot`, `Cross`, `Cross + Dot`, `T-Shape`, `Circle`, `Diamond`, `Chevron`, etc.), size, thickness, gap, outline, color, opacity, or click **High-Contrast Tactical** for instant visibility.
- **Custom Arena & Sky (`LOADOUT → ARENA & SKY`):** Mix and match **4 Arena Themes** (`Obsidian`, `Graybox Cool`, `Graybox Warm`, `Cyber Violet`), **4 Surface Patterns** (`Pure Color`, `Grid Tiles`, `Checkerboard`, `Concrete Tiles`), **3 Room Enclosures**, **5 Sky Gradients**, **4 Target Color Themes**, and toggle a left- or right-handed viewmodel.

### 5. 11 Training Modes, 5 Curated Routines & Custom Routine Maker (`TRAINING`)
- **11 Modes** (`Easy`, `Medium`, `Hard`, and `Custom`, plus a **VALORANT Bot Head `0.105 m`** target preset):
  - **Clicking & Precision:** `Static Clicking`, `Gridshot`, `Microshot`, `Reflex Shot`, `Random Chaos`
  - **Flicks & Switching:** `Flick Training`, `Spidershot`, `Target Switching`
  - **Tracking & Movement:** `Tracking`, `HP Tracking`, `Strafeshot`
- **5 Built-In Playlists:** *Warm-Up*, *Click Accuracy*, *Speed Training*, *Tracking Focus*, and *Full Workout*—or build your own up to **20 stages** in the **Routine Builder**.

---

## Step-by-Step Guide: Custom Profiles, Crosshairs, Routines & Import / Export

AimRituals makes it easy to copy your VALORANT config, back up your setup, or share routines and crosshairs with friends as `.json` files or clipboard text.

### A. Import Your Local VALORANT Sensitivity (`RiotUserSettings.ini`)
1. Open **LOADOUT → SENSITIVITY** from the Home screen.
2. Select an existing VALORANT profile (or click **`+ NEW`** and choose **Valorant**).
3. Click **`IMPORT LOCAL VALORANT CONFIG`** (read-only).
4. AimRituals reads your local `RiotUserSettings.ini`, fills in your exact VALORANT sensitivity (`0.07°/count` + `103°` FOV parity), and updates your `cm/360`.
5. Click **`APPLY & SET ACTIVE`** (or **`▶ ENTER ARENA`**) to start training immediately.

### B. Export & Import Custom Sensitivity Profiles
- **To Export & Share a Profile:**
  1. Go to **LOADOUT → SENSITIVITY** and select the profile in the left sidebar.
  2. Click **`EXPORT`**.
  3. AimRituals automatically downloads `aimrituals-profile-<name>.json` to your Downloads folder **and** opens a modal where you can click **`COPY`** to copy the JSON text for Discord or backup.
- **To Import a Profile:**
  1. Go to **LOADOUT → SENSITIVITY** and click **`IMPORT`**.
  2. Either click **`CHOOSE FILE`** to select a saved `.json` file, **or** paste the exported JSON text into the box.
  3. Click **`IMPORT`** — it is added safely as a new profile without overwriting your current ones.

### C. Export & Import Custom Crosshairs
- **To Export a Crosshair:**
  1. Go to **LOADOUT → CROSSHAIR** and pick your crosshair under **CROSSHAIR PROFILES**.
  2. Click **`EXPORT`** to download `aimrituals-crosshair-<name>.json` and optionally **`COPY`** the JSON text.
- **To Import a Crosshair:**
  1. Go to **LOADOUT → CROSSHAIR** and click **`IMPORT`**.
  2. Use **`CHOOSE FILE`** or paste the shared JSON text, then click **`IMPORT`**.

### D. Create, Export & Share Custom Training Routines (`TRAINING → TRAINING ROUTINES`)
- **To Build Your Own Routine:**
  1. Open **TRAINING** and switch to the **`TRAINING ROUTINES`** tab at the top.
  2. Under **SAVED ROUTINES**, click **`+ NEW`** (or select a built-in routine and click **`DUPLICATE`** to tweak it).
  3. In **ROUTINE BUILDER** on the right, set a **Routine Name** and **Notes / Focus**.
  4. Click **`+ ADD STAGE`** (up to 20 stages), pick each stage's **Mode**, **Difficulty** (`Easy` / `Medium` / `Hard` / `Custom`), **Duration**, and **Target Size** (or **VALORANT Bot Head `0.105 m`**), and reorder or duplicate stages as needed.
  5. Click **`SAVE ROUTINE`**, then hit **`▶ START ROUTINE`** to run your playlist straight through with combined + per-step results at the end.
- **To Export or Import a Routine:**
  - **Export:** Select any routine in **SAVED ROUTINES** and click **`EXPORT`** — it downloads `aimrituals-routine-<name>.json` and lets you **`COPY`** the JSON text to share with teammates or viewers.
  - **Import:** Click **`IMPORT`** under **SAVED ROUTINES**, click **`CHOOSE FILE`** (or paste a friend's routine JSON text), and click **`IMPORT`**.

---

## Quick FAQ & Troubleshooting

- **Is AimRituals safe with VALORANT and Riot Vanguard?**  
  Yes. AimRituals runs as a completely separate offline executable and never attaches to, injects into, or modifies VALORANT. The optional `RiotUserSettings.ini` importer only reads your local config file when you click Import.
- **Does it need internet or an account?**  
  No. Profiles, crosshairs, routines, settings, daily session history, and crash logs stay locally on your PC under `%APPDATA%\AimRituals\`.
- **Missing Edge WebView2 on Windows 10?**  
  Windows 11 includes WebView2 by default. On older Windows 10 installs, the setup `.exe` fetches Microsoft's official WebView2 installer automatically, and the portable build opens Microsoft's official WebView2 link if missing.
- **How do I check for updates or report an issue?**  
  Open **Settings → About** inside AimRituals to click **CHECK FOR LATEST UPDATES**, **KNOW MORE ON GITHUB**, **OPEN LOGS FOLDER**, or **COPY SYSTEM INFO**, then submit feedback on [GitHub Issues](https://github.com/aaluMotaBhaalu/aimRituals/issues).

---

## Know More & Updates

- **Official Website & Overview:** [https://aalumotabhaalu.github.io/aimRituals/](https://aalumotabhaalu.github.io/aimRituals/)
- **Check for Latest Updates:** [Latest Releases](https://github.com/aaluMotaBhaalu/aimRituals/releases/latest) · [Release Notes](RELEASE_NOTES.md)
- **Bug Reports & Feature Ideas:** [GitHub Issues](https://github.com/aaluMotaBhaalu/aimRituals/issues)
- **Privacy & Terms:** [Privacy Policy](https://aalumotabhaalu.github.io/aimRituals/privacy.html) · [Freeware EULA](LICENSE) · Created by **aaluMotaBhaalu**
