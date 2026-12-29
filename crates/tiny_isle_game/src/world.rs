//! Persistent diorama stage, procedural helper meshes, camera rig and world rebuilding.

use bevy::asset::RenderAssetUsages;
use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::CascadeShadowConfigBuilder;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::PI;

use tiny_isle_core::config::ChapterDef;
use tiny_isle_core::map::IslandMap;
use tiny_isle_core::{BuildingKind, EnemyKind, Hex, Pos, Rng, map::Tile};

use crate::assets::GameAssets;
use crate::data::{GameData, building_model, enemy_model};
use crate::env::{CoreLightMarker, CurrentBiome, SkyDomeMarker};
use crate::shaders::{
    SkyMaterial, SkyUniform, WATER_PLANE_SIZE, WaterMaterial, WaterPlane, WaterUniform,
};
use crate::state::{AppState, CodexTab, GameSession, HudDirty, ScreenState};

/// Handles and entities that live for the entire application lifetime.
#[derive(Resource)]
pub struct PersistentScene {
    pub water: Entity,
    pub water_mat: Handle<WaterMaterial>,
    pub sky_mat: Handle<SkyMaterial>,
}

/// Procedural helper meshes.
#[derive(Resource)]
pub struct WorldGeom {
    pub hex_fill: Handle<Mesh>,
    pub hex_ring: Handle<Mesh>,
    pub ring: Handle<Mesh>,
    pub sky: Handle<Mesh>,
    pub water: Handle<Mesh>,
    pub cube: Handle<Mesh>,
    pub sphere: Handle<Mesh>,
}

/// Shared unlit overlay materials.
#[derive(Resource, Clone)]
pub struct OverlayMats {
    pub hover_ok: Handle<StandardMaterial>,
    pub hover_bad: Handle<StandardMaterial>,
    pub hover_neutral: Handle<StandardMaterial>,
    pub selected: Handle<StandardMaterial>,
    pub flood: Handle<StandardMaterial>,
    pub tidal: Handle<StandardMaterial>,
    pub danger: Handle<StandardMaterial>,
    pub ring_teal: Handle<StandardMaterial>,
    pub ring_gold: Handle<StandardMaterial>,
    pub range_tower: Handle<StandardMaterial>,
    pub range_ward: Handle<StandardMaterial>,
    pub hp_bg: Handle<StandardMaterial>,
    pub hp_fg: Handle<StandardMaterial>,
    pub hp_boss: Handle<StandardMaterial>,
    pub channel: Handle<StandardMaterial>,
    pub spawn_ring: Handle<StandardMaterial>,
}

/// Camera orbit rig with damping and screen shake.
#[derive(Resource, Debug)]
pub struct CameraRig {
    pub target: Vec3,
    pub desired_target: Vec3,
    pub yaw: f32,
    pub desired_yaw: f32,
    pub pitch: f32,
    pub desired_pitch: f32,
    pub distance: f32,
    pub desired_distance: f32,
    pub auto_orbit: f32,
    pub shake: f32,
    pub shake_seed: f32,
    pub dragging_orbit: bool,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            target: Vec3::new(0.0, 0.55, 0.1),
            desired_target: Vec3::new(0.0, 0.55, 0.1),
            yaw: 0.55,
            desired_yaw: 0.55,
            pitch: 0.76,
            desired_pitch: 0.76,
            distance: 16.4,
            desired_distance: 16.4,
            auto_orbit: 0.07,
            shake: 0.0,
            shake_seed: 0.0,
            dragging_orbit: false,
        }
    }
}

impl CameraRig {
    pub fn snap(&mut self) {
        self.target = self.desired_target;
        self.yaw = self.desired_yaw;
        self.pitch = self.desired_pitch;
        self.distance = self.desired_distance;
    }
}

/// What the dynamic part of the world currently represents.
#[derive(Clone, Debug, PartialEq)]
pub enum WorldMode {
    Attract { chapter_idx: usize, env_seed: u64 },
    Playing,
    Codex { tab: CodexTab, entry: usize },
}

/// World rebuild state.
#[derive(Resource, Default)]
pub struct WorldRuntime {
    pub mode: Option<WorldMode>,
    pub dirty: bool,
    /// Decor entities grouped by tile so buildings can hide them.
    pub decor_by_tile: HashMap<Hex, Vec<Entity>>,
    pub attract_building_slots: Vec<usize>,
}

