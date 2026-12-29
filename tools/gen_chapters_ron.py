#!/usr/bin/env python3
"""Generates assets/data/chapters.ron (island layouts + 3x8 waves).

Run from the repository root:

    python tools/gen_chapters_ron.py
"""

from __future__ import annotations

import random
from pathlib import Path

HEX_DIRS = [(1, 0), (1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1)]
ISLAND_RADIUS = 5  # keep in sync with tiny_isle_core::tide::ISLAND_RADIUS


def along(direction: int, steps: int) -> tuple[int, int]:
    dq, dr = HEX_DIRS[direction % 6]
    return dq * steps, dr * steps


def hex_ring(q: int, r: int) -> int:
    return max(abs(q), abs(r), abs(q + r))


def gen_tiles(seed: int, dirs: list[int], bias: list[float]) -> list[tuple[int, int, int]]:
    """Generates a 91-tile (radius 5) elevation layout.

    bias = weights for outer non-channel tiles to be [level0, level1, level2].
    Channel spokes are open water routes: outer low, middle mid, inner high.
    The map always provides a broad buildable mix for all four height tiers.
    """
    rng = random.Random(seed)
    radius = ISLAND_RADIUS
    channel: dict[tuple[int, int], tuple[int, int]] = {}
    for ci, d in enumerate(dirs):
        for k in range(1, radius + 1):
            channel[along(d, k)] = (ci, k)
    for _attempt in range(4000):
        tiles: list[tuple[int, int, int]] = []
        for q in range(-radius, radius + 1):
            for r in range(-radius, radius + 1):
                if hex_ring(q, r) > radius:
                    continue
                ring = hex_ring(q, r)
                if (q, r) == (0, 0):
                    lv = 3
                elif (q, r) in channel:
                    _, k = channel[(q, r)]
                    if k == 1:
                        lv = rng.choice([3, 3, 2])
                    elif k == 2:
                        lv = rng.choice([3, 2, 2, 1])
                    elif k == 3:
                        lv = rng.choice([2, 2, 1, 1])
                    elif k == 4:
                        lv = rng.choice([1, 1, 0, 0])
                    else:
                        lv = rng.choice([0, 0, 1])
                elif ring == 1:
                    lv = rng.choice([3, 3, 3, 2])
                elif ring == 2:
                    lv = rng.choices([1, 2, 3, 0], weights=[42, 36, 12, 10])[0]
                elif ring == 3:
                    lv = rng.choices([0, 1, 2, 3], weights=[bias[0] * 0.55, bias[1] * 0.75, bias[2] * 0.75, 10])[0]
                else:
                    lv = rng.choices([0, 1, 2], weights=[bias[0], bias[1], bias[2]])[0]
                tiles.append((q, r, lv))
        counts = {0: 0, 1: 0, 2: 0, 3: 0}
        for q, r, lv in tiles:
            if (q, r) != (0, 0) and (q, r) not in channel:
                counts[lv] += 1
        if counts[0] >= 12 and counts[1] >= 16 and counts[2] >= 12 and counts[3] >= 8:
            return tiles
    raise RuntimeError("could not generate a valid map")


def enemy_id(name: str) -> str:
    return name


def wave(peak: float, two: dict[str, list[tuple[int, int, float, float]]] | None = None, **groups: list[tuple[int, int, float, float]]) -> dict:
    """groups: kind=[(channel, count, start, interval), ...]. 'two' unused (kept for clarity)."""
    out_groups = []
    for kind, entries in groups.items():
        if kind == "peak" or kind == "two":
            continue
        for (ch, count, start, interval) in entries:
            if count <= 0:
                continue
            # Keep the final spawn comfortably inside rise+peak (24 s).
            latest = 23.3 - interval * count
            start = max(0.0, min(float(start), latest))
            out_groups.append(
                f'                (channel: {ch}, enemy: {kind}, count: {count}, start: {start:.2f}, interval: {interval:.2f}),'
            )
    return {"peak": peak, "groups": out_groups}


def fmt_groups(items: list[tuple[str, int, int, float, float]]) -> list[str]:
    out = []
    for enemy, ch, count, start, interval in items:
        latest = 23.3 - interval * count
        start = max(0.0, min(float(start), latest))
        out.append(
            f'                (channel: {ch}, enemy: {enemy}, count: {count}, start: {start:.2f}, interval: {interval:.2f}),'
        )
    return out


