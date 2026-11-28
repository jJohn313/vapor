# Steam Rust — Roadmap & Engineering Notes

A lightweight, **Linux-native** Rust/GPU alternative to the Chromium Steam client (~125 MB PSS / ~61 MB Rust heap, **0 MB** background Steam bloat when idle).

> **Product Scope:** Linux-only (`v1.0.0` target). No Windows port is planned.

---

## Completed

### Core Library, Launch & Telemetry (Library v1)
- [x] **Full Library Discovery**: Reads all installed + uninstalled owned titles (`libraryfolders.vdf`, `appmanifest_*.acf`, `IPlayerService/GetOwnedGames`), playtime, storage size, and Steam accounts (`loginusers.vdf`).
- [x] **Anti-Clutter Two-Tier GPU UI (Rune)**: Tier 1 split view + Tier 2 Detail view with 60 FPS dt-independent 3-color Matugen Aurora (`96×60`), zero-leak fixed GPU atlas slots (`1280×414` banner, `640×260` logo, `48×48` pooled emblems), single persistent latest-wins art worker + neighbor `±1` prefetch + 4-slot LRU (`<0.5 ms` switches), responsive 16:9 & 21:9 stages, and smooth transitions.
- [x] **Rich Telemetry & Achievements**: Live player counts, SteamGridDB heroes & transparent logos (with `hero_1280.jpg` fast disk cache), HowLongToBeat hours, real Steam achievements (accurate Valve BVDF `0x03` float + child-key bit-index decoding, 64-slot sliding-window CDN emblems, uniform glass cards), AreWeAntiCheatYet (weekly auto-sync), offline DLC ownership (`packageinfo.vdf`/`appinfo.vdf`, `HIDE OWNED`, Tier 2 DLC toggle), and Steam Cloud inspection (`remotecache.vdf` + `cloud_log.txt`).
- [x] **0 MB Goldberg Shim Launcher**: Runs supported games without spawning Steam/Chromium, guards native Linux VAC/anti-cheat games from Proton overrides, auto-skips EAC/BattlEye bootstrappers for offline SP, and sets **Direct Goldberg Save Root** (`GseSavePath` → `~/.local/share/Steam/userdata/<uid>` on Linux or `Z:\...\userdata/<uid>` on Proton + synced `configs.user.ini`) so shim & official Steam share one save directory.
- [x] **4-Layer Multi-Root Mod Manager & Headless Workshop Sync (`src/mod_manager.rs`)**:
  - 4-layer resolver: Curated AAA manifest + Thunderstore `ecosystem-schema` JSON cache + Engine/Loader auto-detection (Unreal `~mods`/UE4SS, Unity BepInEx/MelonLoader, Creation Engine, RE Engine) + custom folders.
  - `.zip`/`.7z` archive tree sniffing + MO2/Limo-style hardlink staging (`~/.local/share/steam-rust/mod_staging/<appid>/`), `.disabled/` toggle staging, borderless per-location filter tabs, live mod search, and `RECENT | A–Z | Z–A` sort.
  - 1-click **`Sync Workshop`** via headless cgroup-reclaimed Steam (`sync_workshop_subscriptions_headless`) with live progress & alt-account switching.
- [x] **Unified Multi-Account Library & Redesigned Accounts Modal**:
  - Multi-account library merge & ownership resolution (Primary + linked alts), `Account: <Alt>` badges, Option A alt-ID shim (`SteamID` + `GseSavePath` matched to owning account), and `+ Link Alt Account` flow.
  - Silent auto-switch (`~/.steam/registry.vdf` + `loginusers.vdf` `MostRecent`/`AutoLogin`) + Primary-restore across **Install / Update**, **Sync Workshop**, cross-account download queue handoffs, and `Play (Steam)` collision guard.
- [x] **Standalone Headless Downloads, `cgroup v2` Reclaim & CDN Switcher**:
  - Pure-Rust RFC 6455 CDP controller with live top-bar telemetry (`RegisterForDownloadOverview`: %, MB/s, disk MB/s, ETA, phase), dynamic Pre-Install Drive & Library Picker (`libraryfolders.vdf` + `df -B1`, automatic `SteamLibrary` creation + `AddInstallFolder`), silent install dispatch, post-install manifest re-hydration, and Safe Uninstall Save-Backup Guard.
  - **`cgroup v2` Isolation (`steam-rust-backend.service`)**: Splits `core/` and `webhelper/` (`cpu.weight = 10`) with one-shot proactive `memory.reclaim` into `zram0` (+8s second pass for late CEF renderers), freeing ~560 MB without throttling active games/downloads, plus automatic Steam shutdown when idle.
  - **Live Download Region (CDN) Switcher**: Pure protobuf+base64 setting `8009` via `SteamClient.Settings.SetSetting` + globe pill on the Download Top Bar (changes CDN mid-session with zero Steam restart).
