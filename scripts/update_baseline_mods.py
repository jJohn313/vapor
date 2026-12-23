#!/usr/bin/env python3
"""Aggregate the 3-tier Vapor baseline mod database from 4 upstream sources:
1. Nexus Mods GraphQL v2 (inbound modRequirements across top-endorsed mods)
2. Nexus-Mods/vortex-games (open-source GitHub mod roots & metadata)
3. Thunderstore public API (inbound dependency graphs for BepInEx games)
4. LOOT masterlists (required plugin stems from Bethesda masterlist.yaml)
Merged with assets/baseline_mods_overrides.json (curated additions & exclusions).
Pure Python stdlib — zero external packages required.
"""
from __future__ import annotations

import collections
import datetime as dt
import json
import os
import pathlib
import re
import sys
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT_PATH = ROOT / "assets" / "baseline_mods.json"
OVERRIDES_PATH = ROOT / "assets" / "baseline_mods_overrides.json"

GLOBAL_LOADERS = [
    "bepinex",
    "ue4ss",
    "melonloader",
    "harmony",
    "modloader",
    "mod loader",
    "address library",
    "script extender",
    "corelib",
    "core lib",
    "dinput8",
    "winhttp",
    "version",
    "engine fixes",
]

# Steam AppID -> metadata across all 4 upstream sources
GAME_SOURCES: dict[str, dict[str, str]] = {
    "1091500": {"nexus": "cyberpunk2077", "vortex": "game-cyberpunk2077"},
    "489830": {"nexus": "skyrimspecialedition", "vortex": "game-skyrimse", "loot": "skyrimse"},
    "377160": {"nexus": "fallout4", "vortex": "game-fallout4", "loot": "fallout4"},
    "1716740": {"nexus": "starfield", "vortex": "game-starfield", "loot": "starfield"},
    "413150": {"nexus": "stardewvalley", "vortex": "game-stardewvalley"},
    "294100": {"nexus": "rimworld", "vortex": "game-rimworld"},
    "1086940": {"nexus": "baldursgate3", "vortex": "game-baldursgate3"},
    "632360": {"nexus": "riskofrain2", "thunderstore": "riskofrain2"},
    "1966720": {"nexus": "lethalcompany", "thunderstore": "lethal-company"},
    "892970": {"nexus": "valheim", "vortex": "game-valheim", "thunderstore": "valheim"},
    "1245620": {"nexus": "eldenring", "vortex": "game-eldenring"},
    "292030": {"nexus": "witcher3", "vortex": "game-witcher3"},
    "2050650": {"nexus": "residentevil42023", "vortex": "game-residentevil42023"},
    "1174180": {"nexus": "reddeadredemption2", "vortex": "game-reddeadredemption2"},
    "221100": {"nexus": "dayz"},
}

UA = "vapor-baseline-db/2.0 (+https://github.com/jJohn313/vapor)"
EXT_RE = re.compile(r"\.(esm|esp|esl|dll|asi|archive|xl|reds|pak)$", re.I)


def norm_stem(name: str) -> str:
    s = name.strip().lower()
    s = EXT_RE.sub("", s)
    s = re.sub(r"\s*\(.*?\)\s*$", "", s).strip()
    s = re.sub(r"^[\d_\-\s]+", "", s).strip()
    return s


def http_get_text(url: str, timeout: int = 20) -> str | None:
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.read().decode("utf-8", errors="replace")
    except (urllib.error.URLError, TimeoutError, OSError) as exc:
        print(f"  [warn] GET {url}: {exc}", file=sys.stderr)
        return None


