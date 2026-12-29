//! Custom WESL materials for the tide water and the sky dome.

use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

/// GPU uniform for the water shader.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct WaterUniform {
    pub deep: Vec4,
    pub shallow: Vec4,
    pub foam: Vec4,
    /// x = sun intensity, y = night factor, z = tide turbulence, w = reserved.
    pub params: Vec4,
    /// Warden dry zones: xy = centre (x, z), z = radius, w = active flag.
    /// Up to eight active wardens are shaded (the simulation allows more, but
    /// eight covers every realistic layout on the radius-5 island).
    pub ward0: Vec4,
    pub ward1: Vec4,
    pub ward2: Vec4,
    pub ward3: Vec4,
    pub ward4: Vec4,
    pub ward5: Vec4,
    pub ward6: Vec4,
    pub ward7: Vec4,
    /// Basin geometry: x = clip radius, y/z = rim foam inner/outer, w = island radius.
    pub geo: Vec4,
}

/// Inner radius of the brass basin (matches the generated diorama base).
pub const BASIN_INNER_RADIUS: f32 = 6.30;
/// Fragments of the water plane outside this radius are discarded.
pub const WATER_CLIP_RADIUS: f32 = BASIN_INNER_RADIUS - 0.01;
/// Rim foam band inside the brass wall.
pub const WATER_RIM_START: f32 = BASIN_INNER_RADIUS - 0.20;
pub const WATER_RIM_END: f32 = BASIN_INNER_RADIUS - 0.02;
/// Size of the square water plane covering the basin.
pub const WATER_PLANE_SIZE: f32 = (BASIN_INNER_RADIUS + 1.2) * 2.0;

/// Stylised tide water material.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct WaterMaterial {
    #[uniform(0)]
    pub uniform: WaterUniform,
}

impl Material for WaterMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/water.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    /// The water plane never casts shadows (it would block everything below it).
    fn enable_shadows() -> bool {
        false
    }
}

/// GPU uniform for the sky dome.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct SkyUniform {
    pub zenith: Vec4,
    pub horizon: Vec4,
    pub nadir: Vec4,
    /// xyz = direction toward sun, w = reserved.
    pub sun_dir: Vec4,
    /// rgb = sun colour, a = intensity.
    pub sun_col: Vec4,
    /// xyz = direction toward moon, w = reserved.
    pub moon_dir: Vec4,
    /// rgb = moon colour, a = intensity.
    pub moon_col: Vec4,
    /// x = star intensity, y/z/w reserved.
    pub params: Vec4,
}

/// Procedural gradient sky material.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct SkyMaterial {
    #[uniform(0)]
    pub uniform: SkyUniform,
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky.wesl".into()
    }

    /// The sky dome encloses the scene, so it must never cast sun shadows.
    fn enable_shadows() -> bool {
        false
    }
}

/// Marker component for the single water plane entity.
#[derive(Component)]
pub struct WaterPlane;
