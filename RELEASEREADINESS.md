# Steam Rust — `v1.0.0` Linux Release Readiness

**Baseline Commit:** `1c2bc77` (`main`, dual-pushed to GitHub `origin` and `forgejo`)  
**Scope:** Linux-native only (no Windows port planned)  
**Test Baseline:** `22/22` unit tests passing (`3` ignored live benchmarks), `0` compiler warnings (`cargo build --release` w/ thin LTO)

---

## 1. Completed Release-Readiness Work

### Portability & Binary/Runtime Discovery
- [x] **Distro-agnostic Steam binary resolution (`find_steam_binary()`, `1cd0a11` + `1c2bc77`)**: Checks `/usr/bin/steam`, `/usr/games/steam` (Debian/Ubuntu), `/run/current-system/sw/bin/steam` (NixOS), `/usr/local/bin/steam`, then `$PATH`, eliminating all hardcoded `/usr/bin/steam` call sites and preventing user wrapper scripts (e.g. `~/.local/bin/steam`) from shadowing systemd's main PID.
- [x] **Zero dynamic C++ GUI/media bloat (`ldd`)**: Release binary links only `libc.so.6`, `libm.so.6`, `libgcc_s.so.1`, and `ld-linux-x86-64.so.2`. Embedded trailers load `libmpv.so.2` / `libmpv.so` on demand via `dlopen` and degrade cleanly to browser when absent.
- [x] **Multi-compositor display telemetry (`src/launch_opts.rs`)**: Supports Hyprland (`hyprctl`), generic wlroots (`wlr-randr`), KDE Plasma (`kscreen-doctor`), and X11 (`xrandr`), plus Khronos Vulkan layer auto-discovery.
- [x] **Local filesystem guard on Drive Picker**: Filters `+ CREATE LIBRARY` suggestions to real local block filesystems (`btrfs`, `ext4`, `xfs`, `ntfs3`, `zfs`, etc.) so NAS/FUSE mounts are excluded.
- [x] **Portable unit tests (`1cd0a11`)**: Removed hardcoded `/home/john` paths in `src/main.rs` (`22/22` tests pass on any Linux user/machine).

### First-Run UX, Desktop Integration & Safety
- [x] **System Readiness strip in Settings (`1cd0a11`)**: Displays live green/amber availability chips for `Steam`, `0 MB Shim`, `libmpv`, `Archives` (`bsdtar`/`unzip`/`7z`), `Picker` (`zenity`/`kdialog`), and `cgroup v2`.
- [x] **Desktop Packaging Assets (`46849b3`)**: Added Forged Copper Crank SVG icon (`assets/steam-rust.svg`), XDG entry (`assets/steam-rust.desktop`), `install.sh` (`--dev` / `--no-build`), and `uninstall.sh`.
- [x] **Headless `cgroup v2` isolation & reclaim (`5e4d171`, `dd85658`)**: Delegates `steam-rust-backend.service` safely (`core/` vs `webhelper/`) and falls back cleanly on non-systemd hosts.
- [x] **Local CDP binding**: Headless Steam remote debugging binds strictly to `127.0.0.1:8080`.
- [x] **Secrets hygiene**: API keys and overrides stay out of git in `~/.config/steam-rust/config.env` (`chmod 600`).
- [x] **Zero bundled proprietary/DRM binaries**: Ships no Valve binaries and no Goldberg binaries (only detects user-provided shim files and never bypasses SteamStub or anti-cheat).

---

## 2. Not Done Yet (Must Finish Before Tagging `v1.0.0`)

### A. Build & Dependency Blockers (Critical)
- [ ] **Remove local `../rune` path dependency in `Cargo.toml`**:
  - Currently `rune` and 4 `[patch.crates-io]` crates (`wgpu-hal`, `winit`, `parley_engine`, `accesskit_windows`) point to `../rune/...`.
  - **Important:** `~/1_Projects/rune` (`dev`) currently has **11 locally modified uncommitted files** (`image.rs`, `overlay.rs`, `overlay/draw.rs`, `overlay/input.rs`, `overlay/requests.rs`, `platform/layer_shell.rs`, `render/backdrop_blur.rs`, `window.rs`, `window/create.rs`, `window/pacing.rs`).
  - Before changing `Cargo.toml` to a Git URL / fork / submodule for external builders & AUR `makepkg`, those Rune patches must be committed/pushed to a fork (or upstreamed/vendored) and verified against a fresh clone.

### B. Licensing, Branding & IP Defense
- [ ] **Pick & commit `LICENSE`**:
  - **Option 1 — `GPL-3.0-or-later` (Recommended for Linux/AUR/FOSS launch):** True OSI copyleft; 100% libre with no locked features, blocks closed-source commercial forks, and keeps Arch AUR / Fedora / Flathub + Linux community trust intact.
  - **Option 2 — `PolyForm Noncommercial 1.0.0`:** Source-available with an explicit legal ban on all commercial use (accepted on GitHub & AUR, excluded from strict OSI distro repos).
