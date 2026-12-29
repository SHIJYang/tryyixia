//! Biome palettes and the tide-driven atmosphere (sky, sun/moon, ambient light, water).

use bevy::prelude::*;

use crate::shaders::{
    SkyMaterial, SkyUniform, WATER_CLIP_RADIUS, WATER_RIM_END, WATER_RIM_START, WaterMaterial,
    WaterUniform,
};
use crate::state::{AppState, GameSession};
use crate::world::PersistentScene;

/// A colour keyframe for the procedural sky.
#[derive(Clone, Copy, Debug)]
pub struct SkyKey {
    pub zenith: Color,
    pub horizon: Color,
    pub nadir: Color,
    pub sun: Color,
}

/// Palette for one biome.
#[derive(Clone, Copy, Debug)]
pub struct BiomePalette {
    pub water_deep_day: Color,
    pub water_shallow_day: Color,
    pub water_foam_day: Color,
    pub water_deep_night: Color,
    pub water_shallow_night: Color,
    pub water_foam_night: Color,
    pub sky_day: SkyKey,
    pub sky_dusk: SkyKey,
    pub sky_night: SkyKey,
    pub sun_color_day: Color,
    pub sun_color_dusk: Color,
    pub moon_color: Color,
    pub ambient_day: Color,
    pub ambient_dusk: Color,
    pub ambient_night: Color,
}

const fn sky(z: [f32; 3], h: [f32; 3], n: [f32; 3], s: [f32; 3]) -> SkyKey {
    SkyKey {
        zenith: Color::srgb(z[0], z[1], z[2]),
        horizon: Color::srgb(h[0], h[1], h[2]),
        nadir: Color::srgb(n[0], n[1], n[2]),
        sun: Color::srgb(s[0], s[1], s[2]),
    }
}

pub const EMERALD: BiomePalette = BiomePalette {
    water_deep_day: Color::srgb(0.04, 0.30, 0.38),
    water_shallow_day: Color::srgb(0.16, 0.68, 0.66),
    water_foam_day: Color::srgb(0.94, 0.98, 0.94),
    water_deep_night: Color::srgb(0.02, 0.10, 0.22),
    water_shallow_night: Color::srgb(0.06, 0.38, 0.52),
    water_foam_night: Color::srgb(0.55, 0.84, 0.92),
    sky_day: sky(
        [0.17, 0.44, 0.78],
        [0.95, 0.82, 0.64],
        [0.10, 0.22, 0.30],
        [1.0, 0.86, 0.62],
    ),
    sky_dusk: sky(
        [0.26, 0.25, 0.56],
        [0.98, 0.50, 0.32],
        [0.16, 0.12, 0.22],
        [1.0, 0.56, 0.28],
    ),
    sky_night: sky(
        [0.012, 0.025, 0.085],
        [0.055, 0.11, 0.20],
        [0.008, 0.02, 0.06],
        [0.75, 0.82, 1.0],
    ),
    sun_color_day: Color::srgb(1.0, 0.92, 0.78),
    sun_color_dusk: Color::srgb(1.0, 0.62, 0.40),
    moon_color: Color::srgb(0.56, 0.68, 1.0),
    ambient_day: Color::srgb(0.62, 0.72, 0.86),
    ambient_dusk: Color::srgb(0.62, 0.52, 0.62),
    ambient_night: Color::srgb(0.30, 0.40, 0.68),
};

pub const CRIMSON: BiomePalette = BiomePalette {
    water_deep_day: Color::srgb(0.07, 0.25, 0.34),
    water_shallow_day: Color::srgb(0.20, 0.62, 0.62),
    water_foam_day: Color::srgb(0.99, 0.90, 0.82),
    water_deep_night: Color::srgb(0.04, 0.07, 0.18),
    water_shallow_night: Color::srgb(0.12, 0.34, 0.48),
    water_foam_night: Color::srgb(0.90, 0.72, 0.74),
    sky_day: sky(
        [0.28, 0.36, 0.70],
        [0.98, 0.70, 0.52],
        [0.20, 0.14, 0.22],
        [1.0, 0.86, 0.66],
    ),
    sky_dusk: sky(
        [0.34, 0.16, 0.42],
        [0.99, 0.42, 0.28],
        [0.18, 0.08, 0.14],
        [1.0, 0.50, 0.24],
    ),
    sky_night: sky(
        [0.035, 0.018, 0.09],
        [0.17, 0.08, 0.16],
        [0.02, 0.01, 0.05],
        [1.0, 0.74, 0.66],
    ),
    sun_color_day: Color::srgb(1.0, 0.88, 0.76),
    sun_color_dusk: Color::srgb(1.0, 0.52, 0.34),
    moon_color: Color::srgb(0.84, 0.58, 0.62),
    ambient_day: Color::srgb(0.72, 0.66, 0.80),
    ambient_dusk: Color::srgb(0.68, 0.46, 0.56),
    ambient_night: Color::srgb(0.40, 0.28, 0.46),
};