- [x] **Non-Steam Games & Proton Installers**:
  - Auto-imports existing Steam binary `userdata/<uid>/config/shortcuts.vdf` shortcuts (prefixes, compat tools, custom grid art).
  - **`+ Add` Non-Steam Game / Proton Installer** modal (`~/.config/steam-rust/non_steam.tsv`, isolated Wine/Proton prefixes in `~/.local/share/steam-rust/prefixes/<id>/`), 0 MB Proton/Native execution, **`Run EXE in Prefix`** button (for installers, patchers, redistributables), `Remove from Library`, and SteamGridDB title lookup.
- [x] **Dynamic Launch Options Walkthrough v2 (`src/launch_opts.rs`)**:
  - Multi-desktop display/HDR/VRR (`hyprctl`, `wlr-randr`, `kscreen-doctor`, `xrandr`), Wayland/X11, GPU/battery detection, `$PATH` wrappers, and Khronos Vulkan overlay layer discovery.
  - Native/Proton awareness, 15 proxy DLLs (stock `bink2w64.dll` guard), 6 mod loaders, 11 engines, `umu-protonfixes` (symlink-aware), Lutris fallback, PCGamingWiki (`{{API}}`/`{{Video}}`, `hdr=limited`→Native HDR), Valve Deck Compat, ProtonDB, and RenoDX HDR list.
  - Mutually exclusive radio groups (`GraphicsApi`, `WindowMode`, `DisplayBackend`, `SyncPrimitive`, `FrameLimiter`), **Guide Focus** (`Balanced`, `Max FPS`, `Visuals & HDR`, `Low Power`, `Stability`), ~75+ curated `TokenDoc` entries, and `localconfig.vdf`/`config.vdf` write-back.
- [x] **Minimal Anti-Clutter Store Page (Milestone 2)**:
  - Smooth 3-stage editorial Landing (`01 Spotlight`, `02 Weekly Deals`, `03 Live Pulse` with `100→60` `TOP SPECIALS` & `DEEPEST %` tabs), `HIDE OWNED`, dedicated `/` Search, synced **Steam Wishlist + local Watchlist**, and **Archival Dossier** (`OVERVIEW | MEDIA | PERFORMANCE`, lightbox, isolated `libmpv` trailer player, Valve Deck FPS + Local Rig estimator, honest Browser-Only Checkout).
- [x] **Linux Desktop Packaging & Readiness Baseline**:
  - Forged Copper Crank SVG icon, XDG `.desktop` entry, `install.sh` / `uninstall.sh`, distro-agnostic `find_steam_binary()` (system paths checked before `$PATH`), portable unit tests (`22/22` passing, `0` warnings), and **System Readiness** chip strip in Settings.

---

## Pending Live Verification (At Desk)
- [ ] **Alt-Account Workshop Sync (`1c2bc77`)**: Relaunch release binary and run `Sync Workshop` on S.T.A.L.K.E.R. 2 (`AppID 1643320`, owned by alt `yj1hg5gz9db4`) while watching `journalctl --user -u steam-rust-backend -f` to verify `/usr/bin/steam` stays online past 4s and pulls subscribed Workshop mods into `/mnt/nvme_crucial/SteamLibrary/steamapps/workshop/content/1643320`. (Also toggle/clean the 101 1-year-old leftover Nexus `.pak`/`UE4SS` mods before launching v2.0+.)
- [ ] **Fresh Secondary-Drive Install**: Confirm (1) Steam's native Install popup stays hidden, (2) files land on the chosen drive, and (3) `Game Directory` / `Saves & Wine Prefix` / `Steam Cloud Status` auto-populate.
- [ ] **0 MB Shim Save Continuity**: Launch a 0 MB Shim game and confirm saves land directly under `~/.local/share/Steam/userdata/<uid>/<appid>/remote/` and are visible to official Steam.
- [ ] **`✦ Guided Setup` Sweep**: Smoke-test across Unity, Unreal, Source, and modded games.

---

## Remaining Work for `v1.0.0` (See [RELEASEREADINESS.md](file:///home/john/1_Projects/steam-rust/RELEASEREADINESS.md) for full checklist)
- [ ] **Unblock External `cargo build` (`../rune` dependency)**: Upstream/push local uncommitted Rune patches (`~/1_Projects/rune` on `dev`: 11 modified files across `image.rs`, `overlay*`, `layer_shell.rs`, `backdrop_blur.rs`, `window*`) or vendor/submodule `rune`, then switch `Cargo.toml` from `../rune/...` paths to a pinned Git revision so anyone (and AUR `makepkg`) can build cleanly.
- [ ] **License & Valve Branding Decision**:
  - Choose and commit `LICENSE`: **`GPL-3.0-or-later`** (OSI copyleft — blocks proprietary/closed-source forks, distro/AUR standard) vs **`PolyForm Noncommercial 1.0.0`** (legally bans commercial use; OK for GitHub + AUR).
  - Decide whether to keep `Steam Rust` + prominent *"Unofficial, unaffiliated community project. Steam is a trademark of Valve Corporation."* disclaimer or rebrand cleanly (e.g. `Crank`) before public launch.
