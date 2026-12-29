//! Config validation, tide cycle, flooding and core economy tests.

mod common;

use common::{balance, chapters};

use tiny_isle_core::{
    BoonId, BuildingKind, BuildingState, Command, Hex, MillState, Sim, SimEvent, TidePhase,
};

#[test]
fn balance_and_chapters_are_valid() {
    let bal = balance();
    assert_eq!(bal.buildings.len(), 5);
    assert_eq!(bal.enemies.len(), 5);
    assert_eq!(bal.boons.len(), 15);
    let chs = chapters();
    assert_eq!(chs.chapters.len(), 3);
    for ch in &chs.chapters {
        assert_eq!(ch.tiles.len(), tiny_isle_core::tide::total_tiles());
        assert_eq!(ch.tiles.len(), 91);
        assert_eq!(ch.waves.len(), 8);
        let m = tiny_isle_core::map::IslandMap::from_chapter(ch);
        assert_eq!(m.buildable_count(), 70);
        assert_eq!(
            m.buildable_count(),
            tiny_isle_core::tide::total_buildable_tiles()
        );
        assert_eq!(
            m.tiles.iter().filter(|t| t.channel.is_some()).count(),
            tiny_isle_core::tide::total_channel_tiles()
        );
    }
}

#[test]
fn tide_cycle_progresses_through_all_phases() {
    let (bal, ch) = common::standard();
    let mut sim = Sim::new(&bal, &ch, "standard", false, 7).unwrap();
    assert_eq!(sim.phase, TidePhase::Low);
    let mut events = sim.execute(Command::CallTideEarly).unwrap();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, SimEvent::TideCalledEarly { .. }))
    );
    assert_eq!(sim.phase, TidePhase::Rise);

    let dt = 1.0 / 60.0;
    let mut seen_peak = false;
    let mut seen_fall = false;
    let mut seen_low_again = false;
    let mut saw_spawn = false;
    for _ in 0..(42.0 / dt) as usize {
        events.extend(sim.step(dt));
        for e in &events {
            match e {
                SimEvent::TidePhaseChanged {
                    phase: TidePhase::Peak,
                    ..
                } => seen_peak = true,
                SimEvent::TidePhaseChanged {
                    phase: TidePhase::Fall,
                    ..
                } => seen_fall = true,
                SimEvent::EnemySpawned { .. } => saw_spawn = true,
                SimEvent::LowTideStarted { wave: 2 } => seen_low_again = true,
                _ => {}
            }
        }
        events.clear();
        if sim.awaiting_boon {
            break;
        }
        let _ = seen_low_again;
    }
    assert!(seen_peak, "reached peak");
    assert!(seen_fall, "reached fall");
    assert!(saw_spawn, "enemies spawned");
    assert!(sim.awaiting_boon, "wave cleared and awaiting boon");
    assert_eq!(sim.boon_offers.len(), 3);
}

fn first_buildable_at_level(sim: &Sim, level: u8) -> Hex {
    sim.map
        .tiles
        .iter()
        .find(|t| t.buildable && t.level == level)
        .map(|t| t.hex)
        .expect("tile of level")
}

