//! Headless campaign and endless sanity tests using the tide-aware bot.

mod common;

use tiny_isle_core::Outcome;
use tiny_isle_core::balance::{AutoPlayer, run_campaign};
use tiny_isle_core::config::EnemyKind;
use tiny_isle_core::wave::{flatten_spawns, generate_endless_wave};
use tiny_isle_core::{Command, Sim};

#[test]
fn bot_clears_every_chapter_on_standard() {
    let balance = common::balance();
    let chapters = common::chapters();
    for ch in &chapters.chapters {
        let report = run_campaign(&balance, ch, "standard", 101);
        assert_eq!(
            report.outcome,
            Outcome::Victory,
            "bot should clear {} on standard (reached wave {}, core {:.0})",
            ch.id,
            report.wave_reached,
            report.core_hp
        );
        assert!(
            report.core_fraction > 0.10,
            "{} ended with suspiciously low core fraction {:.2}",
            ch.id,
            report.core_fraction
        );
        assert_eq!(report.boons.len(), 7, "one boon per cleared non-final wave");
    }
}

#[test]
fn endless_waves_scale_and_fit_the_tide_window() {
    let mut last_peak = 0.0;
    for i in 0..30u32 {
        let wave = generate_endless_wave(i, 4242);
        if i < 22 {
            assert!(wave.peak > last_peak, "wave {i} peak must increase");
        } else {
            assert!(wave.peak >= last_peak, "wave {i} peak must not drop");
        }
        assert!(wave.peak <= 0.99 + 1e-6);
        last_peak = wave.peak;
        let spawns = flatten_spawns(&wave);
        assert!(!spawns.is_empty(), "wave {i} must spawn enemies");
        for s in &spawns {
            assert!(
                s.at >= 0.0 && s.at <= 23.6,
                "wave {i} spawn at {} outside rise+peak",
                s.at
            );
        }
        if i >= 4 && (i + 1) % 5 == 0 {
            assert!(
                wave.groups
                    .iter()
                    .any(|g| g.enemy == EnemyKind::AbyssalColossus),
                "wave {i} should include a boss"
            );
        }
    }
}

#[test]
fn endless_mode_runs_without_panics() {
    let (balance, chapter) = common::standard();
    let mut sim = Sim::new(&balance, &chapter, "standard", true, 77).unwrap();
    let mut bot = AutoPlayer::new(78);
    let dt = 1.0 / 60.0;
    let mut guard = 0u32;
    while guard < 200_000 && sim.outcome.is_none() && sim.wave_index < 4 {
        guard += 1;
        bot.update(&mut sim);
        sim.step(dt);
    }
    assert!(
        sim.wave_index >= 3,
        "bot should reach at least wave 4 in endless (wave_index={})",
        sim.wave_index
    );
    assert!(sim.wave_index >= 1);
    let _ = Command::CallTideEarly;
}