/// Marks every transient world entity that should be despawned on rebuild.
#[derive(Component)]
pub struct WorldEntity;

/// Marks UI-blocking elements for pointer capture.
#[derive(Component)]
pub struct UiBlocker;

/// Links a visual part to a simulation building id (0 = attract/idle).
#[derive(Component)]
pub struct BuildingLink {
    pub id: u32,
}

/// Water wheel part marker.
#[derive(Component)]
pub struct WaterWheel {
    pub building_id: u32,
    pub angle: f32,
    pub spin: f32,
}

/// Harpoon turret head marker.
#[derive(Component)]
pub struct TurretHead {
    pub building_id: u32,
    pub yaw: f32,
    pub idle_phase: f32,
}

/// Mortar barrel marker.
#[derive(Component)]
pub struct TurretBarrel {
    pub building_id: u32,
    pub yaw: f32,
    pub pitch: f32,
    pub idle_phase: f32,
}

/// Attract-mode idle auto-rotation marker.
#[derive(Component)]
pub struct AttractIdle;

/// Decor root marker.
#[derive(Component)]
pub struct DecorOfTile;

/// Floating pickup marker (gameplay).
#[derive(Component)]
pub struct PickupOf;

/// Marker for tile visuals.
#[derive(Component)]
pub struct TileOf;

// ---------------------------------------------------------------------------
// Procedural meshes
// ---------------------------------------------------------------------------

