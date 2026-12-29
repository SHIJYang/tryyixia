// Tiny Isle - stylised tide water fragment shader.
// The water plane rises with the tide; fragments outside the brass basin rim
// and inside active warden auras are discarded.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::globals,
};

struct WaterUniform {
    deep: vec4<f32>,
    shallow: vec4<f32>,
    foam: vec4<f32>,
    params: vec4<f32>,
    ward0: vec4<f32>,
    ward1: vec4<f32>,
    ward2: vec4<f32>,
    ward3: vec4<f32>,
    ward4: vec4<f32>,
    ward5: vec4<f32>,
    ward6: vec4<f32>,
    ward7: vec4<f32>,
    // x = clip radius, y/z = rim foam inner/outer, w = island radius
    geo: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> w: WaterUniform;

fn ward_ring(p: vec2<f32>, ward: vec4<f32>, ring: ptr<function, f32>, hit: ptr<function, bool>) {
    if (ward.w < 0.5) {
        return;
    }
    let d = distance(p, ward.xy);
    let glow = 1.0 - smoothstep(0.0, 0.14, abs(d - ward.z));
    *ring = max(*ring, glow);
    if (d < ward.z) {
        *hit = true;
    }
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    let r = length(p);
    if (r > w.geo.x) {
        discard;
    }

    var ring_glow = 0.0;
    var dry = false;
    ward_ring(p, w.ward0, &ring_glow, &dry);
    ward_ring(p, w.ward1, &ring_glow, &dry);
    ward_ring(p, w.ward2, &ring_glow, &dry);
    ward_ring(p, w.ward3, &ring_glow, &dry);
    ward_ring(p, w.ward4, &ring_glow, &dry);
    ward_ring(p, w.ward5, &ring_glow, &dry);
    ward_ring(p, w.ward6, &ring_glow, &dry);
    ward_ring(p, w.ward7, &ring_glow, &dry);
    if (dry) {
        discard;
    }

    let t = globals.time;

    // Soft large colour swells: the main visual texture of the resin sea.
    let swell_a = 0.5 + 0.5 * sin(p.x * 1.55 + p.y * 1.05 + t * 0.30 + 0.9 * sin(p.y * 1.9 - t * 0.22));
    let swell_b = 0.5 + 0.5 * sin(p.x * -1.35 + p.y * 1.85 - t * 0.24 + 0.7 * sin(p.x * 2.2 + t * 0.18));

    // Fine moving ripples for a subtle fake normal and sun glints.
    let e = 0.06;
    let ripple_h = sin(p.x * 7.2 + t * 1.25) * 0.45 + sin(p.y * 6.1 - t * 1.05 + p.x * 1.3) * 0.35 + sin((p.x - p.y) * 11.0 + t * 1.7) * 0.2;
    let ripple_x = sin((p.x + e) * 7.2 + t * 1.25) * 0.45 + sin(p.y * 6.1 - t * 1.05 + (p.x + e) * 1.3) * 0.35 + sin(((p.x + e) - p.y) * 11.0 + t * 1.7) * 0.2;
    let ripple_z = sin(p.x * 7.2 + t * 1.25) * 0.45 + sin((p.y + e) * 6.1 - t * 1.05 + p.x * 1.3) * 0.35 + sin((p.x - (p.y + e)) * 11.0 + t * 1.7) * 0.2;
    let n = normalize(vec3<f32>((ripple_h - ripple_x) * 0.55, e, (ripple_h - ripple_z) * 0.55));

    let view = normalize(vec3<f32>(0.0, 0.80, 0.60));
    let fres = pow(1.0 - clamp(dot(n, view), 0.0, 1.0), 2.2);
    let mix_amt = clamp(fres * 0.62 + swell_a * 0.22 + swell_b * 0.10, 0.0, 1.0);
    var col = mix(w.deep.rgb, w.shallow.rgb, mix_amt);

    // Sun glints.
    let sun_dir = normalize(vec3<f32>(-0.42, 0.80, -0.42));
    let rdot = max(dot(reflect(-sun_dir, n), view), 0.0);
    let spec = pow(rdot, 90.0) * 1.2 + pow(rdot, 18.0) * 0.10;

    // Sparse foam ribbons and rim foam.
    let ribbon_src = swell_a * 0.62 + swell_b * 0.38 + 0.035 * sin(p.x * 5.4 + p.y * 4.7 + t * 0.5 + swell_a * 6.0);
    let ribbon_a = smoothstep(0.895, 0.975, ribbon_src);
    let ribbon_b = smoothstep(0.93, 0.99, 1.0 - ribbon_src);
    let rim = smoothstep(w.geo.y, w.geo.z, r);
    let isle = w.geo.w;
    let inner_rim = smoothstep(isle + 0.46, isle + 0.60, r)
        * (1.0 - smoothstep(isle + 0.60, isle + 0.88, r))
        * 0.22;
    let foam_amt = clamp(ribbon_a * 0.55 + ribbon_b * 0.35 + rim * 0.95 + inner_rim + ring_glow * 0.6, 0.0, 1.0);

    col = mix(col, w.foam.rgb, foam_amt * w.foam.a * 0.86);
    col += vec3<f32>(1.0, 0.92, 0.78) * spec * w.params.x;
    col += vec3<f32>(0.98, 0.76, 0.34) * ring_glow * 1.25;

    // Night tint and soft bioluminescent lift.
    col *= mix(1.0, 0.62, w.params.y);
    col += w.shallow.rgb * (0.06 + 0.06 * swell_a) * w.params.y;

    let alpha = clamp(mix(0.78, 0.93, fres) + foam_amt * 0.05, 0.0, 1.0);
    return vec4<f32>(col, alpha);
}
