# Steam Rust — Roadmap & Engineering Notes

A lightweight, native Rust/GPU alternative to the Chromium Steam client (~125 MB PSS / ~61 MB Rust heap, zero background bloat when idle).

---

## Completed (Library v1)
- [x] **Full Library Discovery**: Reads all installed + uninstalled owned titles (`libraryfolders.vdf`, `appmanifest_*.acf`, `IPlayerService/GetOwnedGames`), playtime, storage size, and Steam accounts (`loginusers.vdf`).
- [x] **Anti-Clutter Two-Tier GPU UI (Rune)**: Tier 1 split view + Tier 2 Detail view with 60 FPS dt-independent 3-color Matugen Aurora (`96×60`), zero-leak fixed GPU atlas slots (`1280×414` banner, `640×260` logo, `48×48` pooled emblems), single persistent latest-wins art worker + neighbor `±1` prefetch + 4-slot LRU (`<0.5 ms` switches), and single-gesture Tier 1 → Tier 2 transitions.
- [x] **Rich Telemetry**: Live player counts, SteamGridDB heroes & transparent logos (with `hero_1280.jpg` fast disk cache), HowLongToBeat hours, real Steam achievements + global rarity tiers + icons, AreWeAntiCheatYet (weekly auto-sync), and Steam Cloud inspection (`remotecache.vdf` + `cloud_log.txt`).
- [x] **0 MB Goldberg Shim Launcher**: Runs supported games without spawning Steam/Chromium, auto-skips EAC/BattlEye bootstrappers for offline SP, and sets **Direct Goldberg Save Root** (`GseSavePath` → `~/.local/share/Steam/userdata/<uid>` on Linux or `Z:\...\userdata\<uid>` on Proton + synced `configs.user.ini`) so shim & official Steam share one save directory with zero symlinks.
- [x] **Mods & Steam Workshop**: Live Workshop metadata/discovery, toggle/uninstall/install via `steamcmd`, and universal local/Nexus `.disabled/` staging.
- [x] **Standalone Headless Downloads & Installs**: Pure-Rust RFC 6455 CDP controller with live top-bar telemetry (`RegisterForDownloadOverview`: %, MB/s, disk MB/s, ETA, phase), dynamic Pre-Install Drive & Library Picker (`libraryfolders.vdf` + `df -B1`, automatic new `SteamLibrary` creation + `AddInstallFolder`), silent install dispatch (no Steam popup), **post-install manifest re-hydration** (`game_path`, `saves_path`, `storage_gb`, `engine_mode`, `cloud_status`), Safe Uninstall Save-Backup Guard, and automatic Steam shutdown + VRAM reclaim when idle.
- [x] **Steam VDF Write-Back**: Persists per-game Launch Options (`localconfig.vdf`) and Proton compatibility tool (`config.vdf`) directly to Steam.
- [x] **Dynamic Launch Options Walkthrough v2 & Conflict-Aware Toggles (`src/launch_opts.rs`)**:
  - General-purpose Linux rig discovery: multi-desktop display/HDR/VRR (`hyprctl`, `wlr-randr`, `kscreen-doctor`, `xrandr`), Wayland vs X11 session, NVIDIA/AMD/Intel + hybrid multi-GPU, battery/portable detection, `$PATH` wrappers, and **all installed Khronos Vulkan overlay layers** (`/usr/share/vulkan/*_layer.d/*.json`, `~/.local/share/vulkan/*_layer.d/*.json`).
  - Wide per-game discovery: Native Linux vs Proton awareness, 15 proxy DLLs (with stock `bink2w64.dll` guard), 6 mod loaders (BepInEx, MelonLoader, REFramework, Special K, OptiScaler, Script Extenders), 11 engines, 3rd-party launchers, DLSS/FSR/XeSS DLLs, deeper `umu-protonfixes` (`protontricks`, `replace_command`, `disable_esync`/`fsync`), Lutris Installers fallback, PCGamingWiki `{{API}}`/`{{Video}}` capability filtering, Valve Steam Deck Compatibility Report (also refines default 0 MB Shim vs Full Steam routing), ProtonDB tier, and weekly-cached RenoDX HDR mod list.
  - Conflict & goal engine: mutually exclusive options (`GraphicsApi`, `WindowMode`, `DisplayBackend`, `SyncPrimitive`, `FrameLimiter`) collapse into single radio-choice cards and auto-resolve in Tier 2 chips; interactive **Guide Focus** (`Balanced`, `Max FPS`, `Visuals & HDR`, `Low Power`, `Stability`) pivots ordering & recommendations without auto-dumping packs or hiding orthogonal options like HDR; ~75+ curated `TokenDoc` entries with `Why` + `Trade-off` callouts and live draft diagnostics.

