# Steam Rust

Lean, anti-clutter Steam library UI built in Rust with [Rune](../rune), following the dual-engine philosophy of SteamTUI (0 MB lightweight shim by default, minimal headless Steam on demand).

## Baseline UI Architecture (Mock-Data First)

- **Tier 1 (Library Split View):**
  - Left pane: search bar, `All / Installed` filter, clean vertical game list with right-aligned status indicators (`●` playable, `▲` update required, `current` / `1` / `2` download queue position, dimmed titles for uninstalled).
  - Right pane: hero banner, green status summary (storage, last played, playtime, Steam Cloud), yellow 2×2 technical spec grid (AppID, runtime, launch engine, DRM/AC), orange active launch commands, and dark-red description + telemetry (live players, HLTB hours, achievements).
- **Tier 2 (Full-Screen Hero Detail View):**
  - Triggered on double-click or `Enter`: the Tier 1 banner expands via `El::matched` shared-element motion into a blurred, scrimmed full-screen background.
  - Asymmetric 3-pane layout (`┤`):
    - **Top-Left:** `Play (Shim)`, `Play (No Shim)`, `Update / Install`, `Online / Offline` toggle, inline `Launch Options` editor, `Proton Picker`, `Game Path`, `Saves / Prefix`, and `Steam Cloud` status.
    - **Bottom-Left:** Unlocked and locked `Achievements` rows.
    - **Right Column:** `Steam Workshop`, `Mods Folder`, and `Subscribed Mods` toggle list.
- **Top Progress Strip (No Separate Downloads Page):**
  - Appears across both Tier 1 and Tier 2 only when downloads or an active game session are running, displaying live progress plus a `+1` / `+2` / `+N` queue counter badge.

## Running & Snapshots

```bash
cargo run
cargo test
cargo run -- --scene tier1 --snap tier1.png
cargo run -- --scene tier2 --snap tier2.png
cargo run -- --scene downloading --snap downloading.png
```