fn build_hex_fill_mesh() -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(7);
    positions.push([0.0, 0.0, 0.0]);
    for i in 0..6 {
        let a = PI / 6.0 + i as f32 * PI / 3.0;
        positions.push([a.cos(), 0.0, a.sin()]);
    }
    let mut indices: Vec<u32> = Vec::with_capacity(18);
    for i in 0..6u32 {
        indices.extend_from_slice(&[0, 1 + i, 1 + (i + 1) % 6]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

fn build_hex_ring_mesh() -> Mesh {
    let (inner, outer) = (0.90_f32, 1.0_f32);
    let mut positions: Vec<[f32; 3]> = Vec::new();
    for i in 0..6 {
        let a = PI / 6.0 + i as f32 * PI / 3.0;
        positions.push([a.cos() * inner, 0.0, a.sin() * inner]);
        positions.push([a.cos() * outer, 0.0, a.sin() * outer]);
    }
    let mut indices: Vec<u32> = Vec::new();
    for i in 0..6u32 {
        let j = (i + 1) % 6;
        let (a, b, c, d) = (i * 2, i * 2 + 1, j * 2, j * 2 + 1);
        indices.extend_from_slice(&[a, c, b, b, c, d]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

fn build_ring_mesh(inner: f32, outer: f32, segments: u32) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    for i in 0..=segments {
        let a = i as f32 / segments as f32 * std::f32::consts::TAU;
        positions.push([a.cos() * inner, 0.0, a.sin() * inner]);
        positions.push([a.cos() * outer, 0.0, a.sin() * outer]);
    }
    let mut indices: Vec<u32> = Vec::new();
    for i in 0..segments {
        let (a, b, c, d) = (i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 3);
        indices.extend_from_slice(&[a, c, b, b, c, d]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

/// Inward-facing UV sphere used as the procedural sky dome.
fn build_sky_mesh() -> Mesh {
    let radius = 60.0_f32;
    let stacks = 20u32;
    let slices = 40u32;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    for i in 0..=stacks {
        let v = i as f32 / stacks as f32;
        let lat = (v - 0.5) * PI;
        let y = lat.sin() * radius;
        let r = lat.cos() * radius;
        for j in 0..=slices {
            let u = j as f32 / slices as f32;
            let lon = u * std::f32::consts::TAU;
            positions.push([r * lon.cos(), y, r * lon.sin()]);
        }
    }
    let mut indices: Vec<u32> = Vec::new();
    let row = slices + 1;
    for i in 0..stacks {
        for j in 0..slices {
            let a = i * row + j;
            let b = a + 1;
            let c = a + row;
            let d = c + 1;
            // Emit both windings so the dome is guaranteed visible from inside
            // regardless of the render pipeline's face culling mode.
            indices.extend_from_slice(&[a, b, c, b, d, c]);
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

fn overlay_mat(rgba: (f32, f32, f32, f32)) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(rgba.0, rgba.1, rgba.2, rgba.3)),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    }
}

fn overlay_mats(materials: &mut Assets<StandardMaterial>) -> OverlayMats {
    OverlayMats {
        hover_ok: materials.add(overlay_mat((0.35, 1.45, 0.75, 0.46))),
        hover_bad: materials.add(overlay_mat((1.65, 0.34, 0.30, 0.50))),
        hover_neutral: materials.add(overlay_mat((1.15, 0.98, 0.68, 0.38))),
        selected: materials.add(overlay_mat((1.75, 1.25, 0.45, 0.95))),
        // Warm amber reads as "this tile floods at the next peak"; the
        // teal layer highlights Tide Mill tidal-band sweet spots.
        flood: materials.add(overlay_mat((1.18, 0.60, 0.20, 0.30))),
        tidal: materials.add(overlay_mat((0.18, 1.12, 0.98, 0.42))),
        danger: materials.add(overlay_mat((1.60, 0.26, 0.20, 0.90))),
        ring_teal: materials.add(overlay_mat((0.32, 1.45, 1.30, 0.86))),
        ring_gold: materials.add(overlay_mat((1.75, 1.10, 0.36, 0.90))),
        range_tower: materials.add(overlay_mat((0.40, 1.25, 1.10, 0.58))),
        range_ward: materials.add(overlay_mat((1.55, 1.00, 0.34, 0.62))),
        hp_bg: materials.add(overlay_mat((0.02, 0.03, 0.04, 0.82))),
        hp_fg: materials.add(overlay_mat((0.95, 0.28, 0.22, 1.0))),
        hp_boss: materials.add(overlay_mat((1.0, 0.55, 0.18, 1.0))),
        channel: materials.add(overlay_mat((0.18, 0.72, 0.68, 0.24))),
        spawn_ring: materials.add(overlay_mat((0.32, 1.15, 1.05, 0.55))),
    }
}

// ---------------------------------------------------------------------------
// Persistent scene setup
// ---------------------------------------------------------------------------

pub fn setup_persistent_scene(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    assets: Res<GameAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    mut water_materials: ResMut<Assets<WaterMaterial>>,
    mut sky_materials: ResMut<Assets<SkyMaterial>>,
) {
    let sky_handle = meshes.add(build_sky_mesh());
    let water_handle = meshes.add(
        Plane3d::default()
            .mesh()
            .size(WATER_PLANE_SIZE, WATER_PLANE_SIZE),
    );
    let geom = WorldGeom {
        hex_fill: meshes.add(build_hex_fill_mesh()),
        hex_ring: meshes.add(build_hex_ring_mesh()),
        ring: meshes.add(build_ring_mesh(0.94, 1.0, 96)),
        sky: sky_handle,
        water: water_handle,
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(1.0).mesh().uv(16, 10)),
    };
    let overlays = overlay_mats(&mut standard_materials);

    // Sky dome.
    let sky_mat = sky_materials.add(SkyMaterial {
        uniform: SkyUniform::default(),
    });
    commands.spawn((
        Name::new("sky_dome"),
        Mesh3d(geom.sky.clone()),
        MeshMaterial3d(sky_mat.clone()),
        SkyDomeMarker,
    ));

    // Water plane (height driven by the atmosphere/sync systems).
    let water_mat = water_materials.add(WaterMaterial {
        uniform: WaterUniform::default(),
    });
    let water = commands
        .spawn((
            Name::new("tide_water"),
            Mesh3d(geom.water.clone()),
            MeshMaterial3d(water_mat.clone()),
            Transform::from_xyz(0.0, 0.06, 0.0),
            WaterPlane,
        ))
        .id();

    // Sand-table base.
    commands.spawn((
        Name::new("diorama_base"),
        WorldAssetRoot(assets.model("prop_base_diorama")),
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));

    // Main camera.
    commands.spawn((
        Name::new("main_camera"),
        Camera3d::default(),
        Hdr,
        Tonemapping::TonyMcMapface,
        Bloom::NATURAL,
        Projection::Perspective(PerspectiveProjection {
            fov: 35.0_f32.to_radians(),
            near: 0.1,
            far: 220.0,
            ..default()
        }),
        Transform::from_xyz(6.0, 8.0, 9.0).looking_at(Vec3::new(0.0, 0.5, 0.0), Vec3::Y),
        crate::world::MainCamera,
    ));

    // Sun / moon directional light.
    commands.spawn((
        Name::new("sun_moon_light"),
        DirectionalLight {
            color: Color::srgb(1.0, 0.92, 0.78),
            illuminance: 26_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            minimum_distance: 1.0,
            maximum_distance: 26.0,
            first_cascade_far_bound: 9.0,
            ..default()
        }
        .build(),
        Transform::from_rotation(Quat::from_rotation_arc(
            Vec3::Z,
            Vec3::new(0.42, 0.72, 0.40).normalize(),
        )),
    ));

    // Warm fire light above the core beacon.
    commands.spawn((
        Name::new("core_fire_light"),
        PointLight {
            color: Color::srgb(1.0, 0.62, 0.30),
            intensity: 10_000.0,
            range: 5.5,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 2.05, 0.0),
        CoreLightMarker,
    ));

    commands.insert_resource(geom);
    commands.insert_resource(overlays);
    commands.insert_resource(PersistentScene {
        water,
        water_mat,
        sky_mat,
    });
    commands.insert_resource(CameraRig::default());
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.62, 0.72, 0.86),
        brightness: 700.0,
        ..default()
    });
    let _ = asset_server;
}

/// Marker for the main camera.
#[derive(Component)]
pub struct MainCamera;

#[derive(Component)]
pub struct EnemyVisual;

/// Marker for gameplay projectile visuals.
#[derive(Component)]
pub struct ProjectileVisual;

// ---------------------------------------------------------------------------
// World rebuild
// ---------------------------------------------------------------------------

/// Rebuilds all transient world entities whenever `WorldRuntime.dirty` is set.
#[allow(clippy::too_many_arguments)]
pub fn rebuild_world_if_dirty(
    mut commands: Commands,
    mut runtime: ResMut<WorldRuntime>,
    assets: Res<GameAssets>,
    data: Res<GameData>,
    state: Res<State<AppState>>,
    screen: Res<ScreenState>,
    session: Option<Res<GameSession>>,
    mut biome: ResMut<CurrentBiome>,
    mut rig: ResMut<CameraRig>,
    geom: Res<WorldGeom>,
    overlays: Res<OverlayMats>,
    existing: Query<Entity, With<WorldEntity>>,
    mut hud_dirty: ResMut<HudDirty>,
) {
    // Determine the desired mode from the screen state when not explicitly set.
    let desired = if runtime.dirty && runtime.mode.is_none() {
        match *state.get() {
            AppState::MainMenu => Some(WorldMode::Attract {
                chapter_idx: screen.chapter_idx.min(data.count_chapters() - 1),
                env_seed: 71,
            }),
            AppState::ChapterSelect => Some(WorldMode::Attract {
                chapter_idx: screen.chapter_idx.min(data.count_chapters() - 1),
                env_seed: 71,
            }),
            AppState::Codex => Some(WorldMode::Codex {
                tab: screen.codex_tab,
                entry: screen.codex_entry,
            }),
            AppState::Playing => Some(WorldMode::Playing),
        }
    } else {
        None
    };
    if let Some(mode) = desired {
        runtime.mode = Some(mode);
    }
    if !runtime.dirty {
        return;
    }
    let Some(mode) = runtime.mode.clone() else {
        return;
    };
    runtime.dirty = false;
    for e in &existing {
        commands.entity(e).despawn();
    }
    runtime.decor_by_tile.clear();
    runtime.attract_building_slots.clear();
    info!(
        "rebuild world mode={:?} cleared={}",
        mode,
        existing.iter().count()
    );

    match mode {
        WorldMode::Attract {
            chapter_idx,
            env_seed,
        } => {
            let idx = chapter_idx.min(data.count_chapters() - 1);
            let chapter = &data.chapters.chapters[idx];
            biome.biome = chapter.biome.clone();
            rig.auto_orbit = 0.065;
            rig.desired_target = Vec3::new(0.0, 0.55, 0.28);
            rig.desired_distance = 17.6;
            rig.desired_pitch = 0.68;
            spawn_island(
                &mut commands,
                &assets,
                &data,
                &mut runtime,
                chapter,
                env_seed,
                geom.cube.clone(),
                geom.ring.clone(),
                &overlays,
                true,
            );
            spawn_attract_buildings(
                &mut commands,
                &assets,
                &data,
                chapter,
                geom.cube.clone(),
                &overlays,
            );
            rig.snap();
            rig.desired_yaw = 0.65;
            rig.yaw = 0.65;
        }
        WorldMode::Codex { tab, entry } => {
            let biome_id = match tab {
                CodexTab::Buildings => "emerald",
                CodexTab::Enemies => "crimson",
                CodexTab::TideManual => "emerald",
                CodexTab::Boons => "frost",
            };
            biome.biome = biome_id.to_string();
            rig.auto_orbit = 0.35;
            rig.desired_target = Vec3::new(0.0, 0.95, 0.0);
            rig.desired_distance = 5.4;
            rig.desired_pitch = 0.34;
            rig.snap();
            spawn_codex_stage(&mut commands, &assets, &data, tab, entry, &geom, &overlays);
        }
        WorldMode::Playing => {
            if let Some(session) = session.as_deref() {
                biome.biome = session.sim.chapter.biome.clone();
                rig.auto_orbit = 0.0;
                rig.desired_target = Vec3::new(0.0, 0.62, 0.05);
                rig.desired_distance = 16.2;
                rig.desired_pitch = 0.80;
                rig.desired_yaw = 0.55;
                let env_seed = session.seed ^ 0xA53C_9E17;
                spawn_island(
                    &mut commands,
                    &assets,
                    &data,
                    &mut runtime,
                    &session.sim.chapter,
                    env_seed,
                    geom.cube.clone(),
                    geom.ring.clone(),
                    &overlays,
                    false,
                );
                // Core beacon visual.
                commands.spawn((
                    Name::new("core_beacon_visual"),
                    WorldEntity,
                    BuildingLink { id: 0 },
                    WorldAssetRoot(assets.model("bld_core_beacon")),
                    Transform::from_xyz(0.0, 1.06, 0.0),
                ));
                rig.snap();
            }
        }
    }
    hud_dirty.rebuild_forecast = true;
}

/// Spawns all static island tiles, decor, channel markers and outer props.
#[allow(clippy::too_many_arguments)]
pub fn spawn_island(
    commands: &mut Commands,
    assets: &GameAssets,
    _data: &GameData,
    runtime: &mut WorldRuntime,
    chapter: &ChapterDef,
    env_seed: u64,
    cube_mesh: Handle<Mesh>,
    ring_mesh: Handle<Mesh>,
    overlays: &OverlayMats,
    attract: bool,
) {
    let map = IslandMap::from_chapter(chapter);
    let biome = chapter.biome.as_str();
    let mut rng = Rng::new(env_seed.max(1));

    // Tiles.
    for t in &map.tiles {
        let model_id = format!("tile_{}_h{}", biome, t.level);
        let mut e = commands.spawn((
            Name::new(format!("tile_{}_{}", t.hex.q, t.hex.r)),
            WorldEntity,
            TileOf,
            WorldAssetRoot(assets.model(&model_id)),
            Transform::from_xyz(t.pos.x, t.elevation, t.pos.z),
        ));
        if t.is_center {
            // lift the centre tile a little above the ring-1 tiles
            e.insert(Transform::from_xyz(t.pos.x, t.elevation, t.pos.z));
        }
        let _ = e;
    }

    // Channel rune strips & entrance rings.
    for ch in &map.channels {
        for k in 1..=tiny_isle_core::tide::ISLAND_RADIUS {
            let hex = Hex::along(usize::from(ch.dir), k);
            let Some(tile) = map.tile(hex) else { continue };
            let yaw = ch.dir_pos.x.atan2(ch.dir_pos.z);
            commands.spawn((
                Name::new(format!("channel_{}_{}", ch.index, k)),
                WorldEntity,
                Mesh3d(cube_mesh.clone()),
                MeshMaterial3d(overlays.channel.clone()),
                Transform::from_xyz(tile.pos.x, tile.elevation + 0.021, tile.pos.z)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::new(0.11, 0.008, 0.55)),
            ));
        }
        let entrance = ch.dir_pos * (tiny_isle_core::tide::ROUTE_LENGTH - 0.07);
        commands.spawn((
            Name::new(format!("channel_spawn_{}", ch.index)),
            WorldEntity,
            Mesh3d(ring_mesh.clone()),
            MeshMaterial3d(overlays.spawn_ring.clone()),
            Transform::from_xyz(entrance.x, 0.065, entrance.z).with_scale(Vec3::splat(0.24)),
        ));
    }

    // Decor (skipped on centre; sparse on channel tiles).
    for t in &map.tiles {
        if t.is_center {
            continue;
        }
        let mut count = if t.buildable {
            1 + rng.range_usize(2)
        } else {
            0
        };
        if attract && t.buildable {
            count = 1 + rng.range_usize(2);
        }
        for _ in 0..count {
            let roll = rng.next_f32();
            let kind = if roll < 0.42 {
                "tree"
            } else if roll < 0.74 {
                "flora"
            } else {
                "rock"
            };
            let model_id = format!("decor_{biome}_{kind}");
            let angle = rng.range_f32(0.0, std::f32::consts::TAU);
            let radius = rng.range_f32(0.37, 0.46);
            let (sx, sz) = (angle.cos(), angle.sin());
            let pos = Vec3::new(
                t.pos.x + sx * radius,
                t.elevation + 0.012,
                t.pos.z + sz * radius,
            );
            let scale = if kind == "tree" { 0.62 } else { 0.72 } * rng.range_f32(0.86, 1.12);
            let yaw = rng.range_f32(0.0, std::f32::consts::TAU);
            let entity = commands
                .spawn((
                    Name::new(format!("decor_{}_{}", t.hex.q, t.hex.r)),
                    WorldEntity,
                    DecorOfTile,
                    WorldAssetRoot(assets.model(&model_id)),
                    Transform::from_xyz(pos.x, pos.y, pos.z)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::splat(scale)),
                ))
                .id();
            runtime.decor_by_tile.entry(t.hex).or_default().push(entity);
        }
    }

    // Outer props at the two directions without channels.
    let used: Vec<u8> = chapter.channels.clone();
    let free: Vec<u8> = (0..6u8).filter(|d| !used.contains(d)).collect();
    let isle = tiny_isle_core::tide::ISLAND_RADIUS as f32;
    let props = [
        ("prop_sea_stack_a", 0.95_f32, isle + 0.82_f32),
        ("prop_sea_stack_b", 0.82_f32, isle + 0.86_f32),
    ];
    for (i, &dir) in free.iter().take(2).enumerate() {
        let (model_id, scale, radius) = props[i];
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_3 * f32::from(dir));
        let pos = turn * Vec3::new(radius, 0.0, 0.0);
        let yaw = rng.range_f32(0.0, std::f32::consts::TAU);
        commands.spawn((
            Name::new(format!("outer_{model_id}_{i}")),
            WorldEntity,
            WorldAssetRoot(assets.model(model_id)),
            Transform::from_xyz(pos.x, 0.0, pos.z)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
        ));
    }
    if let Some(&dir) = free.first() {
        let angle = std::f32::consts::FRAC_PI_3 * f32::from(dir) + 0.52;
        let radius = isle + 0.78_f32;
        let pos = Vec3::new(angle.cos() * radius, 0.02, angle.sin() * radius);
        commands.spawn((
            Name::new("outer_buoy"),
            WorldEntity,
            WorldAssetRoot(assets.model("prop_buoy")),
            Transform::from_xyz(pos.x, pos.y, pos.z).with_scale(Vec3::splat(0.9)),
        ));
    }
    let _ = map;
}

