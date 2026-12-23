use crate::launch_opts::SystemLaunchProfile;
use crate::steam::{app_cache_dir, discover_install_drives};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

/// One hardware cluster entry returned by Valve's live public
/// `IGamePerformanceStatsService/GetGameFrameRateStats/v1/` endpoint.
#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct ValveFpsCluster {
    pub cluster_id: u64,
    pub label: String,
    pub report_days: u32,
    pub report_count: u64,
    pub mean_fps: f32,
    /// 25 buckets in 5-FPS increments (`idx * 5` FPS -> % of sessions, verified from SteamUI `sp.js`).
    pub histogram: Vec<f32>,
    pub dominant_fps: u32,
    pub dominant_pct: u32,
}

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct ValveFrameRateStats {
    pub appid: u32,
    pub deck_lcd: Option<ValveFpsCluster>,
    pub deck_oled: Option<ValveFpsCluster>,
    /// Any additional non-Deck clusters Valve publishes in the future (e.g. Steam Machine / PC clusters).
    pub extra_clusters: Vec<ValveFpsCluster>,
}

impl ValveFrameRateStats {
    pub fn preferred_deck(&self) -> Option<&ValveFpsCluster> {
        self.deck_oled.as_ref().or(self.deck_lcd.as_ref())
    }

    pub fn total_reports(&self) -> u64 {
        self.deck_lcd.as_ref().map(|c| c.report_count).unwrap_or(0)
            + self.deck_oled.as_ref().map(|c| c.report_count).unwrap_or(0)
            + self.extra_clusters.iter().map(|c| c.report_count).sum::<u64>()
    }
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct LocalRigProfile {
    pub gpu_name: String,
    pub gpu_vram_gb: f32,
    /// Relative rasterization strength compared to Steam Deck APU (Van Gogh RDNA2 8-CU @ 15W = 1.00).
    pub gpu_rel_vs_deck: f32,
    pub gpu_matched: bool,
    pub supports_dlss: bool,
    pub supports_dlss_fg: bool,
    pub supports_fsr_fg: bool,
    pub cpu_name: String,
    pub cpu_threads: u32,
    /// Relative gaming CPU throughput compared to Steam Deck Zen 2 4C/8T @ 15W = 1.00.
    pub cpu_rel_vs_deck: f32,
    pub ram_gb: f32,
    pub res_w: u32,
    pub res_h: u32,
    pub refresh_hz: u32,
    pub max_drive_free_gb: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FitStatus {
    Ok,
    Tight,
    Short,
    Unknown,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct RigFpsEstimate {
    pub rig_summary: String,
    pub res_label: String,
    pub deck_anchor_summary: String,
    /// Estimated native FPS band on the user's rig (None if Valve has no Deck telemetry yet).
    pub native_low: Option<u32>,
    pub native_high: Option<u32>,
    /// Optional upscaling (DLSS/FSR Quality) and Frame Gen projected bands.
    pub upscaled_label: Option<String>,
    pub fg_label: Option<String>,
    pub headline: String,
    pub note: String,
    pub deck_saturated: bool,
    pub vram_status: FitStatus,
    pub vram_note: String,
    pub ram_status: FitStatus,
    pub ram_note: String,
    pub disk_status: FitStatus,
    pub disk_note: String,
}

static LOCAL_RIG: OnceLock<LocalRigProfile> = OnceLock::new();

pub fn local_rig_profile() -> &'static LocalRigProfile {
    LOCAL_RIG.get_or_init(LocalRigProfile::detect)
}

impl LocalRigProfile {
    pub fn detect() -> Self {
        let sys = SystemLaunchProfile::detect();
        let (gpu_name, gpu_vram_gb) = detect_gpu_and_vram();
        let (gpu_rel_vs_deck, gpu_matched, supports_dlss, supports_dlss_fg, supports_fsr_fg) =
            lookup_gpu_perf_vs_deck(&gpu_name);
        let (cpu_name, cpu_threads) = detect_cpu_info();
        let cpu_rel_vs_deck = lookup_cpu_perf_vs_deck(&cpu_name, cpu_threads);
        let ram_gb = detect_ram_gb();
        let res_w = if sys.monitor_w > 0 { sys.monitor_w } else { 1920 };
        let res_h = if sys.monitor_h > 0 { sys.monitor_h } else { 1080 };
        let refresh_hz = if sys.refresh_hz >= 30 {
            sys.refresh_hz
        } else {
            60
        };
        let max_drive_free_gb = discover_install_drives()
            .into_iter()
            .map(|d| d.free_gb)
            .fold(0.0f32, f32::max);

        Self {
            gpu_name,
            gpu_vram_gb,
            gpu_rel_vs_deck,
            gpu_matched,
            supports_dlss,
            supports_dlss_fg,
            supports_fsr_fg,
            cpu_name,
            cpu_threads,
            cpu_rel_vs_deck,
            ram_gb,
            res_w,
            res_h,
            refresh_hz,
            max_drive_free_gb,
        }
    }
}

fn fps_cache_path(appid: u32) -> PathBuf {
    app_cache_dir().join("fps_stats").join(format!("{appid}.json"))
}

/// Fetch Valve's public crowdsourced framerate stats (`IGamePerformanceStatsService/GetGameFrameRateStats/v1/`)
/// with 24h local disk cache. Zero API key required.
/// Instant 0 ms disk-cache read for Valve Deck/PC Framerate Stats.
/// Returns `Some(Some(stats))` on fresh 24h positive hit, `Some(None)` on fresh 6h negative hit,
/// or `None` when missing/stale and a network fetch is needed.
pub fn read_valve_fps_disk_cache(appid: u32) -> Option<Option<ValveFrameRateStats>> {
    if appid == 0 {
        return Some(None);
    }
    let cache_p = fps_cache_path(appid);
    let meta = fs::metadata(&cache_p).ok()?;
    let age = meta.modified().ok()?.elapsed().ok()?;
    let raw = fs::read_to_string(&cache_p).ok()?;
    let trimmed = raw.trim();
    if trimmed == "none" {
        return (age.as_secs() < 6 * 3600).then_some(None);
    }
    if age.as_secs() >= 24 * 3600 || trimmed.is_empty() {
        return None;
    }
    Some(parse_valve_framerate_stats_json(appid, trimmed))
}

pub fn fetch_valve_framerate_stats(appid: u32) -> Option<ValveFrameRateStats> {
    if appid == 0 {
        return None;
    }
    if let Some(hit) = read_valve_fps_disk_cache(appid) {
        return hit;
    }
    let cache_p = fps_cache_path(appid);
    let write_neg = || {
        if let Some(parent) = cache_p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&cache_p, "none");
    };

    let url = format!(
        "https://api.steampowered.com/IGamePerformanceStatsService/GetGameFrameRateStats/v1/?input_json=%7B%22appid%22:{appid}%7D"
    );
    let Ok(out) = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "2",
            "--max-time",
            "3",
            &url,
        ])
        .stderr(Stdio::null())
        .output()
    else {
        write_neg();
        return None;
    };
    if !out.status.success() {
        write_neg();
        return None;
    }
    let body = String::from_utf8_lossy(&out.stdout).into_owned();
    let Some(parsed) = parse_valve_framerate_stats_json(appid, &body) else {
        write_neg();
        return None;
    };
    if let Some(parent) = cache_p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&cache_p, &body);
    Some(parsed)
}

