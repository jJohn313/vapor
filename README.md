<div align="center">

<img src="docs/screenshots/vapor_icon.png" alt="Vapor Icon" width="112"/>

# Vapor

**A fast, ~125 MB PSS native Rust/GPU client for Steam on Linux — integrated 4-layer mod manager, 0 MB offline execution, headless `cgroup v2` Steam reclaim, and multi-account library merging.**

`Linux-native` · `GPL-3.0-or-later` · `Zero Electron / Zero CEF Idle`

<img src="docs/screenshots/tier1_1080p.png" alt="Vapor Tier 1 Library View (1920x1080)" width="100%"/>

</div>

---

## 01 // Zero-Bloat Footprint (Verified Runtime Proof)

Vapor renders directly on the GPU via [Rune](https://github.com/jJohn313/rune) and leaves Valve's Chromium/CEF client completely off when idle (**0 MB background Steam**). On a real **1,138-game** library (`target/release/vapor`), `/proc/<pid>/smaps_rollup`, `ps`, and `ldd` measure:

```text
$ ps -p 189431 -o pid,rss:10,vsz:12,%mem,comm
    PID        RSS          VSZ %MEM COMMAND
 189431     181752       508024  0.5 vapor

$ grep -E "^(Rss|Pss|Anonymous|Private_Dirty|Swap):" /proc/189431/smaps_rollup
Rss:              171048 kB    (~167.0 MB incl. shared system/Vulkan libs)
Pss:              127208 kB    (~124.2 MB proportional memory footprint)
Private_Dirty:     58572 kB    (~57.2 MB private dirty heap)
Anonymous:         52228 kB
Swap:                  0 kB
STEAM_PIDS=none                (0 MB background Steam / steamwebhelper)

$ ldd target/release/vapor
	linux-vdso.so.1
	libgcc_s.so.1 => /usr/lib/libgcc_s.so.1
	libm.so.6 => /usr/lib/libm.so.6
	libc.so.6 => /usr/lib/libc.so.6
	/lib64/ld-linux-x86-64.so.2
```

- Embedded store trailers load `libmpv.so.2` lazily via `dlopen` in an isolated child process and drop back to **0 MB** on exit.
- When Steam *is* woken for official launches, downloads, or Workshop syncs, `vapor-backend.service` splits `core/` and `webhelper/` (`cpu.weight = 10`) under delegated `cgroup v2` and triggers one-shot `memory.reclaim` into `zram0`, then shuts Steam down when idle.

---

## 02 // Two-Tier Library, Aurora UI & Ultrawide Support

A clutter-free split library (**Tier 1**) expands into a full-screen game dossier (**Tier 2**) driven by a 60 FPS 3-color Matugen Aurora backdrop, fixed-slot zero-leak GPU image atlases, `hero_1280.jpg` disk caching, live player counts, HowLongToBeat hours, real BVDF achievement decoding, offline DLC ownership (`packageinfo.vdf`/`appinfo.vdf`), and Steam Cloud inspection.

<img src="docs/screenshots/tier1_ultrawide.png" alt="Vapor 21:9 Ultrawide Layout" width="100%"/>

<img src="docs/screenshots/tier2_overview.png" alt="Vapor Tier 2 Overview, Launch Chips & Achievements" width="100%"/>

---

## 03 // 4-Layer Mod Manager & 1-Click Headless Workshop Sync

Manage Steam Workshop subscriptions and local mods from one pane:
- **4-Layer Mod Resolver:** Curated AAA multi-root manifest + Thunderstore `ecosystem-schema` JSON + Engine/Loader auto-detection (Unreal `~mods`/UE4SS, Unity BepInEx/MelonLoader, Creation Engine, RE Engine) + custom folders.
- **Archive Sniffing & Atomic `.disabled/` Toggles:** Extracts `.zip`/`.7z`/`.tar.*` packages into `~/.local/share/vapor/mod_staging/<appid>/` and deploys via hardlinks with zero-copy enable/disable toggles.
- **1-Click `Sync Workshop`:** Wakes headless cgroup-reclaimed Steam over local CDP (auto-switching to the owning alt account if needed) and pulls subscribed items with live progress.

<img src="docs/screenshots/tier2_workshop.png" alt="Vapor Workshop and Mod Manager" width="100%"/>

---

## 04 // Dynamic Guided Launch Options (`✦ Guided Setup`)

Inspects your compositor (`hyprctl`, `wlr-randr`, `kscreen-doctor`, `xrandr`), HDR/VRR state, GPU/VRAM, `$PATH` wrappers (`gamemoderun`, `gamescope`, `mangohud`), Khronos Vulkan layers, 15 proxy DLLs, 11 engines, `umu-protonfixes`, Lutris, PCGamingWiki, Valve Deck Compat, ProtonDB, and RenoDX HDR mods — with mutually exclusive radio groups and **Guide Focus** presets (`Balanced`, `Max FPS`, `Visuals & HDR`, `Low Power`, `Stability`) written straight back to `localconfig.vdf`.

<img src="docs/screenshots/launch_wizard.png" alt="Vapor Dynamic Guided Launch Setup" width="100%"/>

---

## 05 // Multi-Account Merging, Live CDN Switcher & System Readiness

Unifies libraries across your Primary and linked Alt accounts (`loginusers.vdf`):
- **Silent Auto-Switch:** Automatically switches `AutoLoginUser` + `MostRecent` for **Install/Update**, **Sync Workshop**, and **Play (Steam)**, restoring your Primary account on completion/exit (with cross-account download queue guard).
- **0 MB Goldberg Shim (`Option A`):** Launches supported offline single-player titles without Steam, using the owning account's `SteamID64` and `GseSavePath` pointing directly at `~/.local/share/Steam/userdata/<uid>` so saves stay unified.
- **Live CDP Download Region (CDN) Switcher & System Readiness Strip:** Swap Steam's CDN cell mid-download with zero restart, and see live green/amber status for optional dependencies.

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
| **Optional** | Goldberg (`gbe_fork`) libs in `~/.local/share/vapor/shim/` | 0 MB offline single-player execution | Falls back to headless Steam |
| **Optional** | `libmpv.so.2` (`mpv`) | Embedded Dossier video trailers (`dlopen`) | Opens trailer in browser |
| **Optional** | `bsdtar` (`libarchive`) / `unzip` / `7z` | One-click mod archive extraction | Error toast listing required tool |
| **Optional** | `zenity` / `kdialog` | Native file picker (`+ Add`, `Run EXE`, custom mod folders) | Manual path input |
| **Optional** | `systemd` + `cgroup v2` + `zram`/swap | ~560 MB `steamwebhelper` proactive RAM reclaim | Standard headless Steam |
| **Optional** | `hyprctl` / `wlr-randr` / `kscreen-doctor` / `xrandr`, `nvidia-smi`, `steamcmd` | Monitor HDR/VRR telemetry & optional CLI Workshop fetch | Sensible defaults / CDP `Sync Workshop` |

---

## Build & Install

### Arch Linux (AUR)
```bash
paru -S vapor-git   # build from source (packaging/aur/vapor-git/PKGBUILD)
# or pre-compiled release binary:
paru -S vapor-bin   # packaging/aur/vapor-bin/PKGBUILD
```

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

---

## Optional Configuration

### 1. API Keys (Zero Required)
Vapor runs out-of-the-box without any API keys. To unlock full `GetOwnedGames` playtime sync and high-res SteamGridDB heroes/logos, copy [packaging/config.env.example](packaging/config.env.example) to `~/.config/vapor/config.env` (`chmod 600`) or paste keys inside the **Settings / Accounts** modal:
```bash
mkdir -p ~/.config/vapor
cp packaging/config.env.example ~/.config/vapor/config.env
chmod 600 ~/.config/vapor/config.env
```

### 2. Optional 0 MB Offline Shim (User-Provided)
Vapor ships **zero** proprietary Valve binaries and **zero** DRM-bypass tools. If you choose to use the optional 0 MB offline execution path for legitimately owned offline copies, place your own `gbe_fork` build under `~/.local/share/vapor/shim/` (`proton/steamclient64.dll`, `proton/steamclient.dll`, `x64/steamclient.so`, `x32/steamclient.so`). When absent, Vapor falls back cleanly to headless Steam.

---

## Ecosystem & Support Notes

- **Hardware & Compositor Support:** *Tested daily on Hyprland (Wayland) + NVIDIA. Other compositors (KDE, GNOME, Sway) and X11 have theoretical support via Rune's windowing backend, but are currently community-validated.*
- **Headless Engine Precursor:** Built on the dual-engine architecture proven in [`steam-tui`](https://github.com/jJohn313/steam-tui).

---

## Legal & Trademark Disclaimer

> Not affiliated with or endorsed by Valve Corporation. Steam and the Steam logo are trademarks or registered trademarks of Valve Corporation in the U.S. and/or other countries. All game artwork provided via SteamGridDB and Steam CDN endpoints remains the property of their respective owners.

Licensed under [GPL-3.0-or-later](LICENSE).
