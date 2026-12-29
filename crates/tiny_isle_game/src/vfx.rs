//! Lightweight pooled-style particle bursts and expanding rings (no external plugins).

use bevy::prelude::*;
use std::f32::consts::TAU;

use crate::world::{WorldEntity, WorldGeom};

#[derive(Resource, Clone)]
pub struct VfxMats {
    pub gold: Handle<StandardMaterial>,
    pub teal: Handle<StandardMaterial>,
    pub red: Handle<StandardMaterial>,
    pub green: Handle<StandardMaterial>,
    pub white: Handle<StandardMaterial>,
    pub dust: Handle<StandardMaterial>,
    pub fire: Handle<StandardMaterial>,
    pub blue: Handle<StandardMaterial>,
}

#[derive(Clone, Copy, Debug)]
pub enum VfxColor {
    Gold,
    Teal,
    Red,
    Green,
    White,
    Dust,
    Fire,
    Blue,
}

impl VfxColor {
    fn mat(self, mats: &VfxMats) -> Handle<StandardMaterial> {
        match self {
            Self::Gold => mats.gold.clone(),
            Self::Teal => mats.teal.clone(),
            Self::Red => mats.red.clone(),
            Self::Green => mats.green.clone(),
            Self::White => mats.white.clone(),
            Self::Dust => mats.dust.clone(),
            Self::Fire => mats.fire.clone(),
            Self::Blue => mats.blue.clone(),
        }
    }
}

fn bright_mat(r: f32, g: f32, b: f32, a: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(r, g, b, a)),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    }
}

pub fn setup_vfx_mats(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mats = VfxMats {
        gold: materials.add(bright_mat(1.75, 1.15, 0.38, 0.96)),
        teal: materials.add(bright_mat(0.35, 1.45, 1.30, 0.92)),
        red: materials.add(bright_mat(1.80, 0.42, 0.30, 0.92)),
        green: materials.add(bright_mat(0.45, 1.50, 0.52, 0.92)),
        white: materials.add(bright_mat(1.65, 1.58, 1.45, 0.95)),
        dust: materials.add(bright_mat(0.72, 0.62, 0.50, 0.55)),
        fire: materials.add(bright_mat(1.95, 0.95, 0.32, 0.95)),
        blue: materials.add(bright_mat(0.35, 0.80, 1.65, 0.90)),
    };
    commands.insert_resource(mats);
}

#[derive(Component)]
pub struct VfxParticle {
    pub vel: Vec3,
    pub gravity: f32,
    pub ttl: f32,
    pub total: f32,
    pub s0: f32,
    pub s1: f32,
}

#[derive(Component)]
pub struct VfxRing {
    pub ttl: f32,
    pub total: f32,
    pub r0: f32,
    pub r1: f32,
    pub spin: f32,
}

fn next_rand(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    ((*seed >> 8) & 0xFFFF) as f32 / 65535.0
}

/// Spawns a burst of small glowing particles.
#[allow(clippy::too_many_arguments)]
pub fn burst(
    commands: &mut Commands,
    geom: &WorldGeom,
    mats: &VfxMats,
    pos: Vec3,
    color: VfxColor,
    count: usize,
    speed: f32,
    up: f32,
    size: f32,
    ttl: f32,
    seed: u32,
) {
    let mat = color.mat(mats);
    let mut rng = seed.max(1);
    for _ in 0..count {
        let a = next_rand(&mut rng) * TAU;
        let horizontal = 0.4 + next_rand(&mut rng) * 0.9;
        let vy = up * (0.5 + next_rand(&mut rng));
        let vel = Vec3::new(
            a.cos() * horizontal * speed,
            vy,
            a.sin() * horizontal * speed,
        );
        let life = ttl * (0.6 + 0.6 * next_rand(&mut rng));
        let s = size * (0.65 + 0.7 * next_rand(&mut rng));
        commands.spawn((
            WorldEntity,
            Mesh3d(geom.sphere.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(pos).with_scale(Vec3::splat(s)),
            VfxParticle {
                vel,
                gravity: 4.5,
                ttl: life,
                total: life,
                s0: s,
                s1: s * 0.1,
            },
        ));
    }
}

/// Spawns an expanding flat ring at a position (already at the right height).
pub fn ring(
    commands: &mut Commands,
    geom: &WorldGeom,
    mats: &VfxMats,
    pos: Vec3,
    color: VfxColor,
    r0: f32,
    r1: f32,
    ttl: f32,
) {
    commands.spawn((
        WorldEntity,
        Mesh3d(geom.ring.clone()),
        MeshMaterial3d(color.mat(mats)),
        Transform::from_translation(pos).with_scale(Vec3::splat(r0.max(0.01))),
        VfxRing {
            ttl,
            total: ttl,
            r0,
            r1,
            spin: 0.0,
        },
    ));
}

pub fn update_vfx(
    time: Res<Time>,
    mut commands: Commands,
    mut particles: Query<(Entity, &mut VfxParticle, &mut Transform)>,
    mut rings: Query<(Entity, &mut VfxRing, &mut Transform), Without<VfxParticle>>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut p, mut t) in &mut particles {
        p.ttl -= dt;
        if p.ttl <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        p.vel.y -= p.gravity * dt;
        t.translation += p.vel * dt;
        let k = (p.ttl / p.total).clamp(0.0, 1.0);
        let s = (p.s1 + (p.s0 - p.s1) * k).max(0.001);
        t.scale = Vec3::splat(s);
    }
    for (e, mut r, mut t) in &mut rings {
        r.ttl -= dt;
        if r.ttl <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let k = 1.0 - (r.ttl / r.total).clamp(0.0, 1.0);
        let radius = r.r0 + (r.r1 - r.r0) * (1.0 - (1.0 - k) * (1.0 - k));
        t.scale = Vec3::new(radius.max(0.01), 1.0, radius.max(0.01));
        if r.spin != 0.0 {
            t.rotate_y(r.spin * dt);
        }
    }
}