pub fn parse_valve_framerate_stats_json(appid: u32, json: &str) -> Option<ValveFrameRateStats> {
    let arr_start = json.find("\"frame_rates\":[")?;
    let mut rest = &json[arr_start + "\"frame_rates\":[".len()..];
    let mut stats = ValveFrameRateStats {
        appid,
        ..Default::default()
    };

    while let Some(obj_start) = rest.find('{') {
        let slice = &rest[obj_start..];
        let Some(obj_end) = slice.find('}') else {
            break;
        };
        let obj = &slice[..=obj_end];
        rest = &slice[obj_end + 1..];

        let cluster_id = extract_u64_field(obj, "\"clusterid\":")?;
        let report_days = extract_u64_field(obj, "\"report_days\":").unwrap_or(0) as u32;
        let report_count = extract_u64_field(obj, "\"report_count\":").unwrap_or(0);
        let mean_fps = extract_f32_field(obj, "\"mean_frame_rate\":").unwrap_or(0.0);
        let histogram = extract_f32_array(obj, "\"frame_rate_histogram\":[");

        if mean_fps <= 0.0 && histogram.is_empty() {
            continue;
        }

        let (dominant_fps, dominant_pct) = histogram
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, pct)| ((i as u32) * 5, pct.round() as u32))
            .unwrap_or((mean_fps.round() as u32, 0));

        let label = match cluster_id {
            3 => "Steam Deck LCD".to_string(),
            4 => "Steam Deck OLED".to_string(),
            other => format!("Steam Cluster #{other}"),
        };

        let cluster = ValveFpsCluster {
            cluster_id,
            label,
            report_days,
            report_count,
            mean_fps,
            histogram,
            dominant_fps,
            dominant_pct,
        };

        match cluster_id {
            3 => stats.deck_lcd = Some(cluster),
            4 => stats.deck_oled = Some(cluster),
            _ => stats.extra_clusters.push(cluster),
        }
    }

    if stats.deck_lcd.is_none() && stats.deck_oled.is_none() && stats.extra_clusters.is_empty() {
        None
    } else {
        Some(stats)
    }
}

