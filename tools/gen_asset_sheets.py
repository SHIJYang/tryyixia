#!/usr/bin/env python3
"""Builds contact sheets from the Sculta four-view previews in docs/renders.

Run after `tools/build_sculta_assets.ps1 -Render`.
"""
from __future__ import annotations

from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
RENDERS = ROOT / "docs" / "renders"

SHEETS: dict[str, list[str]] = {
    "_contact_tiles.png": [
        f"tile_{biome}_h{level}"
        for biome in ("emerald", "crimson", "frost")
        for level in range(4)
    ],
    "_contact_environment.png": [
        f"decor_{biome}_{kind}"
        for biome in ("emerald", "crimson", "frost")
        for kind in ("tree", "flora", "rock")
    ]
    + [
        "prop_base_diorama",
        "prop_buoy",
        "prop_sea_stack_a",
        "prop_sea_stack_b",
        "pickup_pearl_clam",
        "pickup_driftwood",
    ],
    "_contact_buildings.png": [
        "bld_core_beacon",
        "bld_shed",
        "bld_shed_elite",
        "bld_tide_mill",
        "bld_tide_mill_elite",
        "part_tide_mill_wheel",
        "bld_harpoon",
        "bld_harpoon_elite",
        "part_harpoon_head",
        "bld_mortar",
        "bld_mortar_elite",
        "part_mortar_barrel",
        "bld_warden",
        "bld_warden_elite",
        "bld_plinth_1",
        "bld_plinth_2",
    ],
    "_contact_creatures.png": [
        "enemy_spray_crab",
        "enemy_barnacle_brute",
        "enemy_glimmer_jelly",
        "enemy_coral_shaman",
        "enemy_abyssal_colossus",
        "proj_harpoon",
        "proj_mortar_shell",
    ],
}


def build_sheet(names: list[str], out_name: str) -> None:
    cols = 4
    cell = 380
    rows = (len(names) + cols - 1) // cols
    sheet = Image.new("RGB", (cols * cell, rows * cell), (238, 238, 238))
    draw = ImageDraw.Draw(sheet)
    missing: list[str] = []
    for i, name in enumerate(names):
        path = RENDERS / f"{name}.png"
        if not path.exists():
            missing.append(name)
            continue
        x, y = (i % cols) * cell, (i // cols) * cell
        sheet.paste(Image.open(path).convert("RGB").resize((cell, cell)), (x, y))
        draw.text((x + 8, y + 8), name, fill=(15, 15, 15))
    if missing:
        raise SystemExit(f"missing renders for {out_name}: {missing}")
    sheet.save(RENDERS / out_name)
    print(f"wrote {out_name}: {len(names)} tiles")


def main() -> None:
    for out_name, names in SHEETS.items():
        build_sheet(names, out_name)


if __name__ == "__main__":
    main()
