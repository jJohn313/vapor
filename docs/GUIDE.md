# Vapor — User Guide & Practical Workflows

Everything you need to get the most out of **Vapor** (multi-account switching, browser Workshop gotchas, 0 MB Goldberg Shim setup, local/archive modding, Non-Steam Proton prefixes, and troubleshooting).

---

## Contents
1. [Multi-Account Setup & Workshop Sync Gotchas](#1-multi-account-setup--workshop-sync-gotchas)
2. [0 MB Offline Shim vs. Play (Steam) & Shared Saves](#2-0-mb-offline-shim-vs-play-steam--shared-saves)
3. [4-Layer Mod Manager & Archive Staging](#3-4-layer-mod-manager--archive-staging)
4. [Non-Steam Games & Windows Installers (`setup.exe`)](#4-non-steam-games--windows-installers-setupexe)
5. [Guided Launch Options (`✦ Guided Setup`)](#5-guided-launch-options--guided-setup)
6. [Keyboard Shortcuts](#6-keyboard-shortcuts)
7. [Paths, Backups & Troubleshooting](#7-paths-backups--troubleshooting)

---

## 1. Multi-Account Setup & Workshop Sync Gotchas

Vapor merges owned & installed games across all linked Steam accounts (`loginusers.vdf`) into one library.

### Linking Accounts Correctly
1. Open the **Accounts / Settings** pill in the top-left of the Library.
2. Click **`+ Sign In via Official Steam`** (first account) or **`+ Link Alt Account`** (additional accounts).
3. **Always check `"Remember me"`** when signing in — Vapor needs the saved refresh token (`Auto-Switch Ready` green badge) to switch accounts silently later.
4. Close Steam completely when finished:
   - On **Hyprland**, closing the Steam window is detected automatically.
   - On **KDE / GNOME / Sway / X11**, Steam often minimizes to the system tray instead of exiting — right-click the tray icon and choose **`Steam → Exit`** so Vapor finishes snapshotting the account and restores your Primary account.

### Crucial: Browser Account for Alt-Account Workshop Mods
Vapor never embeds a Steam login browser. When you click **`Browse Steam Workshop ↗`** on a game owned by an alt account, it opens in **your default web browser**:
- **Make sure your web browser is signed into the alt account that owns that game** before clicking **Subscribe** on Workshop items.
- Once subscribed in the browser, click **`Sync Workshop`** inside Vapor. Vapor automatically shuts down any idle Steam, switches `AutoLoginUser` + `MostRecent` to the owning alt account, pulls the newly subscribed Workshop items, restores your Primary account, and shuts Steam down (`0 MB`).

### Cross-Account Download Queue Guard
Headless Steam can only be logged into one Steam account at a time:
- If an install or update is actively downloading for **Account A**, Vapor blocks **`Play (Steam)`** for a game owned by **Account B** until Account A's download finishes or is paused.
- **`Play (Shim · Offline)`** does not use Steam at all, so it works immediately even mid-download on another account.

---

## 2. 0 MB Offline Shim vs. `Play (Steam)` & Shared Saves

Vapor gives supported games two launch buttons on Tier 2:

| Button | How It Runs | Best For |
| :--- | :--- | :--- |
| **`Play (Shim)`** / **`Play (Shim · Offline)`** | Direct Proton / Native launch using your Goldberg (`gbe_fork`) libs (**0 MB** Steam overhead) | Offline single-player games, alt-account single-player, skipping EAC/BattlEye bootstrappers offline |
| **`Play (Steam)`** | Wakes minimal headless Steam under `cgroup v2` (`memory.reclaim` on `steamwebhelper`) and shuts it down on game exit | VAC / online multiplayer, Denuvo / SteamStub / external DRM, or games without Goldberg libs |

### Setting Up the 0 MB Shim
Vapor ships **zero** proprietary Valve binaries and **zero** DRM-bypass tooling. To enable `Play (Shim)` for legitimately owned offline copies, place your own `gbe_fork` build under `~/.local/share/vapor/shim/`:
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
- **Unified Saves (`GseSavePath`):** Vapor automatically points Goldberg's `GseSavePath` straight at `~/.local/share/Steam/userdata/<uid>` (or `Z:\...\userdata/<uid>` under Proton) and syncs `settings/configs.user.ini` with the owning account's persona name and `SteamID64`. Saves created in `Play (Shim)` and `Play (Steam)` stay in the exact same directory.
- **Switching Back to Official Steam:** Whenever you launch via `Play (Steam)` after a Shim run, Vapor automatically restores the original Valve `steamclient*.dll` backups (`*.vapor-orig`) inside the Proton prefix.
- **Uninstall Save Backup Guard:** Uninstalling a game from Tier 2 prompts you to snapshot local saves first into `~/Backups/vapor-saves/<appid>_<title>_<ts>.tar.gz`.

---

## 3. 4-Layer Mod Manager & Archive Staging

Open any game's **Mods / Workshop** tab in Tier 2 to manage both Steam Workshop items and local mods side by side:

1. **Curated Multi-Root Profiles:** Built-in folder maps for multi-root AAA games (e.g., Cyberpunk 2077 across `archive/pc/mod`, `r6/scripts`, `r6/tweaks`, `red4ext/plugins`, `bin/x64/plugins/cyber_engine_tweaks/mods`, and `mods`; Baldur's Gate 3; Skyrim/Fallout; Witcher 3).
2. **Thunderstore Ecosystem Profiles:** Cached Thunderstore schema matching.
3. **Engine / Loader Auto-Detection:** Scans for Unreal (`~mods` / `UE4SS`), Unity (`BepInEx` / `MelonLoader`), Creation Engine, and RE Engine.
4. **Custom Folders (`+ Folder`):** Add any extra folder per game (saved in `~/.config/vapor/mod_roots.tsv`).

### Installing & Toggling Mods Safely
- **`+ Install Archive`:** Accepts `.zip`, `.7z`, `.rar`, and `.tar.*` (requires `bsdtar`, `unzip`, or `7z`). Vapor inspects the inner folder layout, matches it to the right mod root, unpacks into `~/.local/share/vapor/mod_staging/<appid>/`, and deploys via hardlinks.
- **On/Off Toggles:** Toggling a mod off moves it cleanly into a sibling `.disabled/` directory (`0` file copying, completely non-destructive). Toggling it back on moves it straight back.

---

## 4. Non-Steam Games & Windows Installers (`setup.exe`)

- **Auto-Imported Shortcuts:** Existing Steam `userdata/<uid>/config/shortcuts.vdf` entries appear automatically with their configured compatibility tool, prefix, and artwork.
- **Adding a Standalone Game or Installer (`+ Add`):**
  1. Choose an `.exe` / `setup.exe` / Linux binary, title, and Proton or Native runtime.
  2. Vapor creates an isolated prefix at `~/.local/share/vapor/prefixes/<id>/` and persists the entry in `~/.config/vapor/non_steam.tsv`.
  3. If you added a `setup.exe` installer and clicked **`Add & Launch Now`**, run through the installer normally, then open the game's Tier 2 page:
     - Use **`Run EXE in Prefix`** to run patchers, mod installers, or redistributables inside that same prefix.
     - Point the entry's executable path to the newly installed game binary for 1-click **`Play (Proton)`**.

---

## 5. Guided Launch Options (`✦ Guided Setup`)

Click **`+ Guided Setup`** on Tier 2 to inspect:
- Active monitor HDR, VRR, resolution, and refresh rate (`hyprctl`, `wlr-randr`, `kscreen-doctor`, `xrandr`)
- GPU vendor/VRAM & installed wrappers (`gamemoderun`, `gamescope`, `mangohud`) and Khronos Vulkan layers
- Local mod loaders / proxy DLLs (e.g., `dinput8.dll`, `dxgi.dll`, `version.dll`)
- Community intelligence (`umu-protonfixes`, Lutris, PCGamingWiki, Valve Deck Compat, ProtonDB, RenoDX HDR)

Choose a **Guide Focus** (`Balanced`, `Max FPS`, `Visuals & HDR`, `Low Power`, or `Stability`) and click **`Apply & Save to Steam`** — Vapor writes directly to Steam's `localconfig.vdf` (backing up `.bak` first) so official Steam launches obey your changes too.

> **Known `v1.0` caveat:** Toggling an individual detected chip *off* applies for the active session; persisting toggled-off chips across restarts is planned for post-`1.0`.

---

## 6. Keyboard Shortcuts

| Context | Key | Action |
| :--- | :--- | :--- |
| **Library (Tier 1)** | `↑` / `↓` | Move game selection |
| **Library (Tier 1)** | `Enter` | Open Tier 2 game page |
| **Tier 2 / Modals** | `Esc` | Close active modal or return to Tier 1 |
| **Store** | `/` | Focus Store catalog search |
| **Store Landing** | `←` / `→` | Cycle Spotlight carousel |
| **Store Dossier** | `Space` / `M` | Play/Pause or Mute embedded `libmpv` trailer |
| **Store Dossier** | `←` / `→` | Step media lightbox or seek fullscreen trailer (`±5s`) |

---

## 7. Paths, Backups & Troubleshooting

### XDG Files & Directories
- **Config & API Keys:** `~/.config/vapor/` (`config.env` at `chmod 600`, `overrides.tsv`, `watchlist.tsv`, `non_steam.tsv`, `mod_roots.tsv`, `primary_account.txt`)
- **Caches:** `~/.cache/vapor/` (`art/`, `store_art/`, `ach_icons/`, `hltb/`, `deck_compat/`, `launch_hints_v5/`, `awacy.json`, `logs/game_<appid>.log`)
- **Data, Shim & Prefixes:** `~/.local/share/vapor/` (`shim/`, `mod_staging/`, `prefixes/`)
- **Save Backups:** `~/Backups/vapor-saves/`

### Common Troubleshooting
- **Headless Steam / `cgroup v2` logs:** Watch `journalctl --user -u vapor-backend -f` while running `Sync Workshop` or a download.
- **No Steam binary wrappers:** Vapor checks `/usr/bin/steam`, `/usr/games/steam`, `/run/current-system/sw/bin/steam`, and `/usr/local/bin/steam` *before* `$PATH` so user wrapper scripts don't break `systemd` process tracking.
- **No `libmpv` or file picker installed:** Everything degrades cleanly (trailers open in your browser; file dialogs fall back to text input). Check **Settings → System Readiness** to see green/amber tool status at a glance.
- **Store Purchases:** Clicking buy opens Valve's official checkout in your web browser — Vapor never touches payment details or Steam passwords.