/// Estimate realistic performance on the user's detected rig by anchoring to Valve's live Steam Deck
/// telemetry (when available) + relative GPU/CPU strength tables + resolution pixel scaling + spec fit.
pub fn estimate_rig_performance(
    rig: &LocalRigProfile,
    valve_fps: Option<&ValveFrameRateStats>,
    pc_min_specs: &[(String, String)],
    pc_rec_specs: &[(String, String)],
) -> RigFpsEstimate {
    let res_label = format!("{}×{} @ {}Hz", rig.res_w, rig.res_h, rig.refresh_hz);
    let short_gpu = shorten_gpu_name(&rig.gpu_name);
    let rig_summary = if rig.gpu_vram_gb >= 1.0 {
        format!(
            "{short_gpu} ({:.0} GB) · {} · {:.0} GB RAM",
            rig.gpu_vram_gb, res_label, rig.ram_gb
        )
    } else {
        format!("{short_gpu} · {} · {:.0} GB RAM", res_label, rig.ram_gb)
    };

    // Spec checks (VRAM, RAM, Storage) from already-parsed Steam HTML specs
    let req_vram = parse_required_vram_gb(pc_rec_specs).or_else(|| parse_required_vram_gb(pc_min_specs));
    let (vram_status, vram_note) = match (rig.gpu_vram_gb >= 1.0, req_vram) {
        (true, Some(req)) if rig.gpu_vram_gb + 0.5 >= req => (
            FitStatus::Ok,
            format!("VRAM OK ({:.0} / {:.0} GB rec)", rig.gpu_vram_gb, req),
        ),
        (true, Some(req)) if rig.gpu_vram_gb + 2.5 >= req => (
            FitStatus::Tight,
            format!("VRAM Tight ({:.0} / {:.0} GB rec)", rig.gpu_vram_gb, req),
        ),
        (true, Some(req)) => (
            FitStatus::Short,
            format!("VRAM Low ({:.0} / {:.0} GB rec)", rig.gpu_vram_gb, req),
        ),
        (true, None) => (FitStatus::Unknown, format!("VRAM {:.0} GB", rig.gpu_vram_gb)),
        _ => (FitStatus::Unknown, "VRAM —".into()),
    };

    let req_ram = parse_required_gb_field(pc_rec_specs, "memory")
        .or_else(|| parse_required_gb_field(pc_min_specs, "memory"));
    let (ram_status, ram_note) = match (rig.ram_gb >= 2.0, req_ram) {
        (true, Some(req)) if rig.ram_gb + 0.5 >= req => (
            FitStatus::Ok,
            format!("RAM OK ({:.0} / {:.0} GB)", rig.ram_gb, req),
        ),
        (true, Some(req)) => (
            FitStatus::Short,
            format!("RAM Low ({:.0} / {:.0} GB)", rig.ram_gb, req),
        ),
        (true, None) => (FitStatus::Unknown, format!("RAM {:.0} GB", rig.ram_gb)),
        _ => (FitStatus::Unknown, "RAM —".into()),
    };

    let req_disk = parse_required_gb_field(pc_rec_specs, "storage")
        .or_else(|| parse_required_gb_field(pc_min_specs, "storage"));
    let (disk_status, disk_note) = match (rig.max_drive_free_gb > 0.0, req_disk) {
        (true, Some(req)) if rig.max_drive_free_gb >= req * 1.15 => (
            FitStatus::Ok,
            format!("DISK OK ({:.0} GB req · {:.0} GB free)", req, rig.max_drive_free_gb),
        ),
        (true, Some(req)) if rig.max_drive_free_gb >= req => (
            FitStatus::Tight,
            format!("DISK Tight ({:.0} GB req · {:.0} GB free)", req, rig.max_drive_free_gb),
        ),
        (true, Some(req)) => (
            FitStatus::Short,
            format!("DISK Short ({:.0} GB req · {:.0} GB free)", req, rig.max_drive_free_gb),
        ),
        (_, Some(req)) => (FitStatus::Unknown, format!("~{:.0} GB req", req)),
        _ => (FitStatus::Unknown, "Disk req unlisted".into()),
    };

    // Parse Recommended PC GPU from Steam HTML specs (desktop calibration anchor)
    let rec_gpu_info = parse_recommended_gpu_spec(pc_rec_specs);
    let rec_gpu_rel = rec_gpu_info.as_ref().map(|(rel, _, _)| *rel);
    let rec_gpu_label = rec_gpu_info.as_ref().map(|(_, lbl, _)| lbl.as_str());
    let spec_mentions_upscaler = rec_gpu_info.as_ref().is_some_and(|(_, _, up)| *up);

    // Compute Recommended-GPU desktop anchor (60 FPS @ 1080p High; 48 FPS only for ultra-heavy UE5/RT >= 7.0x Deck specs)
    let px_vs_1080p = ((rig.res_w as f32 * rig.res_h as f32) / (1920.0 * 1080.0)).max(0.45);
    let spec_native_mid: Option<f32> = rec_gpu_rel.map(|rec_rel| {
        let rec_base_1080p = if spec_mentions_upscaler || rec_rel >= 7.0 {
            48.0
        } else {
            60.0
        };
        let px_exp = if rec_rel >= 7.0 {
            0.82
        } else if rec_rel >= 5.0 {
            0.72
        } else {
            0.78
        };
        (rec_base_1080p * (rig.gpu_rel_vs_deck / rec_rel) / px_vs_1080p.powf(px_exp))
            .clamp(15.0, 360.0)
    });

    // Apply VRAM penalty if rig is short on recommended VRAM (modest 12/16 GB gap is far milder than <8 GB)
    let vram_factor = match (vram_status, req_vram) {
        (FitStatus::Short, Some(req)) if rig.gpu_vram_gb >= 10.0 && req - rig.gpu_vram_gb <= 4.5 => {
            0.90
        }
        (FitStatus::Short, _) => 0.72,
        (FitStatus::Tight, _) => 0.90,
        _ => 1.0,
    };

    let deck_opt = valve_fps.and_then(|v| v.preferred_deck());
    if deck_opt.is_none() && spec_native_mid.is_none() {
        return RigFpsEstimate {
            rig_summary,
            res_label,
            deck_anchor_summary: "No Valve Deck FPS telemetry or GPU spec anchor published yet".into(),
            native_low: None,
            native_high: None,
            upscaled_label: None,
            fg_label: None,
            headline: "Awaiting FPS telemetry / GPU specs".into(),
            note: "Estimate unlocks automatically when Valve publishes Deck stats or Recommended GPU specs."
                .into(),
            deck_saturated: false,
            vram_status,
            vram_note,
            ram_status,
            ram_note,
            disk_status,
            disk_note,
        };
    }

    let deck_anchor_summary = if let (Some(vstats), Some(deck)) = (valve_fps, deck_opt) {
        format!(
            "{}: {:.0} FPS avg · {}% @ {} FPS ({} sessions)",
            deck.label,
            deck.mean_fps,
            deck.dominant_pct,
            deck.dominant_fps,
            format_compact_count(vstats.total_reports())
        )
    } else if let Some(lbl) = rec_gpu_label {
        format!("Recommended GPU anchor: {lbl} (no Valve Deck telemetry yet)")
    } else {
        "No Deck telemetry".into()
    };

    // Check if Deck is already hitting display/engine cap (e.g. Hades 98% @ 90 FPS, or 60 FPS engine cap)
    let oled_cap90 = valve_fps
        .and_then(|v| v.deck_oled.as_ref())
        .is_some_and(|c| c.dominant_fps >= 85 && c.dominant_pct >= 75);
    let lcd_cap60 = valve_fps
        .and_then(|v| v.deck_lcd.as_ref())
        .is_some_and(|c| c.dominant_fps >= 60 && c.dominant_pct >= 80);
    let both_cap60 = valve_fps
        .and_then(|v| v.deck_lcd.as_ref())
        .is_some_and(|c| c.dominant_fps == 60 && c.dominant_pct >= 30)
        && valve_fps.and_then(|v| v.deck_oled.as_ref()).is_some_and(|c| {
            let above_60: f32 = c.histogram.iter().skip(13).sum();
            above_60 < 2.0 && c.mean_fps <= 59.0
        });
    let deck_saturated =
        oled_cap90 || (valve_fps.is_some_and(|v| v.deck_oled.is_none()) && lcd_cap60);

    // Pixel scaling vs Deck 1280x800 (1.024M px) + Deck-Low/FSR -> Desktop-High normalization.
    // Heavy UE5/modern AAA titles run on Steam Deck at 800p Low + FSR (~500p internal); scaling
    // raw Deck FPS straight to desktop High-Ultra without a quality factor overestimates by 2-3x.
    let px_ratio = ((rig.res_w as f32 * rig.res_h as f32) / (1280.0 * 800.0)).max(0.5);
    let is_ultra_heavy = rec_gpu_rel.is_some_and(|r| r >= 7.0);

    let (raw_mid, cpu_ceiling, anchor_note) = match (deck_opt, spec_native_mid) {
        (Some(deck), Some(spec_mid)) => {
            let px_exp = if is_ultra_heavy {
                0.80
            } else if rec_gpu_rel.is_some_and(|r| r >= 3.5) {
                0.72
            } else {
                0.68
            };
            // Deck users commonly cap games at 30/40/45 FPS for battery, so avoid harsh extra
            // discounts outside ultra-heavy UE5/RT titles (rec_gpu >= 7.0x Deck).
            let deck_quality_norm = if is_ultra_heavy {
                0.50
            } else if rec_gpu_rel.is_some_and(|r| r >= 5.0) {
                0.72
            } else if rec_gpu_rel.is_some_and(|r| r >= 3.5) {
                0.90
            } else {
                1.00
            };
            let gpu_scale = rig.gpu_rel_vs_deck / px_ratio.powf(px_exp);
            let deck_mid = (deck.mean_fps * gpu_scale * deck_quality_norm).clamp(15.0, 480.0);
            let cpu_ceil = deck.mean_fps * rig.cpu_rel_vs_deck.powf(0.85) * 1.85;
            // Balanced fusion for standard titles; conservative weighting only for ultra-heavy UE5/RT specs
            let lo = deck_mid.min(spec_mid);
            let hi = deck_mid.max(spec_mid);
            let fused = if is_ultra_heavy {
                lo * 0.65 + hi * 0.35
            } else {
                (lo + hi) * 0.50
            }
            .min(cpu_ceil)
            .clamp(15.0, 480.0);
            let note = format!(
                "Calibrated from Deck ({:.0} FPS) + Rec GPU ({}) → {} ({:.1}× GPU, {:.1}× px).",
                deck.mean_fps,
                rec_gpu_label.unwrap_or("Spec"),
                short_gpu,
                rig.gpu_rel_vs_deck,
                px_ratio
            );
            (fused, cpu_ceil, note)
        }
        (Some(deck), None) => {
            let px_exp = if deck.mean_fps <= 42.0 { 0.72 } else { 0.66 };
            let deck_quality_norm = if deck.mean_fps <= 34.0 {
                0.72
            } else if deck.mean_fps <= 48.0 {
                0.88
            } else {
                1.00
            };
            let gpu_scale = rig.gpu_rel_vs_deck / px_ratio.powf(px_exp);
            let cpu_ceil = deck.mean_fps * rig.cpu_rel_vs_deck.powf(0.85) * 1.85;
            let mid = (deck.mean_fps * gpu_scale * deck_quality_norm)
                .min(cpu_ceil)
                .clamp(15.0, 480.0);
            let note = format!(
                "Scaled from Valve Deck ({:.0} FPS @ 800p, quality-adjusted) → {} ({:.1}× GPU, {:.1}× px).",
                deck.mean_fps, short_gpu, rig.gpu_rel_vs_deck, px_ratio
            );
            (mid, cpu_ceil, note)
        }
        (None, Some(spec_mid)) => {
            let cpu_ceil = (spec_mid * 1.35 * rig.cpu_rel_vs_deck.powf(0.35)).clamp(45.0, 360.0);
            let note = format!(
                "Estimated from Recommended GPU ({}) → {} @ {}×{} (awaiting Valve Deck telemetry).",
                rec_gpu_label.unwrap_or("Spec"),
                short_gpu,
                rig.res_w,
                rig.res_h
            );
            (spec_mid.min(cpu_ceil), cpu_ceil, note)
        }
        (None, None) => unreachable!(),
    };

    let adj_mid = (raw_mid * vram_factor).clamp(15.0, 480.0);

    let (native_low, native_high, headline, note) = if deck_saturated && rig.gpu_rel_vs_deck >= 1.5 {
        let cap = rig.refresh_hz.max(120);
        let dom = deck_opt.map(|d| d.dominant_fps).unwrap_or(90);
        (
            Some(cap),
            Some(cap),
            format!("EST. {cap}+ FPS (Monitor Cap)"),
            format!(
                "Deck already saturates {} FPS — {} ({:.1}× GPU) will easily max your {} Hz display.",
                dom, short_gpu, rig.gpu_rel_vs_deck, rig.refresh_hz
            ),
        )
    } else if both_cap60 && adj_mid >= 60.0 {
        (
            Some(60),
            Some(60),
            "EST. 60 FPS (Likely Engine-Capped)".into(),
            format!(
                "Deck histogram shows ~0% above 60 FPS (likely engine cap); raw rig headroom ~{:.0} FPS ({:.1}× GPU / {:.1}× CPU).",
                adj_mid, rig.gpu_rel_vs_deck, rig.cpu_rel_vs_deck
            ),
        )
    } else {
        let low = ((adj_mid * 0.88) / 5.0).round() as u32 * 5;
        let high = ((adj_mid * 1.12) / 5.0).round() as u32 * 5;
        let low = low.max(15);
        let high = high.max(low + 5);
        let preset_hint = if low >= 85 && high >= 105 {
            "High–Ultra"
        } else if high >= 60 {
            "High"
        } else if high >= 42 {
            "Med–High"
        } else {
            "Low–Med"
        };
        (
            Some(low),
            Some(high),
            format!("EST. {low}–{high} FPS Native ({preset_hint})"),
            anchor_note,
        )
    };

    // Realistic stacked Upscaling & Frame Gen projections:
    // DLSS/FSR Quality ~1.35x native; FG nets ~1.55x over base (accounting for ~12% FG overhead).
    let (upscaled_label, fg_label) = if !deck_saturated && !both_cap60 && adj_mid < 220.0 {
        let up_mid = (adj_mid * 1.35).min(cpu_ceiling * 1.05).round() as u32;
        let up_lbl = if rig.supports_dlss {
            Some(format!("w/ DLSS Q: ~{up_mid} FPS"))
        } else {
            Some(format!("w/ FSR Q: ~{up_mid} FPS"))
        };
        let fg_base = if adj_mid < 60.0 {
            // Heavy games normally pair FG with upscaling to keep base >= 40 FPS
            (adj_mid * 1.35).min(cpu_ceiling * 1.05)
        } else {
            adj_mid
        };
        let fg_lbl = if (rig.supports_dlss_fg || rig.supports_fsr_fg) && fg_base >= 38.0 {
            let fg_mid = (fg_base * 1.55).round() as u32;
            let tag = if rig.supports_dlss_fg {
                if adj_mid < 60.0 { "DLSS Q + FG" } else { "DLSS FG" }
            } else if adj_mid < 60.0 {
                "FSR Q + FG"
            } else {
                "FSR FG"
            };
            Some(format!("w/ {tag}: ~{fg_mid} FPS"))
        } else {
            None
        };
        (up_lbl, fg_lbl)
    } else {
        (None, None)
    };

    RigFpsEstimate {
        rig_summary,
        res_label,
        deck_anchor_summary,
        native_low,
        native_high,
        upscaled_label,
        fg_label,
        headline,
        note,
        deck_saturated,
        vram_status,
        vram_note,
        ram_status,
        ram_note,
        disk_status,
        disk_note,
    }
}