#[test]
fn low_tile_floods_at_high_tide_and_horn_saves_it() {
    let (bal, ch) = common::standard();
    let mut sim = Sim::new(&bal, &ch, "standard", false, 11).unwrap();
    // Strip pickups so placement is straightforward.
    sim.pickups.clear();
    let low_tile = first_buildable_at_level(&sim, 0);
    sim.wood = 500.0;
    sim.pearls = 500.0;
    let ev = sim
        .execute(Command::PlaceBuilding {
            kind: BuildingKind::Harpoon,
            tile: low_tile,
        })
        .unwrap();
    assert!(
        ev.iter()
            .any(|e| matches!(e, SimEvent::BuildingPlaced { .. }))
    );
    let id = sim.building_at(low_tile).unwrap().id;
    assert_eq!(
        sim.building_state(sim.building_by_id(id).unwrap()),
        BuildingState::Active
    );
    assert!(sim.tile_is_dry_now(low_tile));

    // Raise tide to wave 2 peak (0.30) quickly by finishing wave 1 with a strong tower.
    sim.execute(Command::UpgradeBuilding { id }).unwrap();
    sim.execute(Command::UpgradeBuilding { id }).unwrap();
    let dt = 1.0 / 60.0;
    // Build a second tower on the inner side to clean up.
    let mid = first_buildable_at_level(&sim, 2);
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::Harpoon,
        tile: mid,
    })
    .unwrap();
    let mid_id = sim.building_at(mid).unwrap().id;
    sim.execute(Command::UpgradeBuilding { id: mid_id })
        .unwrap();
    sim.execute(Command::UpgradeBuilding { id: mid_id })
        .unwrap();
    sim.execute(Command::CallTideEarly).unwrap();
    loop {
        sim.step(dt);
        if sim.awaiting_boon || sim.outcome.is_some() {
            break;
        }
    }
    assert!(sim.awaiting_boon, "wave 1 cleared by towers");
    let offers = sim.boon_offers.clone();
    // Choose a harmless boon (first offered).
    sim.execute(Command::ChooseBoon { index: 0 }).unwrap();
    assert_eq!(sim.wave_number(), 2);
    assert!(offers.len() == 3);

    // At low tide wave 2 the level-0 tower is still dry.
    assert!(sim.tile_is_dry_now(low_tile));
    // Call the tide early and watch it flood at wave-2 peak 0.30 > 0.12.
    sim.execute(Command::CallTideEarly).unwrap();
    let mut flooded = false;
    let mut used_horn = false;
    for _ in 0..(20.0 / dt) as usize {
        sim.step(dt);
        if sim.phase == TidePhase::Peak && sim.water > 0.28 && !flooded {
            let b = sim.building_by_id(id).unwrap();
            assert_eq!(sim.building_state(b), BuildingState::Flooded);
            assert!(!sim.is_building_dry(b));
            flooded = true;
            // Use the Ebb Horn: water drops and the tower is dry again.
            sim.horn_cooldown = 0.0;
            sim.execute(Command::UseHorn).unwrap();
            used_horn = true;
            sim.step(dt);
            assert!(sim.is_building_dry(sim.building_by_id(id).unwrap()));
        }
        if sim.awaiting_boon || sim.outcome.is_some() {
            break;
        }
    }
    assert!(
        flooded && used_horn,
        "tower flooded at peak and horn reactivated it"
    );
}

#[test]
fn mill_is_boomy_in_the_tidal_band() {
    let (bal, ch) = common::standard();
    let mut sim = Sim::new(&bal, &ch, "standard", false, 3).unwrap();
    sim.pickups.clear();
    sim.wood = 500.0;
    sim.pearls = 500.0;
    let low_tile = first_buildable_at_level(&sim, 0);
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::TideMill,
        tile: low_tile,
    })
    .unwrap();
    let id = sim.building_at(low_tile).unwrap().id;
    let b = sim.building_by_id(id).unwrap();
    assert_eq!(sim.mill_state(b), MillState::Low);

    // Simulate water above the deck but below the stilt top.
    sim.water = 0.25;
    let b = sim.building_by_id(id).unwrap();
    assert_eq!(sim.mill_state(b), MillState::Tidal);
    let (_, pearls) = sim.production_rates();
    let expected = bal
        .building(BuildingKind::TideMill)
        .level(1)
        .production_tidal;
    assert!(
        (pearls - expected).abs() < 1e-3,
        "tidal rate {pearls} != {expected}"
    );

    // Simulate flooding.
    sim.water = 0.60;
    let b = sim.building_by_id(id).unwrap();
    assert_eq!(sim.mill_state(b), MillState::Flooded);
    assert_eq!(sim.production_rates().1, 0.0);

    // Raise once: now survives 0.60 and stays in tidal mode.
    sim.water = 0.25;
    sim.execute(Command::RaiseBuilding { id }).unwrap();
    let b = sim.building_by_id(id).unwrap();
    assert_eq!(b.raises, 1);
    sim.water = 0.60;
    let b = sim.building_by_id(id).unwrap();
    assert_eq!(sim.mill_state(b), MillState::Tidal);
}

#[test]
fn tidal_site_preview_matches_peak_mill_band() {
    let (bal, ch) = common::standard();
    let mut sim = Sim::new(&bal, &ch, "standard", false, 3).unwrap();
    // Wave 1 peak 0.22 (+ flood eps 0.015): level-0 deck 0.12 floods,
    // while the stilt top 0.12+0.26=0.38 stays dry -> tidal sweet spot.
    assert!((sim.current_peak() - 0.22).abs() < 1e-4);
    assert!(sim.is_tidal_site_at_peak(0.12));
    assert!(!sim.is_tidal_site_at_peak(0.38)); // deck stays dry -> normal Low mill
    // Wave 8 peak 0.84: level-2 deck 0.64 is tidal; level-0 top (0.38) is underwater.
    sim.wave_index = 7;
    assert!(sim.is_tidal_site_at_peak(0.64));
    assert!(!sim.is_tidal_site_at_peak(0.12));
    assert!(!sim.is_tidal_site_at_peak(0.92));
    // Moon Blessing raises a fresh mill's dry height too (+0.13).
    sim.wave_index = 3; // peak 0.46
    sim.boons.push(BoonId::MoonBlessing);
    assert!((sim.fresh_dry_height(BuildingKind::TideMill, 0.12) - 0.51).abs() < 1e-4);
    assert!(sim.is_tidal_site_at_peak(0.12));
}

