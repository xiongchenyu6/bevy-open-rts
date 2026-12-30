// What every surface of the battlefield shares: light from the sky, fog of war, the edge of the map.

#import bevy_pbr::{
    mesh_view_bindings::{globals, view},
    pbr_functions,
    pbr_types::PbrInput,
}

struct World {
    half: vec2<f32>,    // half of the playable rectangle
    wet: f32,           // rain on every surface
    clouds: f32,        // strength of cloud shadows
    sky: vec4<f32>,     // light from above
    bounce: vec4<f32>,  // light from the ground
    haze: vec4<f32>,    // what the land fades into beyond the map
    mist: vec4<f32>,    // colour of the air in a storm, and how much it hides
    dust: vec4<f32>,    // colour of what settles on things, and how much of it on level surfaces
}

@group(#{MATERIAL_BIND_GROUP}) @binding(20) var<storage, read> world: World;
// r: seen now, g: seen before
@group(#{MATERIAL_BIND_GROUP}) @binding(21) var fog_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(22) var fog_sampler: sampler;

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x),
        mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x),
        u.y,
    );
}

fn sky_seen(direction: vec3<f32>, roughness: f32) -> vec3<f32> {
    let up = direction.y;
    let above = mix(world.sky.rgb * 1.5, world.sky.rgb * 0.75, smoothstep(0.0, 0.9, up));
    let edge = 0.06 + 0.5 * roughness;
    return mix(world.bounce.rgb * 0.7, above, smoothstep(-edge, edge, up));
}

// Sun and lamps with shadows from Bevy, sky light and its reflection from the look of the map.
fn light(dry: PbrInput) -> vec3<f32> {
    var input = dry;
    let soaked = world.wet * smoothstep(0.2, 0.9, input.N.y);
    input.material.base_color = vec4(input.material.base_color.rgb * (1.0 - 0.38 * soaked), 1.0);
    input.material.perceptual_roughness = mix(input.material.perceptual_roughness, 0.22, 0.75 * soaked);
    let direct = pbr_functions::apply_pbr_lighting(input).rgb;
    let base = input.material.base_color.rgb;
    let metal = input.material.metallic;
    let rough = input.material.perceptual_roughness;
    let n = input.N;
    let facing = clamp(dot(n, input.V), 0.02, 1.0);
    let ambient = mix(world.bounce.rgb, world.sky.rgb, n.y * 0.5 + 0.5) * base * (1.0 - metal);
    let f0 = mix(vec3(0.04), base, metal);
    // Karis' fit of the environment BRDF
    let r = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
    let a004 = min(r.x * r.x, exp2(-9.28 * facing)) * r.x + r.y;
    let ab = vec2(-1.04, 1.04) * a004 + r.zw;
    let mirror = sky_seen(reflect(-input.V, n), rough) * (f0 * ab.x + ab.y);
    let drift = world.clouds
        * smoothstep(0.42, 0.72, value_noise(input.world_position.xz * 0.028 + globals.time * vec2(0.012, 0.007)));
    return direct * (1.0 - 0.42 * drift) + (ambient + mirror) * input.diffuse_occlusion * view.exposure;
}

fn seen(position: vec3<f32>) -> vec2<f32> {
    let uv = position.xz / (2.0 * world.half) + 0.5;
    return textureSampleLevel(fog_map, fog_sampler, uv, 0.0).rg;
}

// Fog of war, then the fade beyond the edge of the map.
fn veil(colour: vec3<f32>, position: vec3<f32>) -> vec3<f32> {
    let s = seen(position);
    let grey = dot(colour, vec3(0.2126, 0.7152, 0.0722));
    let remembered = mix(vec3(grey), colour, 0.45) * vec3(0.30, 0.34, 0.42);
    let unknown = vec3(0.004, 0.006, 0.010) + remembered * vec3(0.46, 0.48, 0.56);
    let q = abs(position.xz) - world.half;
    let outside = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0);
    let blown = position.xz * 0.075 - globals.time * vec2(0.62, 0.16);
    let gust = value_noise(blown) * 0.6 + value_noise(blown * 2.7 + 11.0) * 0.4;
    let clear = mix(colour, world.mist.rgb, world.mist.a * smoothstep(0.15, 0.75, gust));
    let shown = mix(mix(unknown, remembered, s.y), clear, s.x);
    let far = smoothstep(2.0, 24.0, outside);
    return mix(shown * (1.0 - 0.45 * smoothstep(0.0, 5.0, outside)), world.haze.rgb * mix(0.12, 1.0, s.y), far);
}