/// Relative rasterization performance table vs Steam Deck APU (`1.00` ≈ GTX 1050 Ti / RX 560 @ 15W).
/// Tuple: `(match_substring_lowercase, rel_vs_deck, dlss, dlss_fg, fsr_fg)`.
/// Ordered most-specific first (e.g., `4070 ti super` before `4070 super` before `4070`).
pub fn lookup_gpu_perf_vs_deck(gpu_name: &str) -> (f32, bool, bool, bool, bool) {
    let low = gpu_name.to_lowercase();
    let is_laptop = low.contains("laptop") || low.contains("mobile") || low.contains("max-q");
    let laptop_mult = if is_laptop { 0.78 } else { 1.0 };

    const TABLE: &[(&str, f32, bool, bool, bool)] = &[
        // NVIDIA RTX 50 series
        ("5090", 18.5, true, true, true),
        ("5080", 13.8, true, true, true),
        ("5070 ti", 11.4, true, true, true),
        ("5070", 9.4, true, true, true),
        ("5060 ti", 7.2, true, true, true),
        ("5060", 5.8, true, true, true),
        // NVIDIA RTX 40 series
        ("4090", 14.8, true, true, true),
        ("4080 super", 11.8, true, true, true),
        ("4080", 11.5, true, true, true),
        ("4070 ti super", 10.2, true, true, true),
        ("4070 ti", 9.6, true, true, true),
        ("4070 super", 9.1, true, true, true),
        ("4070", 7.8, true, true, true),
        ("4060 ti", 6.2, true, true, true),
        ("4060", 5.0, true, true, true),
        ("4050", 3.6, true, true, true),
        // NVIDIA RTX 30 series
        ("3090 ti", 9.8, true, false, true),
        ("3090", 9.0, true, false, true),
        ("3080 ti", 8.8, true, false, true),
        ("3080", 8.0, true, false, true),
        ("3070 ti", 6.6, true, false, true),
        ("3070", 6.1, true, false, true),
        ("3060 ti", 5.4, true, false, true),
        ("3060", 4.1, true, false, true),
        ("3050", 2.7, true, false, true),
        // NVIDIA RTX 20 & GTX 16/10 series
        ("2080 ti", 6.2, true, false, true),
        ("2080 super", 5.1, true, false, true),
        ("2080", 4.8, true, false, true),
        ("2070 super", 4.4, true, false, true),
        ("2070", 3.9, true, false, true),
        ("2060 super", 3.7, true, false, true),
        ("2060", 3.2, true, false, true),
        ("1660 super", 2.7, false, false, true),
        ("1660 ti", 2.8, false, false, true),
        ("1660", 2.4, false, false, true),
        ("1650 super", 2.0, false, false, false),
        ("1650", 1.5, false, false, false),
        ("1080 ti", 4.5, false, false, false),
        ("1080", 3.4, false, false, false),
        ("1070 ti", 3.0, false, false, false),
        ("1070", 2.7, false, false, false),
        ("1060", 1.8, false, false, false),
        ("1050 ti", 1.0, false, false, false),
        ("1050", 0.8, false, false, false),
        // AMD RX 9000 / 7000 / 6000 / 5000 / iGPU
        ("9070 xt", 11.2, false, false, true),
        ("9070", 9.6, false, false, true),
        ("7900 xtx", 11.6, false, false, true),
        ("7900 xt", 9.9, false, false, true),
        ("7900 gre", 8.6, false, false, true),
        ("7800 xt", 7.9, false, false, true),
        ("7700 xt", 6.8, false, false, true),
        ("7600 xt", 5.0, false, false, true),
        ("7600", 4.6, false, false, true),
        ("6950 xt", 8.8, false, false, true),
        ("6900 xt", 8.2, false, false, true),
        ("6800 xt", 7.6, false, false, true),
        ("6800", 6.6, false, false, true),
        ("6750 xt", 5.7, false, false, true),
        ("6700 xt", 5.4, false, false, true),
        ("6650 xt", 4.5, false, false, true),
        ("6600 xt", 4.3, false, false, true),
        ("6600", 3.7, false, false, true),
        ("5700 xt", 4.2, false, false, false),
        ("5700", 3.7, false, false, false),
        ("5600 xt", 3.3, false, false, false),
        ("rx 580", 1.7, false, false, false),
        ("rx 570", 1.4, false, false, false),
        ("890m", 1.7, false, false, true),
        ("780m", 1.4, false, false, true),
        ("680m", 1.1, false, false, false),
        ("vangogh", 1.0, false, false, false),
        ("steam deck", 1.0, false, false, false),
        // Intel Arc
        ("b580", 5.2, false, false, true),
        ("b570", 4.5, false, false, true),
        ("a770", 4.7, false, false, true),
        ("a750", 4.3, false, false, true),
        ("a580", 3.4, false, false, true),
        ("a380", 1.4, false, false, false),
    ];

    for &(key, score, dlss, dlss_fg, fsr_fg) in TABLE {
        if low.contains(key) {
            return ((score * laptop_mult).max(0.5), true, dlss, dlss_fg, fsr_fg);
        }
    }

    // Fallback heuristic if GPU model isn't in the table
    if low.contains("rtx") {
        (4.5 * laptop_mult, false, true, false, true)
    } else if low.contains("radeon rx") {
        (4.0 * laptop_mult, false, false, false, true)
    } else if low.contains("intel") || low.contains("uhd") || low.contains("iris") {
        (0.85, false, false, false, false)
    } else {
        (2.5, false, false, false, false)
    }
}