// ---------------------------------------------------------------------------
// Building model helpers
// ---------------------------------------------------------------------------

pub fn head_height(elite: bool) -> f32 {
    if elite { 0.35 } else { 0.31 }
}

pub fn barrel_height(elite: bool) -> f32 {
    if elite { 0.26 } else { 0.21 }
}

/// Spawns the visual pieces for a building (base/elite model, plinth, moving parts).
/// Returns the main visual entity.
#[allow(clippy::too_many_arguments)]
pub fn spawn_building_parts(
    commands: &mut Commands,
    assets: &GameAssets,
    building_id: u32,
    kind: BuildingKind,
    level: u8,
    raises: u8,
    tile_x: f32,
    tile_y: f32,
    tile_z: f32,
) -> Entity {
    let elite = level >= 3;
    let base_y = tile_y + f32::from(raises) * 0.26;
    if raises == 1 {
        commands.spawn((
            Name::new(format!("plinth_{building_id}")),
            WorldEntity,
            BuildingLink { id: building_id },
            WorldAssetRoot(assets.model("bld_plinth_1")),
            Transform::from_xyz(tile_x, tile_y, tile_z),
        ));
    } else if raises >= 2 {
        commands.spawn((
            Name::new(format!("plinth_{building_id}")),
            WorldEntity,
            BuildingLink { id: building_id },
            WorldAssetRoot(assets.model("bld_plinth_2")),
            Transform::from_xyz(tile_x, tile_y, tile_z),
        ));
    }
    let model_id = building_model(kind, elite);
    let main = commands
        .spawn((
            Name::new(format!("bld_{building_id}_{}", kind.id())),
            WorldEntity,
            BuildingLink { id: building_id },
            WorldAssetRoot(assets.model(model_id)),
            Transform::from_xyz(tile_x, base_y, tile_z),
        ))
        .id();
    match kind {
        BuildingKind::TideMill => {
            commands.spawn((
                Name::new(format!("wheel_{building_id}")),
                WorldEntity,
                BuildingLink { id: building_id },
                WaterWheel {
                    building_id,
                    angle: 0.0,
                    spin: 1.2,
                },
                WorldAssetRoot(assets.model("part_tide_mill_wheel")),
                Transform::from_xyz(tile_x + 0.52, base_y + 0.52, tile_z),
            ));
        }
        BuildingKind::Harpoon => {
            commands.spawn((
                Name::new(format!("harpoon_head_{building_id}")),
                WorldEntity,
                BuildingLink { id: building_id },
                TurretHead {
                    building_id,
                    yaw: 2.6,
                    idle_phase: (building_id as f32) * 1.7,
                },
                WorldAssetRoot(assets.model("part_harpoon_head")),
                Transform::from_xyz(tile_x, base_y + head_height(elite), tile_z)
                    .with_rotation(Quat::from_rotation_y(2.6)),
            ));
        }
        BuildingKind::Mortar => {
            commands.spawn((
                Name::new(format!("mortar_barrel_{building_id}")),
                WorldEntity,
                BuildingLink { id: building_id },
                TurretBarrel {
                    building_id,
                    yaw: 2.6,
                    pitch: 0.55,
                    idle_phase: (building_id as f32) * 1.3,
                },
                WorldAssetRoot(assets.model("part_mortar_barrel")),
                Transform::from_xyz(tile_x, base_y + barrel_height(elite), tile_z)
                    .with_rotation(Quat::from_rotation_y(2.6) * Quat::from_rotation_x(0.55)),
            ));
        }
        _ => {}
    }
    main
}

