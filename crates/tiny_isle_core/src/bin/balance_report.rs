//! Headless balance report: runs the bot on all chapters and difficulties.

use tiny_isle_core::balance::run_campaign;
use tiny_isle_core::{Outcome, parse_balance, parse_chapters};

const BALANCE_RON: &str = include_str!("../../../../assets/data/balance.ron");
const CHAPTERS_RON: &str = include_str!("../../../../assets/data/chapters.ron");

fn main() {
    let balance = parse_balance(BALANCE_RON).expect("balance.ron");
    let chapters = parse_chapters(CHAPTERS_RON).expect("chapters.ron");
    let mut failures = 0u32;
    println!(
        "{:<14} {:<9} {:>4} {:<7} {:>5} {:>8} {:>7} {:>6} {:>5}",
        "chapter", "difficulty", "runs", "wins", "win%", "avg_hp%", "avg_wave", "leaks", "secs"
    );
    for ch in &chapters.chapters {
        for diff in &balance.difficulties {
            let seeds = [101u64, 202, 303, 404, 505];
            let mut wins = 0u32;
            let mut hp_sum = 0.0;
            let mut wave_sum = 0.0;
            let mut leak_sum = 0u32;
            let mut sec_sum = 0.0;
            for &seed in &seeds {
                let rep = run_campaign(&balance, ch, &diff.id, seed);
                if rep.outcome == Outcome::Victory {
                    wins += 1;
                }
                hp_sum += rep.core_fraction;
                wave_sum += rep.wave_reached as f32;
                leak_sum += rep.leaks;
                sec_sum += rep.seconds;
                if rep.outcome != Outcome::Victory && std::env::args().any(|a| a == "--verbose") {
                    println!(
                        "  LOSS {} {} seed={} wave={} hp={:.0} boons={:?} wood={:.0} pearls={:.0} bld={}",
                        ch.id,
                        diff.id,
                        seed,
                        rep.wave_reached,
                        rep.core_hp,
                        rep.boons,
                        rep.wood,
                        rep.pearls,
                        rep.buildings
                    );
                }
            }
            let n = seeds.len() as f32;
            println!(
                "{:<14} {:<9} {:>4} {:<7} {:>5.0} {:>8.1} {:>7.1} {:>6.1} {:>5.0}",
                ch.id,
                diff.id,
                seeds.len(),
                wins,
                100.0 * wins as f32 / n,
                100.0 * hp_sum / n,
                wave_sum / n,
                leak_sum as f32 / n,
                sec_sum / n
            );
            if wins < seeds.len() as u32 && (diff.id == "standard" || diff.id == "relaxed") {
                failures += 1;
            }
        }
    }
    if failures > 0 {
        eprintln!("warning: bot lost at least one relaxed/standard run ({failures} groups)");
    }
}
