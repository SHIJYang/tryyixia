//! Headless campaign and endless sanity tests using the tide-aware bot.

mod common;

use tiny_isle_core::Outcome;
use tiny_isle_core::balance::{AutoPlayer, run_campaign};
use tiny_isle_core::config::EnemyKind;
use tiny_isle_core::wave::{
    ENDLESS_BOSS_CAP, ENDLESS_SWARM_CAP, flatten_spawns, generate_endless_wave,
};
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
    for i in 0..100u32 {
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
        let regular: u32 = wave
            .groups
            .iter()
            .filter(|g| g.enemy != EnemyKind::AbyssalColossus)
            .map(|g| g.count)
            .sum();
        let bosses: u32 = wave
            .groups
            .iter()
            .filter(|g| g.enemy == EnemyKind::AbyssalColossus)
            .map(|g| g.count)
            .sum();
        assert!(
            regular <= ENDLESS_SWARM_CAP,
            "wave {i} swarm {regular} exceeds cap {ENDLESS_SWARM_CAP}"
        );
        assert!(
            bosses <= ENDLESS_BOSS_CAP,
            "wave {i} bosses {bosses} exceeds cap {ENDLESS_BOSS_CAP}"
        );
        if i >= 4 && (i + 1) % 5 == 0 {
            assert!(bosses >= 1, "wave {i} should include a boss");
        } else {
            assert_eq!(bosses, 0, "wave {i} should not include a boss");
        }
    }
}

#[test]
fn endless_long_run_reaches_deep_waves_without_soft_lock() {
    let (balance, chapter) = common::standard();
    let mut sim = Sim::new(&balance, &chapter, "standard", true, 2026).unwrap();
    let mut bot = AutoPlayer::new(2027);
    let dt = 1.0 / 60.0;
    let mut guard = 0u32;
    // Reach wave 51 (index 50) so the late-game swarm/boss caps are exercised.
    let target_wave_index = 50;
    let mut peak_enemies = 0usize;
    while guard < 1_000_000 && sim.outcome.is_none() && sim.wave_index < target_wave_index {
        guard += 1;
        bot.update(&mut sim);
        // Keep the run alive so this exercises deep-wave scheduling, upgrades
        // and entity churn instead of ending once the bot's board is worn down.
        if sim.core_hp < sim.core_max_hp * 0.5 {
            sim.core_hp = sim.core_max_hp;
        }
        sim.step(dt);
        peak_enemies = peak_enemies.max(sim.enemies.len());
    }
    assert!(
        sim.wave_index >= target_wave_index,
        "bot should progress past wave 50 in endless (reached index {}, outcome {:?})",
        sim.wave_index,
        sim.outcome
    );
    assert!(sim.outcome.is_none(), "run should still be alive");
    // Bosses split into 4 crabs at half HP, so worst-case alive count is bounded
    // by the swarm cap plus 5 entities per boss.
    let bound = (ENDLESS_SWARM_CAP + ENDLESS_BOSS_CAP * 5) as usize;
    assert!(
        peak_enemies <= bound,
        "peak alive enemies {peak_enemies} exceeds bound {bound}"
    );
    // The active wave must still be a valid capped endless wave.
    let regular: u32 = sim
        .current_wave()
        .groups
        .iter()
        .filter(|g| g.enemy != EnemyKind::AbyssalColossus)
        .map(|g| g.count)
        .sum();
    assert!(regular <= ENDLESS_SWARM_CAP);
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