---

## Pending Live Verification (At Desk)
- [ ] Run a fresh install from `./target/release/steam-rust` on a secondary drive to confirm: (1) Steam's native Install popup stays hidden, (2) files land in the chosen drive, and (3) `Game Directory` / `Saves & Wine Prefix` / `Steam Cloud Status` populate automatically on completion.
- [ ] Launch a 0 MB Shim game and confirm saves land directly under `~/.local/share/Steam/userdata/<uid>/<appid>/remote/` and are visible to official Steam.
- [ ] Test `✦ Guided Setup` across Unity, Unreal, Source, and modded games.

---

## Future Library Updates
- [ ] **Persist Disabled Launch Chips Across Restarts**: Save toggled-off chips in `~/.config/steam-rust/overrides.tsv` (Steam's `localconfig.vdf` only stores enabled flags, so disabled chips currently persist for the current session only).
- [ ] **Verify Integrity of Game Files**: Trigger Steam file verification (`SteamClient.Apps.VerifyApp`) from Tier 2 Overview with live progress in the top bar.
- [ ] **Move Install Folder**: Relocate an installed game between Steam libraries (`SteamClient.InstallFolder.MoveInstallFolderForApp`) reusing the Drive Picker UI with live transfer progress.
- [ ] **Cloud Conflict Diff Resolver**: Side-by-side timestamp/size comparison when local saves are newer than `remotecache.vdf`, with one-click upload via headless Steam.
- [ ] **Dynamic Collections & Sorting**: Sort by Recent / Playtime / Size / Alphabetical and custom tags.

---

## Upcoming Major Milestones

### Milestone 2 — Minimal Anti-Clutter Store Page (Completed)
- [x] Top navigation switch (`LIBRARY // STORE`) reusing existing Matugen Aurora, fixed-size hero/logo GPU slots (`0 MB` extra) + lazy 4 fixed `300×450` Weekly Deals plate slots (1 atlas page) + lazy 4 fixed `480×270` Dossier Media Slit slots (zero `ImageAtlas` leaks, single persistent Store art worker + `malloc_trim(0)`).
- [x] Smooth continuous 3-stage editorial Landing view with clickable right-edge `01 / 02 / 03` sentinel: **01 Spotlight** (diagonal `108°` scrim + `.clip_fade` hero bleed + `< 1/4 >`), **02 Weekly Deals** (4 staggered 2:3 plates with hover-straightening micro-tilt, sibling dimming, and `< 1–4 / N >` paging), and **03 Live Pulse** (giant concurrent counter + `LIVE PLAYERS | TOP SELLERS | NEW & TRENDING` + ambient hover backdrop).
- [x] 4-Voice Editorial Typography (`Outfit` Display, `Spectral` / `Cormorant Garamond` Serif hooks, `Iosevka` tabular prices & counters, `JetBrainsMono` telemetry) + subtle slanted SVG slash & discount ribbon motifs + purely visual `HIDE OWNED` filter toggle.
- [x] Dedicated **`/` Search**, synced **Steam Wishlist + local Watchlist** (`IWishlistService/GetWishlist/v1/` up to 200 items + `~/.config/steam-rust/watchlist.tsv` with private-profile fallback), **Owned-Game detection** (`IN LIBRARY — OPEN`), and **Archival Dossier** view (`OVERVIEW | MEDIA | PERFORMANCE`, paginated all-screenshots + on-demand full-view lightbox, embedded 720p `libmpv` trailer player with fullscreen expand & instant RAM teardown on exit) with inline ProtonDB / Deck / HLTB / AWACY (status-colored) / RenoDX / DRM & 3rd-party launcher / Historical Low / `$/hr` value / Valve live Deck FPS + Local Rig scaling estimator, and honest **Browser-Only Checkout**.
- [ ] **Native Linux Rune Video Player Migration (Future Upgrade):** Replace the temporary embedded `libmpv` (`dlopen("libmpv.so.2")` + `MPV_RENDER_API_TYPE_SW` in `src/video.rs`) trailer backend with zero-copy native `rune-media::Player` as soon as upstream `anomalyco/rune` ships Linux video backend support (replacing `crates/rune-media/src/video/unsupported.rs`).
- [ ] **Native Valve PC Framerate Telemetry (Future Upgrade):** Replace the temporary Steam Deck → PC GPU/CPU scaling heuristic (`src/perf_est.rs`) with direct crowdsourced desktop PC average FPS & histograms from `IGamePerformanceStatsService/GetGameFrameRateStats/v1/` as soon as Valve publishes non-Deck PC hardware `clusterid`s on that endpoint.

### Milestone 3 — Cross-Platform (Windows Support)
- [ ] Split platform-specific discovery, disk enumeration, and process/shim launching into `src/platform/linux.rs` and `src/platform/windows.rs`.
- [ ] Windows registry/drive discovery (`HKCU\Software\Valve\Steam`, NTFS/ReFS volumes) and native `steam_api64.dll` shim support.

### Milestone 4 — Optional Zero-Steam Downloader (Research)
- [ ] Evaluate an optional pure-Rust Steam CM WebSocket depot downloader (like `DepotDownloader` / `steam-vent`) so downloads can optionally run without launching Valve's headless Steam binary at all.

---

## Engineering Notes & Hard-Won Gotchas (Read Before Editing)

### 1. Memory & GPU Atlas Discipline (Keeping PSS ~125 MB)
- **Rune `ImageAtlas` leaks pages on new IDs or size changes:** In `rune/crates/rune/src/image/pixels.rs`, calling `Pixels::new()` per item or calling `.set(w, h, ...)` with changing dimensions pushes a brand-new `ImagePage` that is never freed. **Rule:** Always reuse fixed-size `Pixels` slots in-place (`active_banner` = `1280×414`, `active_logo` = `640×260` on a transparent canvas + `active_logo_visible: bool`, `ach_emblem_pool` = `48×48`, Aurora = `96×60`). Apply this exact same rule when building Store cards/thumbnails!
- **Never `std::thread::spawn` per UI click for image decoding:** Rapid scrolling with `std::thread::spawn` caused glibc to allocate six 64 MB per-thread `malloc` arenas (`+178 MB` unreturned RSS). **Rule:** Route all image/art decoding through the single persistent latest-wins worker (`spawn_single_art_worker` in `src/model.rs`) and call `art::release_freed_heap_to_os()` (`malloc_trim(0)`) after large decodes.
- **Always benchmark & run `--release`:** `target/debug/steam-rust` maps `+60 MB` of debug symbols and decodes PNGs ~15× slower. Raw `RSS` (~235 MB) includes ~135 MB of shared NVIDIA Vulkan `.so`s; measure `Pss` + `Anonymous` in `/proc/<pid>/smaps_rollup` for true footprint.
- **Pre-resized fast disk cache (`hero_1280.jpg`):** SteamGridDB PNGs are often 4–5.4 MB 4K files. Always deliver decoded pixels to the UI *before* writing `hero_1280.jpg` so disk writes never delay display, and invalidate `hero_1280.jpg` whenever new SteamGridDB/CDN art is downloaded.

### 2. Rune UI & Motion Rules
- **Never put `.matched(id)` on a full-window background:** Rune lifts `.matched(...)` elements into an unclipped top-most overlay layer (`Launches::unclip`) until the spring settles — putting it on `hero_bg` covers the entire `tier2-fg` UI until landing, causing a rigid two-stage pop. Use synchronized `Transition` + critically damped `Spring::from_motion(0.26, 0.0)` instead.
- **Frame-paced timers (zero Aurora stutter):** Never reset a fixed `wake_after(N)` on mouse/hover polls. In `src/main.rs` (`on_poll`), compute exact remaining ms until `last_aurora_t + 0.0166` (~60 FPS) and use dt-independent exponential smoothing (`1 - e^(-10·dt)`) in `tick()`.
- **Overflow & scroll hygiene:** Rune `ScrollSpec` takes `ScrollSpec { stick_bottom: false }` (no `Default`). Bound modal lists with `.max_h(...)` + `.scroll(...)`, and wrap long monospace previews inside `el().w_full().clip_rounded(...).child(text(...).w_full().wrap())`.

### 3. Headless Steam CDP Protocol (`src/steam.rs`)
- **Newline escaping in `cdp_eval_shared`:** Must escape `\n` → `\\n` (never `" "` — otherwise any `//` comment comments out the rest of the JS!). Avoid `//` comments inside CDP JS strings anyway.
- **Cold-start readiness:** Always wait for `SharedJSContext` AND `appStore.allApps.length > 0` before dispatching downloads/installs.
- **Required `'0'` `clientid`:** `SteamClient.Downloads.QueueAppUpdate(appid, '0')`, `ResumeAppUpdate(appid, '0')`, and `InstallApp(appid, '0')` require `'0'` as the 2nd arg.
- **Exact Valve `k_EInstallMgrState` enum (verified in `~/.local/share/Steam/steamui/library.js`):** `0 = None`, `7 = ShowConfig`, `8 = ShowEULAs`, `9 = CreateApps`.
- **Silent installs (no Steam popup):** Call `SteamClient.InstallFolder.AddInstallFolder` / `SetDefaultInstallFolder(idx)`, suppress `manager.BShowDiskSettingsForInstall` and `BShowDeckCompatForInstall` (restoring in `finally`), wrap `manager.StartRequestedInstall` to invoke `SteamClient.Installs.SetInstallFolder(idx)` before continuing, and never fall back to `steam://install/<appid>`.
- **Live download telemetry:** Steam does not continuously flush `BytesDownloaded` to `appmanifest_*.acf` mid-download — poll `SteamClient.Downloads.RegisterForDownloadOverview` via CDP on a non-blocking 1s worker.
- **Clean stderr:** Always pass `-fsSL` + `.stderr(Stdio::null())` on `curl` calls.

### 4. Upstream API & Linux Discovery Rules (`src/launch_opts.rs`, `src/steam.rs`)
- **Goldberg (`gbe_fork`) saves:** Both `steamclient64.dll` and `x64/steamclient.so` natively honor `GseSavePath`; pass Linux path for ELF or `Z:\...` for Proton.
- **PCGamingWiki:** `action=cargoquery` is permission-blocked publicly. Use `action=parse&page=<Title>&redirects=1&prop=wikitext&format=json` with `action=opensearch` fallback, track `===Section Headings===`, and only treat uppercase / `mesa_*` `KEY=VAL` spans as Linux env vars (filtering out lowercase game INI keys).
- **`umu-protonfixes`:** Raw GitHub files can be 1-line Git symlinks (e.g. `377160.py` → `22330.py`); always follow `.py` symlinks up to 3 hops and parse both `"""docstrings"""` and `# comments`.
- **Vulkan layers:** Auto-discover installed overlays from Khronos JSON manifests (`/usr/share/vulkan/*_layer.d/*.json`, `~/.local/share/vulkan/*_layer.d/*.json`) rather than hardcoding tool lists.
- **Drive picker:** Filter auto-suggested `+ CREATE LIBRARY` mounts to local block filesystems (`btrfs`, `ext4`, `xfs`, `ntfs`, `ntfs3`, `zfs`, etc.) so NFS/FUSE NAS mounts don't clutter local game installs.

### 5. Repo Hygiene
- Never commit `.env` or editor swap files (`*.kate-swp`); secrets live in `~/.config/steam-rust/config.env` (`chmod 600`).
- Dual-push every finished commit via `git push origin main` (configured for both GitHub and Forgejo `git.lan`).
- Always inspect headless `--snap` PNGs visually after UI changes.