pub const FROST: BiomePalette = BiomePalette {
    water_deep_day: Color::srgb(0.05, 0.25, 0.40),
    water_shallow_day: Color::srgb(0.26, 0.64, 0.78),
    water_foam_day: Color::srgb(0.94, 0.98, 1.0),
    water_deep_night: Color::srgb(0.02, 0.08, 0.20),
    water_shallow_night: Color::srgb(0.12, 0.48, 0.68),
    water_foam_night: Color::srgb(0.68, 0.90, 1.0),
    sky_day: sky(
        [0.22, 0.46, 0.72],
        [0.80, 0.90, 0.95],
        [0.14, 0.24, 0.34],
        [1.0, 0.94, 0.84],
    ),
    sky_dusk: sky(
        [0.22, 0.26, 0.56],
        [0.72, 0.66, 0.82],
        [0.12, 0.14, 0.28],
        [0.96, 0.78, 0.80],
    ),
    sky_night: sky(
        [0.025, 0.055, 0.16],
        [0.08, 0.18, 0.32],
        [0.015, 0.035, 0.09],
        [0.72, 0.90, 1.0],
    ),
    sun_color_day: Color::srgb(0.96, 0.95, 0.90),
    sun_color_dusk: Color::srgb(0.88, 0.72, 0.84),
    moon_color: Color::srgb(0.60, 0.80, 1.0),
    ambient_day: Color::srgb(0.64, 0.76, 0.90),
    ambient_dusk: Color::srgb(0.52, 0.56, 0.74),
    ambient_night: Color::srgb(0.28, 0.42, 0.66),
};

/// Returns the palette for a biome id.
pub fn palette_for(biome: &str) -> &'static BiomePalette {
    match biome {
        "crimson" => &CRIMSON,
        "frost" => &FROST,
        _ => &EMERALD,
    }
}

/// Current biome of the visible scene (updated whenever the world is rebuilt).
#[derive(Resource, Debug, Clone)]
pub struct CurrentBiome {
    pub biome: String,
    pub env_time: f32,
}

impl Default for CurrentBiome {
    fn default() -> Self {
        Self {
            biome: "emerald".into(),
            env_time: 0.0,
        }
    }
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let a = a.to_linear();
    let b = b.to_linear();
    Color::LinearRgba(LinearRgba::new(
        a.red + (b.red - a.red) * t,
        a.green + (b.green - a.green) * t,
        a.blue + (b.blue - a.blue) * t,
        a.alpha + (b.alpha - a.alpha) * t,
    ))
}

fn lin4(c: Color) -> Vec4 {
    let l = c.to_linear();
    Vec4::new(l.red, l.green, l.blue, 1.0)
}

/// Computes the day/dusk/night factor `t` in 0..=1 for the current scene.
pub fn tide_night_factor(state: &AppState, session: Option<&GameSession>) -> f32 {
    match state {
        AppState::Playing => {
            if let Some(s) = session {
                let low = s.sim.balance.tide.low_water;
                let w = s.sim.water;
                ((w - low - 0.05) / 0.50).clamp(0.0, 1.0)
            } else {
                0.15
            }
        }
        _ => 0.15,
    }
}