def mix(seed: int, ch_count: int, pattern: list[tuple[str, int, float]], start_window: float = 20.5) -> list[tuple[str, int, int, float, float]]:
    """Distributes CPU count groups across channels.

    pattern: (enemy, total_count, interval).
    """
    rng = random.Random(seed)
    cursor = [0.5 + i * 0.4 for i in range(4)]
    out: list[tuple[str, int, int, float, float]] = []
    for enemy, total, interval in pattern:
        if total <= 0:
            continue
        remaining = total
        # Larger groups are split across 2-4 channels for pressure from several sides.
        channels = list(range(4))
        rng.shuffle(channels)
        n_split = 1 if total <= 2 else (2 if total <= 6 else min(4, max(2, total // 4)))
        for i in range(n_split):
            if remaining <= 0:
                break
            share = remaining if i == n_split - 1 else max(1, round(total / n_split))
            share = min(share, remaining)
            ch = channels[i % 4]
            start = cursor[ch] + rng.uniform(0.0, 1.1)
            latest = 23.3 - interval * share
            start = max(0.0, min(start, latest, start_window))
            out.append((enemy, ch, share, start, interval))
            cursor[ch] = start + interval * share + rng.uniform(0.3, 1.0)
            remaining -= share
    return out


def chapter_ron(ch: dict) -> str:
    lines = []
    lines.append("        (")
    lines.append(f'            id: "{ch["id"]}",')
    lines.append(f'            name: "{ch["name"]}",')
    lines.append(f'            subtitle: "{ch["subtitle"]}",')
    lines.append(f'            biome: "{ch["biome"]}",')
    lines.append(f'            modifier: "{ch["modifier"]}",')
    lines.append(f'            start_wood: {ch["start_wood"]:.1f},')
    lines.append(f'            start_pearls: {ch["start_pearls"]:.1f},')
    lines.append(f'            core_hp: {ch["core_hp"]:.1f},')
    lines.append(f'            enemy_hp_mult: {ch["enemy_hp_mult"]:.2f},')
    lines.append(f'            enemy_speed_mult: {ch["enemy_speed_mult"]:.2f},')
    lines.append(f'            pearl_mult: {ch["pearl_mult"]:.2f},')
    lines.append(f'            wave_hp_growth: {ch["wave_hp_growth"]:.3f},')
    lines.append("            tiles: [")
    for q, r, lv in ch["tiles"]:
        lines.append(f"                (q: {q}, r: {r}, level: {lv}),")
    lines.append("            ],")
    lines.append(f'            channels: {ch["channels"]},')
    lines.append("            waves: [")
    for peak, items in ch["waves"]:
        lines.append("                (")
        lines.append(f"                    peak: {peak:.2f},")
        lines.append("                    groups: [")
        for line in fmt_groups(items):
            lines.append(line)
        lines.append("                    ],")
        lines.append("                ),")
    lines.append("            ],")
    lines.append("        ),")
    return "\n".join(lines)


def build_chapters() -> list[dict]:
    chapters = []

    # ---------------------------------------------------------------- Ch1
    seed = 1101
    dirs = [0, 1, 3, 4]
    tiles = gen_tiles(seed, dirs, bias=[36, 42, 22])
    w1 = [
        ("spray_crab", 0, 3, 1.0, 0.9),
        ("spray_crab", 2, 3, 2.0, 0.9),
    ]
    w2 = [
        ("spray_crab", 0, 4, 0.8, 0.8),
        ("spray_crab", 1, 3, 1.4, 0.85),
        ("barnacle_brute", 3, 1, 7.0, 1.0),
    ]
    w3 = [
        ("spray_crab", 0, 4, 0.5, 0.7),
        ("spray_crab", 2, 4, 1.0, 0.7),
        ("spray_crab", 1, 2, 10.5, 0.8),
        ("barnacle_brute", 1, 1, 5.5, 1.0),
        ("barnacle_brute", 3, 1, 9.0, 1.0),
    ]
    w4 = [
        ("spray_crab", 0, 4, 0.5, 0.65),
        ("spray_crab", 1, 3, 0.9, 0.7),
        ("spray_crab", 2, 4, 1.2, 0.65),
        ("spray_crab", 3, 3, 1.6, 0.7),
        ("barnacle_brute", 0, 1, 5.5, 1.0),
        ("barnacle_brute", 2, 2, 8.0, 1.4),
        ("glimmer_jelly", 1, 2, 10.0, 1.3),
        ("glimmer_jelly", 3, 2, 12.0, 1.3),
    ]
    w5 = mix(501, 4, [("spray_crab", 24, 0.46), ("barnacle_brute", 6, 1.30), ("glimmer_jelly", 8, 1.05), ("coral_shaman", 3, 1.25)])
    w6 = mix(502, 4, [("spray_crab", 32, 0.42), ("barnacle_brute", 8, 1.22), ("glimmer_jelly", 10, 1.00), ("coral_shaman", 4, 1.15)])
    w7 = mix(503, 4, [("spray_crab", 40, 0.39), ("barnacle_brute", 11, 1.12), ("glimmer_jelly", 14, 0.92), ("coral_shaman", 5, 1.05)])
    w8 = mix(504, 4, [("spray_crab", 36, 0.41), ("barnacle_brute", 10, 1.16), ("glimmer_jelly", 12, 0.95), ("coral_shaman", 4, 1.1)])
    w8.append(("abyssal_colossus", 1, 1, 3.8, 1.0))
    chapters.append({
        "id": "emerald_cove",
        "name": "翠汐湾",
        "subtitle": "潮水退去，炉火初燃",
        "biome": "emerald",
        "modifier": "教学海岸：高潮线平缓抬升，适合熟悉低潮抢建与垫高地基。",
        "start_wood": 45.0,
        "start_pearls": 12.0,
        "core_hp": 100.0,
        "enemy_hp_mult": 1.0,
        "enemy_speed_mult": 1.0,
        "pearl_mult": 1.0,
        "wave_hp_growth": 0.06,
        "tiles": tiles,
        "channels": dirs,
        "waves": list(zip([0.22, 0.30, 0.38, 0.46, 0.54, 0.62, 0.70, 0.84], [w1, w2, w3, w4, w5, w6, w7, w8])),
    })

    # ---------------------------------------------------------------- Ch2
    seed = 2207
    dirs = [0, 2, 3, 5]
    tiles = gen_tiles(seed, dirs, bias=[40, 38, 22])
    w1 = [
        ("spray_crab", 0, 3, 1.0, 0.85),
        ("spray_crab", 2, 3, 1.6, 0.85),
        ("spray_crab", 3, 2, 4.5, 0.9),
    ]
    w2 = mix(601, 4, [("spray_crab", 11, 0.72), ("barnacle_brute", 2, 1.7)])
    w3 = mix(602, 4, [("spray_crab", 13, 0.68), ("barnacle_brute", 2, 1.6), ("glimmer_jelly", 3, 1.35)])
    w4 = mix(603, 4, [("spray_crab", 12, 0.64), ("barnacle_brute", 2, 1.55), ("glimmer_jelly", 3, 1.3), ("coral_shaman", 1, 1.0)])
    w5 = mix(604, 4, [("spray_crab", 24, 0.46), ("barnacle_brute", 6, 1.30), ("glimmer_jelly", 8, 1.05), ("coral_shaman", 3, 1.25)])
    w6 = mix(605, 4, [("spray_crab", 30, 0.43), ("barnacle_brute", 8, 1.22), ("glimmer_jelly", 10, 1.00), ("coral_shaman", 4, 1.15)])
    w7 = mix(606, 4, [("spray_crab", 36, 0.40), ("barnacle_brute", 10, 1.14), ("glimmer_jelly", 12, 0.94), ("coral_shaman", 5, 1.05)])
    w8 = mix(607, 4, [("spray_crab", 34, 0.41), ("barnacle_brute", 10, 1.16), ("glimmer_jelly", 12, 0.96), ("coral_shaman", 4, 1.1)])
    w8.append(("abyssal_colossus", 1, 1, 3.5, 1.0))
    w8.append(("abyssal_colossus", 3, 1, 9.2, 1.0))
    chapters.append({
        "id": "crimson_atoll",
        "name": "赤礁环",
        "subtitle": "珊瑚红了，潮水也急了",
        "biome": "crimson",
        "modifier": "赤礁大潮：潮珠产出 +20%，但敌人更多、更早出现双 Boss。",
        "start_wood": 45.0,
        "start_pearls": 12.0,
        "core_hp": 100.0,
        "enemy_hp_mult": 1.04,
        "enemy_speed_mult": 1.0,
        "pearl_mult": 1.20,
        "wave_hp_growth": 0.060,
        "tiles": tiles,
        "channels": dirs,
        "waves": list(zip([0.26, 0.34, 0.42, 0.50, 0.58, 0.66, 0.74, 0.88], [w1, w2, w3, w4, w5, w6, w7, w8])),
    })

    # ---------------------------------------------------------------- Ch3
    seed = 3319
    dirs = [1, 2, 4, 5]
    tiles = gen_tiles(seed, dirs, bias=[32, 34, 34])
    w1 = mix(701, 4, [("spray_crab", 7, 0.78), ("barnacle_brute", 1, 1.5)])
    w2 = mix(702, 4, [("spray_crab", 10, 0.70), ("barnacle_brute", 2, 1.55), ("glimmer_jelly", 2, 1.4)])
    w3 = mix(703, 4, [("spray_crab", 12, 0.65), ("barnacle_brute", 2, 1.5), ("glimmer_jelly", 3, 1.35), ("coral_shaman", 1, 1.0)])
    w4 = mix(704, 4, [("spray_crab", 14, 0.62), ("barnacle_brute", 3, 1.45), ("glimmer_jelly", 4, 1.3), ("coral_shaman", 1, 1.4)])
    w5 = mix(705, 4, [("spray_crab", 26, 0.45), ("barnacle_brute", 7, 1.26), ("glimmer_jelly", 9, 1.02), ("coral_shaman", 3, 1.22)])
    w6 = mix(706, 4, [("spray_crab", 32, 0.42), ("barnacle_brute", 8, 1.20), ("glimmer_jelly", 10, 0.98), ("coral_shaman", 4, 1.12)])
    w7 = mix(707, 4, [("spray_crab", 38, 0.39), ("barnacle_brute", 11, 1.10), ("glimmer_jelly", 12, 0.92), ("coral_shaman", 5, 1.02)])
    w8 = mix(708, 4, [("spray_crab", 36, 0.40), ("barnacle_brute", 12, 1.08), ("glimmer_jelly", 12, 0.92), ("coral_shaman", 5, 1.0)])
    w8.append(("abyssal_colossus", 0, 1, 3.0, 1.0))
    w8.append(("abyssal_colossus", 2, 1, 8.6, 1.0))
    chapters.append({
        "id": "frostveil_isle",
        "name": "霜雾屿",
        "subtitle": "长夜极潮，灯火不熄",
        "biome": "frost",
        "modifier": "极夜大潮：终波高潮线 0.96，连 0.92 高地也会被淹；敌人更快，初始物资更足。",
        "start_wood": 55.0,
        "start_pearls": 16.0,
        "core_hp": 100.0,
        "enemy_hp_mult": 1.06,
        "enemy_speed_mult": 1.04,
        "pearl_mult": 1.12,
        "wave_hp_growth": 0.06,
        "tiles": tiles,
        "channels": dirs,
        "waves": list(zip([0.30, 0.38, 0.46, 0.54, 0.62, 0.70, 0.78, 0.96], [w1, w2, w3, w4, w5, w6, w7, w8])),
    })

    return chapters


def main() -> None:
    chapters = build_chapters()
    lines = [
        "// Tiny Isle - chapters, island layouts and 24 campaign waves (schema v1).",
        "// Regenerate with: python tools/gen_chapters_ron.py",
        "(",
        "    schema_version: 1,",
        "    chapters: [",
    ]
    for ch in chapters:
        counts = {0: 0, 1: 0, 2: 0, 3: 0}
        chset = set()
        for ci, d in enumerate(ch["channels"]):
            for k in range(1, ISLAND_RADIUS + 1):
                chset.add(along(d, k))
        for q, r, lv in ch["tiles"]:
            if (q, r) != (0, 0) and (q, r) not in chset:
                counts[lv] += 1
        print(f'{ch["id"]}: buildable levels {counts} (total {sum(counts.values())})')
        lines.append(chapter_ron(ch))
    lines.append("    ],")
    lines.append(")")
    out = Path("assets/data/chapters.ron")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