fn assert_peak_prediction_matches_live(sim: &mut Sim) {
    let peak = sim.current_peak();
    let saved_water = sim.water;
    let ids: Vec<u32> = sim.buildings.iter().map(|b| b.id).collect();
    for id in ids {
        let b = sim.building_by_id(id).unwrap().clone();
        let predicted_state = sim.peak_building_state(&b);
        let predicted_mill = sim.peak_mill_state(&b);
        let predicted_height = sim.peak_dry_height(&b);

        sim.water = peak;
        let live = sim.building_by_id(id).unwrap();
        assert_eq!(
            sim.building_state(live),
            predicted_state,
            "peak building state mismatch for id={id} at peak={peak}"
        );
        assert_eq!(
            sim.mill_state(live),
            predicted_mill,
            "peak mill state mismatch for id={id} at peak={peak}"
        );
        assert!(
            (sim.building_dry_height(live) - predicted_height).abs() < 1e-5,
            "peak dry height mismatch for id={id} at peak={peak}"
        );
        sim.water = saved_water;
    }
    sim.water = saved_water;
}

#[test]
fn peak_prediction_matches_live_state_for_wardens_raises_and_mills() {
    let (bal, ch) = common::standard();
    let mut sim = Sim::new(&bal, &ch, "standard", false, 31).unwrap();
    sim.pickups.clear();
    sim.wood = 900.0;
    sim.pearls = 900.0;

    // Wave 2 peak 0.30: two adjacent level-0 tiles (elev 0.12) flood unless protected.
    sim.wave_index = 1;
    assert!((sim.current_peak() - 0.30).abs() < 1e-4);
    let mut low_pair = None;
    for a in sim.map.tiles.iter().filter(|t| t.buildable && t.level == 0) {
        for b in sim.map.tiles.iter().filter(|t| t.buildable && t.level == 0) {
            if a.hex != b.hex && a.pos.distance(b.pos) <= 1.5 {
                low_pair = Some((a.hex, b.hex));
                break;
            }
        }
        if low_pair.is_some() {
            break;
        }
    }
    let (low, other_low) = low_pair.expect("two adjacent low tiles");
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::Harpoon,
        tile: low,
    })
    .unwrap();
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::Warden,
        tile: other_low,
    })
    .unwrap();
    let tower = sim
        .building_by_id(sim.building_at(low).unwrap().id)
        .unwrap();
    let warden = sim
        .building_by_id(sim.building_at(other_low).unwrap().id)
        .unwrap();
    // A level-0 warden floods at peak, so it cannot protect the low tower.
    assert_eq!(sim.peak_building_state(warden), BuildingState::Swamped);
    assert_eq!(sim.peak_building_state(tower), BuildingState::Flooded);
    assert_peak_prediction_matches_live(&mut sim);

    // Warden on adjacent level-2 tile: base dry 0.64 > 0.30+eps -> stays
    // active at peak and its +0.26 bonus saves the low tower (0.12+0.26 > 0.315).
    sim.buildings.clear();
    let mut high_low = None;
    for high_t in sim.map.tiles.iter().filter(|t| t.buildable && t.level == 2) {
        for low_t in sim.map.tiles.iter().filter(|t| t.buildable && t.level == 0) {
            if high_t.pos.distance(low_t.pos) <= 1.5 {
                high_low = Some((high_t.hex, low_t.hex));
                break;
            }
        }
        if high_low.is_some() {
            break;
        }
    }
    let (high, low_neighbour) = high_low.expect("level-2 tile near a level-0 tile");
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::Warden,
        tile: high,
    })
    .unwrap();
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::Harpoon,
        tile: low_neighbour,
    })
    .unwrap();
    let warden = sim
        .building_by_id(sim.building_at(high).unwrap().id)
        .unwrap();
    let tower = sim
        .building_by_id(sim.building_at(low_neighbour).unwrap().id)
        .unwrap();
    assert_eq!(sim.peak_building_state(warden), BuildingState::Active);
    assert_eq!(sim.peak_building_state(tower), BuildingState::Active);
    assert!(sim.is_protected_by_warden_at_water(tower, sim.current_peak()));
    assert_peak_prediction_matches_live(&mut sim);

    // Tide-mill bands at peak: level-0 mill is Tidal at wave 1 (0.22), Flooded
    // at wave 5 (0.54), and Tidal again after one raise.
    sim.buildings.clear();
    sim.wave_index = 0;
    let mill_tile = first_buildable_at_level(&sim, 0);
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::TideMill,
        tile: mill_tile,
    })
    .unwrap();
    let mill_id = sim.building_at(mill_tile).unwrap().id;
    assert_eq!(
        sim.peak_mill_state(sim.building_by_id(mill_id).unwrap()),
        MillState::Tidal
    );
    sim.wave_index = 4;
    assert_eq!(
        sim.peak_mill_state(sim.building_by_id(mill_id).unwrap()),
        MillState::Flooded
    );
    sim.execute(Command::RaiseBuilding { id: mill_id }).unwrap();
    assert_eq!(
        sim.peak_mill_state(sim.building_by_id(mill_id).unwrap()),
        MillState::Tidal
    );
    assert_peak_prediction_matches_live(&mut sim);

    // Moon Blessing increases the predicted peak dry height and can keep a
    // building dry that would otherwise flood.
    sim.buildings.clear();
    let low = first_buildable_at_level(&sim, 0);
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::Shed,
        tile: low,
    })
    .unwrap();
    sim.wave_index = 0; // peak 0.22: level-0 shed dry 0.12 floods
    let shed_id = sim.building_at(low).unwrap().id;
    assert_eq!(
        sim.peak_building_state(sim.building_by_id(shed_id).unwrap()),
        BuildingState::Flooded
    );
    sim.boons.push(BoonId::MoonBlessing);
    let shed = sim.building_by_id(shed_id).unwrap();
    assert!((sim.peak_dry_height(shed) - 0.25).abs() < 1e-4);
    assert_eq!(sim.peak_building_state(shed), BuildingState::Active);
    assert_peak_prediction_matches_live(&mut sim);
}

