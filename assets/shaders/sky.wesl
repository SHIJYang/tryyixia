// Tiny Isle - painted diorama backdrop with sun/moon glow, stars and cloud streaks.
// The camera looks down at the table, so rays hit the lower part of the dome.
// We remap elevation into a "virtual backdrop" gradient (top = zenith, bottom = horizon)
// which keeps the jewel-box/tabletop backdrop rich at any orbit angle.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::globals,
};

struct SkyUniform {
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    nadir: vec4<f32>,
    sun_dir: vec4<f32>,
    sun_col: vec4<f32>,
    moon_dir: vec4<f32>,
    moon_col: vec4<f32>,
    params: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> s: SkyUniform;

fn hash(n: f32) -> f32 {
    return fract(sin(n) * 43758.5453);
}

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn cloud_noise(p: vec2<f32>) -> f32 {
    var q = p;
    var amp = 0.55;
    var sum = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        let cell = floor(q);
        let f = fract(q);
        let u = f * f * (3.0 - 2.0 * f);
        let a = hash2(cell);
        let b = hash2(cell + vec2<f32>(1.0, 0.0));
        let c = hash2(cell + vec2<f32>(0.0, 1.0));
        let d = hash2(cell + vec2<f32>(1.0, 1.0));
        sum += amp * mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
        q = q * 2.03 + vec2<f32>(11.7, 5.3);
        amp *= 0.5;
    }
    return sum;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - vec3<f32>(0.0, 0.2, 0.0));

    // Virtual backdrop elevation: 1 = top of view, 0 = horizon behind the table.
    let v = clamp((dir.y + 0.92) * 1.18, 0.0, 1.0);
    let grad = pow(v, 1.15);
    var col = mix(s.horizon.rgb, s.zenith.rgb, grad);
    // Soft warm floor bounce at the very bottom.
    col = mix(col, s.nadir.rgb, (1.0 - smoothstep(0.0, 0.22, v)) * 0.55);

    // Painted cloud streaks drifting slowly.
    let plane = dir.xz / (0.34 + v * 0.85);
    let c1 = cloud_noise(plane * vec2<f32>(1.15, 1.85) + vec2<f32>(globals.time * 0.0035, 0.0));
    let c2 = cloud_noise(plane * vec2<f32>(2.9, 4.2) + vec2<f32>(3.1 - globals.time * 0.0025, 1.7));
    let cloud_shape = smoothstep(0.50, 0.80, c1 * 0.68 + c2 * 0.32);
    let cloud_fade = smoothstep(0.04, 0.30, v) * (1.0 - 0.55 * smoothstep(0.55, 1.0, v));
    let cloud = cloud_shape * cloud_fade * s.params.z;
    let cloud_col = mix(s.horizon.rgb * 1.15 + vec3<f32>(0.06), s.zenith.rgb * 0.72 + s.horizon.rgb * 0.24, v);
    col = mix(col, cloud_col, cloud * 0.55);

    // Warm sun glow near the backdrop horizon.
    let sun_dir = normalize(s.sun_dir.xyz);
    let sd = max(dot(dir, sun_dir), 0.0);
    col += s.sun_col.rgb * (pow(sd, 24.0) * 0.42 + pow(sd, 5.0) * 0.12 + pow(sd, 300.0) * 2.4) * s.sun_col.a;

    // Moon disc + cool halo.
    let moon_dir = normalize(s.moon_dir.xyz);
    let md = max(dot(dir, moon_dir), 0.0);
    col += s.moon_col.rgb * (smoothstep(0.9975, 0.9988, md) * 2.0 + pow(md, 28.0) * 0.25) * s.moon_col.a;

    // Painted stars on the upper backdrop.
    let stars = s.params.x;
    if (stars > 0.01 && v > 0.25) {
        let g = vec2<f32>(dir.x, v * 1.55 - 0.42) * 38.0;
        let cell = floor(g);
        let f = fract(g);
        let hsh = hash2(cell);
        let centre = vec2<f32>(0.25 + 0.5 * hash2(cell + vec2<f32>(3.1, 7.7)), 0.25 + 0.5 * hash2(cell + vec2<f32>(11.3, 2.9)));
        let twinkle = 0.62 + 0.38 * sin(globals.time * (0.9 + hsh * 2.0) + hsh * 60.0);
        let core = max(0.0, 1.0 - length(f - centre) * 5.2);
        let star = step(0.966, hsh) * core * core;
        col += vec3<f32>(0.82, 0.90, 1.0) * star * twinkle * stars * smoothstep(0.25, 0.55, v);
    }

    // Dithering keeps the gradient free of banding.
    col += (hash(dot(dir, vec3<f32>(12.9898, 78.233, 37.719))) - 0.5) * 0.012;
    return vec4<f32>(col, 1.0);
}