/// Attract-mode sample buildings placed on sensible tiles.
fn spawn_attract_buildings(
    commands: &mut Commands,
    assets: &GameAssets,
    data: &GameData,
    chapter: &ChapterDef,
    _cube: Handle<Mesh>,
    _overlays: &OverlayMats,
) {
    let map = IslandMap::from_chapter(chapter);
    let mut occupied: Vec<Hex> = vec![Hex::ZERO];
    let mut next_id = 9001u32;

    // Warden on a high buildable tile near the centre.
    let place = |kind: BuildingKind,
                 level: u8,
                 raises: u8,
                 filter: &dyn Fn(&Tile) -> bool,
                 score: &dyn Fn(&Tile) -> f32,
                 commands: &mut Commands,
                 occupied: &mut Vec<Hex>,
                 next_id: &mut u32| {
        let best = map
            .tiles
            .iter()
            .filter(|t| t.buildable && !occupied.contains(&t.hex) && filter(t))
            .max_by(|a, b| score(a).total_cmp(&score(b)));
        if let Some(t) = best {
            occupied.push(t.hex);
            spawn_building_parts(
                commands,
                assets,
                *next_id,
                kind,
                level,
                raises,
                t.pos.x,
                t.elevation,
                t.pos.z,
            );
            *next_id += 1;
        }
    };

    // Channel route midpoints (ring 2) to anchor towers near active routes.
    let ch_points: Vec<Pos> = map.channels.iter().map(|c| c.route_pos(2.0, 0.0)).collect();

    place(
        BuildingKind::Warden,
        2,
        0,
        &|t| t.level >= 2,
        &|t| t.elevation * 4.0 - t.pos.length() * 1.3,
        commands,
        &mut occupied,
        &mut next_id,
    );
    place(
        BuildingKind::Harpoon,
        3,
        0,
        &|t| t.level >= 1,
        &|t| {
            let d = ch_points
                .iter()
                .map(|p| p.distance(t.pos))
                .fold(f32::MAX, f32::min);
            5.0 - d
        },
        commands,
        &mut occupied,
        &mut next_id,
    );
    place(
        BuildingKind::Mortar,
        3,
        1,
        &|t| t.level >= 1,
        &|t| {
            let d = ch_points[2].distance(t.pos) + ch_points[3].distance(t.pos) * 0.6;
            6.0 - d
        },
        commands,
        &mut occupied,
        &mut next_id,
    );
    place(
        BuildingKind::TideMill,
        2,
        1,
        &|_| true,
        &|t| -(t.elevation - 0.20).abs(),
        commands,
        &mut occupied,
        &mut next_id,
    );
    place(
        BuildingKind::Shed,
        2,
        0,
        &|_| true,
        &|t| t.elevation * 2.0 - t.pos.length() * 0.4,
        commands,
        &mut occupied,
        &mut next_id,
    );
    place(
        BuildingKind::Harpoon,
        2,
        0,
        &|t| t.level >= 1,
        &|t| {
            let d = ch_points[1].distance(t.pos);
            5.0 - d
        },
        commands,
        &mut occupied,
        &mut next_id,
    );
    let _ = data;
}