/// Relative gaming CPU throughput vs Steam Deck Zen 2 4C/8T @ 15W (`1.00`).
pub fn lookup_cpu_perf_vs_deck(cpu_name: &str, threads: u32) -> f32 {
    let low = cpu_name.to_lowercase();
    const TABLE: &[(&str, f32)] = &[
        // AMD X3D & Ryzen 9000/7000/5000/3000
        ("9800x3d", 3.9),
        ("9950x3d", 3.9),
        ("9900x3d", 3.7),
        ("7800x3d", 3.5),
        ("7950x3d", 3.5),
        ("7900x3d", 3.3),
        ("5800x3d", 2.9),
        ("5700x3d", 2.75),
        ("9950x", 3.3),
        ("9900x", 3.15),
        ("9700x", 3.1),
        ("9600x", 2.95),
        ("7950x", 3.1),
        ("7900x", 3.0),
        ("7700x", 2.9),
        ("7700", 2.8),
        ("7600x", 2.75),
        ("7600", 2.65),
        ("5950x", 2.55),
        ("5900x", 2.5),
        ("5800x", 2.4),
        ("5700x", 2.3),
        ("5600x", 2.2),
        ("5600", 2.15),
        ("3900x", 1.85),
        ("3700x", 1.75),
        ("3600", 1.65),
        ("z1 extreme", 1.7),
        ("custom apu 0405", 1.0),
        ("custom apu 0932", 1.05),
        // Intel 14th / 13th / 12th / 11th / 10th / Core Ultra
        ("14900k", 3.35),
        ("14700k", 3.15),
        ("14600k", 2.9),
        ("13900k", 3.25),
        ("13700k", 3.05),
        ("13600k", 2.8),
        ("12900k", 2.8),
        ("12700k", 2.65),
        ("12600k", 2.5),
        ("12400", 2.15),
        ("ultra 9 285", 3.2),
        ("ultra 7 265", 2.95),
        ("ultra 5 245", 2.7),
        ("11900k", 2.2),
        ("11700k", 2.1),
        ("11600k", 2.0),
        ("10900k", 2.05),
        ("10700k", 1.95),
        ("10400", 1.65),
        ("9900k", 1.85),
        ("9700k", 1.75),
        ("8700k", 1.6),
    ];

    for &(key, score) in TABLE {
        if low.contains(key) {
            return score;
        }
    }
    // Thread-count fallback
    match threads {
        24.. => 2.9,
        16..=23 => 2.45,
        12..=15 => 2.15,
        8..=11 => 1.6,
        _ => 1.15,
    }
}

