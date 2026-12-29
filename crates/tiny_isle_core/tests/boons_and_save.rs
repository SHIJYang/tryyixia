//! Boon effect checks and snapshot round trips.

mod common;

use tiny_isle_core::{
    BoonId, BuildingKind, Command, Hex, Rng, RunSnapshot, Sim, SimEvent, TargetMode, TidePhase,
};

fn fresh() -> Sim {
    let (bal, ch) = common::standard();
    Sim::new(&bal, &ch, "standard", false, 1234).unwrap()
}

fn place(sim: &mut Sim, kind: BuildingKind, tile: Hex) -> u32 {
    sim.pickups.clear();
    sim.wood = 5000.0;
    sim.pearls = 5000.0;
    sim.execute(Command::PlaceBuilding { kind, tile })
        .expect("place");
    sim.building_at(tile).unwrap().id
}

fn buildable(sim: &Sim, level_min: u8, skip: &[Hex]) -> Hex {
    sim.map
        .tiles
        .iter()
        .find(|t| t.buildable && t.level >= level_min && !skip.contains(&t.hex))
        .map(|t| t.hex)
        .expect("buildable tile")
}

#[test]
fn boon_modifiers_apply_to_queries() {
    let mut sim = fresh();
    // Pearl gain.
    sim.boons.push(BoonId::PearlGain);
    assert!((sim.pearl_multiplier() - 1.25).abs() < 1e-5);
    // Moon blessing raises dry height.
    let tile = buildable(&sim, 0, &[]);
    let before_id = place(&mut sim, BuildingKind::Harpoon, tile);
    let b = sim.building_by_id(before_id).unwrap().clone();
    let h0 = sim.base_dry_height(&b);
    sim.boons.push(BoonId::MoonBlessing);
    let b = sim.building_by_id(before_id).unwrap().clone();
    let h1 = sim.base_dry_height(&b);
    assert!(
        (h1 - h0 - 0.13).abs() < 1e-4,
        "moon blessing delta {}",
        h1 - h0
    );
    // Warden boons.
    let w_tile = buildable(&sim, 2, &[tile]);
    let w = place(&mut sim, BuildingKind::Warden, w_tile);
    let wb = sim.building_by_id(w).unwrap().clone();
    let r0 = sim.warden_radius(&wb);
    let s0 = sim.warden_slow(&wb);
    sim.boons.push(BoonId::WardenRange);
    sim.boons.push(BoonId::WardenChill);
    assert!((sim.warden_radius(&wb) - r0 - 0.3).abs() < 1e-4);
    assert!((sim.warden_slow(&wb) - s0 - 0.1).abs() < 1e-4);
    // Raise discount.
    let c0 = sim.raise_cost_for(BuildingKind::Harpoon);
    sim.boons.push(BoonId::RaiseDiscount);
    let c1 = sim.raise_cost_for(BuildingKind::Harpoon);
    assert!((c1.wood - c0.wood * 0.7).abs() < 1e-4);
    assert!((c1.pearls - c0.pearls * 0.7).abs() < 1e-4);
    // Harpoon / mortar damage bonuses.
    sim.boons.push(BoonId::HarpoonForge);
    sim.boons.push(BoonId::MortarEcho);
    assert!((sim.damage_mult(BuildingKind::Harpoon) - 1.2).abs() < 1e-5);
    assert!((sim.damage_mult(BuildingKind::Mortar) - 1.15).abs() < 1e-5);
    // Last stand below 40% core.
    sim.boons.push(BoonId::LastStand);
    sim.core_hp = sim.core_max_hp * 0.3;
    assert!((sim.damage_mult(BuildingKind::Harpoon) - 1.5).abs() < 1e-5);
    // Tide resonance during peak.
    sim.boons.push(BoonId::TideResonance);
    sim.phase = TidePhase::Peak;
    assert!((sim.attack_speed_mult() - 1.2).abs() < 1e-5);
    sim.phase = TidePhase::Rise;
    sim.rise_elapsed = 1.0;
    sim.boons.push(BoonId::WhitecapTempo);
    assert!((sim.attack_speed_mult() - 1.5).abs() < 1e-5);
    sim.rise_elapsed = 5.0;
    assert!((sim.attack_speed_mult() - 1.0).abs() < 1e-5);
}

