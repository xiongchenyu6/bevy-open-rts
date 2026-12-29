// Standing water, or lava on the ash maps. The vertex colour carries the depth of the bed and the
// metres to the shore.
#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{globals, lights, view},
    pbr_fragment::pbr_input_from_vertex_output,
}
#import "shaders/world.wgsl"::{hash21, light, veil, value_noise}

struct Water {
    shallow: vec4<f32>, // w: 1 where ice covers the shores
    deep: vec4<f32>,    // w: 1 for lava
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> water: Water;

fn swell(p: vec2<f32>, t: f32) -> f32 {
    return value_noise(p * 0.9 + vec2(t * 0.35, t * 0.22)) * 0.5
        + value_noise(p * 2.3 + vec2(-t * 0.42, t * 0.31)) * 0.3
        + value_noise(p * 5.1 + vec2(t * 0.55, -t * 0.47)) * 0.2;
}

// Drifting plates of crust or ice: distance to the nearest joint, and a number for the plate.
fn plates(p: vec2<f32>, t: f32) -> vec2<f32> {
    let cell = floor(p);
    let f = p - cell;
    var first = 8.0;
    var second = 8.0;
    var plate = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2(f32(x), f32(y));
            let h = vec2(hash21(cell + o), hash21(cell + o + 57.3));
            let q = o + 0.5 + 0.36 * sin(t + 6.2831 * h) - f;
            let d = dot(q, q);
            if d < first {
                second = first;
                first = d;
                plate = h.x;
            } else if d < second {
                second = d;
            }
        }
    }
    return vec2(sqrt(second) - sqrt(first), plate);
}

// Closed ice along the shore that breaks into floes further out: metres from the edge of the ice
// at this place, negative on open water, and a number for the floe.
fn ice_at(p: vec2<f32>, depth: f32, t: f32) -> vec2<f32> {
    let warp = vec2(value_noise(p * 0.7), value_noise(p * 0.7 + 5.0));
    let floe = plates(p * 0.36 + 0.35 * warp, t * 0.02);
    let gap = 0.02 + 0.55 * smoothstep(0.45, 1.35, depth + 0.35 * (value_noise(p * 0.22) - 0.5));
    return vec2((floe.x - gap) / 0.72, floe.y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let t = globals.time;
#ifdef VERTEX_COLORS
    let depth = max(in.color.r, 0.0);
    let from_shore = in.color.g;
#else
    let depth = 1.0;
    let from_shore = 4.0;
#endif
    var pbr = pbr_input_from_vertex_output(in, is_front, false);

    if water.deep.w > 0.5 {
        // a slow current carries plates of crust; where it is hot they part
        let flow = p.xz + vec2(t * 0.06, t * 0.035);
        let q = flow + 0.55 * vec2(value_noise(flow * 1.3), value_noise(flow * 1.3 + 31.0));
        let large = plates(q * 0.42, t * 0.05);
        let small = plates(q * 1.35 + 9.0, t * 0.08);
        let warmth = value_noise(p.xz * 0.16 + vec2(t * 0.012, -t * 0.02)) * 0.7 + value_noise(p.xz * 0.5 - t * 0.03) * 0.3;
        let bank = smoothstep(0.55, 0.05, depth);
        let open = mix(0.015, 0.34, smoothstep(0.40, 0.85, warmth)) + bank * 0.10;
        let wide = smoothstep(open + 0.05, open * 0.35, large.x);
        let thin = smoothstep(0.10, 0.0, small.x) * smoothstep(0.30, 0.75, warmth) * 0.75;
        let hot = clamp(max(wide, thin) + bank * 0.25, 0.0, 1.0);
        let grain = value_noise(q * 7.0) * 0.6 + value_noise(q * 19.0) * 0.4;
        pbr.material.base_color = vec4(vec3(0.045, 0.036, 0.036) * (0.45 + grain) * (0.75 + 0.5 * large.y), 1.0);
        pbr.material.perceptual_roughness = 0.65;
        let halo = smoothstep(open + 0.45, open, large.x) * smoothstep(0.35, 0.8, warmth);
        let melt = mix(vec3(0.75, 0.045, 0.004), vec3(1.0, 0.36, 0.045), hot) * hot * (0.65 + 0.7 * value_noise(q * 3.0 + t * 0.2));
        let colour = light(pbr) + melt * 5.5 + vec3(0.30, 0.030, 0.003) * halo;
        return vec4(veil(colour, p), 1.0);
    }

    let e = 0.12;
    let here = swell(p.xz, t);
    let slope = vec2(swell(p.xz + vec2(e, 0.0), t) - here, swell(p.xz + vec2(0.0, e), t) - here) / e;
    pbr.N = normalize(vec3(-slope.x * 0.20, 1.0, -slope.y * 0.20));
    let murk = 1.0 - exp(-depth * 1.9);
    let edge = from_shore + (here - 0.5) * 0.30;
    let line = smoothstep(0.02, 0.09, edge) * smoothstep(0.34 + 0.09 * sin(t * 0.9 + p.x * 0.7 + p.z * 0.5), 0.12, edge);
    let foam = line * smoothstep(0.35, 0.65, value_noise(p.xz * 6.0 + t * 0.25)) * 0.8;
    pbr.material.base_color = vec4(mix(mix(water.shallow.rgb, water.deep.rgb, murk), vec3(0.75), foam), 1.0);
    pbr.material.perceptual_roughness = mix(0.09, 0.7, foam);
    pbr.material.reflectance = vec3(0.4);
    var alpha = clamp(max(mix(0.25, 0.94, murk), foam) * smoothstep(0.0, 0.05, depth), 0.0, 1.0);
    if water.shallow.w > 0.5 {
        let floe = ice_at(p.xz, depth, t);
        let ice = smoothstep(0.0, 0.05, floe.x);
        // the floes stand a hand above the water: their sides towards the sun are bright, on the
        // other side they throw a shadow
        let sun = lights.directional_lights[0].direction_to_light.xz;
        let ahead = sun / max(length(sun), 1e-3) * 0.16;
        let sunward = smoothstep(0.0, 0.05, ice_at(p.xz + ahead, depth, t).x);
        let frost = value_noise(p.xz * 2.4) * 0.5 + value_noise(p.xz * 9.0) * 0.5;
        let snow = smoothstep(0.10, 0.60, floe.x + (frost - 0.5) * 0.35);
        let old = mix(vec3(0.16, 0.33, 0.42), vec3(0.34, 0.50, 0.58), frost);
        let sheet = mix(old, vec3(0.70, 0.77, 0.82) * (0.80 + 0.20 * floe.y), snow) * mix(1.45, 1.0, sunward);
        let open = pbr.material.base_color.rgb * mix(1.0, 0.35, sunward);
        pbr.material.base_color = vec4(mix(open, sheet, ice), 1.0);
        pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, mix(0.25, 0.75, snow), ice);
        let tilt = vec3((value_noise(p.xz * 1.7) - 0.5) * 0.12, 1.0, (value_noise(p.xz * 1.7 + 9.0) - 0.5) * 0.12);
        pbr.N = normalize(mix(pbr.N, tilt, ice));
        alpha = max(alpha, ice * smoothstep(0.0, 0.05, depth));
    }
    return vec4(veil(light(pbr), p), alpha);
}