- [ ] **Code & UX Polish**:
  - **Clean Legacy `steam_tui` Fallbacks** (`~/.cache/steam_tui`, `~/.config/steam_tui`, `~/.local/share/steam_tui/shim` in `src/steam.rs`) — audit or drop before public release.
  - **0 MB Shim Missing Notice**: Surface a clearer setup hint when falling back to headless Steam because Goldberg binaries aren't placed in `~/.local/share/steam-rust/shim/`.
  - **Non-Hyprland Sign-In Tray Hint**: Mention in the Steam sign-in toast that on KDE/GNOME/Sway users should fully quit Steam from the tray (`Steam -> Exit`) rather than just minimizing its window.
  - **AMD / Intel VRAM Telemetry Check**: Verify `lspci` / sysfs VRAM fallback on non-NVIDIA GPUs (`src/perf_est.rs` / `src/launch_opts.rs`).
- [ ] **Documentation & Distribution**:
  - Rewrite [README.md](file:///home/john/1_Projects/steam-rust/README.md) with accurate features, fresh screenshots, runtime dependency table, optional Goldberg user-setup instructions (zero binaries bundled), and install commands.
  - Bump `Cargo.toml` to `1.0.0`, add an Arch AUR `PKGBUILD` + GitHub Release binary/tarball, and run the clean-`HOME`, missing-optional-tool, multi-compositor (X11 / `cage` / `gamescope` / Ubuntu+Fedora `distrobox`), and `--snap` visual test matrix.

---

## Future Post-1.0 Updates & Research
- [ ] **Persist Disabled Launch Chips Across Restarts**: Save toggled-off chips in `~/.config/steam-rust/overrides.tsv` (`localconfig.vdf` only stores enabled flags, so disabled chips currently last for the active session only).
- [ ] **Non-Steam Installer -> Game EXE Handoff**: After `Add & Launch Now` runs a `setup.exe` inside an isolated prefix, scan newly created `.exe` files inside `pfx/drive_c` so the user can 1-click promote the installed game binary as the entry's main executable.
- [ ] **Verify Integrity of Game Files**: Trigger Steam file verification (`SteamClient.Apps.VerifyApp`) from Tier 2 Overview with live top-bar progress.
- [ ] **Move Install Folder**: Relocate an installed game between Steam libraries (`SteamClient.InstallFolder.MoveInstallFolderForApp`) reusing the Drive Picker UI.
- [ ] **Cloud Conflict Diff Resolver**: Side-by-side timestamp/size comparison when local saves are newer than `remotecache.vdf`, with one-click upload via headless Steam.
- [ ] **Dynamic Collections & Sorting**: Sort by Recent / Playtime / Size / Alphabetical and custom tags.
- [ ] **Native Linux `rune-media::Player` Migration**: Replace temporary `dlopen("libmpv.so.2")` (`src/video.rs`) once upstream `anomalyco/rune` ships Linux video backend support.
- [ ] **Native Valve PC Framerate Telemetry**: Replace Deck → PC hardware scaling heuristic (`src/perf_est.rs`) once Valve publishes desktop PC `clusterid`s on `IGamePerformanceStatsService/GetGameFrameRateStats/v1/`.
- [ ] **Optional Zero-Steam CM Downloader (Research)**: Evaluate a pure-Rust Steam CM WebSocket depot downloader (`steam-vent` / `DepotDownloader` protocol) so downloads can optionally run without launching Valve's headless Steam binary at all.

---

## Engineering Notes & Hard-Won Gotchas (Read Before Editing)

### 1. Memory & GPU Atlas Discipline (Keeping PSS ~125 MB)
- **Rune `ImageAtlas` leaks pages on new IDs or size changes:** Calling `Pixels::new()` per item or `.set(w, h, ...)` with changing dimensions pushes an unfreed `ImagePage`. **Rule:** Always reuse fixed-size `Pixels` slots in-place (`active_banner` = `1280×414`, `active_logo` = `640×260` + `active_logo_visible`, `ach_emblem_pool` = `64×48×48`, Aurora = `96×60`, Store plates/slits).
- **Never `std::thread::spawn` per UI click for image decoding:** Causes glibc 64 MB per-thread `malloc` arena bloat. **Rule:** Route all decoding through `spawn_single_art_worker` (`src/model.rs`) and call `art::release_freed_heap_to_os()` (`malloc_trim(0)`).
- **Always benchmark & run `--release`:** Debug builds map `+60 MB` symbols and decode PNGs ~15× slower; measure `Pss` + `Anonymous` in `/proc/<pid>/smaps_rollup`.
- **Pre-resized fast disk cache (`hero_1280.jpg`):** Deliver decoded pixels to the UI *before* writing `hero_1280.jpg`, and invalidate on fresh art downloads.

### 2. Rune UI & Motion Rules
- **Never put `.matched(id)` on a full-window background:** Rune lifts `.matched(...)` into an unclipped top overlay (`Launches::unclip`). Use synchronized `Transition` + `Spring::from_motion(0.26, 0.0)`.
- **Frame-paced timers:** Compute exact ms until `last_aurora_t + 0.0166` in `on_poll` and use `1 - e^(-10·dt)` smoothing in `tick()`.
- **Overflow & scroll hygiene:** `ScrollSpec { stick_bottom: false }` (no `Default`); bound modal lists with `.max_h(...)` + `.scroll(...)` and wrap long paths with `.w_full().wrap()`.

### 3. Headless Steam CDP Protocol & Wrapper Trap (`src/steam.rs`)
- **System `steam` binary MUST beat `$PATH` (`find_steam_binary`):** Checking `$PATH` first can pick up user wrappers like `~/.local/bin/steam` (`steam-tui`), which spawn a side daemon and exit `0` as `steam-rust-backend.service`'s main PID — triggering `systemd` `KillMode=control-group` to `SIGTERM` headless Steam in ~4s! Always check `/usr/bin/steam`, `/usr/games/steam`, `/run/current-system/sw/bin/steam` first.
- **Newline escaping in `cdp_eval_shared`:** Escape `\n` → `\\n` (never `" "` — avoids breaking `//` comments); prefer no `//` comments inside CDP JS.
- **Cold-start readiness:** Wait for `SharedJSContext` AND `appStore.allApps.length > 0` before dispatching downloads/Workshop sync.
- **Exact SteamClient arities (verified in `~/.local/share/Steam/steamui/sp.js`):**
  - `SteamClient.Downloads.EnableAllDownloads(true, '0')` requires **2 arguments** (wrapped in its own `try/catch`).
  - `QueueAppUpdate(appid, '0')`, `ResumeAppUpdate(appid, '0')`, and `InstallApp(appid, '0')` require `'0'` as 2nd arg.
- **Exact `k_EInstallMgrState` (`library.js`):** `0 = None`, `7 = ShowConfig`, `8 = ShowEULAs`, `9 = CreateApps`.
- **Silent installs:** Use `AddInstallFolder`/`SetDefaultInstallFolder`, suppress `BShowDiskSettingsForInstall` & `BShowDeckCompatForInstall`, wrap `StartRequestedInstall`, and never fall back to `steam://install/<appid>`.
- **Multi-account `MostRecent`/`AutoLogin` parity:** When switching accounts on disk, patch `AutoLoginUser` (`~/.steam/registry.vdf`) AND `MostRecent`/`AutoLogin`/`AllowAutoLogin` (`loginusers.vdf`), and never bleed global `config.vdf` `CompatToolMapping` or shared `packageinfo.vdf` ownership across non-`most_recent` accounts.
- **Live telemetry:** Poll `RegisterForDownloadOverview` via CDP (`appmanifest_*.acf` lags mid-download) and pass `-fsSL` + `Stdio::null()` on `curl`.

### 4. Upstream API & Linux Discovery Rules (`src/launch_opts.rs`, `src/steam.rs`)
- **Goldberg (`gbe_fork`) saves:** Both `steamclient64.dll` and `x64/steamclient.so` honor `GseSavePath`; match `SteamID` to the owning account (`Option A` alt-ID shim).
- **PCGamingWiki:** Use `action=parse&page=<Title>&redirects=1&prop=wikitext&format=json` (`cargoquery` is blocked), track `===Sections===`, and treat `hdr=limited` as Native HDR.
- **`umu-protonfixes`:** Follow 1-line Git `.py` symlinks up to 3 hops; parse both docstrings and `#` comments.
- **Vulkan layers & drives:** Discover overlays dynamically from Khronos JSON manifests; filter `+ CREATE LIBRARY` suggestions to local block filesystems (`btrfs`, `ext4`, `xfs`, `ntfs`, `ntfs3`, `zfs`).

### 5. Repo Hygiene
- Never commit `.env` or editor swap files (`*.kate-swp`); secrets live in `~/.config/steam-rust/config.env` (`chmod 600`).
- Dual-push every finished commit to both `origin` (GitHub) and `forgejo` (`git.lan`).
- Inspect headless `--snap` PNGs visually at `1920×1080` and `2560×1080` after UI changes.