def fetch_nexus_core_plugins(domain: str) -> list[str]:
    """Query Nexus Mods GraphQL v2 (works unauthenticated; uses NEXUS_API_KEY if set)."""
    query = (
        "{ mods(filter:{gameDomainName:[{value:\"%s\",op:EQUALS}]},"
        " sort:{endorsements:{direction:DESC}}, count:100)"
        " { nodes { name modId modRequirements { nexusRequirements { nodes { modName modId } } } } } }"
        % domain
    )
    payload = json.dumps({"query": query}).encode("utf-8")
    headers = {"Content-Type": "application/json", "User-Agent": UA}
    api_key = os.environ.get("NEXUS_API_KEY", "").strip()
    if api_key:
        headers["apikey"] = api_key
    req = urllib.request.Request(
        "https://api.nexusmods.com/v2/graphql", data=payload, headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(req, timeout=25) as resp:
            data = json.loads(resp.read().decode("utf-8", errors="replace"))
    except (urllib.error.URLError, json.JSONDecodeError, TimeoutError, OSError) as exc:
        print(f"  [warn] Nexus GraphQL ({domain}): {exc}", file=sys.stderr)
        return []

    nodes = (((data or {}).get("data") or {}).get("mods") or {}).get("nodes") or []
    counts: collections.Counter[str] = collections.Counter()
    for node in nodes:
        reqs = (
            ((node.get("modRequirements") or {}).get("nexusRequirements") or {}).get("nodes") or []
        )
        seen_in_mod: set[str] = set()
        for r in reqs:
            nm = norm_stem(r.get("modName") or "")
            if len(nm) >= 2 and nm not in seen_in_mod:
                seen_in_mod.add(nm)
                counts[nm] += 1
    # Genuine shared dependencies are required by >= 3 of the top 100 endorsed mods
    return [name for name, cnt in counts.most_common(30) if cnt >= 3]


def fetch_vortex_mod_roots(folder: str) -> list[str]:
    """Fetch open-source game extension index.js from Nexus-Mods/vortex-games and extract mod paths."""
    url = f"https://raw.githubusercontent.com/Nexus-Mods/vortex-games/master/{folder}/index.js"
    raw = http_get_text(url, timeout=15)
    if not raw:
        return []
    found: list[str] = []
    # Match `modPath: 'archive/pc/mod'` or `path.join('archive', 'pc', 'mod')` inside queryModPath
    for m in re.finditer(r"modPath\s*:\s*['\"]([^'\"]+)['\"]", raw):
        p = m.group(1).strip().replace("\\", "/")
        if p and p not in (".", "./") and not p.startswith("{") and len(p) < 80 and p not in found:
            found.append(p)
    for m in re.finditer(r"queryModPath\s*:\s*\(\)\s*=>\s*['\"]([^'\"]+)['\"]", raw):
        p = m.group(1).strip().replace("\\", "/")
        if p and p not in (".", "./") and p not in found:
            found.append(p)
    return found


def fetch_thunderstore_core_plugins(community: str) -> list[str]:
    """Find the most-depended-on packages in the top 250 Thunderstore packages by downloads."""
    url = f"https://thunderstore.io/c/{community}/api/v1/package/"
    raw = http_get_text(url, timeout=25)
    if not raw:
        return []
    try:
        pkgs = json.loads(raw)
    except json.JSONDecodeError:
        return []
    if not isinstance(pkgs, list):
        return []

    def total_dl(pkg: dict) -> int:
        versions = pkg.get("versions") or []
        return sum(int(v.get("downloads") or 0) for v in versions)

    pkgs.sort(key=total_dl, reverse=True)
    counts: collections.Counter[str] = collections.Counter()
    for pkg in pkgs[:250]:
        versions = pkg.get("versions") or []
        if not versions:
            continue
        deps = versions[0].get("dependencies") or []
        seen: set[str] = set()
        for d in deps:
            parts = str(d).split("-")
            if len(parts) >= 2:
                stem = norm_stem(parts[1])
                if len(stem) >= 2 and stem not in seen:
                    seen.add(stem)
                    counts[stem] += 1
    return [name for name, cnt in counts.most_common(20) if cnt >= 5]


def fetch_loot_required_plugins(repo: str) -> list[str]:
    """Parse LOOT masterlist.yaml `req:` blocks for frequently required plugins/frameworks."""
    url = f"https://raw.githubusercontent.com/loot/{repo}/master/masterlist.yaml"
    raw = http_get_text(url, timeout=25)
    if not raw:
        return []
    counts: collections.Counter[str] = collections.Counter()
    in_req = False
    for line in raw.splitlines():
        stripped = line.strip()
        if stripped == "req:":
            in_req = True
            continue
        if in_req:
            if not line.startswith((" ", "\t")) or (
                stripped.endswith(":")
                and not stripped.startswith("-")
                and stripped not in ("req:", "name:")
            ):
                in_req = False
                continue
            m = re.search(r"(?:name:\s*['\"]?|-\s*['\"]?)([A-Za-z0-9_\-. ]+\.(?:esm|esp|esl|dll))", stripped, re.I)
            if m:
                stem = norm_stem(m.group(1))
                if len(stem) >= 3:
                    counts[stem] += 1
    return [name for name, cnt in counts.most_common(20) if cnt >= 3]


def main() -> int:
    overrides = json.loads(OVERRIDES_PATH.read_text(encoding="utf-8"))
    ov_games: dict = overrides.get("games", {})

    games_out: dict[str, dict] = {}
    stats = {"nexus": 0, "vortex": 0, "thunderstore": 0, "loot": 0}

    for appid, src in GAME_SOURCES.items():
        ov = ov_games.get(appid, {})
        name = ov.get("name", appid)
        mod_roots: list[str] = list(ov.get("mod_roots", []))
        protected: list[str] = list(ov.get("protected_loaders", []))
        excludes: set[str] = {norm_stem(x) for x in ov.get("exclude_core_plugins", [])} | {
            x.strip().lower() for x in ov.get("exclude_core_plugins", [])
        }
        core: list[str] = []
        seen_core: set[str] = set()

        def add_core(items: list[str]) -> None:
            for item in items:
                s = item.strip().lower()
                ns = norm_stem(s)
                if not s or s in excludes or ns in excludes or s in seen_core:
                    continue
                seen_core.add(s)
                core.append(s)

        add_core(ov.get("add_core_plugins", []))

        if "nexus" in src:
            nx = fetch_nexus_core_plugins(src["nexus"])
            if nx:
                stats["nexus"] += 1
                add_core(nx)

        if "vortex" in src:
            vr = fetch_vortex_mod_roots(src["vortex"])
            if vr:
                stats["vortex"] += 1
                for r in vr:
                    if r not in mod_roots:
                        mod_roots.append(r)

        if "thunderstore" in src:
            ts = fetch_thunderstore_core_plugins(src["thunderstore"])
            if ts:
                stats["thunderstore"] += 1
                add_core(ts)

        if "loot" in src:
            lt = fetch_loot_required_plugins(src["loot"])
            if lt:
                stats["loot"] += 1
                add_core(lt)

        games_out[appid] = {
            "name": name,
            "mod_roots": mod_roots,
            "protected_loaders": protected,
            "core_plugins": sorted(core),
        }
        print(
            f"  {appid:>7} {name:<26} roots={len(mod_roots)} loaders={len(protected)} core={len(core)}"
        )

    out = {
        "version": 2,
        "generated_at": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "sources": ["nexus_graphql_v2", "vortex_games", "thunderstore", "loot"],
        "_global": GLOBAL_LOADERS,
        "games": games_out,
    }
    OUT_PATH.write_text(json.dumps(out, indent=2) + "\n", encoding="utf-8")
    print(f"Wrote {OUT_PATH} ({OUT_PATH.stat().st_size} bytes) · source hits={stats}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
