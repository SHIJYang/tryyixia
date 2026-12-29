//! Keeps Bevy entities in sync with the deterministic simulation.

use bevy::prelude::*;
use std::collections::HashSet;
use std::f32::consts::TAU;

use tiny_isle_core::{BuildingKind, EnemyKind, MillState, PickupKind, ProjectileKind, TidePhase};

use crate::assets::GameAssets;
use crate::data::enemy_model;
use crate::env::CurrentBiome;
use crate::game::{
    EnemyBarBg, EnemyBarFill, GameplayVis, approx_ground, enemy_height_offset, enemy_scale,
    enemy_world_pos, visual_tower_target,
};
use crate::state::{AppState, GameSession};
use crate::world::{
    BuildingLink, EnemyVisual, MainCamera, OverlayMats, PersistentScene, ProjectileVisual,
    TurretBarrel, TurretHead, WaterWheel, WorldEntity, WorldGeom, WorldRuntime,
    spawn_building_parts,
};

fn visual_height(kind: EnemyKind) -> f32 {
    match kind {
        EnemyKind::SprayCrab => 0.50,
        EnemyKind::BarnacleBrute => 0.78,
        EnemyKind::GlimmerJelly => 0.80,
        EnemyKind::CoralShaman => 0.98,
        EnemyKind::AbyssalColossus => 1.34,
    }
}

/// Spawns / rebuilds / despawns building visuals from the simulation state.
#[allow(clippy::too_many_arguments)]
pub fn sync_buildings(
    mut commands: Commands,
    state: Res<State<AppState>>,
    session: Option<Res<GameSession>>,
    assets: Res<GameAssets>,
    mut runtime: ResMut<WorldRuntime>,
    vis: Option<ResMut<GameplayVis>>,
    links: Query<(Entity, &BuildingLink)>,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    let Some(mut vis) = vis else {
        return;
    };
    let Some(session) = session else {
        return;
    };
    let sim = &session.sim;
    let alive: HashSet<u32> = sim.buildings.iter().map(|b| b.id).collect();

    // Remove sold buildings.
    let removed: Vec<u32> = vis
        .building_state
        .keys()
        .copied()
        .filter(|id| !alive.contains(id))
        .collect();
    for id in removed {
        vis.building_state.remove(&id);
        for (e, link) in &links {
            if link.id == id {
                commands.entity(e).despawn();
            }
        }
    }

    // Spawn new / upgrade / raised visuals.
    for b in &sim.buildings {
        let want = (b.level, b.raises);
        if vis.building_state.get(&b.id) == Some(&want) {
            continue;
        }
        vis.building_state.insert(b.id, want);
        for (e, link) in &links {
            if link.id == b.id {
                commands.entity(e).despawn();
            }
        }
        let Some(tile) = sim.map.tile(b.tile) else {
            continue;
        };
        spawn_building_parts(
            &mut commands,
            &assets,
            b.id,
            b.kind,
            b.level,
            b.raises,
            tile.pos.x,
            tile.elevation,
            tile.pos.z,
        );
        if let Some(decor) = runtime.decor_by_tile.remove(&b.tile) {
            for e in decor {
                commands.entity(e).despawn();
            }
        }
    }
}

