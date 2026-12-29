#!/usr/bin/env python3
"""Builds glyph-subset runtime fonts from the full OFL originals.

The full fonts live in ``assets_src/fonts`` (not shipped in ``dist/``); the game
loads the much smaller subsets written to ``assets/fonts``.  Needed glyphs are
collected from the Rust sources and data RON files, plus a safety set of ASCII,
digits, punctuation and symbols used by formatted UI strings.

Requirements: ``python -m pip install fonttools``

Usage:
    python tools/subset_fonts.py            # rebuild assets/fonts/*.ttf
    python tools/subset_fonts.py --check    # verify subsets cover all glyphs
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC_DIR = ROOT / "assets_src" / "fonts"
OUT_DIR = ROOT / "assets" / "fonts"
GLYPH_MANIFEST = ROOT / "tools" / "font_glyphs.txt"
FONTS = ["SmileySans-Oblique.ttf", "LXGWWenKai-Medium.ttf"]

# Explicit fallback set for glyphs that may be produced dynamically or live in
# contexts not scanned as Rust string literals.
EXTRA_CHARS = (
    "".join(chr(c) for c in range(0x20, 0x7F))
    + "·—–…“”‘’（）【】《》「」『』、。，；：！？"
    + "×÷±≥≤≠→←↑↓★☆✓▶◀∞○●◎①②③④⑤⑥⑦⑧⑨⑩℃°％＋－"
    + "０１２３４５６７８９"
)


def _is_control(ch: str) -> bool:
    code = ord(ch)
    return code < 0x20 or 0x7F <= code <= 0x9F


def collect_chars() -> set[str]:
    chars: set[str] = set(EXTRA_CHARS)
    files: list[Path] = []
    files.extend((ROOT / "crates").rglob("*.rs"))
    files.extend((ROOT / "assets" / "data").glob("*.ron"))
    for path in files:
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        for ch in text:
            if _is_control(ch):
                continue
            chars.add(ch)
    # Control-free, printable-ish characters only.
    return {ch for ch in chars if not _is_control(ch)}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument(
        "--check",
        action="store_true",
        help="do not write files; verify existing subsets cover every needed glyph",
    )
    args = parser.parse_args(argv)

    try:
        from fontTools import subset
        from fontTools.ttLib import TTFont
    except Exception as exc:  # noqa: BLE001
        print(
            "fonttools is required: python -m pip install fonttools",
            file=sys.stderr,
        )
        print(f"import error: {exc}", file=sys.stderr)
        return 2

    needed = collect_chars()
    ordered = "".join(sorted(needed))
    if not args.check:
        OUT_DIR.mkdir(parents=True, exist_ok=True)
        GLYPH_MANIFEST.write_text(ordered + "\n", encoding="utf-8", newline="\n")

    covered_union: set[str] = set()
    missing_union = set(needed)
    failures: list[str] = []

    for name in FONTS:
        src = SRC_DIR / name
        dst = OUT_DIR / name
        if not src.is_file():
            failures.append(f"missing source font: {src.relative_to(ROOT)}")
            continue
        src_font = TTFont(str(src))
        src_cmap = src_font.getBestCmap() or {}
        present = {ch for ch in needed if ord(ch) in src_cmap}
        missing = sorted(needed - present)
        covered_union |= present
        missing_union -= present

        if args.check:
            if not dst.is_file():
                failures.append(f"missing subset font: {dst.relative_to(ROOT)}")
                continue
            out_font = TTFont(str(dst))
            out_cmap = out_font.getBestCmap() or {}
            lacking = sorted(ch for ch in present if ord(ch) not in out_cmap)
            if lacking:
                failures.append(
                    f"{name}: subset lacks {len(lacking)} needed glyphs "
                    f"(e.g. {ascii(''.join(lacking[:16]))}); run python tools/subset_fonts.py"
                )
            print(
                f"{name}: {dst.stat().st_size / 1024:.0f} KB, "
                f"{len(out_cmap)} glyphs, covers {len(present)}/{len(needed)} needed"
            )
            if missing:
                print(
                    f"  note: {len(missing)} needed chars absent from original "
                    f"(e.g. {ascii(''.join(missing[:12]))})"
                )
            continue

        opts = subset.Options()
        opts.layout_features = ["*"]
        opts.name_IDs = ["*"]
        opts.name_languages = ["*"]
        opts.notdef_outline = True
        opts.recommended_glyphs = True
        opts.glyph_names = False
        opts.legacy_kern = True
        subsetter = subset.Subsetter(options=opts)
        subsetter.populate(unicodes=sorted(ord(ch) for ch in present))
        subsetter.subset(src_font)
        src_font.save(str(dst))

        out_font = TTFont(str(dst))
        out_cmap = out_font.getBestCmap() or {}
        lacking = [ch for ch in present if ord(ch) not in out_cmap]
        if lacking:
            failures.append(
                f"{name}: subset build missing glyphs: {ascii(''.join(sorted(lacking)))}"
            )
        before_mb = src.stat().st_size / (1024 * 1024)
        after_kb = dst.stat().st_size / 1024
        print(
            f"{name}: {before_mb:.2f} MB -> {after_kb:.1f} KB "
            f"({after_kb / (before_mb * 1024) * 100:.1f}%), "
            f"{len(out_cmap)} glyphs, covers {len(present)}/{len(needed)} needed"
        )
        if missing:
            print(
                f"  note: {len(missing)} needed chars absent from original "
                f"(e.g. {ascii(''.join(missing[:12]))})"
            )

    if missing_union:
        missing_sorted = "".join(sorted(missing_union))
        print(
            f"warning: {len(missing_union)} needed chars are in neither font: "
            f"{ascii(missing_sorted[:40])}",
            file=sys.stderr,
        )

    if failures:
        for f in failures:
            print("ERROR:", f, file=sys.stderr)
        return 1
    total_out = sum(
        (OUT_DIR / n).stat().st_size for n in FONTS if (OUT_DIR / n).is_file()
    )
    print(f"runtime font payload: {total_out / 1024:.1f} KB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