- [x] **Finalize User-Facing Name & Binary (Trademark Defense)**:
  - Chosen brand: **`Vapor`** (`vapor` binary & AUR package, `vapor.desktop` with `Name=Vapor`, `GenericName=Steam Client`, `Comment=Lightweight native Rust client for Steam`, `vapor-backend.service`, XDG paths `~/.config/vapor`, `~/.cache/vapor`, `~/.local/share/vapor` with automatic one-time migration from `steam-rust`).
- [x] **Audit Icons & Assets**: Kept custom Forged Copper Crank SVG (`assets/vapor.svg`) — zero Valve logo/trademark assets shipped.
- [x] **Add Mandatory Legal Disclaimer (UI Settings/About modal)** / [ ] **(`README.md`)**:
  > *"Not affiliated with or endorsed by Valve Corporation. Steam and the Steam logo are trademarks or registered trademarks of Valve Corporation in the U.S. and/or other countries. All game artwork provided via SteamGridDB and Steam CDN endpoints remains the property of their respective owners."*
- [ ] **Verify README/Docs Framing**: Clearly state that 0 MB Shim support requires user-provided Goldberg files for legitimately owned local offline copies and never ships DRM-bypass tooling.

### C. Code & Cross-DE Polish
- [x] **Audit / Remove legacy `steam_tui` fallback paths** in `src/steam.rs` (`owned_cache.json`, `config.env`, `steam_tui/shim` removed).
- [x] **0 MB Shim Setup Notice**: Clearer Settings readiness notice + launch fallback toast (`0 MB Shim missing in ~/.local/share/vapor/shim/ — launched via Headless Steam`).
- [x] **Non-Hyprland Steam GUI Close Hint**: Added `Steam -> Exit` tray reminder in `trigger_steam_sign_in()` and `link_alt_account_via_steam()` when `HYPRLAND_INSTANCE_SIGNATURE` is unset.
- [x] **Verify Non-NVIDIA GPU Telemetry**: Audited `detect_gpu_and_vram()` (`src/perf_est.rs`) and `query_gpu_vram_mb()` (`src/steam.rs`); added Intel `xe` sysfs (`tile0/memory/vram0/*`, `lmem_total_bytes`) and `/sys/class/drm/*/device/vendor` fallback when `lspci` is absent.

### D. Documentation, Packaging & Release Artifacts
- [ ] **Rewrite `README.md`**:
  - Replace the Nov 24 baseline doc with current architecture, screenshots, exact required vs optional runtime dependency matrix, config/API key setup, and install/build guide.
  - Include the **Mandatory Valve Legal Disclaimer** (see 2B).
  - Include the **Hardware & Compositor Support Disclaimer**: *"Tested daily on Hyprland (Wayland) + NVIDIA. Other compositors (KDE, GNOME, Sway) and X11 have theoretical support via Rune's windowing backend, but are currently community-validated."*
  - Cross-reference `steam-tui` in `README.md` as the proven headless engine precursor, and add a pure optional "buy a coffee" tip-jar link (GitHub Sponsors / Ko-fi) in the footer (no gated features).
- [ ] **Cross-link `steam-tui` repository**: Add a maintenance/precursor note on `steam-tui` pointing users who want a graphical UI to this client.
- [ ] **Bump version & ship release artifacts**:
  - Set `version = "1.0.0"` in `Cargo.toml` and commit a hermetic `Cargo.lock`.
  - Deploy Arch **AUR `PKGBUILD`** pair under the finalized package name (e.g. `rune-steam-git` / `crank-git` source build + `-bin` pre-compiled release binary, plus clean-prefix `--destdir` support in `install.sh` if needed).
  - Publish a **GitHub Release tarball** (compiled binary, sample config, `.desktop`, custom SVG icon, `LICENSE`, `README.md`) + tag `v1.0.0`.

---

## 3. Exact Runtime Dependency Matrix (For `README.md` & `PKGBUILD`)

