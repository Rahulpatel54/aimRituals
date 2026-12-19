# Release Notes

All notable releases of **AimRituals** (created by **aaluMotaBhaalu**) are documented here.

## v1.0.0 — Launch Release

### Core Features
- **Offline-First Single Executable:** Embedded Web UI and `.ogg` audio cues inside one Windows executable — zero accounts, zero network dependencies, and `%APPDATA%\AimRituals\` local persistence (with automatic one-time migration from `%APPDATA%\AimForge\`).
- **Calibrated Raw Mouse Input, Local VALORANT Import & `cm/360` Converter:** Frame-rate-independent raw Win32 mouse look (`WM_INPUT`), physical `cm/360` calculation, horizontal/vertical FOV conversion locked to 16:9 `MaintainYFOV` parity, one-click local VALORANT `RiotUserSettings.ini` import alongside manual entry, JSON profile import/export, and **9 presets** (`Valorant`, `Counter-Strike 2`, `Apex Legends`, `Overwatch 2`, `KovaaK's`, `Aimlabs`, `Roblox`, `Minecraft Java`, and `Direct cm/360`).
- **Setup Parity Check & VALORANT Bot-Head Scale:** Real-time low-latency alignment diagnostics (VSync, FPS cap, dedicated vs integrated GPU selection, heavy iGPU MSAA, and VALORANT 103° FOV check) plus exact **`0.105 m` VALORANT Range Bot Head** target preset alongside `0.35x–1.50x` manual scale.
- **11 Built-In Training Modes:** `Static Clicking`, `Gridshot`, `Flick Training`, `Tracking`, `HP Tracking` (Hover / Hold Click + optional regen), `Target Switching`, `Strafeshot`, `Spidershot`, `Microshot`, `Reflex Shot`, and `Random Chaos` with `Easy`, `Medium`, `Hard`, and `Custom` controls.
- **Multi-Step Training Routines:** 5 curated playlists (*Warm-Up*, *Click Accuracy*, *Speed Training*, *Tracking Focus*, *Full Workout*), customizable up-to-20-step sequence editor, JSON import/export, active HUD/Pause step banner, clean state resets between steps, and combined + per-step Routine Results.
- **Analytical 3D Arena & Fast Entity Shader:** Procedural analytical arena shaders (`Pure Color`, `Grid Tiles`, `Checkerboard`, `Concrete Tiles`), 4 themes (`Obsidian`, `Graybox Cool`, `Graybox Warm`, `Cyber Violet`), 3 enclosure modes, 5 solid-gradient skies, zero-PBR `EntityFastMaterial` target & viewmodel shading, and toggleable left/right-handed viewmodel.
- **Integrated-GPU & Resource Optimization:**
  - `Settings -> Performance` calibration presets (`Potato` through `Ultra`), **3D Render Scale (`50%–100%`)**, MSAA/mesh/lighting controls, GPU adapter selector, worker thread count, and swapchain latency tuning.
  - High-resolution Win32 `WaitableTimer` CPU frame pacer, `UpdateMode::reactive_low_power` menu coasting, WebView2 `MemoryUsageLevel::Low` during gameplay, 15 FPS background throttling, and lightweight `CreateToolhelp32Snapshot` process-tree telemetry.
- **Session History & Live Diagnostics:** Atomic JSON session logs, personal-best tracking, overshoot/undershoot/switch efficiency metrics, angular error analytics, F3 corner overlay, and 60-second History performance graphs.
- **Stability, Security & Support:**
  - Panic crash hook writing timestamped backtraces to `%APPDATA%\AimRituals\logs\crash-*.log` with startup recovery notices and `Open Logs Folder` / `Copy System Info` buttons in `Settings -> About`.
  - Startup Edge WebView2 runtime check with native prompt/download link on Windows 10.
  - Strict offline Content-Security-Policy and XSS-safe DOM rendering inside the embedded WebView UI.
  - High-Contrast Crosshair preset (`High-Contrast Tactical`, `#FFFFFF` + `#000000` outline) and verified target luminance/chrominance separation across all arena themes.
