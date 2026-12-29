#!/usr/bin/env python3
"""Validates generated Tiny Isle assets (GLBs, manifest, fonts, audio, licenses).

Usage: python tools/check_assets.py
Exit code 0 = all checks passed.
"""
from __future__ import annotations

import json
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
MODELS = ASSETS / "models"
# 12 tiles + 9 decor + 6 props/pickups + 16 buildings + 5 enemies + 2 projectiles = 50
EXPECTED_MODELS = 50


def glb_info(path: Path) -> dict:
    data = path.read_bytes()
    if data[:4] != b"glTF":
        raise ValueError(f"{path}: not a GLB file")
    _, _, length = struct.unpack("<4sII", data[:12])
    off = 12
    doc = None
    while off < length:
        clen, ctype = struct.unpack("<II", data[off : off + 8])
        chunk = data[off + 8 : off + 8 + clen]
        off += 8 + clen
        if ctype == 0x4E4F534A:
            doc = json.loads(chunk.decode("utf-8"))
    if doc is None:
        raise ValueError(f"{path}: missing JSON chunk")
    tris = 0
    for mesh in doc.get("meshes", []):
        for prim in mesh.get("primitives", []):
            if "indices" in prim:
                tris += doc["accessors"][prim["indices"]]["count"] // 3
            else:
                tris += doc["accessors"][prim["attributes"]["POSITION"]]["count"] // 3
    return {
        "nodes": len(doc.get("nodes", [])),
        "meshes": len(doc.get("meshes", [])),
        "materials": len(doc.get("materials", [])),
        "triangles": tris,
    }


def main() -> int:
    errors: list[str] = []
    glbs = sorted(MODELS.rglob("*.glb"))
    if len(glbs) != EXPECTED_MODELS:
        errors.append(f"expected {EXPECTED_MODELS} GLB files, found {len(glbs)}")
    total_tris = 0
    manifests = {}
    manifest_path = MODELS / "asset_manifest.json"
    if not manifest_path.exists():
        errors.append("assets/models/asset_manifest.json missing - run tools/build_sculta_assets.ps1")
    else:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8-sig"))
        manifests = {m["name"]: m for m in manifest}
        if len(manifest) != EXPECTED_MODELS:
            errors.append(f"manifest has {len(manifest)} entries, expected {EXPECTED_MODELS}")
    for glb in glbs:
        try:
            info = glb_info(glb)
        except Exception as exc:  # noqa: BLE001
            errors.append(str(exc))
            continue
        total_tris += info["triangles"]
        if info["triangles"] <= 0:
            errors.append(f"{glb.name}: no triangles")
        if info["triangles"] > 120_000:
            errors.append(f"{glb.name}: triangle budget exceeded ({info['triangles']})")
        if info["materials"] < 1:
            errors.append(f"{glb.name}: no materials")
        entry = manifests.get(glb.stem)
        if entry and entry.get("bytes") != glb.stat().st_size:
            errors.append(f"{glb.name}: size differs from manifest (stale manifest?)")

    glyph_manifest = ROOT / "tools" / "font_glyphs.txt"
    needed_chars: set[str] | None = None
    if glyph_manifest.exists():
        needed_chars = set(glyph_manifest.read_text(encoding="utf-8")) - {"\n", "\r"}
    else:
        errors.append("tools/font_glyphs.txt missing - run tools/subset_fonts.py")
    try:
        from fontTools.ttLib import TTFont  # optional, installed with subset tooling
    except Exception:  # noqa: BLE001
        TTFont = None
    for font in ["SmileySans-Oblique.ttf", "LXGWWenKai-Medium.ttf"]:
        p = ASSETS / "fonts" / font
        if not p.exists() or p.stat().st_size < 20_000:
            errors.append(f"font subset missing or truncated: {font}")
            continue
        if p.stat().st_size > 3_000_000:
            errors.append(f"font looks unsubsetted ({p.stat().st_size} bytes): {font}")
        src = ROOT / "assets_src" / "fonts" / font
        if not src.exists() or src.stat().st_size < 500_000:
            errors.append(f"full source font missing (needed to rebuild subsets): {font}")
        if TTFont is not None and needed_chars is not None:
            cmap = TTFont(str(p)).getBestCmap() or {}
            lacking = sorted(ch for ch in needed_chars if ord(ch) not in cmap)
            # Full body font (LXGW) must cover every needed glyph; title font
            # (Smiley) covers a subset of symbols and is allowed to lack some.
            if font.startswith("LXGW") and lacking:
                errors.append(
                    f"{font} lacks {len(lacking)} needed glyphs: {ascii(''.join(lacking[:12]))}"
                )
    for audio in ["music/bgm_day.wav", "music/bgm_night.wav", "ambience/waves.wav"]:
        p = ASSETS / "audio" / audio
        if not p.exists() or p.stat().st_size < 50_000:
            errors.append(f"audio missing or too small: {audio}")
    sfx_dir = ASSETS / "audio" / "sfx"
    sfx_count = len(list(sfx_dir.glob("*.wav"))) if sfx_dir.exists() else 0
    if sfx_count < 15:
        errors.append(f"expected >= 15 sfx files, found {sfx_count}")
    for lic in ["licenses/OFL-SmileySans.txt", "licenses/OFL-LXGWWenKai.txt"]:
        if not (ROOT / lic).exists():
            errors.append(f"missing license: {lic}")
    for shader in ["water.wesl", "sky.wesl"]:
        if not (ASSETS / "shaders" / shader).exists():
            errors.append(f"missing shader: {shader}")

    print(f"GLBs: {len(glbs)}  triangles: {total_tris:,}  manifest entries: {len(manifests)}  sfx: {sfx_count}")
    if errors:
        print("ASSET VALIDATION FAILED:")
        for e in errors:
            print(" -", e)
        return 1
    print("asset validation OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