fn detect_gpu_and_vram() -> (String, f32) {
    // 1. NVIDIA fast query (`nvidia-smi`)
    if let Ok(out) = Command::new("nvidia-smi")
        .args(["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"])
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout);
            if let Some(first) = s.lines().next() {
                let mut parts = first.split(',');
                let name = parts.next().unwrap_or("").trim().to_string();
                let mb: f32 = parts.next().unwrap_or("0").trim().parse().unwrap_or(0.0);
                if !name.is_empty() {
                    return (name, mb / 1024.0);
                }
            }
        }
    }

    // 2. AMD/Intel via sysfs VRAM + lspci / DRM vendor fallback
    let mut vram_gb = 0.0f32;
    let mut sysfs_vendor: Option<&'static str> = None;
    if let Ok(rd) = fs::read_dir("/sys/class/drm") {
        for e in rd.flatten() {
            let dev = e.path().join("device");
            for rel in [
                "mem_info_vram_total",
                "tile0/memory/vram0/total",
                "lmem_total_bytes",
            ] {
                if let Ok(raw) = fs::read_to_string(dev.join(rel)) {
                    if let Ok(bytes) = raw.trim().parse::<u64>() {
                        let gb = bytes as f32 / (1024.0 * 1024.0 * 1024.0);
                        if gb > vram_gb {
                            vram_gb = gb;
                        }
                    }
                }
            }
            if sysfs_vendor.is_none() {
                if let Ok(v) = fs::read_to_string(dev.join("vendor")) {
                    sysfs_vendor = match v.trim() {
                        "0x1002" => Some("AMD Radeon GPU"),
                        "0x8086" => Some("Intel Graphics"),
                        "0x10de" => Some("NVIDIA GPU"),
                        _ => None,
                    };
                }
            }
        }
    }

    if let Ok(out) = Command::new("lspci").stderr(Stdio::null()).output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout);
            for line in s.lines() {
                if line.contains("VGA compatible controller")
                    || line.contains("3D controller")
                    || line.contains("Display controller")
                {
                    if let Some((_, desc)) = line.split_once(": ") {
                        return (desc.trim().to_string(), vram_gb);
                    }
                }
            }
        }
    }

    (sysfs_vendor.unwrap_or("Unknown GPU").to_string(), vram_gb)
}