| Tier | Dependency | Purpose | Fallback When Missing |
| :--- | :--- | :--- | :--- |
| **Required** | `steam` (native), `curl`, `procps-ng` (`pgrep`/`pkill`), `xdg-utils`, `coreutils` (`df`/`kill`), Vulkan driver | Core launcher, CDN/API fetches, headless Steam lifecycle, GPU UI | Core dependency |
| **Optional** | Goldberg (`gbe_fork`) libs in `~/.local/share/steam-rust/shim/` | 0 MB offline game launching | Falls back to headless Steam |
| **Optional** | `libmpv.so.2` (`mpv`) | Embedded Dossier video trailers (`dlopen`) | Opens trailer in browser |
| **Optional** | `bsdtar` (`libarchive`) / `unzip` / `7z` | One-click mod archive extraction | Error toast with tool requirement |
| **Optional** | `zenity` / `kdialog` | Native file picker (`+ Add`, `Run EXE`, custom mod folders) | Cancel / manual path input |
| **Optional** | `systemd` + `cgroup v2` + `zram`/swap | ~560 MB `steamwebhelper` proactive RAM reclaim | Standard headless Steam |
| **Optional** | `hyprctl` / `wlr-randr` / `kscreen-doctor` / `xrandr`, `nvidia-smi`, `steamcmd` | Monitor HDR/VRR telemetry & optional CLI workshop download | Sensible defaults / CDP `Sync Workshop` |

---

## 4. Pre-Release Verification Matrix

1. **Automated Tests & Live Benchmarks:**
   - `cargo test` (`22/22` pass, `0` warnings)
   - `cargo test -- --ignored` (live Steam HLS trailer RAM + live `cgroup v2` reclaim benchmarks)
2. **At-Desk Functional Checks:**
   - Live `Sync Workshop` on alt-owned S.T.A.L.K.E.R. 2 (`1c2bc77`) via `journalctl --user -u steam-rust-backend -f`
   - Secondary-drive silent install + manifest re-hydration
   - 0 MB Shim save round-trip under `userdata/<uid>/<appid>/remote/`
3. **Clean First-Run Sandbox (`Ephemeral Home`):**
   - `HOME=/tmp/sr_fresh ./target/release/steam-rust` (verify zero config, zero SteamGridDB/Steam Web API key, empty caches work cleanly without panics)
   - Smoke test with missing optional tools (`mpv`, `zenity`, `7z`, `steamcmd`) to verify graceful fallbacks + System Readiness chips.
4. **Visual Snapshot Sweep (`1920x1080` + `2560x1080`):**
   - `--scene` + `--snap` across `tier1`, `tier2`, `tier2-workshop`, `tier2-achievements`, `accounts-modal`, and `store`.
5. **Cross-DE / Multi-Distro Smoke Tests:**
   - X11 backend: `WINIT_UNIX_BACKEND=x11 ./target/release/steam-rust`
   - Nested Wayland: `cage -- ./target/release/steam-rust` or `gamescope -W 1920 -H 1080 -- ./target/release/steam-rust`
   - Ubuntu / Fedora `distrobox` smoke test (`/usr/games/steam`, Debian `/usr/lib/x86_64-linux-gnu/libmpv.so.2`).

---

## 5. Post-Tag Launch & Community Distribution (Zero-Budget / Proof Over Pitch)

> Run only **after** Sections 2–4 are complete, `v1.0.0` is tagged with a GitHub Release tarball, and AUR packages are live. Zero paid ads/sponsored posts.

### Step 1: Capture Launch Media
- [ ] **30–45s Silent Demo Video** (uncompressed, high-FPS `.mp4` / `.webm`) showing:
  1. Instant launch alongside `btop` (~125 MB PSS / ~135 MB RSS).
  2. `Play (Shim)` on an offline single-player title (instant start, 0 MB background Steam).
  3. Live multi-account session swap launching a game from an alt library.
  4. Atomic `.disabled/` mod toggle on a multi-folder title (e.g., Cyberpunk 2077).
- [ ] **3–4 Clean Screenshots** showing `21:9` ultrawide and `16:9` OLED-black Hyprland/Wayland layouts.

### Step 2: Community & Press Drops
- [ ] **`r/linux_gaming` (Reddit)**:
  - *Focus:* Performance, memory reduction, and anti-CEF utility.
  - *Pitch:* *"I built an open-source, native Rust client for Steam (135MB RAM, multi-account library merging, built-in mod toggler, and 0MB offline Goldberg shim)."*
  - *Follow-up:* Immediate top-level comment covering architecture, local credential safety, and build/AUR instructions.
- [ ] **`r/unixporn` (Reddit)**:
  - *Focus:* Aesthetic craft, typography, OLED-black styling, and Hyprland/Wayland integration (`21:9` + `16:9` screenshots).
- [ ] **Hacker News (`Show HN`)**:
  - *Title:* `Show HN: A native, 135MB Rust frontend for Steam with integrated mod management`
  - *Angle:* Technical trade-offs (Rune GPU UI, headless Steam/CDP suppression + `cgroup v2` reclaim, atomic `.disabled/` mod trees, browser-only checkout).
- [ ] **GamingOnLinux (Direct Press Tip)**:
  - Send a concise 4-line email to Liam Dawe with the repo link, key metrics (~135 MB RAM vs 1 GB+ CEF), and demo video.