#[test]
fn keeper_boons_change_pickups_and_stipend() {
    let (bal, ch) = common::standard();
    let mut sim = Sim::new(&bal, &ch, "standard", false, 55).unwrap();
    let clams0 = sim
        .pickups
        .iter()
        .filter(|p| p.kind == tiny_isle_core::PickupKind::PearlClam)
        .count();
    let drift0 = sim
        .pickups
        .iter()
        .filter(|p| p.kind == tiny_isle_core::PickupKind::Driftwood)
        .count();
    assert!(clams0 >= 3 && drift0 >= 2);
    let _ = &mut sim;
    // Apply extra pickups + stipend and start the next low tide manually through a wave clear.
    sim.boons.push(BoonId::ExtraClam);
    sim.boons.push(BoonId::ExtraDriftwood);
    sim.boons.push(BoonId::WaveStipend);
    let before_wood = sim.wood;
    let before_pearls = sim.pearls;
    sim.wave_index = 1;
    sim.pending_spawns.clear();
    // Advance through a complete wave quickly (no towers -> some leaks, core survives wave 1).
    sim.phase = TidePhase::Low;
    sim.phase_timer = 0.01;
    sim.core_hp = 1000.0;
    sim.core_max_hp = 1000.0;
    let dt = 1.0 / 60.0;
    for _ in 0..(60.0 / dt) as usize {
        sim.step(dt);
        if sim.awaiting_boon {
            break;
        }
    }
    assert!(sim.awaiting_boon, "wave should clear");
    let offers = sim.boon_offers.len();
    assert_eq!(offers, 3);
    sim.execute(Command::ChooseBoon { index: 0 }).unwrap();
    let clams1 = sim
        .pickups
        .iter()
        .filter(|p| p.kind == tiny_isle_core::PickupKind::PearlClam)
        .count();
    let drift1 = sim
        .pickups
        .iter()
        .filter(|p| p.kind == tiny_isle_core::PickupKind::Driftwood)
        .count();
    assert!(
        clams1 >= 4,
        "extra clam boon should add a clam (got {clams1})"
    );
    assert!(
        drift1 >= 3,
        "extra driftwood boon should add a bundle (got {drift1})"
    );
    assert!(
        sim.wood > before_wood,
        "stipend + clear reward should add wood"
    );
    assert!(sim.pearls > before_pearls || sim.stats.pearls_earned > 0.0);
    let _ = Rng::new(1);
}

#[test]
fn snapshot_roundtrip_restores_low_tide_state() {
    let (bal, ch) = common::standard();
    let mut sim = Sim::new(&bal, &ch, "standard", false, 909).unwrap();
    sim.pickups.clear();
    sim.wood = 300.0;
    sim.pearls = 300.0;
    let t1 = buildable(&sim, 0, &[]);
    let t2 = buildable(&sim, 2, &[t1]);
    let t3 = buildable(&sim, 1, &[t1, t2]);
    let id1 = place(&mut sim, BuildingKind::TideMill, t1);
    let id2 = place(&mut sim, BuildingKind::Harpoon, t2);
    let _ = place(&mut sim, BuildingKind::Warden, t3);
    sim.execute(Command::RaiseBuilding { id: id1 }).unwrap();
    sim.execute(Command::UpgradeBuilding { id: id2 }).unwrap();
    sim.execute(Command::SetTargetMode {
        id: id2,
        mode: TargetMode::Strongest,
    })
    .unwrap();
    sim.core_hp = 73.0;
    let snap: RunSnapshot = sim.snapshot().expect("low tide snapshot");
    let text = ron::to_string(&snap).unwrap();
    let parsed = tiny_isle_core::parse_snapshot(&text).unwrap();
    let restored = Sim::from_snapshot(&bal, &ch, &parsed).unwrap();
    assert_eq!(restored.wood, sim.wood);
    assert_eq!(restored.pearls, sim.pearls);
    assert_eq!(restored.core_hp, sim.core_hp);
    assert_eq!(restored.wave_index, sim.wave_index);
    assert_eq!(restored.phase, TidePhase::Low);
    assert_eq!(restored.buildings.len(), 3);
    let rb = restored.building_by_id(id2).unwrap();
    assert_eq!(rb.level, 2);
    assert_eq!(rb.target_mode, TargetMode::Strongest);
    let rm = restored.building_by_id(id1).unwrap();
    assert_eq!(rm.raises, 1);
    // Continue stepping restored sim without panicking.
    let mut restored = restored;
    for _ in 0..120 {
        restored.step(1.0 / 60.0);
    }
}

#[test]
fn endless_echo_prevents_soft_lock_after_all_boons_are_owned() {
    let (bal, ch) = common::standard();
    let mut sim = Sim::new(&bal, &ch, "standard", true, 77).unwrap();
    sim.boons = bal.boons.iter().map(|b| b.id).collect();
    assert_eq!(sim.boons.len(), 15, "all boons owned");
    sim.core_hp = 50.0;
    sim.wood = 0.0;
    sim.pearls = 0.0;
    sim.enemies.clear();
    sim.phase = TidePhase::Fall;
    sim.phase_timer = 0.0001;
    sim.phase_total = 0.0001;

    // Let the fall timer expire with every boon already chosen.
    let events = sim.step(1.0 / 60.0);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, SimEvent::EndlessEcho { wave: 1, .. })),
        "echo event emitted: {events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, SimEvent::LowTideStarted { wave: 2 })),
        "next low tide starts automatically"
    );
    assert!(!sim.awaiting_boon, "must not wait for a boon pick");
    assert!(sim.boon_offers.is_empty());
    assert_eq!(sim.phase, TidePhase::Low);
    assert_eq!(sim.wave_index, 1);
    assert!(
        (sim.core_hp - 62.0).abs() < 1e-3,
        "core heal capped/applied"
    );
    // 12 clear + 24 echo + 10 WaveStipend on beginning the next low tide.
    assert!(
        (sim.wood - 46.0).abs() < 1e-3,
        "12 clear + 24 echo + 10 stipend wood"
    );
    // 5 clear pearls * 1.25 (PearlGain) = 6.25 -> 6, plus 12 echo + 6 WaveStipend pearls.
    assert!((sim.pearls - 24.0).abs() < 1e-3, "pearls: {}", sim.pearls);
    assert!(
        sim.execute(Command::ChooseBoon { index: 0 }).is_err(),
        "no boon pick is pending"
    );
    // The next low tide ticks normally and the run continues.
    let before = sim.phase_timer;
    sim.step(0.1);
    assert!(sim.phase_timer < before);
    assert!(sim.outcome.is_none());
}