fn detect_cpu_info() -> (String, u32) {
    let mut name = String::new();
    let mut threads = 0u32;
    if let Ok(raw) = fs::read_to_string("/proc/cpuinfo") {
        for line in raw.lines() {
            if line.starts_with("model name") && name.is_empty() {
                if let Some((_, v)) = line.split_once(':') {
                    name = v.trim().to_string();
                }
            } else if line.starts_with("processor") {
                threads += 1;
            }
        }
    }
    if name.is_empty() {
        name = "Unknown CPU".to_string();
    }
    (name, threads.max(1))
}

fn detect_ram_gb() -> f32 {
    if let Ok(raw) = fs::read_to_string("/proc/meminfo") {
        for line in raw.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                let kb: f32 = rest
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0.0);
                let gb = kb / (1024.0 * 1024.0);
                // Snap nominal kernel-reserved RAM (e.g. 31.1 GB -> 32 GB) for clean display
                for &nom in &[8.0f32, 16.0, 24.0, 32.0, 48.0, 64.0, 96.0, 128.0] {
                    if (gb - nom).abs() <= nom * 0.06 {
                        return nom;
                    }
                }
                return gb;
            }
        }
    }
    0.0
}

fn shorten_gpu_name(raw: &str) -> String {
    raw.replace("NVIDIA GeForce ", "")
        .replace("AMD Radeon ", "")
        .replace("Intel(R) ", "")
        .trim()
        .to_string()
}