/// Atmosphere keyframe triple blended by `t`.
fn blend_sky(day: SkyKey, dusk: SkyKey, night: SkyKey, t: f32) -> SkyKey {
    if t < 0.55 {
        let k = (t / 0.55).clamp(0.0, 1.0);
        SkyKey {
            zenith: lerp_color(day.zenith, dusk.zenith, k),
            horizon: lerp_color(day.horizon, dusk.horizon, k),
            nadir: lerp_color(day.nadir, dusk.nadir, k),
            sun: lerp_color(day.sun, dusk.sun, k),
        }
    } else {
        let k = ((t - 0.55) / 0.45).clamp(0.0, 1.0);
        SkyKey {
            zenith: lerp_color(dusk.zenith, night.zenith, k),
            horizon: lerp_color(dusk.horizon, night.horizon, k),
            nadir: lerp_color(dusk.nadir, night.nadir, k),
            sun: lerp_color(dusk.sun, night.sun, k),
        }
    }
}

/// Updates sky, water, sun/moon and ambient light every frame.
#[allow(clippy::too_many_arguments)]
pub fn update_atmosphere(
    time: Res<Time>,
    state: Res<State<AppState>>,
    session: Option<Res<GameSession>>,
    mut biome: ResMut<CurrentBiome>,
    persistent: Res<PersistentScene>,
    mut water_mats: ResMut<Assets<WaterMaterial>>,
    mut sky_mats: ResMut<Assets<SkyMaterial>>,
    mut lights: Query<(&mut DirectionalLight, &mut Transform)>,
    mut core_light: Query<&mut PointLight, With<CoreLightMarker>>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    biome.env_time += time.delta_secs();
    let pal = palette_for(&biome.biome);
    let mut t = tide_night_factor(&state, session.as_deref());
    // In attract screens gently drift between golden day and early dusk.
    if *state.get() != AppState::Playing {
        t = 0.24 + 0.16 * (biome.env_time * 0.22).sin();
    }

    let sky_key = blend_sky(pal.sky_day, pal.sky_dusk, pal.sky_night, t);
    let night = ((t - 0.52) / 0.36).clamp(0.0, 1.0);
    let dusk = (1.0 - (t - 0.42).abs() / 0.30).clamp(0.0, 1.0);

    // Sky dome: physical light direction is kept separate from the painted
    // backdrop glow directions (the diorama camera looks down at the table).
    let sun_dir_day = Vec3::new(0.42, 0.78, 0.40).normalize();
    let sun_dir_dusk = Vec3::new(0.72, 0.30, 0.36).normalize();
    let moon_dir_light = Vec3::new(-0.38, 0.66, -0.36).normalize();
    let sun_dir = sun_dir_day
        .lerp(sun_dir_dusk, (t / 0.6).clamp(0.0, 1.0))
        .normalize();
    let sky_sun_dir = Vec3::new(0.42, -0.02, 0.34).normalize();
    let sky_moon_dir = Vec3::new(-0.42, 0.10, 0.36).normalize();
    let sky_sun_color = lerp_color(
        pal.sun_color_day,
        pal.sun_color_dusk,
        (t / 0.62).clamp(0.0, 1.0),
    );
    if let Some(mut mat) = sky_mats.get_mut(&persistent.sky_mat) {
        let z = sky_key.zenith.to_linear();
        let h = sky_key.horizon.to_linear();
        let n = sky_key.nadir.to_linear();
        mat.uniform = SkyUniform {
            zenith: Vec4::new(z.red * 1.30, z.green * 1.30, z.blue * 1.35, 1.0),
            horizon: Vec4::new(h.red * 1.25, h.green * 1.20, h.blue * 1.15, 1.0),
            nadir: Vec4::new(n.red * 0.9, n.green * 0.9, n.blue * 1.0, 1.0),
            sun_dir: Vec4::new(sky_sun_dir.x, sky_sun_dir.y, sky_sun_dir.z, 0.0),
            sun_col: Vec4::new(
                sky_sun_color.to_linear().red,
                sky_sun_color.to_linear().green,
                sky_sun_color.to_linear().blue,
                (1.0 - night).clamp(0.0, 1.0),
            ),
            moon_dir: Vec4::new(sky_moon_dir.x, sky_moon_dir.y, sky_moon_dir.z, 0.0),
            moon_col: Vec4::new(
                pal.moon_color.to_linear().red,
                pal.moon_color.to_linear().green,
                pal.moon_color.to_linear().blue,
                night,
            ),
            params: Vec4::new(night, t, 0.75, 0.0),
        };
    }

    // Water.
    let deep = if t < 0.5 {
        lerp_color(pal.water_deep_day, pal.water_deep_night, t * 1.3)
    } else {
        lerp_color(
            lerp_color(pal.water_deep_day, pal.water_deep_night, 0.65),
            pal.water_deep_night,
            (t - 0.5) * 2.0,
        )
    };
    let shallow = lerp_color(pal.water_shallow_day, pal.water_shallow_night, t);
    let foam = lerp_color(pal.water_foam_day, pal.water_foam_night, t);
    const MAX_WARD_VISUALS: usize = 8;
    let mut wards = [Vec4::ZERO; MAX_WARD_VISUALS];
    let mut turbulence = 0.2;
    if let Some(s) = session.as_deref() {
        if *state.get() == AppState::Playing {
            let active = s.sim.active_wardens();
            for (i, (pos, radius, _)) in active.iter().take(MAX_WARD_VISUALS).enumerate() {
                wards[i] = Vec4::new(pos.x, pos.z, *radius, 1.0);
            }
            turbulence = (s.sim.water * 0.6).clamp(0.0, 0.6);
        }
    }
    let sun_strength = (1.0 - night * 0.72) * (0.85 + 0.15 * (1.0 - dusk));
    if let Some(mut mat) = water_mats.get_mut(&persistent.water_mat) {
        mat.uniform = WaterUniform {
            deep: lin4(deep),
            shallow: lin4(shallow),
            foam: lin4(foam),
            params: Vec4::new(sun_strength, night, turbulence, 0.0),
            ward0: wards[0],
            ward1: wards[1],
            ward2: wards[2],
            ward3: wards[3],
            ward4: wards[4],
            ward5: wards[5],
            ward6: wards[6],
            ward7: wards[7],
            geo: Vec4::new(
                WATER_CLIP_RADIUS,
                WATER_RIM_START,
                WATER_RIM_END,
                tiny_isle_core::tide::ISLAND_RADIUS as f32,
            ),
        };
    }

    // Directional light: sun by day, moon by night.
    let light_dir = if night > 0.55 {
        moon_dir_light
    } else {
        sun_dir
            .lerp(Vec3::new(-0.1, 0.92, 0.25).normalize(), night * 1.2)
            .normalize()
    };
    let day_col = pal.sun_color_day;
    let dusk_col = pal.sun_color_dusk;
    let sun_illum = 24_000.0 * (1.0 - night) + 5_500.0 * night;
    let sun_col = if night > 0.5 {
        lerp_color(
            dusk_col,
            pal.moon_color,
            ((night - 0.5) * 2.0).clamp(0.0, 1.0),
        )
    } else if t < 0.4 {
        lerp_color(day_col, day_col, 0.0)
    } else {
        lerp_color(day_col, dusk_col, ((t - 0.4) / 0.35).clamp(0.0, 1.0))
    };
    for (mut light, mut transform) in &mut lights {
        light.color = if night > 0.5 {
            lerp_color(pal.moon_color, pal.moon_color, 0.0)
        } else {
            sun_col
        };
        light.illuminance = sun_illum;
        transform.rotation = Quat::from_rotation_arc(Vec3::Z, light_dir);
    }

    // Ambient.
    let amb_col = if t < 0.45 {
        lerp_color(
            pal.ambient_day,
            pal.ambient_dusk,
            (t / 0.45).clamp(0.0, 1.0),
        )
    } else if t < 0.75 {
        pal.ambient_dusk
    } else {
        lerp_color(
            pal.ambient_dusk,
            pal.ambient_night,
            ((t - 0.75) / 0.25).clamp(0.0, 1.0),
        )
    };
    ambient.color = amb_col;
    ambient.brightness = 360.0 - 170.0 * night + 60.0 * dusk;

    // Warm core fire light gets stronger at night.
    if let Ok(mut light) = core_light.single_mut() {
        light.color = Color::srgb(1.0, 0.62, 0.30);
        light.intensity = 8_000.0 + 40_000.0 * night;
        light.range = 5.5;
    }
}

/// Marker for the sky dome entity.
#[derive(Component)]
pub struct SkyDomeMarker;

/// Marker for the core point light.
#[derive(Component)]
pub struct CoreLightMarker;
