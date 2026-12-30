use crate::launch_opts::{DeckCompatReport, fetch_deck_compat_report, lookup_renodx_hdr};
use crate::perf_est::{
    RigFpsEstimate, ValveFrameRateStats, estimate_rig_performance, fetch_valve_framerate_stats,
    local_rig_profile,
};
use crate::steam::{fetch_hltb_hours, load_awacy_anticheat_map};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum StoreView {
    #[default]
    Landing,
    Search,
    Wishlist,
    Dossier,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PulseFeed {
    #[default]
    LivePlayers,
    TopSellers,
    NewTrending,
}

impl PulseFeed {
    pub fn label(self) -> &'static str {
        match self {
            Self::LivePlayers => "LIVE PLAYERS",
            Self::TopSellers => "TOP SELLERS",
            Self::NewTrending => "NEW & TRENDING",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DossierTab {
    #[default]
    Overview,
    System,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SpecTier {
    #[default]
    Min,
    Rec,
    Linux,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WishlistSort {
    #[default]
    Discount,
    Price,
    Title,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DealsSort {
    #[default]
    TopSpecials,
    Deepest,
}

#[derive(Clone, Debug, Default)]
pub struct StoreItem {
    pub appid: u32,
    pub name: String,
    pub developer: String,
    pub release_year: Option<u16>,
    pub short_desc: String,
    pub currency: String,
    pub initial_cents: u32,
    pub final_cents: u32,
    pub discount_pct: u8,
    pub is_free: bool,
    pub formatted_original: String,
    pub formatted_final: String,
    pub concurrent_players: u32,
    pub peak_players: u32,
    pub review_label: String,
    pub review_pct: u8,
    pub review_count: u32,
    pub deck_category: u8,
    pub linux_native: bool,
    pub hero_url: String,
    pub capsule_2x3_url: String,
    pub logo_url: String,
    pub header_url: String,
    pub fallback_colors: [[u8; 3]; 3],
}

impl StoreItem {
    pub fn deck_badge(&self) -> Option<&'static str> {
        match self.deck_category {
            3 => Some("Deck: Verified"),
            2 => Some("Deck: Playable"),
            1 => Some("Deck: Unsupported"),
            _ => None,
        }
    }

    pub fn display_price(&self) -> String {
        if self.is_free {
            "FREE TO PLAY".to_string()
        } else if !self.formatted_final.is_empty() {
            self.formatted_final.clone()
        } else if self.final_cents > 0 {
            format_cents_price(self.final_cents, &self.currency)
        } else {
            "TBD".to_string()
        }
    }

    pub fn display_original_price(&self) -> Option<String> {
        if self.discount_pct == 0 || self.is_free {
            return None;
        }
        if !self.formatted_original.is_empty() {
            Some(self.formatted_original.clone())
        } else if self.initial_cents > 0 {
            Some(format_cents_price(self.initial_cents, &self.currency))
        } else {
            None
        }
    }

    pub fn store_url(&self) -> String {
        format!("https://store.steampowered.com/app/{}/", self.appid)
    }
}

#[derive(Clone, Debug, Default)]
pub struct StoreFrontpage {
    pub country_code: String,
    pub currency: String,
    pub total_concurrent_pulse: u32,
    pub spotlights: Vec<StoreItem>,
    pub weekly_deals: Vec<StoreItem>,
    pub live_players: Vec<StoreItem>,
    pub top_sellers: Vec<StoreItem>,
    pub new_trending: Vec<StoreItem>,
}

#[derive(Clone, Debug, Default)]
pub struct StoreWishlistResult {
    pub items: Vec<StoreItem>,
    pub steam_ids: Vec<u32>,
    pub steam_count: usize,
    pub profile_private: bool,
}

#[derive(Clone, Debug, Default)]
pub struct StoreTrailer {
    pub name: String,
    pub stream_url: String,
    pub poster_url: String,
}

#[derive(Clone, Debug, Default)]
pub struct StoreDossierExtra {
    pub appid: u32,
    pub detailed_desc: String,
    pub screenshots: Vec<String>,
    pub screenshots_full: Vec<String>,
    pub trailers: Vec<StoreTrailer>,
    pub trailer_poster_url: Option<String>,
    pub trailer_url: Option<String>,
    pub pc_min_specs: Vec<(String, String)>,
    pub pc_rec_specs: Vec<(String, String)>,
    pub linux_min_specs: Vec<(String, String)>,
    pub metacritic: Option<u8>,
    pub protondb_tier: Option<String>,
    pub deck_compat: Option<DeckCompatReport>,
    pub hltb_hours: Option<f32>,
    pub anticheat_note: Option<String>,
    pub anticheat_broken: bool,
    pub anticheat_supported: bool,
    pub renodx_hdr: Option<String>,
    pub live_players: Option<u32>,
    // Pre-Purchase Linux Truth & Value fields (parsed from already-fetched appdetails + CheapShark 24h cache)
    pub categories: Vec<String>,
    pub genres: Vec<String>,
    pub drm_notice: Option<String>,
    pub third_party_account: Option<String>,
    pub dlc_count: usize,
    pub historical_low_usd: Option<f32>,
    // Valve live Deck/PC FPS telemetry + Local Rig scaling estimate
    pub valve_fps: Option<ValveFrameRateStats>,
    pub rig_estimate: Option<RigFpsEstimate>,
}

/// Incremental secondary telemetry patch streamed into an open Store Archival Dossier
/// after Phase 1 (`fetch_store_dossier_core`) has already rendered the page.
#[derive(Clone, Debug)]
pub enum StoreDossierPatch {
    LivePlayers(Option<u32>),
    ProtonDb(Option<String>),
    DeckCompat(Option<DeckCompatReport>),
    Hltb(Option<f32>),
    HistoricalLow(Option<f32>),
    ValveFps(Option<ValveFrameRateStats>),
    RenoDx(Option<String>),
}

impl StoreDossierExtra {
    pub fn apply_patch(&mut self, patch: StoreDossierPatch) {
        match patch {
            StoreDossierPatch::LivePlayers(v) => self.live_players = v,
            StoreDossierPatch::ProtonDb(v) => self.protondb_tier = v,
            StoreDossierPatch::DeckCompat(v) => self.deck_compat = v,
            StoreDossierPatch::Hltb(v) => self.hltb_hours = v,
            StoreDossierPatch::HistoricalLow(v) => self.historical_low_usd = v,
            StoreDossierPatch::ValveFps(v) => {
                self.valve_fps = v;
                let rig = local_rig_profile();
                self.rig_estimate = Some(estimate_rig_performance(
                    rig,
                    self.valve_fps.as_ref(),
                    &self.pc_min_specs,
                    &self.pc_rec_specs,
                ));
            }
            StoreDossierPatch::RenoDx(v) => self.renodx_hdr = v,
        }
    }
}

pub fn format_cents_price(cents: u32, currency: &str) -> String {
    let whole = cents / 100;
    let frac = cents % 100;
    let cur = currency.trim();
    if cur.is_empty() {
        format!("{whole}.{frac:02}")
    } else {
        format!("{whole}.{frac:02} {cur}")
    }
}

pub fn palette_seed_for_appid(appid: u32) -> [[u8; 3]; 3] {
    let h = appid.wrapping_mul(2654435761);
    let r = (110 + (h & 0x7f)) as u8;
    let g = (100 + ((h >> 8) & 0x7f)) as u8;
    let b = (115 + ((h >> 16) & 0x7f)) as u8;
    [
        [10, 12, 16],
        [r / 2, g / 2, b / 2],
        [r.max(90), g.max(90), b.max(95)],
    ]
}

fn store_cache_dir() -> PathBuf {
    crate::steam::app_cache_dir().join("store_art")
}

fn watchlist_path() -> PathBuf {
    crate::steam::app_config_dir().join("watchlist.tsv")
}

pub fn load_local_watchlist() -> Vec<u32> {
    let Ok(raw) = fs::read_to_string(watchlist_path()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in raw.lines() {
        if let Ok(id) = line.trim().parse::<u32>() {
            if id > 0 && !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

pub fn save_local_watchlist(ids: &[u32]) {
    let p = watchlist_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let body: String = ids.iter().map(|id| format!("{id}\n")).collect();
    let _ = fs::write(p, body);
}

fn curl_get_text(url: &str, timeout_s: &str) -> Option<String> {
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "5",
            "--max-time",
            timeout_s,
            "-A",
            "vapor/0.2",
            url,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn curl_get_bytes(url: &str, timeout_s: &str) -> Option<Vec<u8>> {
    if url.is_empty() {
        return None;
    }
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", timeout_s, "-A", "vapor/0.2", url])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.len() < 128 {
        return None;
    }
    Some(out.stdout)
}

/// Download & disk-cache compressed Store image bytes (7-day TTL) so plate/hero switching is instant.
pub fn fetch_store_image_cached(appid: u32, tag: &str, url: &str) -> Option<Vec<u8>> {
    if url.is_empty() {
        return None;
    }
    let dir = store_cache_dir();
    let path = dir.join(format!("{appid}_{tag}.img"));
    if let Ok(meta) = fs::metadata(&path) {
        if let Ok(age) = meta
            .modified()
            .and_then(|m| SystemTime::now().duration_since(m).map_err(|_| std::io::Error::other("t")))
        {
            if age < Duration::from_secs(7 * 86400) {
                if let Ok(bytes) = fs::read(&path) {
                    if bytes.len() >= 128 {
                        return Some(bytes);
                    }
                }
            }
        }
    }
    let bytes = curl_get_bytes(url, "6")?;
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(&path, &bytes);
    Some(bytes)
}

/// Read a cached Store image from disk if already fetched and valid (0 network I/O).
pub fn read_cached_store_image(appid: u32, tag: &str) -> Option<Vec<u8>> {
    let path = store_cache_dir().join(format!("{appid}_{tag}.img"));
    let data = fs::read(&path).ok()?;
    if data.len() >= 128 {
        Some(data)
    } else {
        None
    }
}

/// Batch-prefetch missing Store images onto disk in parallel via one `curl --parallel` process
/// (0 extra Rust threads/glibc arenas, ~0.35s for 24 thumbnails instead of 5s serial fetches).
pub fn prefetch_store_images_parallel(jobs: &[(u32, &str, String)]) {
    if jobs.is_empty() {
        return;
    }
    let dir = store_cache_dir();
    let mut cfg = String::new();
    let mut expected: Vec<PathBuf> = Vec::new();
    for (appid, tag, url) in jobs {
        if url.is_empty() || url.contains('\n') || url.contains('"') {
            continue;
        }
        let path = dir.join(format!("{appid}_{tag}.img"));
        let fresh = fs::metadata(&path)
            .ok()
            .and_then(|m| {
                m.modified()
                    .ok()
                    .and_then(|mt| SystemTime::now().duration_since(mt).ok())
                    .map(|age| age < Duration::from_secs(7 * 86400) && m.len() >= 128)
            })
            .unwrap_or(false);
        if fresh {
            continue;
        }
        if !expected.iter().any(|p| p == &path) {
            if !(url.starts_with("https://") || url.starts_with("http://")) {
                continue;
            }
            let (Some(esc_url), Some(esc_out)) = (
                crate::steam::curl_config_escape(url),
                crate::steam::curl_config_escape(&path.to_string_lossy()),
            ) else {
                continue;
            };
            cfg.push_str(&format!("url = \"{esc_url}\"\noutput = \"{esc_out}\"\n"));
            expected.push(path);
        }
    }
    if expected.is_empty() {
        return;
    }
    let _ = fs::create_dir_all(&dir);
    if let Ok(mut child) = Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=https,http",
            "--proto-redir",
            "=https,http",
            "--max-filesize",
            "16777216",
            "--parallel",
            "--parallel-max",
            "8",
            "--max-time",
            "4",
            "-A",
            "vapor/0.2",
            "-K",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(cfg.as_bytes());
        }
        let _ = child.wait();
    }
    for p in expected {
        if fs::metadata(&p).map(|m| m.len() < 128).unwrap_or(false) {
            let _ = fs::remove_file(&p);
        }
    }
}

fn parse_search_specials_appids(raw: &str, limit: usize) -> Vec<u32> {
    let norm = raw.replace("\\/", "/");
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = norm[pos..].find("/apps/") {
        let abs = pos + rel + "/apps/".len();
        pos = abs;
        let rest = &norm[abs..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(id) = digits.parse::<u32>() {
            if id > 0 && !out.contains(&id) {
                out.push(id);
                if out.len() >= limit {
                    break;
                }
            }
        }
    }
    out
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn infer_cc_from_currency(cur: &str) -> String {
    match cur.to_uppercase().as_str() {
        "CHF" => "CH",
        "EUR" => "DE",
        "GBP" => "GB",
        "JPY" => "JP",
        "CAD" => "CA",
        "AUD" => "AU",
        "BRL" => "BR",
        "PLN" => "PL",
        "KRW" => "KR",
        "CNY" => "CN",
        _ => "US",
    }
    .to_string()
}

/// Fetch the full Store frontpage cleanly using zero-auth Steam APIs:
/// 1. `store.steampowered.com/api/featuredcategories?l=english` (Spotlight, Specials, Top Sellers, New Releases, auto currency)
/// 2. `api.steampowered.com/ISteamChartsService/GetMostPlayedGames/v1/` (Live Pulse rankings + concurrent counts)
/// 3. ONE batched `IStoreBrowseService/GetItems/v1/` request to hydrate developers, descriptions, reviews,
///    Deck compatibility, regional prices, vertical 2:3 capsules, heroes, logos & screenshots!
pub fn fetch_store_frontpage() -> StoreFrontpage {
    let mut fp = StoreFrontpage {
        country_code: "US".into(),
        currency: "USD".into(),
        ..Default::default()
    };

    // 1. Featured Categories (also reveals user's auto-detected regional currency!)
    let mut specials_ids: Vec<u32> = Vec::new();
    let mut top_seller_ids: Vec<u32> = Vec::new();
    let mut new_release_ids: Vec<u32> = Vec::new();
    let mut fallback_items: HashMap<u32, StoreItem> = HashMap::new();

    if let Some(fc_raw) =
        curl_get_text("https://store.steampowered.com/api/featuredcategories?l=english", "6")
    {
        if let Some(cur) = extract_json_str(&fc_raw, "\"currency\":\"") {
            if !cur.is_empty() {
                fp.currency = cur.clone();
                fp.country_code = infer_cc_from_currency(&cur);
            }
        }
        for (section_key, dst) in [
            ("\"specials\":", &mut specials_ids),
            ("\"top_sellers\":", &mut top_seller_ids),
            ("\"new_releases\":", &mut new_release_ids),
        ] {
            let parsed = parse_featured_category_items(&fc_raw, section_key, 28);
            for item in parsed {
                if !dst.contains(&item.appid) {
                    dst.push(item.appid);
                }
                fallback_items.entry(item.appid).or_insert(item);
            }
        }
    }

    // 2. Also pull Steam's top-selling Specials list (over-fetch 100 candidates so HIDE OWNED
    //    and DEEPEST % have deep headroom even during Summer/Winter/Black Friday sales)
    if specials_ids.len() < 105 {
        let sp_url = format!(
            "https://store.steampowered.com/search/results/?specials=1&filter=topsellers&json=1&count=100&cc={}",
            percent_encode(&fp.country_code)
        );
        if let Some(sp_raw) = curl_get_text(&sp_url, "6") {
            for id in parse_search_specials_appids(&sp_raw, 100) {
                if !specials_ids.contains(&id) {
                    specials_ids.push(id);
                }
            }
        }
    }

    // 3. Most Played Live Pulse (official Steam Charts API)
    let mut live_pairs: Vec<(u32, u32)> = Vec::new();
    if let Some(mp_raw) = curl_get_text(
        "https://api.steampowered.com/ISteamChartsService/GetMostPlayedGames/v1/",
        "6",
    ) {
        let all_ranks = parse_most_played_json(&mp_raw);
        fp.total_concurrent_pulse = all_ranks.iter().map(|(_, p)| *p).sum();
        live_pairs = all_ranks.into_iter().take(12).collect();
    }

    // 4. Collect unique AppIDs and hydrate in batched `IStoreBrowseService/GetItems/v1/` calls
    let mut batch_ids: Vec<u32> = Vec::new();
    let mut push_unique = |id: u32| {
        if id > 0 && !batch_ids.contains(&id) {
            batch_ids.push(id);
        }
    };
    for &id in specials_ids.iter().take(108) {
        push_unique(id);
    }
    for &(id, _) in live_pairs.iter().take(10) {
        push_unique(id);
    }
    for &id in top_seller_ids.iter().take(10) {
        push_unique(id);
    }
    for &id in new_release_ids.iter().take(10) {
        push_unique(id);
    }

    let cc = fp.country_code.as_str();
    let hydrated: HashMap<u32, StoreItem> = std::thread::scope(|scope| {
        let handles: Vec<_> = batch_ids
            .chunks(40)
            .map(|chunk| scope.spawn(move || fetch_browse_items_batch(chunk, cc, false)))
            .collect();
        let mut map = HashMap::with_capacity(batch_ids.len());
        for h in handles {
            if let Ok(items) = h.join() {
                for item in items {
                    map.insert(item.appid, item);
                }
            }
        }
        map
    });

    // Merge fallback featured info with hydrated browse info
    let resolve = |appid: u32, peak_override: Option<u32>| -> Option<StoreItem> {
        let mut item = hydrated
            .get(&appid)
            .cloned()
            .or_else(|| fallback_items.get(&appid).cloned())?;
        if let Some(fb) = fallback_items.get(&appid) {
            if item.name.is_empty() {
                item.name = fb.name.clone();
            }
            if item.discount_pct == 0 && fb.discount_pct > 0 {
                item.discount_pct = fb.discount_pct;
                item.initial_cents = fb.initial_cents;
                item.final_cents = fb.final_cents;
                item.currency = fb.currency.clone();
            }
            if item.header_url.is_empty() {
                item.header_url = fb.header_url.clone();
            }
        }
        if let Some(pk) = peak_override {
            item.peak_players = pk;
            item.concurrent_players = pk;
        }
        if item.currency.is_empty() {
            item.currency = fp.currency.clone();
        }
        if item.hero_url.is_empty() {
            item.hero_url = format!(
                "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"
            );
        }
        if item.capsule_2x3_url.is_empty() {
            item.capsule_2x3_url = format!(
                "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900.jpg"
            );
        }
        if item.logo_url.is_empty() {
            item.logo_url = format!(
                "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{appid}/logo.png"
            );
        }
        Some(item)
    };

    // Build Spotlights: pick up to 4 visually rich top specials / top sellers (fallback even if short_desc is empty)
    let mut spot_seen: HashSet<u32> = HashSet::new();
    for &id in specials_ids.iter().chain(top_seller_ids.iter()) {
        if fp.spotlights.len() >= 4 {
            break;
        }
        if !spot_seen.insert(id) {
            continue;
        }
        if let Some(item) = resolve(id, None) {
            if !item.name.is_empty() && !item.short_desc.is_empty() {
                fp.spotlights.push(item);
            }
        }
    }
    if fp.spotlights.is_empty() {
        for &id in specials_ids.iter().chain(top_seller_ids.iter()).take(4) {
            if let Some(item) = resolve(id, None) {
                if !item.name.is_empty() {
                    fp.spotlights.push(item);
                }
            }
        }
    }

    // Build Weekly Deals (up to 100 discounted candidates; UI exposes up to 60 deals / 12 pages of 5)
    for &id in specials_ids.iter().take(108) {
        if fp.weekly_deals.len() >= 100 {
            break;
        }
        if let Some(item) = resolve(id, None) {
            if item.discount_pct > 0 && !fp.weekly_deals.iter().any(|x| x.appid == item.appid) {
                fp.weekly_deals.push(item);
            }
        }
    }

    // Build Live Players (top 10)
    for &(id, peak) in live_pairs.iter().take(10) {
        if let Some(item) = resolve(id, Some(peak)) {
            fp.live_players.push(item);
        }
    }

    // Build Top Sellers (top 10)
    for &id in top_seller_ids.iter().take(10) {
        if let Some(item) = resolve(id, None) {
            if !fp.top_sellers.iter().any(|x| x.appid == item.appid) {
                fp.top_sellers.push(item);
            }
        }
    }

    // Build New & Trending (top 10)
    for &id in new_release_ids.iter().take(10) {
        if let Some(item) = resolve(id, None) {
            if !fp.new_trending.iter().any(|x| x.appid == item.appid) {
                fp.new_trending.push(item);
            }
        }
    }

    fp
}

/// Live Steam Store Search (`storesearch` + 1 batched `IStoreBrowseService` hydration for full metadata).
pub fn search_store_items(query: &str, cc: &str) -> Vec<StoreItem> {
    let q = query.trim();
    if q.len() < 2 {
        return Vec::new();
    }
    let cc_use = if cc.is_empty() { "US" } else { cc };
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc={}",
        percent_encode(q),
        percent_encode(cc_use)
    );
    let Some(raw) = curl_get_text(&url, "5") else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    let mut pos = 0usize;
    while let Some(idx) = raw[pos..].find("\"id\":") {
        let abs = pos + idx + 5;
        pos = abs;
        let rest = raw[abs..].trim_start();
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        if let Ok(id) = rest[..end].parse::<u32>() {
            if id > 0 && !ids.contains(&id) {
                ids.push(id);
                if ids.len() >= 14 {
                    break;
                }
            }
        }
    }
    if ids.is_empty() {
        return Vec::new();
    }
    let hydrated = fetch_browse_items_batch(&ids, cc_use, false);
    // Preserve search relevance order
    let mut by_id: HashMap<u32, StoreItem> = hydrated.into_iter().map(|i| (i.appid, i)).collect();
    ids.into_iter().filter_map(|id| by_id.remove(&id)).collect()
}

/// Fetch public Steam Wishlist (`IWishlistService/GetWishlist/v1`) merged with local Watchlist,
/// hydrated in 1 batched `IStoreBrowseService` request.
pub fn fetch_store_wishlist(
    steamid64: Option<u64>,
    local_ids: &[u32],
    cc: &str,
) -> StoreWishlistResult {
    let mut steam_ids: Vec<u32> = Vec::new();
    let mut profile_private = false;

    if let Some(sid) = steamid64.filter(|&s| s > 0) {
        let url = format!(
            "https://api.steampowered.com/IWishlistService/GetWishlist/v1/?steamid={sid}"
        );
        if let Some(raw) = curl_get_text(&url, "5") {
            let mut pos = 0usize;
            while let Some(idx) = raw[pos..].find("\"appid\":") {
                let abs = pos + idx + 8;
                pos = abs;
                let rest = raw[abs..].trim_start();
                let end = rest
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(rest.len());
                if let Ok(id) = rest[..end].parse::<u32>() {
                    if id > 0 && !steam_ids.contains(&id) {
                        steam_ids.push(id);
                    }
                }
            }
            if steam_ids.is_empty() {
                profile_private = true;
            }
        }
    }

    let mut merged: Vec<u32> = Vec::new();
    for &id in local_ids {
        if !merged.contains(&id) {
            merged.push(id);
        }
    }
    for &id in &steam_ids {
        if !merged.contains(&id) {
            merged.push(id);
        }
    }
    merged.truncate(200);

    let cc_use = if cc.is_empty() { "US" } else { cc };
    let mut items = Vec::new();
    for chunk in merged.chunks(40) {
        items.extend(fetch_browse_items_batch(chunk, cc_use, false));
    }

    StoreWishlistResult {
        items,
        steam_count: steam_ids.len(),
        steam_ids,
        profile_private,
    }
}

/// Lazy-fetch full Archival Monograph details for one Store game in parallel across all endpoints
/// Instant 0 ms disk-cache read for ProtonDB tier (24h positive, 6h `"none"` negative).
fn read_protondb_disk_cache(appid: u32) -> Option<Option<String>> {
    let cache_p = crate::steam::app_cache_dir()
        .join("protondb")
        .join(format!("{appid}.txt"));
    let meta = fs::metadata(&cache_p).ok()?;
    let age = meta.modified().ok()?.elapsed().ok()?;
    let raw = fs::read_to_string(&cache_p).ok()?;
    let t = raw.trim();
    if t == "none" {
        return (age.as_secs() < 6 * 3600).then_some(None);
    }
    if age.as_secs() < 24 * 3600 && !t.is_empty() {
        return Some(Some(t.to_string()));
    }
    None
}

fn fetch_protondb_tier_cached(appid: u32) -> Option<String> {
    if let Some(hit) = read_protondb_disk_cache(appid) {
        return hit;
    }
    let cache_dir = crate::steam::app_cache_dir().join("protondb");
    let cache_p = cache_dir.join(format!("{appid}.txt"));
    let tier = curl_get_text(
        &format!("https://www.protondb.com/api/v1/reports/summaries/{appid}.json"),
        "3",
    )
    .and_then(|raw| extract_json_str(&raw, "\"tier\":\""))
    .and_then(|tier| {
        let mut c = tier.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str())
    });
    let _ = fs::create_dir_all(&cache_dir);
    match tier {
        Some(t) => {
            let _ = fs::write(&cache_p, &t);
            Some(t)
        }
        None => {
            let _ = fs::write(&cache_p, "none");
            None
        }
    }
}

/// Phase 1 (Immediate Core Render — `<5 ms` cached / `~150–300 ms` cold):
/// Loads ONLY Steam `appdetails` (6h disk cache) + instant 0 ms disk-cached telemetry
/// (ProtonDB, Deck Compat, HLTB, CheapShark, Valve FPS, RenoDX, AWACY) so the Dossier
/// renders descriptions, specs, trailers, and begins loading screenshots immediately.
pub fn fetch_store_dossier_core(appid: u32, title: &str, _cc: &str) -> StoreDossierExtra {
    let mut extra = StoreDossierExtra {
        appid,
        ..Default::default()
    };

    let cache_path = crate::steam::app_cache_dir()
        .join("store_dossier_raw")
        .join(format!("{appid}.json"));
    let fresh = fs::metadata(&cache_path)
        .and_then(|m| m.modified())
        .and_then(|t| t.elapsed().map_err(|_| std::io::Error::other("clock")))
        .map(|d| d.as_secs() < 6 * 3600)
        .unwrap_or(false);
    let appdetails_raw = if fresh {
        fs::read_to_string(&cache_path)
            .ok()
            .filter(|s| !s.is_empty())
    } else {
        None
    }
    .or_else(|| {
        let fetched = curl_get_text(
            &format!("https://store.steampowered.com/api/appdetails?appids={appid}&l=english&cc=US"),
            "4",
        );
        if let Some(ref raw) = fetched {
            if let Some(p) = cache_path.parent() {
                let _ = fs::create_dir_all(p);
            }
            let _ = fs::write(&cache_path, raw);
        }
        fetched
    });

    // Hydrate any secondary telemetry that already sits fresh on disk (0 ms I/O, zero network)
    if let Some(hit) = read_protondb_disk_cache(appid) {
        extra.protondb_tier = hit;
    }
    if let Some(hit) = crate::launch_opts::read_deck_compat_disk_cache(appid) {
        extra.deck_compat = hit;
    }
    if let Some(hit) = crate::steam::read_hltb_disk_cache(appid) {
        extra.hltb_hours = hit;
    }
    if let Some(hit) = read_historical_low_disk_cache(appid) {
        extra.historical_low_usd = hit;
    }
    if let Some(hit) = crate::perf_est::read_valve_fps_disk_cache(appid) {
        extra.valve_fps = hit;
    }

    if let Some(raw) = appdetails_raw {
        if let Some(desc) = extract_json_str(&raw, "\"short_description\":\"") {
            extra.detailed_desc = decode_html_text(&desc);
        }
        if let Some(mc_pos) = raw.find("\"metacritic\":") {
            extra.metacritic =
                extract_json_u32(&raw[mc_pos..], "\"score\":").map(|n| n.min(100) as u8);
        }

        // Screenshots (`path_thumbnail` 600x338 + `path_full` 1080p) across full Steam gallery
        if let Some(ss_pos) = raw.find("\"screenshots\":[") {
            let slice = &raw[ss_pos + "\"screenshots\":[".len()..];
            let end = slice.find("],\"").or_else(|| slice.find("]}")).unwrap_or(slice.len());
            let arr = &slice[..end];
            let mut cur = 0usize;
            while let Some(rel_open) = arr[cur..].find('{') {
                let obj_start = cur + rel_open;
                let Some(rel_close) = arr[obj_start..].find('}') else {
                    break;
                };
                let obj = &arr[obj_start..=obj_start + rel_close];
                if let Some(thumb) = extract_json_str(obj, "\"path_thumbnail\":\"") {
                    let clean_thumb = thumb.replace("\\/", "/");
                    let clean_full = extract_json_str(obj, "\"path_full\":\"")
                        .map(|f| f.replace("\\/", "/"))
                        .unwrap_or_else(|| clean_thumb.clone());
                    if !extra.screenshots.contains(&clean_thumb) {
                        extra.screenshots.push(clean_thumb);
                        extra.screenshots_full.push(clean_full);
                    }
                    if extra.screenshots.len() >= 24 {
                        break;
                    }
                }
                cur = obj_start + rel_close + 1;
            }
        }

        // Parse ALL Steam trailers (HLS/DASH/MP4) so the Media pillar can cycle every trailer
        if let Some(mv_pos) = raw.find("\"movies\":[") {
            let slice = &raw[mv_pos + "\"movies\":[".len()..];
            for obj in split_top_level_json_objects(slice).into_iter().take(10) {
                let stream = extract_json_str(obj, "\"hls_h264\":\"")
                    .or_else(|| extract_json_str(obj, "\"dash_h264\":\""))
                    .or_else(|| extract_json_str(obj, "\"max\":\""))
                    .or_else(|| extract_json_str(obj, "\"480\":\""))
                    .map(|u| u.replace("\\/", "/"));
                let Some(stream_url) = stream else {
                    continue;
                };
                if extra.trailers.iter().any(|t| t.stream_url == stream_url) {
                    continue;
                }
                let name = extract_json_str(obj, "\"name\":\"")
                    .map(|n| decode_html_text(&n))
                    .unwrap_or_default();
                let poster_url = extract_json_str(obj, "\"thumbnail\":\"")
                    .map(|u| u.replace("\\/", "/"))
                    .unwrap_or_default();
                extra.trailers.push(StoreTrailer {
                    name,
                    stream_url,
                    poster_url,
                });
            }
            if let Some(first) = extra.trailers.first() {
                extra.trailer_url = Some(first.stream_url.clone());
                if !first.poster_url.is_empty() {
                    extra.trailer_poster_url = Some(first.poster_url.clone());
                }
            }
        }

        // PC & Linux system requirements parsed from HTML into 2-column Technical Ledger pairs
        if let Some(pc_pos) = raw.find("\"pc_requirements\":{") {
            let block = extract_json_object_block(&raw[pc_pos + "\"pc_requirements\":".len()..]);
            if let Some(min_html) = extract_json_str(block, "\"minimum\":\"") {
                extra.pc_min_specs = parse_steam_req_html(&min_html);
            }
            if let Some(rec_html) = extract_json_str(block, "\"recommended\":\"") {
                extra.pc_rec_specs = parse_steam_req_html(&rec_html);
            }
        }
        if let Some(lx_pos) = raw.find("\"linux_requirements\":{") {
            let block = extract_json_object_block(&raw[lx_pos + "\"linux_requirements\":".len()..]);
            if let Some(min_html) = extract_json_str(block, "\"minimum\":\"") {
                extra.linux_min_specs = parse_steam_req_html(&min_html);
            }
        }

        // Pre-purchase traps & feature badges already inside `appdetails` (0 extra HTTP calls!)
        if let Some(drm) = extract_json_str(&raw, "\"drm_notice\":\"") {
            let clean = decode_html_notice(&drm);
            if !clean.is_empty() {
                extra.drm_notice = Some(clean);
            }
        }
        if let Some(ext_acc) = extract_json_str(&raw, "\"ext_user_account_notice\":\"") {
            let clean = decode_html_notice(&ext_acc);
            if !clean.is_empty() {
                extra.third_party_account = Some(clean);
            }
        }
        extra.categories = extract_appdetails_descriptions(&raw, "\"categories\":[", 10);
        extra.genres = extract_appdetails_descriptions(&raw, "\"genres\":[", 5);
        if let Some(dlc_pos) = raw.find("\"dlc\":[") {
            let slice = &raw[dlc_pos + "\"dlc\":[".len()..];
            if let Some(end) = slice.find(']') {
                extra.dlc_count = slice[..end]
                    .split(',')
                    .filter(|s| !s.trim().is_empty())
                    .count();
            }
        }
    }

    // Local/cached fast lookups (0 ms disk-only RenoDX, AWACY, initial Local Rig FPS scaling)
    let (renodx_cached, _renodx_fresh) = crate::launch_opts::lookup_renodx_hdr_cached_only(title);
    extra.renodx_hdr = renodx_cached;

    let awacy = load_awacy_anticheat_map();
    let key = title
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>();
    if let Some(info) = awacy.get(&key) {
        let low = info.to_lowercase();
        extra.anticheat_broken = low.contains("broken") || low.contains("denied");
        extra.anticheat_supported = low.contains("supported") || low.contains("running");
        extra.anticheat_note = Some(info.clone());
    }

    let rig = local_rig_profile();
    extra.rig_estimate = Some(estimate_rig_performance(
        rig,
        extra.valve_fps.as_ref(),
        &extra.pc_min_specs,
        &extra.pc_rec_specs,
    ));

    extra
}

/// Phase 2 (Non-Blocking Background Telemetry Stream):
/// Spawns concurrent threads ONLY for secondary endpoints that missed disk cache (plus live players)
/// and invokes `on_patch` immediately as each individual call completes — zero tail-latency barrier.
pub fn stream_store_dossier_telemetry<F>(appid: u32, title: &str, on_patch: F)
where
    F: Fn(StoreDossierPatch) + Send + Sync,
{
    let need_pdb = read_protondb_disk_cache(appid).is_none();
    let need_deck = crate::launch_opts::read_deck_compat_disk_cache(appid).is_none();
    let need_hltb = crate::steam::read_hltb_disk_cache(appid).is_none();
    let need_low = read_historical_low_disk_cache(appid).is_none();
    let need_fps = crate::perf_est::read_valve_fps_disk_cache(appid).is_none();
    let (_, renodx_fresh) = crate::launch_opts::lookup_renodx_hdr_cached_only(title);

    std::thread::scope(|s| {
        let cb = &on_patch;
        s.spawn(move || {
            let v = curl_get_text(
                &format!("https://api.steampowered.com/ISteamUserStats/GetNumberOfCurrentPlayers/v1/?appid={appid}"),
                "3",
            )
            .and_then(|raw| extract_json_u32(&raw, "\"player_count\":"));
            cb(StoreDossierPatch::LivePlayers(v));
        });
        if need_pdb {
            s.spawn(move || {
                cb(StoreDossierPatch::ProtonDb(fetch_protondb_tier_cached(appid)));
            });
        }
        if need_deck {
            s.spawn(move || {
                cb(StoreDossierPatch::DeckCompat(fetch_deck_compat_report(appid)));
            });
        }
        if need_hltb {
            s.spawn(move || {
                cb(StoreDossierPatch::Hltb(fetch_hltb_hours(appid, title)));
            });
        }
        if need_low {
            s.spawn(move || {
                cb(StoreDossierPatch::HistoricalLow(fetch_historical_low_usd(appid)));
            });
        }
        if need_fps {
            s.spawn(move || {
                cb(StoreDossierPatch::ValveFps(fetch_valve_framerate_stats(appid)));
            });
        }
        if !renodx_fresh {
            s.spawn(move || {
                cb(StoreDossierPatch::RenoDx(lookup_renodx_hdr(title)));
            });
        }
    });
}

/// Convenience synchronous wrapper (used by tests / one-shot callers).
#[allow(dead_code)]
pub fn fetch_store_dossier(appid: u32, title: &str, cc: &str) -> StoreDossierExtra {
    let extra = std::sync::Mutex::new(fetch_store_dossier_core(appid, title, cc));
    stream_store_dossier_telemetry(appid, title, |patch| {
        if let Ok(mut g) = extra.lock() {
            g.apply_patch(patch);
        }
    });
    extra.into_inner().unwrap_or_default()
}

fn extract_appdetails_descriptions(raw: &str, array_key: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let Some(pos) = raw.find(array_key) else {
        return out;
    };
    let slice = &raw[pos + array_key.len()..];
    let end = slice.find(']').unwrap_or(slice.len());
    let mut cur = 0usize;
    while let Some(rel) = slice[cur..end].find("\"description\":\"") {
        let start = cur + rel + "\"description\":\"".len();
        if let Some(val) = read_json_string_at(slice, start) {
            let clean = decode_html_text(&val);
            if !clean.is_empty() && !out.contains(&clean) {
                out.push(clean);
                if out.len() >= max {
                    break;
                }
            }
        }
        cur = start + 4;
    }
    out
}

/// Instant 0 ms disk-cache read for CheapShark historical low (24h positive, 4h `"none"` negative).
fn read_historical_low_disk_cache(appid: u32) -> Option<Option<f32>> {
    let cache_p = crate::steam::app_cache_dir()
        .join("hist_low")
        .join(format!("{appid}.txt"));
    let meta = fs::metadata(&cache_p).ok()?;
    let age = meta.modified().ok()?.elapsed().ok()?;
    let raw = fs::read_to_string(&cache_p).ok()?;
    let t = raw.trim();
    if t == "none" {
        return (age.as_secs() < 4 * 3600).then_some(None);
    }
    if age.as_secs() < 24 * 3600 {
        return t.parse::<f32>().ok().map(Some);
    }
    None
}

/// Fetch all-time historical low price (USD) from CheapShark's free public API (24h positive / 4h negative cache).
fn fetch_historical_low_usd(appid: u32) -> Option<f32> {
    if let Some(hit) = read_historical_low_disk_cache(appid) {
        return hit;
    }
    let cache_dir = crate::steam::app_cache_dir().join("hist_low");
    let cache_p = cache_dir.join(format!("{appid}.txt"));
    let write_neg = || {
        let _ = fs::create_dir_all(&cache_dir);
        let _ = fs::write(&cache_p, "none");
    };

    let deals_url = format!("https://www.cheapshark.com/api/1.0/deals?steamAppID={appid}&pageSize=1");
    let Ok(out1) = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "2",
            "--max-time",
            "2.5",
            "-A",
            "SteamRust/0.1 (linux-native-client)",
            &deals_url,
        ])
        .stderr(Stdio::null())
        .output()
    else {
        write_neg();
        return None;
    };
    if !out1.status.success() {
        write_neg();
        return None;
    }
    let body1 = String::from_utf8_lossy(&out1.stdout);
    let Some(game_id) = extract_json_str(&body1, "\"gameID\":\"") else {
        write_neg();
        return None;
    };
    if game_id.is_empty() || !game_id.bytes().all(|b| b.is_ascii_digit()) {
        write_neg();
        return None;
    }

    let game_url = format!("https://www.cheapshark.com/api/1.0/games?id={game_id}");
    let Ok(out2) = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "2",
            "--max-time",
            "2.5",
            "-A",
            "SteamRust/0.1 (linux-native-client)",
            &game_url,
        ])
        .stderr(Stdio::null())
        .output()
    else {
        write_neg();
        return None;
    };
    if !out2.status.success() {
        write_neg();
        return None;
    }
    let body2 = String::from_utf8_lossy(&out2.stdout);
    let Some(low_pos) = body2.find("\"cheapestPriceEver\"") else {
        write_neg();
        return None;
    };
    let Some(price_str) = extract_json_str(&body2[low_pos..], "\"price\":\"") else {
        write_neg();
        return None;
    };
    let Some(price) = price_str.parse::<f32>().ok() else {
        write_neg();
        return None;
    };

    let _ = fs::create_dir_all(&cache_dir);
    let _ = fs::write(&cache_p, format!("{price:.2}"));
    Some(price)
}

/// Batched call to Valve's public `IStoreBrowseService/GetItems/v1/` (50+ AppIDs in 1 HTTP request!).
pub fn fetch_browse_items_batch(
    appids: &[u32],
    cc: &str,
    include_screenshots: bool,
) -> Vec<StoreItem> {
    if appids.is_empty() {
        return Vec::new();
    }
    let ids_json: String = appids
        .iter()
        .map(|id| format!("{{\"appid\":{id}}}"))
        .collect::<Vec<_>>()
        .join(",");
    let cc_use = if cc.is_empty() { "US" } else { cc };
    let input_json = format!(
        "{{\"ids\":[{ids_json}],\"context\":{{\"language\":\"english\",\"country_code\":\"{cc_use}\"}},\"data_request\":{{\"include_basic_info\":true,\"include_assets\":true,\"include_reviews\":true,\"include_release\":true,\"include_platforms\":true,\"include_screenshots\":{include_screenshots}}}}}"
    );
    let url = format!(
        "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}",
        percent_encode(&input_json)
    );
    let Some(raw) = curl_get_text(&url, "8").or_else(|| {
        std::thread::sleep(std::time::Duration::from_millis(250));
        curl_get_text(&url, "12")
    }) else {
        return Vec::new();
    };
    parse_store_browse_items_json(&raw)
}

/// Pure parser for `IStoreBrowseService/GetItems/v1/` JSON response.
pub fn parse_store_browse_items_json(raw: &str) -> Vec<StoreItem> {
    let mut out = Vec::new();
    let Some(arr_pos) = raw.find("\"store_items\":[") else {
        return out;
    };
    let slice = &raw[arr_pos + "\"store_items\":[".len()..];
    for obj in split_top_level_json_objects(slice) {
        let Some(appid) = extract_json_u32(obj, "\"appid\":")
            .or_else(|| extract_json_u32(obj, "\"id\":"))
        else {
            continue;
        };
        let Some(name) = extract_json_str(obj, "\"name\":\"") else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let is_free = obj.contains("\"is_free\":true");
        let short_desc = extract_json_str(obj, "\"short_description\":\"")
            .map(|s| decode_html_text(&s))
            .unwrap_or_default();

        let developer = obj
            .find("\"developers\":[")
            .and_then(|p| extract_json_str(&obj[p..], "\"name\":\""))
            .unwrap_or_default();

        let release_year = obj
            .find("\"release\":{")
            .and_then(|p| {
                let block = extract_json_object_block(&obj[p + "\"release\":".len()..]);
                extract_json_u32(block, "\"steam_release_date\":")
            })
            .filter(|&ts| ts > 946_684_800)
            .map(|ts| (1970 + ts / 31_557_600) as u16);

        let (review_label, review_pct, review_count) = obj
            .find("\"summary_filtered\":{")
            .map(|p| {
                let r = extract_json_object_block(&obj[p + "\"summary_filtered\":".len()..]);
                let lbl = extract_json_str(r, "\"review_score_label\":\"").unwrap_or_default();
                let pct = extract_json_u32(r, "\"percent_positive\":")
                    .unwrap_or(0)
                    .min(100) as u8;
                let cnt = extract_json_u32(r, "\"review_count\":").unwrap_or(0);
                (lbl, pct, cnt)
            })
            .unwrap_or_default();

        let (deck_category, linux_native) = obj
            .find("\"platforms\":{")
            .map(|p| {
                let block = extract_json_object_block(&obj[p + "\"platforms\":".len()..]);
                let dc = extract_json_u32(block, "\"steam_deck_compat_category\":")
                    .unwrap_or(0)
                    .min(3) as u8;
                let lx = block.contains("\"linux\":true") || block.contains("\"steamos_linux\":true");
                (dc, lx)
            })
            .unwrap_or((0, false));

        // Price block (`best_purchase_option`) — string-aware JSON object slice
        let (final_cents, initial_cents, discount_pct, formatted_final, formatted_original, currency) =
            obj.find("\"best_purchase_option\":{")
                .map(|p| {
                    let b = extract_json_object_block(&obj[p + "\"best_purchase_option\":".len()..]);
                    let fc = extract_json_str(b, "\"final_price_in_cents\":\"")
                        .and_then(|s| s.parse::<u32>().ok())
                        .or_else(|| extract_json_u32(b, "\"final_price_in_cents\":"))
                        .unwrap_or(0);
                    let ic = extract_json_str(b, "\"original_price_in_cents\":\"")
                        .and_then(|s| s.parse::<u32>().ok())
                        .or_else(|| extract_json_u32(b, "\"original_price_in_cents\":"))
                        .unwrap_or(fc);
                    let dp = extract_json_u32(b, "\"discount_pct\":").unwrap_or(0).min(100) as u8;
                    let ff = extract_json_str(b, "\"formatted_final_price\":\"").unwrap_or_default();
                    let fo =
                        extract_json_str(b, "\"formatted_original_price\":\"").unwrap_or_default();
                    let cur = ff
                        .split_whitespace()
                        .find(|t| t.chars().all(|c| c.is_ascii_alphabetic()) && t.len() == 3)
                        .unwrap_or("")
                        .to_string();
                    (fc, ic, dp, ff, fo, cur)
                })
                .unwrap_or_default();

        // Official Steam CDN asset URLs using string-aware `extract_json_object_block`
        // (crucial because `asset_url_format` contains `${FILENAME}` with a literal `}`!)
        let base_cdn = "https://shared.akamai.steamstatic.com/store_item_assets/";
        let (hero_url, capsule_2x3_url, logo_url, header_url) = obj
            .find("\"assets\":{")
            .map(|p| {
                let b = extract_json_object_block(&obj[p + "\"assets\":".len()..]);
                let fmt = extract_json_str(b, "\"asset_url_format\":\"")
                    .unwrap_or_else(|| format!("steam/apps/{appid}/${{FILENAME}}"));
                let resolve_asset = |keys: &[&str], fallback_name: &str| -> String {
                    let fname = keys
                        .iter()
                        .find_map(|k| extract_json_str(b, k).filter(|s| !s.is_empty()))
                        .unwrap_or_else(|| fallback_name.to_string());
                    format!("{base_cdn}{}", fmt.replace("${FILENAME}", &fname))
                };
                let hero = resolve_asset(&["\"library_hero_2x\":\"", "\"library_hero\":\""], "library_hero.jpg");
                let cap = resolve_asset(
                    &["\"library_capsule\":\"", "\"hero_capsule\":\"", "\"main_capsule\":\""],
                    "library_600x900.jpg",
                );
                let logo = format!("{base_cdn}{}", fmt.replace("${FILENAME}", "logo.png"));
                let hdr = resolve_asset(&["\"header\":\"", "\"main_capsule\":\""], "header.jpg");
                (hero, cap, logo, hdr)
            })
            .unwrap_or_else(|| {
                (
                    format!("{base_cdn}steam/apps/{appid}/library_hero.jpg"),
                    format!("{base_cdn}steam/apps/{appid}/library_600x900.jpg"),
                    format!("{base_cdn}steam/apps/{appid}/logo.png"),
                    format!("{base_cdn}steam/apps/{appid}/header.jpg"),
                )
            });

        out.push(StoreItem {
            appid,
            name,
            developer,
            release_year,
            short_desc,
            currency,
            initial_cents,
            final_cents,
            discount_pct,
            is_free,
            formatted_original,
            formatted_final,
            concurrent_players: 0,
            peak_players: 0,
            review_label,
            review_pct,
            review_count,
            deck_category,
            linux_native,
            hero_url,
            capsule_2x3_url,
            logo_url,
            header_url,
            fallback_colors: palette_seed_for_appid(appid),
        });
    }
    out
}

/// Pure parser for `ISteamChartsService/GetMostPlayedGames/v1/` JSON response -> `(appid, peak_in_game)`.
pub fn parse_most_played_json(raw: &str) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let Some(pos) = raw.find("\"ranks\":[") else {
        return out;
    };
    let slice = &raw[pos + "\"ranks\":[".len()..];
    for obj in split_top_level_json_objects(slice) {
        if let Some(appid) = extract_json_u32(obj, "\"appid\":") {
            let peak = extract_json_u32(obj, "\"peak_in_game\":")
                .or_else(|| extract_json_u32(obj, "\"concurrent_in_game\":"))
                .unwrap_or(0);
            out.push((appid, peak));
        }
    }
    out
}

fn parse_featured_category_items(raw: &str, key: &str, limit: usize) -> Vec<StoreItem> {
    let mut out = Vec::new();
    let Some(sec_pos) = raw.find(key) else {
        return out;
    };
    let rest = &raw[sec_pos..];
    let Some(items_pos) = rest.find("\"items\":[") else {
        return out;
    };
    let slice = &rest[items_pos + "\"items\":[".len()..];
    for obj in split_top_level_json_objects(slice) {
        if out.len() >= limit {
            break;
        }
        let Some(appid) = extract_json_u32(obj, "\"id\":") else {
            continue;
        };
        let name = extract_json_str(obj, "\"name\":\"").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let discount_pct = extract_json_u32(obj, "\"discount_percent\":")
            .unwrap_or(0)
            .min(100) as u8;
        let initial_cents = extract_json_u32(obj, "\"original_price\":").unwrap_or(0);
        let final_cents = extract_json_u32(obj, "\"final_price\":").unwrap_or(0);
        let currency = extract_json_str(obj, "\"currency\":\"").unwrap_or_default();
        let header_url = extract_json_str(obj, "\"header_image\":\"")
            .or_else(|| extract_json_str(obj, "\"large_capsule_image\":\""))
            .map(|s| s.replace("\\/", "/"))
            .unwrap_or_default();
        let is_free = final_cents == 0 && initial_cents == 0;

        out.push(StoreItem {
            appid,
            name,
            currency: currency.clone(),
            initial_cents,
            final_cents,
            discount_pct,
            is_free,
            formatted_original: if initial_cents > 0 {
                format_cents_price(initial_cents, &currency)
            } else {
                String::new()
            },
            formatted_final: if final_cents > 0 {
                format_cents_price(final_cents, &currency)
            } else {
                String::new()
            },
            header_url,
            fallback_colors: palette_seed_for_appid(appid),
            ..Default::default()
        });
    }
    out
}

/// Parse Valve's raw HTML `pc_requirements` / `linux_requirements` into crisp `(Key, Value)` Technical Ledger rows.
pub fn parse_steam_req_html(html: &str) -> Vec<(String, String)> {
    let decoded = html
        .replace("\\r", "")
        .replace("\\n", "\n")
        .replace("\\t", " ")
        .replace("\\/", "/")
        .replace("\\u00ae", "®")
        .replace("\\u2122", "™")
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("</li>", "\n");

    let mut rows = Vec::new();
    for raw_line in decoded.lines() {
        let stripped = strip_html_tags(raw_line);
        let clean = decode_html_text(&stripped);
        let trimmed = clean.trim();
        if trimmed.is_empty()
            || trimmed.eq_ignore_ascii_case("minimum:")
            || trimmed.eq_ignore_ascii_case("recommended:")
        {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let mut val = v.trim().to_string();
            if !key.is_empty() && key.len() <= 24 && !val.is_empty() {
                if key.eq_ignore_ascii_case("additional notes") && val.chars().count() > 190 {
                    let cut: String = val.chars().take(190).collect();
                    val = format!("{}…", cut.trim_end());
                }
                rows.push((key.to_string(), val));
            }
        }
    }
    rows
}

fn strip_html_tags(s: &str) -> String {
    strip_html_tags_with_br(s, " ")
}

/// Strip raw HTML tags (`<br>`, `<p>`, `<strong>`, `<a ...>`) before decoding entities so
/// legitimate `&lt;`/`&gt;` entities are preserved while Steam HTML markup never leaks to the UI.
fn strip_html_tags_with_br(s: &str, br_replacement: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            let mut tag = String::new();
            let mut closed = false;
            for tc in chars.by_ref() {
                if tc == '>' {
                    closed = true;
                    break;
                }
                tag.push(tc);
            }
            if !closed {
                out.push('<');
                out.push_str(&tag);
            } else {
                let low = tag.trim().to_ascii_lowercase();
                if low == "br" || low == "br/" || low == "br /" || low.starts_with("br ") {
                    out.push_str(br_replacement);
                } else {
                    out.push(' ');
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn decode_html_text_with_br(s: &str, br_replacement: &str) -> String {
    let unescaped = s
        .replace("\\/", "/")
        .replace("\\r\\n", " ")
        .replace("\\n", " ")
        .replace("\\\"", "\"");
    strip_html_tags_with_br(&unescaped, br_replacement)
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn decode_html_text(s: &str) -> String {
    decode_html_text_with_br(s, " ")
}

fn decode_html_notice(s: &str) -> String {
    decode_html_text_with_br(s, " · ")
}

/// Extract a balanced `{ ... }` JSON object block starting at the first `{`, ignoring braces inside strings.
fn extract_json_object_block(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    let mut start: Option<usize> = None;
    for (i, &b) in bytes.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    start = Some(i);
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(st) = start {
                        return &s[st..=i];
                    }
                }
            }
            _ => {}
        }
    }
    s
}

/// Split top-level `{ ... }` JSON objects inside a JSON array slice (stops at matching `]`).
fn split_top_level_json_objects(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    let mut obj_start: Option<usize> = None;

    for (i, &b) in bytes.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    obj_start = Some(i);
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(st) = obj_start.take() {
                        out.push(&s[st..=i]);
                    }
                }
            }
            b']' if depth == 0 => break,
            _ => {}
        }
    }
    out
}