/// Extract the Recommended desktop GPU performance relative to Steam Deck from Steam's HTML specs.
/// Returns `(gpu_rel_vs_deck, short_label, mentions_upscaling)` when a known GPU model is matched.
pub fn parse_recommended_gpu_spec(specs: &[(String, String)]) -> Option<(f32, String, bool)> {
    let mentions_upscaling = specs.iter().any(|(_, v)| {
        let l = v.to_lowercase();
        l.contains("dlss") || l.contains("fsr") || l.contains("upscal") || l.contains("frame gen")
    });
    for (k, v) in specs {
        let kl = k.to_lowercase();
        if !kl.contains("graphics") && !kl.contains("video") && !kl.contains("gpu") {
            continue;
        }
        let mut best: Option<(f32, String)> = None;
        for part in v
            .split(['/', ',', '|'])
            .flat_map(|s| s.split(" or "))
            .flat_map(|s| s.split(" OR "))
        {
            let clean = part.trim();
            if clean.len() < 4 {
                continue;
            }
            let (rel, matched, _, _, _) = lookup_gpu_perf_vs_deck(clean);
            if matched {
                let short = shorten_gpu_name(clean);
                if best.as_ref().is_none_or(|(b, _)| rel > *b) {
                    best = Some((rel, short));
                }
            }
        }
        if let Some((rel, label)) = best {
            return Some((rel, label, mentions_upscaling));
        }
    }
    None
}

fn parse_required_gb_field(specs: &[(String, String)], key_sub: &str) -> Option<f32> {
    for (k, v) in specs {
        if k.to_lowercase().contains(key_sub) {
            if let Some(gb) = extract_gb_number(v) {
                return Some(gb);
            }
        }
    }
    None
}

fn parse_required_vram_gb(specs: &[(String, String)]) -> Option<f32> {
    for (k, v) in specs {
        if k.to_lowercase().contains("graphics") {
            if let Some(gb) = extract_gb_number(v) {
                if gb <= 32.0 {
                    return Some(gb);
                }
            }
            // Infer typical VRAM from well-known recommended GPUs if GB isn't written explicitly
            let low = v.to_lowercase();
            if low.contains("4080") || low.contains("7900") || low.contains("6800") {
                return Some(16.0);
            } else if low.contains("3080 ti") {
                return Some(12.0);
            } else if low.contains("3080") {
                return Some(10.0);
            } else if low.contains("4070") || low.contains("3060") || low.contains("6700") {
                return Some(12.0);
            } else if low.contains("3070")
                || low.contains("2070")
                || low.contains("2060 super")
                || low.contains("1070")
                || low.contains("1080")
                || low.contains("6600")
                || low.contains("5700")
            {
                return Some(8.0);
            } else if low.contains("2060") || low.contains("1660") || low.contains("1060") {
                return Some(6.0);
            } else if low.contains("1650") || low.contains("1050") || low.contains("rx 570") {
                return Some(4.0);
            }
        }
    }
    None
}

fn extract_gb_number(s: &str) -> Option<f32> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let num_str = &s[start..i];
            let tail = s[i..].trim_start().to_lowercase();
            if tail.starts_with("gb") {
                if let Ok(n) = num_str.parse::<f32>() {
                    if n > 0.0 && n < 2000.0 {
                        return Some(n);
                    }
                }
            } else if tail.starts_with("mb") {
                if let Ok(n) = num_str.parse::<f32>() {
                    if n >= 512.0 {
                        return Some(n / 1024.0);
                    }
                }
            }
        } else {
            i += 1;
        }
    }
    None
}

fn format_compact_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.0}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn extract_u64_field(obj: &str, key: &str) -> Option<u64> {
    let pos = obj.find(key)? + key.len();
    let rest = obj[pos..].trim_start().trim_start_matches('"');
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse::<u64>().ok()
}

fn extract_f32_field(obj: &str, key: &str) -> Option<f32> {
    let pos = obj.find(key)? + key.len();
    let rest = obj[pos..].trim_start().trim_start_matches('"');
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e' || c == 'E' || c == '+'))
        .unwrap_or(rest.len());
    rest[..end].parse::<f32>().ok()
}

fn extract_f32_array(obj: &str, key: &str) -> Vec<f32> {
    let Some(pos) = obj.find(key) else {
        return Vec::new();
    };
    let rest = &obj[pos + key.len()..];
    let Some(end) = rest.find(']') else {
        return Vec::new();
    };
    rest[..end]
        .split(',')
        .filter_map(|t| t.trim().parse::<f32>().ok())
        .collect()
}