/// Syncs collectibles with the simulation.
#[allow(clippy::too_many_arguments)]
pub fn sync_pickups(
    mut commands: Commands,
    state: Res<State<AppState>>,
    session: Option<Res<GameSession>>,
    assets: Res<GameAssets>,
    geom: Res<WorldGeom>,
    overlays: Res<OverlayMats>,
    vis: Option<ResMut<GameplayVis>>,
    mut q: Query<&mut Transform, (With<crate::world::PickupOf>, Without<MainCamera>)>,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    let Some(mut vis) = vis else {
        return;
    };
    let Some(session) = session else {
        return;
    };
    let sim = &session.sim;
    let ids: Vec<u32> = sim.pickups.iter().map(|p| p.id).collect();
    let alive: HashSet<u32> = ids.iter().copied().collect();
    let stale: Vec<u32> = vis
        .pickup_entities
        .keys()
        .copied()
        .filter(|id| !alive.contains(id))
        .collect();
    for id in stale {
        if let Some(e) = vis.pickup_entities.remove(&id) {
            commands.entity(e).despawn();
        }
    }
    for p in &sim.pickups {
        let elev = sim.map.tile(p.tile).map_or(0.1, |t| t.elevation);
        let bob = (sim.run_time * 2.4 + p.id as f32 * 0.7).sin() * 0.028;
        let model_id = match p.kind {
            PickupKind::PearlClam => "pickup_pearl_clam",
            PickupKind::Driftwood => "pickup_driftwood",
        };
        if let Some(&e) = vis.pickup_entities.get(&p.id) {
            if let Ok(mut t) = q.get_mut(e) {
                t.translation = Vec3::new(p.pos.x, elev + 0.016 + bob + 0.02, p.pos.z);
                t.rotation = Quat::from_rotation_y(sim.run_time * 0.5 + p.id as f32);
            }
        } else {
            let ring_mat = match p.kind {
                PickupKind::PearlClam => overlays.ring_teal.clone(),
                PickupKind::Driftwood => overlays.ring_gold.clone(),
            };
            let e = commands
                .spawn((
                    WorldEntity,
                    crate::world::PickupOf,
                    WorldAssetRoot(assets.model(model_id)),
                    Transform::from_xyz(p.pos.x, elev + 0.036 + bob, p.pos.z)
                        .with_scale(Vec3::splat(0.86)),
                ))
                .id();
            commands.entity(e).with_children(|parent| {
                parent.spawn((
                    Mesh3d(geom.ring.clone()),
                    MeshMaterial3d(ring_mat),
                    Transform::from_xyz(0.0, -0.012, 0.0).with_scale(Vec3::new(0.35, 1.0, 0.35)),
                ));
            });
            vis.pickup_entities.insert(p.id, e);
        }
    }
}

