<div align="center">
  <img src="assets/logo-banner.svg" alt="Desk Panel MP157 — Liquid Glass Dashboard" width="100%" />

  <br />

  **English** · [Italiano](README.it.md)

  <br /><br />

  [![CI Build](https://img.shields.io/github/actions/workflow/status/zChronoX/DeskPanel/build.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=Build)](https://github.com/zChronoX/DeskPanel/actions)
  [![Version](https://img.shields.io/badge/Version-v1.3.1-0A6CF0?style=flat-square)](docs/piano-v1.3.1.md)
  [![Hardware](https://img.shields.io/badge/Target-STM32MP157F--DK2-0A6CF0?style=flat-square&logo=stmicroelectronics&logoColor=white)](https://www.st.com/en/evaluation-tools/stm32mp157f-dk2.html)
  [![Firmware](https://img.shields.io/badge/Firmware-C11%20%C2%B7%20LVGL%20v9.2-1E293B?style=flat-square&logo=c&logoColor=white)](firmware/)
  [![PC Agent](https://img.shields.io/badge/Windows%20Agent-Rust%20Native-D97714?style=flat-square&logo=rust&logoColor=white)](pc-agent/)
  [![Display](https://img.shields.io/badge/Display-800%C3%97480%20MIPI--DSI-129458?style=flat-square)](docs/progetto-dashboard-mp157.md)
  [![License](https://img.shields.io/badge/License-MIT-634EE8?style=flat-square)](LICENSE)

  <p align="center">
    <strong>A <em>Liquid Glass</em> hardware desktop dashboard for real-time PC monitoring, per-app audio mixing, media control and touch shortcuts on STM32MP157F-DK2.</strong>
  </p>
</div>

---

## Overview

**Desk Panel MP157** turns the **STM32MP157F-DK2** development kit (dual ARM Cortex-A7 + 4" `800×480` capacitive MIPI-DSI display) into a standalone, responsive desktop companion paired with a **native Windows 11 background service written in Rust**.

The UI uses a custom **Liquid Glass** design language engineered to stay lightweight on embedded hardware: pre-rendered atmospheric backdrops (zero per-frame Gaussian blur), rotated DRM dirty-rectangle clipping, **Google Sans Flex** typography (`ExtraLight 200`, `Light 300`, `Regular 400` with tabular figures `tnum`), supersampled `A8` vector icons, and 6 accent palettes across **Light**, **Dark**, and **Automatic** (night-schedule synced) themes.

---

## Interface Gallery

### Embedded Dashboard (`800×480` · C11 + LVGL v9.2)

| Home — Light Theme (*Ice*) | Music — Album Art & Adaptive Tint |
| :---: | :---: |
| ![Home Light](assets/preview-home-light.png) | ![Music Dark](assets/preview-music-dark.png) |
| **60s CPU Detail — Top 5 Processes & Threads** | **60s GPU Detail — Top 5 VRAM & *Burgundy*** |
| ![CPU Detail](assets/preview-cpu-detail.png) | ![GPU Detail](assets/preview-gpu-detail.png) |
| **Gaming Screen — FPS & Frametime (RTSS)** | **Board Settings — Touch & Night Schedule** |
| ![Gaming Dark](assets/preview-gaming-dark.png) | ![Board Settings](assets/preview-settings-board.png) |

### Windows Desktop Settings App (`Rust` + `egui` · Bilingual EN/IT · 8 Pages)

<div align="center">
  <img src="assets/preview-desktop-app.png" alt="Desk Panel Desktop Settings App" width="92%" />
</div>

---

## Key Features

- **7 Swipe Screens (7-icon Dock) + 60s Detail Views + Board Settings**:
  - **Home**: clock/date, connection state, weather summary, mini media player with cover art, `270°` arc gauges for CPU & GPU, RAM/VRAM progress bars, network throughput with real-time **Ping RTT (`ms`)**, and aggregated physical disk activity.
  - **60-Second Detail Views (Tap CPU or GPU card)**: dual-series history chart (load `%` and temperature `°C`), *Min / Avg / Peak* summary, **per-core CPU load bars** / GPU telemetry (`W`, VRAM, clock `MHz`, fan `%`), and **Top 5 CPU or NVIDIA VRAM processes** polled on demand only while open.
  - **Music + Cover Art, Seek & Adaptive Tint**: native WinRT GSMTC integration (*Spotify*, *YouTube*, *YouTube Music*), 6 s anti-flicker cover stability across track changes, smooth upscaling for small thumbnails, interactive **Seek bar** (`TryChangePlaybackPositionAsync`), and active app volume slider.
  - **CoreAudio Mixer Deck**: adaptive vertical multi-channel mixer (shows **Master** and active audio sessions) with pill faders and speaker mute toggles.
  - **Coordinate-Locked Open-Meteo Weather**: unambiguous city search saved by latitude/longitude, 4 uniform metric tiles (*Humidity*, *Wind + direction*, *Rain %*, *Sunrise · Sunset*), **hourly outlook**, and **5-day forecast**.
  - **Touch Shortcuts (8 Tiles)**: customizable `4×2` grid from the PC app with **16 A8 icons**, websites/app launchers, and Windows system actions (*Mute Master*, *Mute Mic*, *Play/Pause*, *Screenshot*, *Lock PC*, *Task Manager*).
  - **Gaming Monitor (Read-Only RTSS) + Post-Game Summary**: real-time FPS, configurable average (`5 s` / `30 s` / `Session`), `1% low`, **60s frametime chart**, active game name and session duration from `RTSSSharedMemoryV2` (plus CPU/GPU fallback without RTSS), auto-switch on game launch, optional full brightness in game, and a **10s floating post-game summary card** (`>= 60 s` sessions) on exit.
  - **Dual-PC Auto-Switching**: connect up to **2 PCs simultaneously** (desktop + laptop) with automatic arbitration (manual tap on Home `2 PC` pill > active game > most recent input `idle_s` with 10 s hysteresis > configurable Primary PC) and low-overhead `2 s` standby for the inactive PC.
  - **Read-Only Windows Notifications *(Experimental, OFF by default)***: optional 6s top banner (queue max 3, swipe-up dismiss) reading toast events from `wpndatabase.db` in read-only mode (zero admin rights), per-app allowlist, app-only privacy mode, quiet during Night/Gaming, and a single *Mute mic* action for calls.
  - **Night Schedule, Ambient Clock & DK2 Physical Keys**: configurable quiet hours (`23:00 -> 07:00`), **Automatic** Light/Dark switching, MIPI-DSI backlight dimming, configurable **`USER1`** (*Mute Master* or *Mute Mic* with OSD), and **`USER2`** (*Ambient Clock → Blackout `0%`*).
- **Native Windows Service in Rust (`desk_panel_agent.exe`)**:
  - Two-tier architecture: runs quietly in the Windows **System Tray** (`0%` GPU); opening Settings launches the **8-page desktop window** (`Overview`, `Board`, `Appearance`, `Display`, `Weather`, `Actions`, `Gaming`, `System`) built with *Liquid Glass* + *Material 3* styling and **Google Sans Flex**.
  - **Bilingual App (`English` / `Italiano` / `Automatic`)**: follows Windows UI language (`GetUserDefaultUILanguage`) or switches live in *System → App language*, including localized decimal separators.
  - **SHA-256 Verified GitHub Updates**: optional startup (60 s delay) + 24 h stable release check or on-demand check in *System*, verifies the GitHub asset `digest` via SHA-256 before running the installer, and supports optional automatic board OTA (skipped during gaming).
  - **Guided 5-Step USB First-Time Setup (`CN7`)**: scan and connect to 2.4 GHz Wi-Fi from your PC without serial console typing, generate a CSPRNG **LAN security code**, toggle **SSH (Dropbear, off by default)**, and deploy **SHA-256 verified firmware OTA**.
  - **LAN Security & Safe Board Execution**: privileged commands (`set_wifi`, `set_ssh`, `fw_ota`) require the LAN token over Wi-Fi/Ethernet or an authenticated direct USB connection; no credentials or secrets are baked into public Buildroot images.
  - **Windows Lock / Monitor Sleep Sync (`Win+L`)**: automatically transitions the board to Ambient Clock or blackout when Windows locks or sleeps.
  - **Read-Only CPU Temperature & Power (MSI Afterburner)**: reads `CPU temperature` and `CPU power` directly from MSI Afterburner's `MAHMSharedMemory` (read-only, zero custom drivers, no UAC prompts, anti-cheat friendly). Keep MSI Afterburner running with both sensors enabled in its *Monitoring* tab.

---

## System Architecture

```mermaid
flowchart LR
    subgraph PC["Windows 11 PC (Ethernet / LAN)"]
        NVML["NVIDIA NVML\n(nvml.dll)"] --> AGENT
        GSMTC["WinRT GSMTC\n(Spotify / YouTube + Cover)"] --> AGENT
        CA["CoreAudio COM\n(Per-app Mixer)"] --> AGENT
        AB["MSI Afterburner\n(MAHMSharedMemory, Read-Only)"] -.-> AGENT
        AGENT["Rust Background Agent\n(System Tray + IPC + Updater)"] <--> UI["Liquid Glass UI\n(8 Pages EN/IT)"]
    end

    subgraph BOARD["STM32MP157F-DK2 (Wi-Fi 2.4 GHz / USB CN7)"]
        NET["TCP Server + UDP Discovery\n(Port 7777 · Auth Token)"] <--> LVGL["C11 + LVGL v9.2 Firmware\n(800×480 DRM/KMS + Touch + GPIO)"]
    end

    AGENT <== "TCP :7777 (JSON Stream + OTA + Setup)\nUDP :7777 (Auto-Discovery)" ==> NET
```

---

## Repository Structure

```text
├── assets/                     # SVG banner and UI screenshots
├── buildroot/                  # Minimal STM32MP157F-DK2 Buildroot external tree (zero ST logo, fast boot)
│   ├── board/stm32mp157f-dk2/  # U-Boot/Linux fragments, init.d/Wi-Fi overlay and post-build.sh
│   └── configs/                # desk_panel_stm32mp157f_dk2_defconfig (Linux 6.6 + Bootlin toolchain)
├── docs/
│   └── progetto-dashboard-mp157.md  # Full hardware, protocol and design specification
├── firmware/                   # C11 + LVGL v9.2 app (STM32MP157F-DK2 + Win32 simulator)
│   ├── cmake/                  # Cross-compilation toolchain for ARM Cortex-A7 (NEON hard-float)
│   ├── dist/                   # Prebuilt static ARM binary (desk_panel) ready for OTA/deploy
│   ├── lib/lvgl/               # LVGL v9.2.2 submodule
│   ├── scripts/                # Linux service, Weston toggle, and Wi-Fi scripts
│   ├── src/                    # C sources (Liquid Glass UI, JSON rx/tx, SHA-256 OTA, DRM/KMS + touch)
│   ├── tests/                  # Host C unit tests (`test_drm_clip`)
│   └── tools/                  # Google Sans Flex (`tnum`) font & supersampled A8 icon generators
├── installer/
│   └── desk_panel.iss          # Bilingual (EN/IT) Inno Setup 6 script for DeskPanel_Setup.exe
├── pc-agent/                   # Native Windows Rust service & Liquid Glass settings UI
│   ├── assets/                 # Multi-res .ico icon and Google Sans Flex TTF fonts
│   └── src/                    # Rust modules (daemon, afterburner, i18n, updater, gaming/RTSS, fw_ota, nvml, media, audio, weather, ui/)
└── scripts/                    # PowerShell build, CPU measurement, simulator and deploy scripts
```

---

## Hardware Wiring (`STM32MP157F-DK2`)

| Connector / Switch | Purpose | Desk Operation |
| :--- | :--- | :--- |
| **`CN6` (`PWR_IN` USB-C)** | `5 V / 3 A` power input (USB-C ↔ USB-C) | **Connected** (single cable required once on Wi-Fi) |
| **`CN7` (`USB_OTG` USB-C)** | DFU microSD flashing & USB CDC-NCM setup (`192.168.7.1`) | **Connected for first-time setup** in the app wizard; optional later |
| **`CN11` (`ST-LINK` micro-USB)** | Linux serial console (`115200 8N1`) | Disconnected (advanced debugging only; on the public Buildroot image `root` has a locked password until set via the setup wizard SSH step, so serial login is intentionally unavailable out of the box) |
| **`SW1` (`BOOT0` / `BOOT2`)** | `ON / ON` (`1 / 1`) = Normal boot from microSD<br>`OFF / OFF` (`0 / 0`) = Forced USB Boot (DFU flash) | Set to **`ON / ON`** |

---

## Installation & Quick Start

### 1. Windows PC (Installer or Simulator)

1. Run the bilingual installer **`DeskPanel_Setup.exe`** (built via `.\scripts\build-all.ps1` or downloaded from *Releases*):
   - Installs `desk_panel_agent.exe` per-user without requiring admin rights;
   - Enables silent background autostart on login and restarts automatically after in-app updates;
   - Adds the **Desk Panel MP157** Start Menu shortcut.
2. To preview the full `800×480` dashboard immediately **without physical hardware**, launch the Win32 simulator connected live to the Rust agent:
   ```powershell
   .\scripts\run-simulator.ps1 -OpenSettings
   ```

### 2. STM32MP157F-DK2 Board (First Boot & USB Setup Wizard)

Use your own microSD card (keep the factory ST card untouched) with either supported OS:

#### Option A — Minimal Buildroot Image *(Recommended: fast boot, zero ST splash logos, SSH off by default)*
1. Flip `SW1` switches to `OFF / OFF`, connect `CN6` (power) and `CN7` (data to PC), and flash `buildroot\dist\flashlayout\flash.tsv` *(Binaries path = `...\buildroot\dist\flashlayout`)* with **STM32CubeProgrammer** (or build from source in WSL via `.\scripts\build-buildroot.ps1`).
2. Switch `SW1` back to `ON / ON` and reboot while leaving `CN7` plugged in: Windows detects the USB CDC-NCM network (`192.168.7.1`) and the PC app opens the **5-step setup wizard** to configure Wi-Fi, LAN security code and SSH toggle without using a serial console. Note: on the public image, `root` has no usable password until set in the SSH step (serial console login is disabled by design), and turning SSH off from the *System* page stops Dropbear while keeping the configured `root` password.

#### Option B — ST OpenSTLinux Starter Package
1. **Flash OpenSTLinux to microSD** (step-by-step instructions in [`docs/progetto-dashboard-mp157.md`](docs/progetto-dashboard-mp157.md)), then set `SW1` back to `ON / ON`.
2. **Deploy Firmware & Autostart Service**:
   ```powershell
   .\scripts\deploy-board.ps1 <BOARD_IP> -InstallService -HideStSplash -StartNow
   ```
3. **2.4 GHz Wi-Fi Setup**: complete the in-app setup wizard or run `/home/root/desk_panel/setup_wifi.sh "WIFI_24GHZ_SSID" "WIFI_PASSWORD"`. Once connected, you can unplug `CN7` and run with power only on `CN6` via **UDP Auto-Discovery (`:7777`)**.

---

## Building from Source

### Windows 11 Prerequisites
- **MinGW-w64 (GCC + WinRes)**, **CMake** and **Ninja**
- **Rust (`stable-x86_64-pc-windows-gnu`)**
- **Inno Setup 6** *(to package `DeskPanel_Setup.exe`)*
- *(Optional to rebuild the Linux ARM binary or Buildroot image)*: **WSL2 (`Ubuntu 24.04`)** with `gcc-arm-linux-gnueabihf`, `cmake` and `ninja-build`

### Clone & Full Build

```powershell
git clone --recurse-submodules https://github.com/zChronoX/DeskPanel.git
cd DeskPanel

# Builds Win32 Simulator, Rust Agent, and DeskPanel_Setup.exe
# (add -BuildArm to cross-compile firmware/dist/desk_panel in WSL too)
.\scripts\build-all.ps1 -BuildArm
```

---

## Quick Controls & Shortcuts

| Board / Simulator Input | Action |
| :--- | :--- |
| **Horizontal Swipe Left / Right** | Cycle across the 7 main screens (`Home ↔ Music ↔ Weather ↔ Shortcuts ↔ Audio ↔ Gaming ↔ Ambient Clock`) or return Home from *Detail* / *Settings* |
| **Tap CPU / GPU card** *(keys `C` / `G`)* | Open **60-second Detail** view with **Top 5 CPU / VRAM processes** |
| **Key `F`** *(Simulator only)* | Open **Gaming** screen |
| **Tap `⚙`** *(key `S`)* | Toggle on-board **Settings** |
| **Physical button `USER1`** *(key `M`)* | Toggle **Master Audio Mute** or **Mic Mute** (configurable) with OSD toast |
| **Physical button `USER2`** *(key `B`)* | 1st press: **Dimmed Ambient Clock** · 2nd press: **Blackout (`0%`)** |
| **Key `T` / `D`** *(Simulator only)* | Toggle Light/Dark theme (`T`) or Demo mode (`D`) |

---

## License

Licensed under the **[MIT](LICENSE)** License.
