#!/usr/bin/env python3
"""Exports Tiny Isle campaign waves into the JSON spec consumed by the
tower-defense skill's curve checker.

    python tools/td_curve_export.py
    python .opencode/skills/tower-defense/scripts/td_curve_check.py docs/analysis/td_curve/emerald_cove.json

The game economy uses two resources (wood + pearls) and two currencies per
wave (kill bounties + low-tide pickups + clear reward). The curve checker only
understands one currency, so this exporter converts pearls to wood-equivalent
"gold" at a fixed rate (``--pearl-value``, default 1.5) and values all income
that arrives between waves at its expected value:

* low-tide pickups spawn every low tide: 3 clams (2-3 pearls each) and
  2 driftwood bundles (8-12 wood each), so expected pickup income is
  20 wood + 7.5 pearls; the run opens in low tide with those pickups already
  on the island, so the first haul is included in ``start_gold``;
* the clear reward is 12 wood + 5 pearls.

The reference tower is the Harpoon L1 (no upgrades, no boons, no passive
production), which makes the check conservative: real players also build
Sheds/Tide Mills and upgrade towers. The kill zone is the stretch of the
6-tile route where the player's towers can engage an enemy; the checker's
efficiency factor (default 0.6) then covers coverage, overkill and travel
losses, matching the skill's default.

The real wave data spawns groups in parallel on up to four channels with
independent start times. The checker's multi-group model is sequential, so
every scheduled spawn becomes a count=1 group whose ``spacing`` equals the
delay to the next spawn; that reproduces the true spawn timeline (including
overlapping channels) exactly inside the checker's model.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_BALANCE = ROOT / "assets" / "data" / "balance.ron"
DEFAULT_CHAPTERS = ROOT / "assets" / "data" / "chapters.ron"
DEFAULT_OUT = ROOT / "docs" / "analysis" / "td_curve"

# ---------------------------------------------------------------------------
# Minimal RON reader (structs, maps, lists, strings, numbers, identifiers).
# Only the subset used by assets/data/*.ron is supported.
# ---------------------------------------------------------------------------


class RonError(ValueError):
    pass


class _Ron:
    def __init__(self, text: str, name: str) -> None:
        self.text = text
        self.name = name
        self.i = 0

    def error(self, message: str) -> RonError:
        line = self.text.count("\n", 0, self.i) + 1
        col = self.i - self.text.rfind("\n", 0, self.i)
        return RonError(f"{self.name}:{line}:{col}: {message}")

    def skip(self) -> None:
        while self.i < len(self.text):
            c = self.text[self.i]
            if c in " \t\r\n":
                self.i += 1
            elif self.text.startswith("//", self.i):
                nl = self.text.find("\n", self.i)
                self.i = len(self.text) if nl < 0 else nl + 1
            elif self.text.startswith("/*", self.i):
                end = self.text.find("*/", self.i + 2)
                if end < 0:
                    raise self.error("unterminated block comment")
                self.i = end + 2
            else:
                break

    def peek(self) -> str:
        self.skip()
        return self.text[self.i] if self.i < len(self.text) else ""

    def expect(self, ch: str) -> None:
        if self.peek() != ch:
            raise self.error(f"expected '{ch}'")
        self.i += 1

    def parse_value(self):
        c = self.peek()
        if c == "(":
            return self.parse_struct()
        if c == "{":
            return self.parse_map()
        if c == "[":
            return self.parse_list()
        if c == '"':
            return self.parse_string()
        if c in "+-" or c.isdigit():
            return self.parse_number()
        if c.isalpha() or c == "_":
            ident = self.parse_ident()
            if ident == "true":
                return True
            if ident == "false":
                return False
            if ident == "None":
                return None
            if self.peek() == "(":  # enum variant with payload, e.g. Foo(...)
                return self.parse_struct()
            return ident
        raise self.error(f"unexpected character {c!r}")

    def parse_ident(self) -> str:
        self.skip()
        start = self.i
        while self.i < len(self.text) and (
            self.text[self.i].isalnum() or self.text[self.i] == "_"
        ):
            self.i += 1
        if start == self.i:
            raise self.error("expected identifier")
        return self.text[start : self.i]

    def parse_string(self) -> str:
        self.expect('"')
        out = []
        while self.i < len(self.text):
            c = self.text[self.i]
            self.i += 1
            if c == '"':
                return "".join(out)
            if c == "\\":
                if self.i >= len(self.text):
                    break
                esc = self.text[self.i]
                self.i += 1
                out.append({"n": "\n", "t": "\t", "r": "\r"}.get(esc, esc))
            else:
                out.append(c)
        raise self.error("unterminated string")

    def parse_number(self):
        self.skip()
        start = self.i
        if self.text[self.i] in "+-":
            self.i += 1
        while self.i < len(self.text) and (
            self.text[self.i].isdigit()
            or self.text[self.i] in ".eE+-"
        ):
            if self.text[self.i] in "+-" and self.text[self.i - 1] not in "eE":
                break
            self.i += 1
        raw = self.text[start : self.i]
        try:
            return float(raw) if any(ch in raw for ch in ".eE") else int(raw)
        except ValueError:
            raise self.error(f"bad number {raw!r}") from None

    def parse_list(self) -> list:
        self.expect("[")
        out = []
        while True:
            if self.peek() == "]":
                self.i += 1
                return out
            out.append(self.parse_value())
            c = self.peek()
            if c == ",":
                self.i += 1
            elif c == "]":
                self.i += 1
                return out
            else:
                raise self.error("expected ',' or ']' in list")

    def parse_struct(self) -> dict:
        self.expect("(")
        out = {}
        while True:
            if self.peek() == ")":
                self.i += 1
                return out
            key = self.parse_ident()
            self.expect(":")
            out[key] = self.parse_value()
            c = self.peek()
            if c == ",":
                self.i += 1
            elif c == ")":
                self.i += 1
                return out
            else:
                raise self.error("expected ',' or ')' in struct")

    def parse_map(self) -> dict:
        self.expect("{")
        out = {}
        while True:
            if self.peek() == "}":
                self.i += 1
                return out
            c = self.peek()
            key = self.parse_string() if c == '"' else self.parse_ident()
            self.expect(":")
            out[key] = self.parse_value()
            c = self.peek()
            if c == ",":
                self.i += 1
            elif c == "}":
                self.i += 1
                return out
            else:
                raise self.error("expected ',' or '}' in map")


def load_ron(path: Path):
    return _Ron(path.read_text(encoding="utf-8"), str(path)).parse_value()


# ---------------------------------------------------------------------------
# Wave / economy conversion
# ---------------------------------------------------------------------------


def chapter_spec(
    chapter: dict,
    balance: dict,
    difficulty_id: str,
    *,
    pearl_value: float,
    kill_zone: float,
    efficiency: float,
    tower_id: str,
    tower_level: int,
    include_pickups: bool,
) -> tuple[dict, dict]:
    diffs = {d["id"]: d for d in balance["difficulties"]}
    if difficulty_id not in diffs:
        raise SystemExit(f"unknown difficulty '{difficulty_id}'")
    diff = diffs[difficulty_id]

    tower_def = balance["buildings"][tower_id]
    level_def = tower_def["levels"][tower_level - 1]
    tower_cost = (
        tower_def["cost"]["wood"] + tower_def["cost"]["pearls"] * pearl_value
    )
    tower_dps = level_def["damage"] / level_def["cooldown"]

    pearl_mult = chapter["pearl_mult"]
    start_mult = diff["start_bonus_mult"]
    start_wood = round(chapter["start_wood"] * start_mult)
    start_pearls = round(chapter["start_pearls"] * start_mult)

    # Income that arrives between waves: clear reward + expected low-tide
    # pickups (3 clams averaging 2.5 pearls, 2 driftwood bundles averaging 10).
    pickups = balance["pickups"]
    reward = balance["clear_reward"]
    pickup_wood = 0.0
    pickup_pearls = 0.0
    if include_pickups:
        pickup_wood = (
            pickups["driftwood_count"]
            * (pickups["driftwood_min"] + pickups["driftwood_max"])
            / 2.0
        )
        pickup_pearls = (
            pickups["clam_count"] * (pickups["clam_min"] + pickups["clam_max"]) / 2.0
        )
    # The run opens in Low tide with pickups already on the island and 22 s to
    # gather them, so the expected first haul is available before wave 1 too.
    start_gold = (
        start_wood
        + start_pearls * pearl_value
        + pickup_wood
        + pickup_pearls * pearl_mult * pearl_value
    )
    clear_wood = reward["wood"] + pickup_wood
    clear_pearls = (reward["pearls"] + pickup_pearls) * pearl_mult
    clear_bonus = clear_wood + clear_pearls * pearl_value

    speed_scale = chapter["enemy_speed_mult"] * diff["enemy_speed_mult"]
    growth = chapter["wave_hp_growth"]

    waves_out = []
    tower_counts = []
    costs = []
    for wave_index, wave in enumerate(chapter["waves"]):
        hp_scale = (
            (1.0 + growth * wave_index)
            * chapter["enemy_hp_mult"]
            * diff["enemy_hp_mult"]
        )
        # Flatten the real parallel schedule to spawn events sorted by time.
        events = []
        for group in wave["groups"]:
            enemy = balance["enemies"][group["enemy"]]
            for k in range(int(group["count"])):
                events.append(
                    (
                        group["start"] + group["interval"] * k,
                        group["channel"],
                        group["enemy"],
                        enemy,
                    )
                )
        events.sort(key=lambda e: (e[0], e[1]))

        groups_out = []
        for idx, (at, _channel, _kind, enemy) in enumerate(events):
            next_at = events[idx + 1][0] if idx + 1 < len(events) else at
            spacing = max(0.0, next_at - at)
            bounty = round(enemy["bounty"] * pearl_mult * diff["bounty_mult"])
            groups_out.append(
                {
                    "hp": round(enemy["hp"] * hp_scale, 3),
                    "count": 1,
                    "speed": round(enemy["speed"] * speed_scale, 4),
                    "spacing": round(spacing, 4),
                    "bounty": bounty * pearl_value,
                    "armor": enemy["armor"],
                }
            )
            tower_counts.append(group["enemy"])
        costs.append(clear_bonus)
        waves_out.append({"groups": groups_out, "clear_bonus": round(clear_bonus, 3)})

    spec = {
        "meta": {
            "game": "Tiny Isle",
            "chapter": chapter["id"],
            "chapter_name": chapter["name"],
            "difficulty": difficulty_id,
            "pearl_value_in_wood": pearl_value,
            "reference_tower": f"{tower_id}_l{tower_level}",
            "reference_tower_cost": round(tower_cost, 3),
            "reference_tower_dps": round(tower_dps, 3),
            "kill_zone": kill_zone,
            "efficiency": efficiency,
            "income_model": (
                "kill bounties (pearls) + clear reward (12w+5p) + expected "
                "low-tide pickups (20w+7.5p, including the opening low tide in "
                "start_gold); passive production and boons ignored"
            ),
        },
        "start_gold": round(start_gold, 3),
        "tower": {"cost": round(tower_cost, 3), "dps": round(tower_dps, 3)},
        "kill_zone": kill_zone,
        "efficiency": efficiency,
        "waves": waves_out,
    }
    info = {
        "chapter": chapter["id"],
        "start_gold": start_gold,
        "tower_cost": tower_cost,
        "tower_dps": tower_dps,
        "clear_bonus": clear_bonus,
        "wave_count": len(waves_out),
        "enemy_spawns": len(tower_counts),
    }
    return spec, info


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--balance", type=Path, default=DEFAULT_BALANCE)
    parser.add_argument("--chapters", type=Path, default=DEFAULT_CHAPTERS)
    parser.add_argument("--out-dir", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--chapter", default=None, help="export only this chapter id")
    parser.add_argument("--difficulty", default="standard")
    parser.add_argument("--pearl-value", type=float, default=1.5)
    parser.add_argument("--kill-zone", type=float, default=4.5)
    parser.add_argument("--efficiency", type=float, default=0.6)
    parser.add_argument("--tower", default="harpoon")
    parser.add_argument("--tower-level", type=int, default=1)
    parser.add_argument(
        "--no-pickups",
        action="store_true",
        help="exclude expected low-tide pickup income from clear bonuses",
    )
    args = parser.parse_args(argv)

    balance = load_ron(args.balance)
    chapters = load_ron(args.chapters)["chapters"]
    args.out_dir.mkdir(parents=True, exist_ok=True)

    exported = 0
    for chapter in chapters:
        if args.chapter and chapter["id"] != args.chapter:
            continue
        spec, info = chapter_spec(
            chapter,
            balance,
            args.difficulty,
            pearl_value=args.pearl_value,
            kill_zone=args.kill_zone,
            efficiency=args.efficiency,
            tower_id=args.tower,
            tower_level=args.tower_level,
            include_pickups=not args.no_pickups,
        )
        out_path = args.out_dir / f"{chapter['id']}.json"
        out_path.write_text(
            json.dumps(spec, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        print(
            f"{chapter['id']}: {info['wave_count']} waves, "
            f"start_gold={info['start_gold']:.1f}, "
            f"tower={info['tower_cost']:.1f}g/{info['tower_dps']:.1f}dps, "
            f"clear_bonus={info['clear_bonus']:.1f}g -> {out_path}"
        )
        exported += 1
    if exported == 0:
        print("no chapters matched", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
