<div align="center">

<img src="docs/screenshots/vapor_icon.png" alt="Vapor Icon" width="112"/>

# Vapor

**A fast, Linux-native Rust/GPU client for Steam — ~120 MB PSS / 0 MB background Steam when idle, 4-layer mod management, 0 MB offline execution, and multi-account library merging.**

`Linux-native` · `GPL-3.0-or-later` · `Zero Electron / Zero CEF Idle`

[Runtime Proof](#01--zero-bloat-footprint-verified-runtime-proof) · [Library UI](#02--two-tier-library-aurora-ui--ultrawide-support) · [Mod Manager](#03--4-layer-mod-manager--1-click-headless-workshop-sync) · [Guided Launch](#04--dynamic-guided-launch-options--guided-setup) · [Multi-Account](#05--multi-account-merging-live-cdn-switcher--system-readiness) · [Store](#07--minimal-anti-clutter-store--archival-dossier) · [Install](#build--install)

<img src="docs/screenshots/tier1_1080p.png" alt="Vapor Tier 1 Library View (1920x1080)" width="100%"/>

</div>

---

## 01 // Zero-Bloat Footprint (Verified Runtime Proof)

Vapor renders directly on the GPU via [Rune](https://github.com/jJohn313/rune) and leaves Valve's Chromium/CEF client completely off when idle (**0 MB background Steam**). On a live multi-account library (**430+ owned games across 3 linked accounts, 1,138 GB installed across 63 manifests**), `btop`, `/proc/<pid>/smaps_rollup`, and `ldd` measure:

<img src="docs/screenshots/ram_btop_proof.png" alt="btop showing live Vapor memory footprint on a multi-account library" width="100%"/>

```text
$ grep -E "^(Rss|Pss|Private_Dirty|Swap):" /proc/379201/smaps_rollup
Rss:              170844 kB    (~167 MiB RSS / 175M in btop incl. shared Vulkan & system libs)
Pss:              126915 kB    (~124 MiB proportional physical RAM)
Private_Dirty:     59228 kB    (~58 MiB private Rust heap & UI allocations)
Swap:                  0 kB
# STEAM_PIDS=none              (0 MB background Steam / steamwebhelper)

$ ldd target/release/vapor
	linux-vdso.so.1
	libgcc_s.so.1 => /usr/lib/libgcc_s.so.1
	libm.so.6 => /usr/lib/libm.so.6
	libc.so.6 => /usr/lib/libc.so.6
	/lib64/ld-linux-x86-64.so.2
```

- **Why PSS (~124 MB) vs `btop` RSS (`175M`):** `btop`'s `MemB` column reports **RSS**, which counts 100% of shared system/Vulkan/Mesa `.so` mappings; Linux **PSS** (`smaps_rollup`) gives Vapor's true proportional share (~124 MiB), and **`Private_Dirty`** (~58 MiB) is Vapor's own private allocation.
- **Lazy Video & `cgroup v2` Isolation:** Store trailers load `libmpv.so.2` via `dlopen` in an isolated child process and return to **0 MB** on exit. When Steam is woken for official launches, downloads, or Workshop syncs, `vapor-backend.service` splits `core/` and `webhelper/` (`cpu.weight = 10`) under delegated `cgroup v2`, triggers one-shot `memory.reclaim` into `zram0`, and shuts Steam down when idle.

---

## 02 // Two-Tier Library, Aurora UI & Ultrawide Support

A clutter-free split library (**Tier 1**) expands into a full-screen game dossier (**Tier 2**) driven by a 60 FPS 3-color Matugen Aurora backdrop, fixed-slot zero-leak GPU image atlases, `hero_1280.jpg` disk caching, live player counts, HowLongToBeat hours, real BVDF achievement decoding, offline DLC ownership (`packageinfo.vdf`/`appinfo.vdf`), and Steam Cloud inspection.

<img src="docs/screenshots/tier1_ultrawide.png" alt="Vapor 21:9 Ultrawide Layout" width="100%"/>

<img src="docs/screenshots/tier2_overview.png" alt="Vapor Tier 2 Overview, Launch Chips & Achievements" width="100%"/>

---

## 03 // 4-Layer Mod Manager & 1-Click Headless Workshop Sync

Works seamlessly across both **non-Workshop / local mod setups** (including multi-root AAA titles and Non-Steam games) and **Steam Workshop titles**:

- **4-Layer Mod Resolver:** Curated AAA multi-root manifest + Thunderstore `ecosystem-schema` JSON + Engine/Loader auto-detection (Unreal `~mods`/UE4SS, Unity BepInEx/MelonLoader, Creation Engine, RE Engine, REDengine 4) + custom folders.
- **Archive Sniffing & Atomic `.disabled/` Toggles:** Extracts `.zip`/`.7z`/`.tar.*` archives into `~/.local/share/vapor/mod_staging/<appid>/` and hardlink-deploys across roots with instant non-destructive `.disabled/` toggles.
- **1-Click `Sync Workshop`:** Wakes headless cgroup-reclaimed Steam over local CDP (auto-switching to the owning alt account if needed) and pulls subscribed items with live progress.

**Multi-Root Local Mods — Cyberpunk 2077 (`1,645` mods across 6 REDengine 4 folders):**
<img src="docs/screenshots/cyberpunk_mods.png" alt="Cyberpunk 2077 Multi-Root Mod Manager in Vapor" width="100%"/>

**Steam Workshop + Headless Sync — DayZ (`61` subscribed mods):**
<img src="docs/screenshots/tier2_workshop.png" alt="DayZ Steam Workshop and Mod Manager in Vapor" width="100%"/>

---

## 04 // Dynamic Guided Launch Options (`✦ Guided Setup`)

Inspects your compositor (`hyprctl`, `wlr-randr`, `kscreen-doctor`, `xrandr`), HDR/VRR state, GPU/VRAM, `$PATH` wrappers (`gamemoderun`, `gamescope`, `mangohud`), Khronos Vulkan layers, 15 proxy DLLs, 11 engines, `umu-protonfixes`, Lutris, PCGamingWiki, Valve Deck Compat, ProtonDB, and RenoDX HDR mods — with mutually exclusive radio groups and **Guide Focus** presets (`Balanced`, `Max FPS`, `Visuals & HDR`, `Low Power`, `Stability`) written straight back to `localconfig.vdf`.

> **Status note:** Dynamic Launch Options are functional and behave well across common engines and compositors, though edge cases and minor tweaks are still being refined.

<img src="docs/screenshots/launch_wizard.png" alt="Vapor Dynamic Guided Launch Setup" width="100%"/>

---

## 05 // Multi-Account Merging, Live CDN Switcher & System Readiness

Unifies libraries across your Primary and linked Alt accounts (`loginusers.vdf`):
- **Silent Auto-Switch:** Automatically switches `AutoLoginUser` + `MostRecent` for **Install/Update**, **Sync Workshop**, and **Play (Steam)**, restoring your Primary account on completion/exit (with cross-account download queue guard).
- **0 MB Goldberg Shim (`Option A`):** Launches supported offline single-player titles without Steam, using the owning account's `SteamID64` and `GseSavePath` pointing directly at `~/.local/share/Steam/userdata/<uid>` so saves stay unified.
- **Live CDP Download Region (CDN) Switcher & System Readiness Strip:** Swap Steam's CDN cell mid-download with zero restart, and spot optional dependency status at a glance.

<img src="docs/screenshots/accounts_modal.png" alt="Vapor Accounts, CDN Switcher, and System Readiness" width="100%"/>

---

## 06 // Non-Steam Games & Isolated Proton Prefixes

Import existing Steam `shortcuts.vdf` entries or add standalone `.exe` installers/games with isolated prefixes under `~/.local/share/vapor/prefixes/<id>/`, 0 MB Proton/Native execution, `Run EXE in Prefix` for patchers/redistributables, and automatic SteamGridDB artwork lookup.

<img src="docs/screenshots/add_game_modal.png" alt="Vapor Add Non-Steam Game Modal" width="100%"/>

---

## 07 // Minimal Anti-Clutter Store & Archival Dossier

3-stage editorial Store (**Spotlight**, **Weekly Deals**, **Live Pulse** with `HIDE OWNED`), instant `/` catalog search, synced Steam Wishlist + local Watchlist, and an **Archival Dossier** featuring Valve Steam Deck FPS histograms scaled to your local GPU/resolution, spec checks, and isolated `libmpv` video trailers. *(Purchases open in your default browser — Vapor never touches Steam checkout credentials.)*

<img src="docs/screenshots/store_landing.png" alt="Vapor Store Landing" width="100%"/>

<img src="docs/screenshots/store_dossier.png" alt="Vapor Store Archival Dossier" width="100%"/>

---

## System Requirements

| Tier | Dependency | Purpose | Fallback When Missing |
| :--- | :--- | :--- | :--- |
| **Required** | `steam` (native), `curl`, `procps-ng` (`pgrep`/`pkill`), `xdg-utils`, `coreutils` (`df`/`kill`), Vulkan driver | Core launcher, CDN/API fetches, headless Steam lifecycle, GPU UI | Core dependency |
| **Recommended (Core)** | Goldberg (`gbe_fork`) libs in `~/.local/share/vapor/shim/` (user-provided) | 0 MB offline single-player execution (primary zero-Steam launch path) | Falls back to headless Steam |
| **Optional** | `libmpv.so.2` (`mpv`) | Embedded Dossier video trailers (`dlopen`) | Opens trailer in browser |
| **Optional** | `bsdtar` (`libarchive`) / `unzip` / `7z` | One-click mod archive extraction | Error toast listing required tool |
| **Optional** | `zenity` / `kdialog` | Native file picker (`+ Add`, `Run EXE`, custom mod folders) | Manual path input |
| **Optional** | `systemd` + `cgroup v2` + `zram`/swap | ~560 MB `steamwebhelper` proactive RAM reclaim | Standard headless Steam |
| **Optional** | `hyprctl` / `wlr-randr` / `kscreen-doctor` / `xrandr`, `nvidia-smi`, `steamcmd` | Monitor HDR/VRR telemetry & optional CLI Workshop fetch | Sensible defaults / CDP `Sync Workshop` |

---

## Build & Install

### Build From Source (Any Linux Distro)
```bash
git clone https://github.com/jJohn313/vapor.git
cd vapor
./install.sh        # builds `cargo build --release --locked` and installs to ~/.local/bin + XDG desktop/icon
```
For development (`~/.local/bin/vapor` symlinked to `target/release/vapor`):
```bash
./install.sh --dev
```

### Arch Linux (`makepkg` / AUR PKGBUILDs)
`PKGBUILD` recipes are included in [packaging/aur/vapor-git/PKGBUILD](packaging/aur/vapor-git/PKGBUILD) and [packaging/aur/vapor-bin/PKGBUILD](packaging/aur/vapor-bin/PKGBUILD):
```bash
cd packaging/aur/vapor-git && makepkg -si
# Once published to AUR:
# paru -S vapor-git   (or paru -S vapor-bin)
```

---

## Setup & Configuration

### 1. 0 MB Offline Shim (Recommended Core Feature — User-Provided)
0 MB execution is Vapor's core zero-overhead launch path for legitimately owned offline single-player games. Vapor ships **zero** proprietary Valve binaries and **zero** DRM-bypass tools, so place your own `gbe_fork` build into `~/.local/share/vapor/shim/`:
```text
~/.local/share/vapor/shim/
├── proton/
│   ├── steamclient64.dll
│   └── steamclient.dll
├── x64/
│   └── steamclient.so
└── x32/
    └── steamclient.so
```
Once placed, **Settings → System Readiness** flips `0 MB Shim` to green automatically. If omitted (or for VAC/anti-cheat/SteamStub titles), Vapor falls back cleanly to headless Steam.

### 2. API Keys (Optional — Quick Setup)
Vapor runs out of the box without any API keys. To unlock full `GetOwnedGames` playtime sync and high-res SteamGridDB heroes/logos:

1. Get your **Steam Web API Key** → [https://steamcommunity.com/dev/apikey](https://steamcommunity.com/dev/apikey) *(any domain such as `localhost` works)*
2. Get your **SteamGridDB API Key** → [https://www.steamgriddb.com/profile/preferences/api](https://www.steamgriddb.com/profile/preferences/api)
3. Replace the placeholders below with your keys and run (or paste them directly inside the **Settings / Accounts** modal):
```bash
mkdir -p ~/.config/vapor && cat <<'EOF' > ~/.config/vapor/config.env
STEAM_API_KEY="YOUR_STEAM_API_KEY"
STEAMGRIDDB_API_KEY="YOUR_STEAMGRIDDB_API_KEY"
EOF
chmod 600 ~/.config/vapor/config.env
```
*(Template also available at [packaging/config.env.example](packaging/config.env.example).)*

---

## Ecosystem & Support Notes

- **Hardware & Compositor Support:** *Tested daily on Hyprland (Wayland) + NVIDIA. Other compositors (KDE, GNOME, Sway) and X11 have theoretical support via Rune's windowing backend, but are currently community-validated.*
- **Headless Engine Precursor:** Built on the dual-engine architecture proven in [`steam-tui`](https://github.com/jJohn313/steam-tui).
- **Support (Optional Tip Jar):** Vapor is 100% libre (`GPL-3.0-or-later`) — zero gated features, zero telemetry, zero Chromium bloat. If Vapor freed up ~1 GB of your RAM and you'd like to drop a tip, you can [buy a Reclaimed Megabyte on Ko-fi](https://ko-fi.com/jjohn31360024).

---

## Legal & Trademark Disclaimer

> Not affiliated with or endorsed by Valve Corporation. Steam and the Steam logo are trademarks or registered trademarks of Valve Corporation in the U.S. and/or other countries. All game artwork provided via SteamGridDB and Steam CDN endpoints remains the property of their respective owners.

This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version. See [LICENSE](LICENSE) (`GPL-3.0-or-later`).
