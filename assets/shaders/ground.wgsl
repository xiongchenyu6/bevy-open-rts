// The ground and everything made of the same rock: four layers seen from above, cliffs from the side.
#import bevy_pbr::{
    forward_io::VertexOutput,
    pbr_fragment::pbr_input_from_vertex_output,
}
#import "shaders/world.wgsl"::{light, veil, value_noise}

struct Ground {
    scale: vec4<f32>,       // repeats per metre: open ground, patches, tracks, scree
    rough: vec4<f32>,
    cliff: vec4<f32>,       // repeats per metre, roughness, slope (normal.y) where rock begins, where it is all rock
    wet: vec4<f32>,         // colour of the bed under water, height of the surface
    glow: vec4<f32>,        // light of lava on the banks
}

const OPEN: i32 = 0;
const PATCH: i32 = 1;
const TRACK: i32 = 2;
const SCREE: i32 = 3;
const CLIFF: i32 = 4;

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> ground: Ground;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var colours: texture_2d_array<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var reliefs: texture_2d_array<f32>;  // normal xy, height
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var tiled: sampler;

struct Layer {
    colour: vec3<f32>,
    tilt: vec2<f32>,
    height: f32,
}

fn layer(index: i32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Layer {
    var out: Layer;
    out.colour = textureSampleGrad(colours, tiled, uv, index, dx, dy).rgb;
    let relief = textureSampleGrad(reliefs, tiled, uv, index, dx, dy).rgb;
    out.tilt = relief.rg * 2.0 - 1.0;
    out.height = relief.b;
    return out;
}

fn turned(index: i32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, i: f32) -> Layer {
    let angle = i * 2.4;
    let m = mat2x2(cos(angle), sin(angle), -sin(angle), cos(angle));
    var out = layer(index, m * uv + sin(vec2(3.0, 7.0) * i) * 5.0, m * dx, m * dy);
    out.tilt = out.tilt * m;
    return out;
}

// The same picture twice, shifted and turned by a slowly changing amount: hides the repetition.
fn varied(index: i32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, choice: f32) -> Layer {
    let k = choice * 6.0;
    let i = floor(k);
    let blend = smoothstep(0.25, 0.75, k - i);
    let a = turned(index, uv, dx, dy, i);
    let b = turned(index, uv, dx, dy, i + 1.0);
    var out: Layer;
    out.colour = mix(a.colour, b.colour, blend);
    out.tilt = mix(a.tilt, b.tilt, blend);
    out.height = mix(a.height, b.height, blend);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    var pbr = pbr_input_from_vertex_output(in, is_front, false);
    let p = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let dx = dpdx(p);
    let dy = dpdy(p);
    let broad = value_noise(p.xz * 0.045) * 0.65 + value_noise(p.xz * 0.17 + 40.0) * 0.35;

#ifdef VERTEX_COLORS
    var weights = vec4(1.0, in.color.rgb);
    let occlusion = in.color.a;
#else
    var weights = vec4(1.0, 0.0, 0.0, 0.0);
    let occlusion = 1.0;
#endif

    // The edges of tracks and patches fray.
    let fray = value_noise(p.xz * 1.9 + 3.0) * 0.6 + value_noise(p.xz * 5.3 + 21.0) * 0.4 - 0.5;
    weights.y = smoothstep(0.12, 0.88, weights.y + fray * 0.8 * smoothstep(0.0, 0.3, weights.y));
    weights.z = smoothstep(0.16, 0.84, weights.z + fray * 1.1 * smoothstep(0.0, 0.25, weights.z));

    // from above
    var colour = vec3(0.0);
    var tilt = vec2(0.0);
    var rough = 0.0;
    var best = -1.0;
    var layers: array<Layer, 4>;
    var strength = vec4(0.0);
    for (var i = 0; i < 4; i++) {
        if weights[i] < 0.004 { continue; }
        let s = ground.scale[i];
        if i == OPEN {
            layers[i] = varied(i, p.xz * s, dx.xz * s, dy.xz * s, broad);
        } else {
            layers[i] = layer(i, p.xz * s, dx.xz * s, dy.xz * s);
        }
        // the first layer lies under the others
        strength[i] = select(weights[i] * 1.35, 0.55, i == OPEN) + layers[i].height * 0.55;
        best = max(best, strength[i]);
    }
    var total = 0.0;
    for (var i = 0; i < 4; i++) {
        let w = max(strength[i] - best + 0.22, 0.0) * step(0.004, weights[i]);
        colour += layers[i].colour * w;
        tilt += layers[i].tilt * w;
        rough += ground.rough[i] * w;
        total += w;
    }
    colour /= total;
    tilt /= total;
    rough /= total;
    colour *= 0.80 + 0.40 * broad;
#ifdef VERTEX_UVS_A
    // wheel ruts on both sides of a track, with the earth they pushed up
    let lane = in.uv.x + 0.5 * (value_noise(p.xz * 0.55) - 0.5);
    let worn = weights.z * smoothstep(0.22, 0.55, value_noise(p.xz * 0.33 + 17.0));
    let rut = exp(-pow((lane - 0.95) / 0.17, 2.0)) * worn;
    let ridge = (exp(-pow((lane - 1.30) / 0.11, 2.0)) + exp(-pow((lane - 0.60) / 0.11, 2.0))) * worn;
    colour *= 1.0 - 0.42 * rut + 0.16 * ridge;
#endif
    var normal = normalize(n + vec3(tilt.x, 0.0, -tilt.y) * 0.9);

    // rock faces from the side
    let ragged = value_noise(p.xz * 1.7 + p.y) - 0.5;
    let rock = smoothstep(ground.cliff.z, ground.cliff.w, n.y + ragged * 0.16);
    if rock > 0.004 {
        let s = ground.cliff.x;
        // Seen along the three axes; what looks away from all of them takes a little of each.
        var side = pow(abs(n), vec3(5.0));
        side = max(side / (side.x + side.y + side.z) - 0.03, vec3(0.0));
        side /= side.x + side.y + side.z;
        var face = vec3(0.0);
        var bump = vec3(0.0);
        if side.x > 0.0 {
            let l = layer(CLIFF, vec2(p.z, -p.y) * s, vec2(dx.z, -dx.y) * s, vec2(dy.z, -dy.y) * s);
            face += l.colour * side.x;
            bump += vec3(0.0, l.tilt.y, l.tilt.x) * side.x;
        }
        if side.y > 0.0 {
            let l = layer(CLIFF, p.xz * s + 0.71, dx.xz * s, dy.xz * s);
            face += l.colour * side.y;
            bump += vec3(l.tilt.x, 0.0, -l.tilt.y) * side.y;
        }
        if side.z > 0.0 {
            let l = layer(CLIFF, vec2(p.x, -p.y) * s + 0.37, vec2(dx.x, -dx.y) * s, vec2(dy.x, -dy.y) * s);
            face += l.colour * side.z;
            bump += vec3(l.tilt.x, l.tilt.y, 0.0) * side.z;
        }
        // Worn edges are pale, clefts keep the dirt.
        face *= (0.82 + 0.36 * value_noise(p.xz * 0.4 + 9.0)) * mix(0.55, 1.08, occlusion);
        colour = mix(colour, face, rock);
        normal = normalize(mix(normal, normalize(n + bump * 0.9), rock));
        rough = mix(rough, ground.cliff.y, rock);
    }

    // beds and shores
    let depth = ground.wet.w - p.y;
    let damp = smoothstep(-0.22, 0.02, depth);
    colour *= mix(1.0, 0.55, damp);
    rough = mix(rough, 0.35, damp * (1.0 - rock));
    colour = mix(colour, ground.wet.rgb, smoothstep(0.0, 1.3, depth) * 0.75);

    pbr.material.base_color = vec4(colour, 1.0);
    pbr.material.perceptual_roughness = clamp(rough, 0.2, 1.0);
    pbr.material.reflectance = vec3(0.35);
    pbr.diffuse_occlusion = vec3(occlusion);
    pbr.N = normal;
    let heated = smoothstep(-0.12, 0.30, depth) * ground.glow.rgb * (0.12 + colour);
    return vec4(veil(light(pbr) + heated, p), 1.0);
}
