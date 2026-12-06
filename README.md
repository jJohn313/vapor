<div align="center">

<img src="docs/screenshots/hero_banner.png" alt="Vapor — Linux-native Steam client" width="100%"/>

<br/><br/>

[Why Vapor](#vapor-vs-default-steam) · [RAM Proof](#01--stops-steams-background-browser-from-eating-your-ram) · [Library](#02--clean-library-without-clutter) · [Mod Manager](#03--built-in-mod-manager-workshop--local-mods) · [Launch Setup](#04--guided-launch-options-no-guesswork) · [Multi-Account](#05--all-your-steam-accounts-in-one-library) · [Store](#07--minimal-store-real-perf-estimates--trailers) · [Install](#install) · [User Guide](docs/GUIDE.md) · [Roadmap](https://github.com/jJohn313/vapor/discussions/1) · [Support](#08--support-vapor)

<img src="docs/screenshots/tier1_1080p.png" alt="Vapor Tier 1 Library View (1920x1080)" width="100%"/>

</div>

---

## Vapor vs. Default Steam

| | Default Steam Client | **Vapor** |
| :--- | :--- | :--- |
| **Idle RAM Usage** | ~1 GB+ across Chromium/CEF background helpers | **~120 MB PSS (`175M` RSS in `btop`)**, **0 MB** background Steam |
| **Offline Single-Player** | Must keep Steam running in the background | **0 MB direct launch** via user-provided Goldberg shim (`GseSavePath` shared saves) |
| **Switching Accounts** | Re-enter Steam Guard / restart client | **One unified library** — silent auto-switch + Primary restore |
| **Modding** | Workshop only (no local/Nexus folder manager) | **Built-in 4-layer mod manager** (Workshop + interactive archive installer + `.disabled/` toggles + **Mod Crash Bisector**) |
| **Store & Trailers** | Heavy embedded web browser | **Native GPU Store** + isolated `libmpv` trailers (checkout opens safely in your browser) |

---

## 01 // Stops Steam's Background Browser From Eating Your RAM

Instead of embedding a Chromium web browser, Vapor draws its UI directly on your GPU using Rust and [Rune](https://github.com/jJohn313/rune), keeping Valve's client completely closed while you browse or play offline.

On a real multi-account library (**430+ owned games, 1,138 GB installed**), `btop` shows Vapor using **`175M`** total mapped memory (**~124 MB** proportional physical RAM, **~58 MB** private heap) at near-zero CPU — with **zero** `steam` or `steamwebhelper` processes running.

<img src="docs/screenshots/ram_btop_proof.png" alt="btop showing live Vapor memory footprint on a multi-account library" width="100%"/>

<details>
<summary><b>Technical memory breakdown (`smaps_rollup` + `ldd`)</b></summary>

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

- **Why `btop` (`175M`) differs from PSS (`~124 MiB`):** `btop`'s `MemB` column reports **RSS**, which counts 100% of shared system/Vulkan/Mesa `.so` mappings; Linux **PSS** gives Vapor's true proportional share, and **`Private_Dirty`** (`~58 MiB`) is Vapor's own private heap.
- **When Steam *is* needed** (downloads, Workshop sync, or anti-cheat/DRM launches), `vapor-backend.service` isolates `steamwebhelper` inside a `cgroup v2` slice (`cpu.weight = 10`), reclaims cold Chromium pages into `zram0`, and shuts Steam back down automatically when idle.
- **Video trailers** load `libmpv.so.2` on demand in an isolated worker process and drop back to **0 MB** on exit.

</details>

---

## 02 // Clean Library Without Clutter

Browse your installed and uninstalled games in a fast split view, or press `Enter` on any game for a full-screen game page with dynamic artwork colors, player counts, HowLongToBeat completion times, achievements, DLC ownership, and Steam Cloud save status. Scales cleanly on both `16:9` and `21:9` ultrawide displays.

<img src="docs/screenshots/tier1_ultrawide.png" alt="Vapor 21:9 Ultrawide Layout" width="100%"/>

<img src="docs/screenshots/tier2_overview.png" alt="Vapor Tier 2 Overview, Launch Chips & Achievements" width="100%"/>

---

## 03 // Built-In Mod Manager (Workshop + Local Mods)

No separate mod launcher needed. Toggle mods on or off with zero file copying (`archive` / `.disabled/`), drop `.zip` or `.7z` mod downloads straight into a game, or sync Steam Workshop subscriptions in one click:

- **Works for non-Workshop & multi-folder games:** Automatically detects mod folders for Unreal, Unity, Creation Engine, RE Engine, REDengine 4, and custom paths (with smooth virtualized scrolling for 1,600+ mod load orders).
- **Interactive Archive Installer & Safe Staging:** Preview `.zip`, `.7z`, and `.rar` contents before extracting, auto-uncheck clutter (`README`/screenshots), unwrap variant folders, and stage cleanly via hardlinks under `~/.local/share/vapor/mod_staging/<appid>/`.
- **Mod Crash Bisector (`Bisect Mods`):** Find a crashing mod in huge load orders in `⌈log₂(N)⌉` launches while pinning required baseline frameworks (`ArchiveXL`, `UE4SS`, `BepInEx`, `SKSE`, etc.), with crash-proof disk snapshots, pairwise conflict detection, and 1-click rollback.
- **1-click `Sync Workshop`:** Wakes headless Steam in the background (auto-switching to the owning account if needed) and pulls subscribed items with live progress.

**Multi-Root Local Mods — Cyberpunk 2077 (`1,645` mods across 6 REDengine 4 folders):**
<img src="docs/screenshots/cyberpunk_mods.png" alt="Cyberpunk 2077 Multi-Root Mod Manager in Vapor" width="100%"/>

**Mod Crash Bisector — Narrow 1,645 mods down to the culprit in ~10 steps while keeping baseline frameworks pinned:**

> **Status note:** The Mod Crash Bisector is stable and ready to use today, and is actively being refined for future updates (including community framework/dependency detection — see the [Public Roadmap](https://github.com/jJohn313/vapor/discussions/1)).

<img src="docs/screenshots/mod_bisector.png" alt="Vapor Mod Crash Bisector on Cyberpunk 2077" width="100%"/>

**Steam Workshop + Headless Sync — DayZ (`77` subscribed mods):**
<img src="docs/screenshots/tier2_workshop.png" alt="DayZ Steam Workshop and Mod Manager in Vapor" width="100%"/>

---

## 04 // Guided Launch Options & Proton Manager (No Guesswork)

Click **`+ Guided Setup`** on any game for a structured top-to-bottom walkthrough (Display Path → HDR Path → Game Fixes → Utilities). Vapor automatically inspects your monitor (HDR, VRR, resolution, refresh rate), GPU (including NVIDIA DLSS 4 / DRS overrides), Intel hybrid P-core layout, installed tools (`gamemoderun`, `gamescope`, `mangohud`), local mod loaders, `umu-protonfixes`, PCGamingWiki, ProtonDB, and Steam Deck reports — then assembles canonically ordered, Proton-verified launch options.

- **Built-in Proton-GE Auto-Updater & Recommender:** Checks for new `GE-Proton` releases, verifies host architecture (`x86_64` ELF) and SHA-512 checksums, upgrades in-place with automatic game migration, and recommends the best Proton runtime per game (including cutscene codec fixes).

<img src="docs/screenshots/launch_wizard.png" alt="Vapor Dynamic Guided Launch Setup" width="100%"/>

---

## 05 // All Your Steam Accounts in One Library

Have games spread across more than one Steam account? Vapor merges them into one unified library:
- **Automatic account switching:** Installing, updating, syncing Workshop mods, or launching via `Play (Steam)` switches accounts silently in the background and restores your primary account when finished *(see [User Guide: Alt-Account Workshop & Browser Login](docs/GUIDE.md#1-multi-account-setup--workshop-sync-gotchas))*.
- **0 MB offline saves stay together:** `Play (Shim)` launches directly using that account's Steam ID and writes saves into Steam's own `userdata/<uid>` folder so your progress stays in sync.
- **Live CDN switcher & Readiness strip:** Change your Steam download region mid-download without restarting, and check which Linux helper tools are ready at a glance.

<img src="docs/screenshots/accounts_modal.png" alt="Vapor Accounts, CDN Switcher, and System Readiness" width="100%"/>

---

## 06 // Non-Steam Games & Isolated Windows Prefixes

Imports your existing Steam non-Steam shortcuts automatically and syncs new entries cleanly back to Steam's binary `shortcuts.vdf` (with a Steam-running race guard). Add any Linux binary or Windows `.exe` / `setup.exe` installer with its own isolated Proton prefix under `~/.local/share/vapor/prefixes/`, a `Run EXE in Prefix` helper, direct **`Winetricks`** prefix launch, and automatic SteamGridDB artwork.

<img src="docs/screenshots/add_game_modal.png" alt="Vapor Add Non-Steam Game Modal" width="100%"/>

---

## 07 // Minimal Store, Real Perf Estimates & Trailers

Explore Spotlight releases, Weekly Deals, and Live Pulse (`HIDE OWNED` keeps things you own out of the way), search the catalog with `/`, sync your Steam Wishlist, open instant progressively-loaded game Dossiers, watch trailers inside the app via `libmpv`, and see dual-anchor FPS estimates calibrated from Steam Deck benchmarks and recommended desktop GPU specs for your exact rig and resolution. *(Clicking buy opens Valve's checkout in your normal browser — Vapor never handles payment info or Steam passwords.)*

<img src="docs/screenshots/store_landing.png" alt="Vapor Store Landing" width="100%"/>

<img src="docs/screenshots/store_dossier.png" alt="Vapor Store Archival Dossier" width="100%"/>

---

## Install

### Arch Linux / CachyOS / EndeavourOS (`makepkg`)
Both prebuilt binary ([`vapor-bin`](packaging/aur/vapor-bin/PKGBUILD)) and source ([`vapor-git`](packaging/aur/vapor-git/PKGBUILD)) `PKGBUILD` recipes are included (`steam`, `curl`, `procps-ng`, `xdg-utils`, `coreutils`, `vulkan-icd-loader` install automatically, and optional helpers like `mpv`, `zenity`, `libarchive`, `gamescope`, `gamemode` are listed after install):
```bash
# Fast prebuilt binary package from GitHub Releases (no Rust build needed):
curl -fLO https://raw.githubusercontent.com/jJohn313/vapor/main/packaging/aur/vapor-bin/PKGBUILD
makepkg -si

# Or build from source:
git clone https://github.com/jJohn313/vapor.git
cd vapor/packaging/aur/vapor-git && makepkg -si
```
*(Direct AUR helper installs like `paru -S vapor-bin` will be added once upstream `aur.archlinux.org` reopens new maintainer registrations.)*

### Ubuntu, Fedora, Bazzite, or Any Linux Distro (From Source)
Requires Rust (`cargo`), `steam`, `curl`, `procps-ng`, `xdg-utils`, and a working Vulkan driver:
```bash
git clone https://github.com/jJohn313/vapor.git
cd vapor
./install.sh        # builds `cargo build --release --locked` and installs `vapor` + desktop icon into ~/.local
```
*(Developers: use `./install.sh --dev` to symlink `~/.local/bin/vapor` straight to `target/release/vapor`.)*

---

## Setup & Optional Features

### 1. 0 MB Offline Shim (`Recommended Core Feature — User-Provided`)
0 MB offline execution lets you launch legitimately owned offline single-player games without waking Steam at all. Because Vapor ships **zero** proprietary Valve binaries and **zero** DRM-bypass tools, place your own `gbe_fork` build into `~/.local/share/vapor/shim/`:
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
Once placed, **Settings → System Readiness** turns `0 MB Shim` green automatically. If omitted (or for VAC / anti-cheat / SteamStub titles), Vapor falls back cleanly to headless Steam.

### 2. Optional API Keys (Works Out of the Box Without Them)
Vapor works right away with zero keys. To unlock full playtime syncing for uninstalled games and extra high-res SteamGridDB banners/logos:
1. Get a free **Steam Web API Key** → [https://steamcommunity.com/dev/apikey](https://steamcommunity.com/dev/apikey) *(any domain name like `localhost` works)*
2. Get a free **SteamGridDB API Key** → [https://www.steamgriddb.com/profile/preferences/api](https://www.steamgriddb.com/profile/preferences/api)
3. Paste your keys inside **Settings → API Integrations**, or replace the placeholders below and run:
```bash
mkdir -p ~/.config/vapor && cat <<'EOF' > ~/.config/vapor/config.env
STEAM_API_KEY="YOUR_STEAM_API_KEY"
STEAMGRIDDB_API_KEY="YOUR_STEAMGRIDDB_API_KEY"
EOF
chmod 600 ~/.config/vapor/config.env
```
*(Template also saved in [packaging/config.env.example](packaging/config.env.example).)*

### 3. Optional Helper Tools (Graceful Fallbacks When Missing)

| Tool | What It Unlocks | If Not Installed |
| :--- | :--- | :--- |
| `mpv` (`libmpv.so.2`) | Embedded Store video trailers | Opens trailer in browser |
| `bsdtar` (`libarchive`), `unzip`, or `7z` | Interactive mod archive preview & extraction | Shows toast naming the missing extractor |
| `winetricks` | Direct `Winetricks` GUI for any Proton prefix | Optional (use `Run EXE in Prefix` instead) |
| `zenity` or `kdialog` | Native file picker (`+ Add`, `Run EXE`, custom mod folders) | Manual path input |
| `systemd` + `cgroup v2` + `zram` | ~560 MB `steamwebhelper` proactive RAM reclaim | Standard headless Steam |
| `hyprctl` / `wlr-randr` / `kscreen-doctor` / `xrandr`, `nvidia-smi`, `steamcmd` | Monitor HDR/VRR telemetry & optional CLI Workshop downloads | Sensible defaults / CDP `Sync Workshop` |

---

## Ecosystem & Support Notes

- **Full User Guide & Troubleshooting:** See [docs/GUIDE.md](docs/GUIDE.md) for alt-account Workshop browser rules, Goldberg shim file layout, Non-Steam `setup.exe` workflows, keyboard shortcuts, and `cgroup v2` debugging.
- **Tested Environment:** *Tested daily on Hyprland (Wayland) + NVIDIA. Other compositors (KDE, GNOME, Sway) and X11 have theoretical support via Rune's windowing backend, but are currently community-validated.*
- **Headless Engine Precursor:** Built on the dual-engine architecture proven in [`steam-tui`](https://github.com/jJohn313/steam-tui).

---

## 08 // Support Vapor

<div align="center">

<a href="https://ko-fi.com/jjohn31360024"><img src="docs/screenshots/kofi_card.png" alt="Buy a Reclaimed Megabyte on Ko-fi" width="760"/></a>

</div>

---

## Legal & Trademark Disclaimer

> Not affiliated with or endorsed by Valve Corporation. Steam and the Steam logo are trademarks or registered trademarks of Valve Corporation in the U.S. and/or other countries. All game artwork provided via SteamGridDB and Steam CDN endpoints remains the property of their respective owners.

This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version. See [LICENSE](LICENSE) (`GPL-3.0-or-later`).