#[test]
fn warden_protects_neighbours_but_not_itself() {
    let (bal, ch) = common::standard();
    let mut sim = Sim::new(&bal, &ch, "standard", false, 5).unwrap();
    sim.pickups.clear();
    sim.wood = 900.0;
    sim.pearls = 900.0;
    // Two low buildable tiles within warden range of each other.
    let mut pair = None;
    for a in sim.map.tiles.iter().filter(|t| t.buildable && t.level == 0) {
        for b in sim.map.tiles.iter().filter(|t| t.buildable && t.level == 0) {
            if a.hex != b.hex && a.pos.distance(b.pos) <= 1.5 {
                pair = Some((a.hex, b.hex));
                break;
            }
        }
        if pair.is_some() {
            break;
        }
    }
    let (low, other_low) = pair.expect("two adjacent low tiles");
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::Harpoon,
        tile: low,
    })
    .unwrap();
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::Warden,
        tile: other_low,
    })
    .unwrap();
    let tower_id = sim.building_at(low).unwrap().id;
    let warden_id = sim.building_at(other_low).unwrap().id;

    // At low tide both are active.
    assert!(sim.is_building_dry(sim.building_by_id(tower_id).unwrap()));

    // At water 0.33 both low-tile buildings are awash: the warden is flooded,
    // and a swamped warden cannot project an aura, so its neighbour is flooded too.
    sim.water = 0.33;
    assert!(!sim.warden_aura_active(sim.building_by_id(warden_id).unwrap()));
    assert!(!sim.is_protected_by_warden(sim.building_by_id(tower_id).unwrap()));
    assert!(!sim.is_building_dry(sim.building_by_id(tower_id).unwrap()));

    // Put the warden on a high tile instead: it stays active and covers a low neighbour.
    sim.buildings.clear();
    sim.water = sim.balance.tide.low_water;
    let mut high_low = None;
    for high_t in sim.map.tiles.iter().filter(|t| t.buildable && t.level == 2) {
        for low_t in sim.map.tiles.iter().filter(|t| t.buildable && t.level == 0) {
            if high_t.pos.distance(low_t.pos) <= 1.5 {
                high_low = Some((high_t.hex, low_t.hex));
                break;
            }
        }
        if high_low.is_some() {
            break;
        }
    }
    let (high, low_neighbour) = high_low.expect("high tile near a low tile");
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::Warden,
        tile: high,
    })
    .unwrap();
    sim.execute(Command::PlaceBuilding {
        kind: BuildingKind::Harpoon,
        tile: low_neighbour,
    })
    .unwrap();
    let w = sim.building_at(high).unwrap().id;
    let t = sim.building_at(low_neighbour).unwrap().id;
    sim.water = 0.33;
    assert!(sim.warden_aura_active(sim.building_by_id(w).unwrap()));
    assert!(sim.is_protected_by_warden(sim.building_by_id(t).unwrap()));
    assert!(sim.is_building_dry(sim.building_by_id(t).unwrap()));
    // A warden never protects itself: put it in water above its own dry height.
    let warden = sim.building_by_id(w).unwrap().clone();
    sim.water = sim.base_dry_height(&warden) + 0.02;
    assert!(!sim.warden_aura_active(&warden));
}