fn extract_json_u32(s: &str, key: &str) -> Option<u32> {
    let pos = s.find(key)? + key.len();
    let rest = s[pos..].trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse::<u32>().ok()
}

fn extract_json_str(s: &str, key: &str) -> Option<String> {
    let pos = s.find(key)? + key.len();
    read_json_string_at(s, pos)
}

fn read_json_string_at(s: &str, start: usize) -> Option<String> {
    let mut out = String::new();
    let mut chars = s[start..].chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => {}
                't' => out.push(' '),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Ok(code) = u16::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(code as u32) {
                            out.push(ch);
                        }
                    }
                }
                other => out.push(other),
            }
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

#[cfg(test)]
mod dossier_patch_tests {
    use super::*;

    #[test]
    fn apply_patch_streams_secondary_telemetry_into_core_dossier() {
        let mut extra = StoreDossierExtra {
            appid: 1808500,
            detailed_desc: "Loaded instantly from Phase 1".into(),
            ..Default::default()
        };
        extra.apply_patch(StoreDossierPatch::LivePlayers(Some(42_500)));
        extra.apply_patch(StoreDossierPatch::ProtonDb(Some("Platinum".into())));
        extra.apply_patch(StoreDossierPatch::Hltb(Some(24.5)));
        extra.apply_patch(StoreDossierPatch::HistoricalLow(Some(19.99)));
        extra.apply_patch(StoreDossierPatch::RenoDx(Some("Native".into())));

        assert_eq!(extra.live_players, Some(42_500));
        assert_eq!(extra.protondb_tier.as_deref(), Some("Platinum"));
        assert_eq!(extra.hltb_hours, Some(24.5));
        assert_eq!(extra.historical_low_usd, Some(19.99));
        assert_eq!(extra.renodx_hdr.as_deref(), Some("Native"));
    }

    #[test]
    fn decode_html_notice_strips_br_and_tags_without_eating_entities() {
        assert_eq!(
            decode_html_notice("Denuvo Anti-tamper<br>5 different PC within a day machine activation limit"),
            "Denuvo Anti-tamper · 5 different PC within a day machine activation limit"
        );
        assert_eq!(
            decode_html_text("<strong>Fast</strong> &amp; &lt;5ms<br/>startup"),
            "Fast & <5ms startup"
        );
    }
}