/// Syncs enemy bodies, procedural motion and floating health bars.
#[allow(clippy::too_many_arguments)]
pub fn sync_enemies(
    mut commands: Commands,
    state: Res<State<AppState>>,
    session: Option<Res<GameSession>>,
    assets: Res<GameAssets>,
    geom: Res<WorldGeom>,
    overlays: Res<OverlayMats>,
    vis: Option<ResMut<GameplayVis>>,
    camera: Query<&GlobalTransform, With<MainCamera>>,
    mut enemies_q: Query<(&EnemyVisual, &mut Transform)>,
    mut bg_q: Query<
        (&EnemyBarBg, &mut Transform, &mut Visibility),
        (Without<EnemyBarFill>, Without<EnemyVisual>),
    >,
    mut fill_q: Query<
        (&EnemyBarFill, &mut Transform, &mut Visibility),
        (Without<EnemyBarBg>, Without<EnemyVisual>),
    >,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    let Some(mut vis) = vis else {
        return;
    };
    let Some(session) = session else {
        return;
    };
    let sim = &session.sim;
    let cam_rot = camera
        .single()
        .map(|g| g.rotation())
        .unwrap_or(Quat::IDENTITY);

    let alive: HashSet<u32> = sim
        .enemies
        .iter()
        .filter(|e| !e.dead)
        .map(|e| e.id)
        .collect();
    let stale: Vec<u32> = vis
        .enemy_entities
        .keys()
        .copied()
        .filter(|id| !alive.contains(id))
        .collect();
    for id in stale {
        if let Some(e) = vis.enemy_entities.remove(&id) {
            commands.entity(e).despawn();
        }
        if let Some((bg, fill, _)) = vis.enemy_bars.remove(&id) {
            commands.entity(bg).despawn();
            commands.entity(fill).despawn();
        }
    }

    for e in sim.enemies.iter().filter(|e| !e.dead) {
        let kind = e.kind;
        let boss = kind == EnemyKind::AbyssalColossus;
        let scale = enemy_scale(kind);
        let root_pos = enemy_world_pos(sim, e);
        let phase = e.id as f32 * 0.77;

        // Spawn body if new.
        vis.enemy_entities.entry(e.id).or_insert_with(|| {
            commands
                .spawn((
                    WorldEntity,
                    EnemyVisual,
                    WorldAssetRoot(assets.model(enemy_model(kind))),
                    Transform::from_translation(root_pos).with_scale(Vec3::splat(scale)),
                ))
                .id()
        });

        let pos_a = sim.map.route_pos(e.channel, e.s, e.lane);
        let pos_b = sim.map.route_pos(
            e.channel,
            (e.s + 0.12).min(tiny_isle_core::tide::ROUTE_LENGTH),
            e.lane,
        );
        let dir = pos_b - pos_a;
        let yaw = dir.x.atan2(dir.z);
        let (bob, extra_y, lean) = match kind {
            EnemyKind::GlimmerJelly => (
                (e.age * 2.0 + phase).sin() * 0.05,
                0.10 + (e.age * 1.7 + phase).sin() * 0.06,
                (e.age * 1.5 + phase).sin() * 0.10,
            ),
            _ => {
                if e.stranded {
                    (
                        (e.age * 11.0 + phase).sin().abs() * 0.10,
                        0.0,
                        (e.age * 9.0 + phase).sin() * 0.32,
                    )
                } else {
                    (
                        (e.age * 8.0 + phase).sin() * 0.028,
                        0.0,
                        (e.age * 8.0 + phase).cos() * 0.045,
                    )
                }
            }
        };
        let render_pos = Vec3::new(pos_a.x, root_pos.y + bob + extra_y + 0.015, pos_a.z);
        let rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(lean);
        if let Some(&entity) = vis.enemy_entities.get(&e.id) {
            if let Ok((_, mut t)) = enemies_q.get_mut(entity) {
                t.translation = render_pos;
                t.rotation = rotation;
                t.scale = Vec3::splat(scale);
            }
        }

        // Health bar.
        let width = if boss { 0.95 } else { 0.44 };
        let frac = if e.max_hp > 0.0 {
            (e.hp / e.max_hp).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let visible = boss || frac < 0.999;
        vis.enemy_bars.entry(e.id).or_insert_with(|| {
            let bg = commands
                .spawn((
                    WorldEntity,
                    EnemyBarBg,
                    Mesh3d(geom.cube.clone()),
                    MeshMaterial3d(overlays.hp_bg.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();
            let fill_mat = if boss {
                overlays.hp_boss.clone()
            } else {
                overlays.hp_fg.clone()
            };
            let fill = commands
                .spawn((
                    WorldEntity,
                    EnemyBarFill,
                    Mesh3d(geom.cube.clone()),
                    MeshMaterial3d(fill_mat),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();
            (bg, fill, boss)
        });
        if let Some(&(bg, fill, _)) = vis.enemy_bars.get(&e.id) {
            let bar_center = render_pos + Vec3::Y * (visual_height(kind) * scale + 0.24);
            let right = cam_rot * Vec3::X;
            let fill_w = (width * frac).max(0.025);
            if let Ok((_, mut t, mut v)) = bg_q.get_mut(bg) {
                t.translation = bar_center;
                t.rotation = cam_rot;
                t.scale = Vec3::new(width, 0.042, 0.020);
                *v = if visible {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
            if let Ok((_, mut t, mut v)) = fill_q.get_mut(fill) {
                t.translation = bar_center - right * ((width - fill_w) * 0.5);
                t.rotation = cam_rot;
                t.scale = Vec3::new(fill_w, 0.032, 0.030);
                *v = if visible {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}

/// Syncs projectile visuals (harpoons and arcing mortar shells).
#[allow(clippy::too_many_arguments)]
pub fn sync_projectiles(
    mut commands: Commands,
    state: Res<State<AppState>>,
    session: Option<Res<GameSession>>,
    assets: Res<GameAssets>,
    vis: Option<ResMut<GameplayVis>>,
    mut q: Query<&mut Transform, (With<ProjectileVisual>, Without<MainCamera>)>,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    let Some(mut vis) = vis else {
        return;
    };
    let Some(session) = session else {
        return;
    };
    let sim = &session.sim;
    let alive: HashSet<u32> = sim
        .projectiles
        .iter()
        .filter(|p| !p.dead)
        .map(|p| p.id)
        .collect();
    let stale: Vec<u32> = vis
        .projectile_entities
        .keys()
        .copied()
        .filter(|id| !alive.contains(id))
        .collect();
    for id in stale {
        if let Some(e) = vis.projectile_entities.remove(&id) {
            commands.entity(e).despawn();
        }
    }
    for p in sim.projectiles.iter().filter(|p| !p.dead) {
        let model_id = match p.kind {
            ProjectileKind::Harpoon => "proj_harpoon",
            ProjectileKind::Mortar => "proj_mortar_shell",
        };
        let entity = if let Some(&e) = vis.projectile_entities.get(&p.id) {
            e
        } else {
            let e = commands
                .spawn((
                    WorldEntity,
                    ProjectileVisual,
                    WorldAssetRoot(assets.model(model_id)),
                    Transform::default(),
                ))
                .id();
            vis.projectile_entities.insert(p.id, e);
            e
        };
        let Ok(mut t) = q.get_mut(entity) else {
            continue;
        };
        match p.kind {
            ProjectileKind::Harpoon => {
                let y = approx_ground(sim, p.pos) + 0.56;
                let dir = Vec3::new(p.target_pos.x - p.pos.x, 0.07, p.target_pos.z - p.pos.z);
                let dir = if dir.length_squared() > 1e-6 {
                    dir.normalize()
                } else {
                    Vec3::Y
                };
                t.translation = Vec3::new(p.pos.x, y, p.pos.z);
                t.rotation = Quat::from_rotation_arc(Vec3::Y, dir);
                t.scale = Vec3::splat(0.95);
            }
            ProjectileKind::Mortar => {
                let tt = p.t.clamp(0.0, 1.0);
                let arc = 1.1 + 1.45 * (tt * std::f32::consts::PI).sin();
                let horizontal = Vec3::new(p.pos.x, 0.0, p.pos.z);
                t.translation = Vec3::new(horizontal.x, arc, horizontal.z);
                let dur = p.duration.max(0.1);
                let base_vel =
                    Vec3::new(p.target_pos.x - p.start.x, 0.0, p.target_pos.z - p.start.z) / dur;
                let up_vel = 1.45 * std::f32::consts::PI * (tt * std::f32::consts::PI).cos() / dur;
                let vel = base_vel + Vec3::Y * up_vel;
                let dir = if vel.length_squared() > 1e-6 {
                    vel.normalize()
                } else {
                    Vec3::Y
                };
                t.rotation = Quat::from_rotation_arc(Vec3::Y, dir);
                t.scale = Vec3::splat(1.0);
            }
        }
    }
}

/// Rotates wheels and aims turret heads/barrels based on the simulation.
#[allow(clippy::too_many_arguments)]
pub fn animate_building_parts(
    time: Res<Time>,
    state: Res<State<AppState>>,
    session: Option<Res<GameSession>>,
    mut wheels: Query<(&mut WaterWheel, &mut Transform), Without<TurretHead>>,
    mut heads: Query<
        (&mut TurretHead, &mut Transform),
        (Without<WaterWheel>, Without<TurretBarrel>),
    >,
    mut barrels: Query<
        (&mut TurretBarrel, &mut Transform),
        (Without<WaterWheel>, Without<TurretHead>),
    >,
) {
    let dt = time.delta_secs().min(0.05);
    let sim = if *state.get() == AppState::Playing {
        session.as_deref().map(|s| &s.sim)
    } else {
        None
    };

    for (mut wheel, mut t) in &mut wheels {
        let spin = if let Some(sim) = sim {
            match sim.building_by_id(wheel.building_id) {
                Some(b) if b.kind == BuildingKind::TideMill => match sim.mill_state(b) {
                    MillState::Tidal => 3.2,
                    MillState::Low => 1.0,
                    MillState::Flooded => 0.0,
                },
                _ => 1.15,
            }
        } else {
            1.15
        };
        wheel.spin = spin;
        wheel.angle += spin * dt;
        t.rotation = Quat::from_rotation_x(wheel.angle);
    }

    for (mut head, mut t) in &mut heads {
        let mut desired_yaw = 2.6 + (time.elapsed_secs() * 0.45 + head.idle_phase).sin() * 0.65;
        if let Some(sim) = sim {
            if let Some(b) = sim.building_by_id(head.building_id) {
                let lv = sim.balance.building(b.kind).level(b.level);
                if sim.is_building_dry(b) {
                    if let Some(target) = visual_tower_target(sim, b, lv.range) {
                        let p = sim.map.route_pos(target.channel, target.s, target.lane);
                        let dx = p.x - b.pos.x;
                        let dz = p.z - b.pos.z;
                        // Harpoon head model points along local -Z.
                        desired_yaw = (-dx).atan2(-dz);
                    }
                }
            }
        }
        let mut delta = desired_yaw - head.yaw;
        while delta > std::f32::consts::PI {
            delta -= TAU;
        }
        while delta < -std::f32::consts::PI {
            delta += TAU;
        }
        head.yaw += delta * (1.0 - (-dt * 9.0).exp());
        t.rotation = Quat::from_rotation_y(head.yaw);
    }

    for (mut barrel, mut t) in &mut barrels {
        let mut desired_yaw = 2.6 + (time.elapsed_secs() * 0.35 + barrel.idle_phase).sin() * 0.55;
        let mut desired_pitch = 0.55 + (time.elapsed_secs() * 0.8 + barrel.idle_phase).sin() * 0.08;
        let mut recoil = 0.0_f32;
        let mut base_pos = t.translation;
        if let Some(sim) = sim {
            if let Some(b) = sim.building_by_id(barrel.building_id) {
                let lv = sim.balance.building(b.kind).level(b.level);
                if let Some(tile) = sim.map.tile(b.tile) {
                    let elite = b.level >= 3;
                    let base_y = tile.elevation
                        + f32::from(b.raises) * 0.26
                        + crate::world::barrel_height(elite);
                    base_pos = Vec3::new(tile.pos.x, base_y, tile.pos.z);
                }
                if sim.is_building_dry(b) {
                    if let Some(target) = visual_tower_target(sim, b, lv.range) {
                        let p = sim.map.route_pos(target.channel, target.s, target.lane);
                        let dx = p.x - b.pos.x;
                        let dz = p.z - b.pos.z;
                        desired_yaw = (-dx).atan2(-dz);
                        let dist = (dx * dx + dz * dz).sqrt();
                        desired_pitch = (0.52 + dist * 0.16).clamp(0.5, 0.95);
                    }
                }
                if lv.cooldown > 0.01 {
                    let k = (b.cooldown / lv.cooldown).clamp(0.0, 1.0);
                    recoil = 0.11 * k * k;
                }
            }
        }
        let mut delta = desired_yaw - barrel.yaw;
        while delta > std::f32::consts::PI {
            delta -= TAU;
        }
        while delta < -std::f32::consts::PI {
            delta += TAU;
        }
        barrel.yaw += delta * (1.0 - (-dt * 7.0).exp());
        barrel.pitch += (desired_pitch - barrel.pitch) * (1.0 - (-dt * 7.0).exp());
        let rot = Quat::from_rotation_y(barrel.yaw) * Quat::from_rotation_x(barrel.pitch);
        t.translation = base_pos + rot * Vec3::new(0.0, 0.0, recoil);
        t.rotation = rot;
    }
}

/// Moves the water plane smoothly to the simulated (or ambient) tide level.
pub fn sync_water_plane(
    time: Res<Time>,
    state: Res<State<AppState>>,
    session: Option<Res<GameSession>>,
    biome: Res<CurrentBiome>,
    persistent: Res<PersistentScene>,
    vis: Option<ResMut<GameplayVis>>,
    mut transforms: Query<&mut Transform>,
) {
    let Some(mut vis) = vis else {
        return;
    };
    let target = if *state.get() == AppState::Playing {
        session.as_deref().map_or(0.14, |s| s.sim.water)
    } else if *state.get() == AppState::Codex {
        0.16
    } else {
        0.15 + 0.055 * (biome.env_time * 0.42).sin()
    };
    let dt = time.delta_secs().min(0.05);
    let k = if *state.get() == AppState::Playing {
        1.0 - (-dt * 9.0).exp()
    } else {
        1.0 - (-dt * 2.2).exp()
    };
    vis.water_level += (target - vis.water_level) * k;
    if let Ok(mut t) = transforms.get_mut(persistent.water) {
        t.translation.y = vis.water_level;
    }
}

/// Decrements transient UI timers (banner, toasts, flashes).
pub fn tick_session_timers(time: Res<Time>, session: Option<ResMut<GameSession>>) {
    let Some(mut session) = session else { return };
    let dt = time.delta_secs().min(0.1);
    session.flash_red = (session.flash_red - dt * 2.8).max(0.0);
    session.flash_gold = (session.flash_gold - dt * 2.0).max(0.0);
    if let Some(b) = session.banner.as_mut() {
        b.ttl -= dt;
    }
    if session.banner.as_ref().is_some_and(|b| b.ttl <= 0.0) {
        session.banner = None;
    }
    for t in &mut session.toasts {
        t.ttl -= dt;
    }
    session.toasts.retain(|t| t.ttl > 0.0);
    let _ = &approx_ground;
    let _ = TidePhase::Low;
    let _ = enemy_height_offset;
}