#[test]
fn place_upgrade_sell_and_repair_economy() {
    let (bal, ch) = common::standard();
    let mut sim = Sim::new(&bal, &ch, "standard", false, 9).unwrap();
    sim.pickups.clear();
    sim.wood = 100.0;
    sim.pearls = 100.0;
    let tile = first_buildable_at_level(&sim, 1);
    let ev = sim
        .execute(Command::PlaceBuilding {
            kind: BuildingKind::Shed,
            tile,
        })
        .unwrap();
    assert!(matches!(ev[0], SimEvent::BuildingPlaced { .. }));
    let id = sim.building_at(tile).unwrap().id;
    assert!((sim.wood - 85.0).abs() < 1e-3);
    sim.execute(Command::RaiseBuilding { id }).unwrap();
    sim.execute(Command::UpgradeBuilding { id }).unwrap();
    let b = sim.building_by_id(id).unwrap();
    assert_eq!(b.level, 2);
    assert_eq!(b.raises, 1);
    let invest_w = b.invested.wood;
    let invest_p = b.invested.pearls;
    let ev = sim.execute(Command::SellBuilding { id }).unwrap();
    let refund = ev
        .iter()
        .find_map(|e| match e {
            SimEvent::BuildingSold {
                wood_refund,
                pearl_refund,
                ..
            } => Some((*wood_refund, *pearl_refund)),
            _ => None,
        })
        .unwrap();
    assert!((refund.0 - invest_w * 0.6).abs() < 1e-3);
    assert!((refund.1 - invest_p * 0.6).abs() < 1e-3);
    assert!(sim.building_by_id(id).is_none());

    // Repair only at low tide and only when damaged.
    sim.core_hp = 50.0;
    let ev = sim.execute(Command::RepairCore).unwrap();
    assert!(matches!(ev[0], SimEvent::CoreRepaired { .. }));
    assert!((sim.core_hp - 70.0).abs() < 1e-3);
    assert!(sim.execute(Command::RepairCore).is_ok());
    assert!((sim.core_hp - 90.0).abs() < 1e-3);
    assert!(sim.execute(Command::RepairCore).is_ok());
    assert!((sim.core_hp - 100.0).abs() < 1e-3);
    assert!(matches!(
        sim.execute(Command::RepairCore),
        Err(tiny_isle_core::SimError::CoreFull)
    ));
}

#[test]
fn pickups_collect_and_wash_away() {
    let (bal, ch) = common::standard();
    let mut sim = Sim::new(&bal, &ch, "standard", false, 21).unwrap();
    assert!(!sim.pickups.is_empty());
    let clams: Vec<_> = sim
        .pickups
        .iter()
        .filter(|p| p.kind == tiny_isle_core::PickupKind::PearlClam)
        .cloned()
        .collect();
    assert_eq!(clams.len(), 3);
    let pearls_before = sim.pearls;
    sim.execute(Command::CollectPickup { id: clams[0].id })
        .unwrap();
    assert!(sim.pearls > pearls_before);
    assert!(sim.pickups.iter().all(|p| p.id != clams[0].id));

    // During rise/peak, low-tile pickups are washed away once water covers them.
    sim.execute(Command::CallTideEarly).unwrap();
    let dt = 1.0 / 60.0;
    let mut washed = false;
    let mut events = Vec::new();
    for _ in 0..(30.0 / dt) as usize {
        events.extend(sim.step(dt));
        if events
            .iter()
            .any(|e| matches!(e, SimEvent::PickupWashed { .. }))
        {
            washed = true;
        }
        if sim.awaiting_boon {
            break;
        }
    }
    assert!(washed, "some pickups should be washed away by the tide");
    assert!(sim.pickups.is_empty());
}