/// Codex pedestal + one rotating model (or a tide manual scroll).
fn spawn_codex_stage(
    commands: &mut Commands,
    assets: &GameAssets,
    data: &GameData,
    tab: CodexTab,
    entry: usize,
    geom: &WorldGeom,
    _overlays: &OverlayMats,
) {
    commands.spawn((
        Name::new("codex_pedestal"),
        WorldEntity,
        WorldAssetRoot(assets.model("bld_plinth_2")),
        Transform::from_xyz(0.0, 0.10, 0.0).with_scale(Vec3::splat(1.35)),
    ));
    let base_y = 0.62_f32;
    match tab {
        CodexTab::Buildings => {
            let kinds = BuildingKind::ALL;
            let kind = kinds[entry % kinds.len()];
            let model = crate::data::building_codex_model(kind);
            // One rotating pivot carries the body and any animated parts (the
            // Tide Mill water wheel) as children, so the wheel stays keyed to
            // the axle while the showcase turntable spins.
            let pivot = commands
                .spawn((
                    Name::new("codex_model_pivot"),
                    WorldEntity,
                    AttractIdle,
                    Transform::from_xyz(0.0, base_y, 0.0).with_scale(Vec3::splat(1.15)),
                ))
                .id();
            let body = commands
                .spawn((
                    Name::new("codex_model"),
                    WorldEntity,
                    WorldAssetRoot(assets.model(model)),
                    Transform::IDENTITY,
                ))
                .id();
            commands.entity(pivot).add_child(body);
            if kind == BuildingKind::TideMill {
                let wheel = commands
                    .spawn((
                        Name::new("codex_wheel"),
                        WorldEntity,
                        WorldAssetRoot(assets.model("part_tide_mill_wheel")),
                        Transform::from_xyz(0.52, 0.52, 0.0),
                    ))
                    .id();
                commands.entity(pivot).add_child(wheel);
            }
        }
        CodexTab::Enemies => {
            let kinds = EnemyKind::ALL;
            let kind = kinds[entry % kinds.len()];
            let scale = if kind == EnemyKind::AbyssalColossus {
                0.82
            } else {
                1.35
            };
            let y = if kind == EnemyKind::GlimmerJelly {
                base_y + 0.35
            } else {
                base_y
            };
            commands.spawn((
                Name::new("codex_model"),
                WorldEntity,
                AttractIdle,
                WorldAssetRoot(assets.model(enemy_model(kind))),
                Transform::from_xyz(0.0, y, 0.0).with_scale(Vec3::splat(scale)),
            ));
        }
        CodexTab::TideManual | CodexTab::Boons => {
            // A small floating core beacon as the visual anchor.
            commands.spawn((
                Name::new("codex_model"),
                WorldEntity,
                AttractIdle,
                WorldAssetRoot(assets.model("bld_core_beacon")),
                Transform::from_xyz(0.0, base_y, 0.0).with_scale(Vec3::splat(0.9)),
            ));
            let _ = (data, geom);
        }
    }
    let _ = assets;
}
