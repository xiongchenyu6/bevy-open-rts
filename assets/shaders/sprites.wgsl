// Smoke, fire, sparks and marks. Every quad takes its place, size and paint from `sprites`.
// All colours go out multiplied with their opacity, so light adds up and smoke covers.
#import bevy_pbr::{
    mesh_view_bindings::{globals, lights, view},
    view_transformations::position_world_to_clip,
}
#import "shaders/world.wgsl"::{hash21, seen, value_noise, world}

struct Sprite {
    centre: vec4<f32>,  // middle; height of the ground below, or radius of the corners of a ring
    right: vec4<f32>,   // half of the width; frame of a film, or minus the number of a shape
    up: vec4<f32>,      // half of the height; heat of a film, or a measure of the shape
    colour: vec4<f32>,
}

// Three films on one sheet, all three channels as square roots: sunlight on the smoke, heat, how much it hides.
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var films: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var film_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<storage, read> sprites: array<Sprite>;
// x: 0 on the ground, 1 in the air, 2 above everything
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> layer: vec4<f32>;

const GLOW: i32 = 1;
const SPARK: i32 = 2;
const WAVE: i32 = 3;
const BEAM: i32 = 4;
const CHIP: i32 = 5;
const DART: i32 = 6;
const SCORCH: i32 = 7;
const TREAD: i32 = 8;
const RING: i32 = 9;
const BAR: i32 = 10;
const DOME: i32 = 11;
const DISC: i32 = 12;
const ARROW: i32 = 13;
const STAR: i32 = 14;
const CANOPY: i32 = 15;
const DASH: i32 = 16;
const TONGUE: i32 = 17;

struct Painted {
    @builtin(position) position: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) world_position: vec3<f32>,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    @location(3) @interpolate(flat) paint: vec2<f32>,
    @location(4) @interpolate(flat) half_size: vec2<f32>,
    @location(5) @interpolate(flat) ground: f32,
}

@vertex
fn vertex(@location(0) place: vec3<f32>) -> Painted {
    let sprite = sprites[u32(place.z)];
    let corner = place.xy;
    let at = sprite.centre.xyz + sprite.right.xyz * corner.x + sprite.up.xyz * corner.y;
    var out: Painted;
    out.position = position_world_to_clip(at);
    if layer.x < 1.5 && sprite.colour.a != 0.0 {
        // Smoke lies in front of the body it comes from, marks on top of the ground.
        let nearer = select(length(sprite.up.xyz) * 0.6, 0.18, layer.x < 0.5);
        let pulled = position_world_to_clip(at + normalize(view.world_position - at) * nearer);
        out.position.z = pulled.z / pulled.w * out.position.w;
    }
    out.corner = corner;
    out.world_position = at;
    out.colour = sprite.colour;
    out.paint = vec2(sprite.right.w, sprite.up.w);
    out.half_size = vec2(length(sprite.right.xyz), length(sprite.up.xyz));
    out.ground = sprite.centre.w;
    return out;
}

fn frame_uv(frame: f32, corner: vec2<f32>) -> vec2<f32> {
    let inside = vec2(corner.x, -corner.y) * 0.496 + 0.5;
    if frame < 31.5 {
        return (vec2(frame % 8.0, floor(frame / 8.0)) + inside) * 256.0 / 2048.0;
    }
    let small = frame - 32.0;
    return (vec2(small % 10.0, floor(small / 10.0)) + inside) * 192.0 / 2048.0 + vec2(0.0, 0.5);
}

fn film(frame: f32, corner: vec2<f32>) -> vec3<f32> {
    let first = floor(frame);
    // The flames go round, the others end.
    let next = select(first + 1.0, 64.0, first > 78.5);
    let a = frame_uv(first, corner);
    let b = frame_uv(next, corner);
    let t = mix(textureSampleLevel(films, film_sampler, a, 0.0).rgb, textureSampleLevel(films, film_sampler, b, 0.0).rgb, fract(frame));
    return t * t;
}

// Colours of glowing gas. The hottest is yellow: white would wash out everything around it.
fn fire(heat: f32) -> vec3<f32> {
    let hot = max(heat, 0.0);
    let h = hot / (1.0 + 0.45 * hot);
    return vec3(3.4 * h, 1.55 * h * h, 0.42 * h * h * h) + vec3(0.25, 0.02, 0.0) * min(h * 6.0, 1.0) * h;
}

// One inside, zero outside, over the width of a pixel.
fn soft(distance: f32, pixel: f32) -> f32 {
    return clamp(0.5 - distance / pixel, 0.0, 1.0);
}

@fragment
fn fragment(in: Painted) -> @location(0) vec4<f32> {
    let p = in.corner;
    let r = length(p);
    let tint = in.colour.rgb;
    let strength = in.colour.a;
    let measure = in.paint.y;
    let shape = i32(round(-in.paint.x));
    // A pixel as a share of the quad and in metres. Browsers want this before the first branch.
    let unit = max(fwidth(p), vec2(1e-5));
    let share = max(unit.x, unit.y);
    let metre = max(unit.x * in.half_size.x, unit.y * in.half_size.y);
    var shown = 1.0;
    if layer.x < 1.5 { shown = seen(in.world_position).x; }

    if in.paint.x >= 0.0 {
        let gas = film(in.paint.x, p);
        let above = smoothstep(0.0, 0.45 * in.half_size.y, in.world_position.y - in.ground + 0.1 * in.half_size.y);
        let dense = gas.b * strength * above * shown;
        let sun = lights.directional_lights[0].color.rgb * view.exposure * 0.30;
        let sky = mix(world.bounce.rgb, world.sky.rgb, 0.65) * view.exposure;
        let lit = tint * (sun * gas.r + sky * gas.b * 0.8) * strength * above * shown;
        return vec4(lit + fire(gas.g * measure) * strength * mix(above, 1.0, 0.6) * shown, dense);
    }

    switch shape {
        case GLOW: {
            let soft_disc = pow(max(1.0 - r, 0.0), 2.0) + 1.6 * exp(-r * r * 26.0) * measure;
            return vec4(tint * strength * soft_disc * shown, 0.0);
        }
        case STAR: {
            // The flash of a gun: a hot middle and a few ragged tongues.
            let a = atan2(p.y, p.x);
            let tongue = 0.42 + 0.58 * pow(abs(sin(a * 2.5 + measure * 6.3)), 3.0);
            let body = smoothstep(tongue, tongue * 0.25, r);
            return vec4(tint * strength * (body * body * 1.4 + 1.5 * exp(-r * r * 18.0)) * shown, 0.0);
        }
        case TONGUE: {
            // One flame of a fire: broad at the foot, torn at the tip, its pattern always rising.
            let y = p.y * 0.5 + 0.5;
            let rise = globals.time * 1.5 + measure * 61.0;
            let sway = (value_noise(vec2(measure * 23.0, y * 2.2 - rise)) - 0.5) * 1.2 * y
                + (value_noise(vec2(measure * 71.0 + p.x * 1.5, y * 5.0 - rise * 2.4)) - 0.5) * 0.45;
            let x = p.x + sway;
            let wide = 0.92 * sqrt(min(y * 3.2, 1.0)) * pow(max(1.0 - y, 0.0), 0.62) + 1e-3;
            let torn = value_noise(vec2(x * 2.2 + measure * 47.0, y * 1.8 - rise * 1.6)) * 0.6
                + value_noise(vec2(x * 5.2 + measure * 11.0, y * 4.0 - rise * 3.0)) * 0.4;
            let cut = 1.0 - abs(x) / wide - (1.0 - torn) * (0.35 + 1.25 * y);
            let body = smoothstep(-0.12, 0.45, cut) * smoothstep(1.0, 0.8, abs(p.x));
            let heat = body * (0.3 + 1.25 * clamp(cut + 0.1, 0.0, 1.0)) * (1.2 - 0.75 * y);
            return vec4(fire(heat * tint.x), body * 0.45) * strength * shown;
        }
        case SPARK: {
            let along = p.y * 0.5 + 0.5;
            let body = pow(max(1.0 - abs(p.x), 0.0), 2.0) * along * along * smoothstep(1.0, 0.86, along);
            return vec4(tint * strength * body * shown, 0.0);
        }
        case WAVE: {
            let edge = abs(r - 1.0 + measure) / measure;
            let body = pow(max(1.0 - edge, 0.0), 1.5) * step(r, 1.0);
            return vec4(tint * strength * body * shown, 0.0);
        }
        case BEAM: {
            let across = abs(p.x);
            let flicker = 0.85 + 0.15 * sin(globals.time * 90.0 + p.y * 40.0);
            let ends = smoothstep(1.0, 0.97, abs(p.y));
            let body = exp(-across * across * 60.0) * 2.4 + pow(max(1.0 - across, 0.0), 3.0) * 0.55;
            let core = exp(-across * across * 160.0) * 2.0 * measure;
            return vec4((tint * body + vec3(core)) * strength * flicker * ends * shown, 0.0);
        }
        case CHIP: {
            // A splinter: a rough polygon with a lighter upper edge.
            let a = atan2(p.y, p.x);
            let corner = 0.62 + 0.36 * hash21(vec2(floor(a * 0.9549 + 3.0), measure * 91.0));
            let body = soft(r - corner, share);
            let sun = lights.directional_lights[0].color.rgb * view.exposure * 0.2;
            let sky = world.sky.rgb * view.exposure;
            let lit = tint * (sun * (0.55 + 0.45 * p.y) + sky);
            return vec4(lit * body, body) * strength * shown;
        }
        case DART: {
            // A shell or rocket from the side: round body, pointed at the upper end.
            let wide = 0.86 * sqrt(clamp((1.0 - p.y) * 1.9, 0.0, 1.0));
            let body = soft(abs(p.x) - wide, unit.x) * step(-1.0, p.y);
            let round = sqrt(max(1.0 - p.x * p.x / max(wide * wide, 0.01), 0.0));
            let sun = lights.directional_lights[0].color.rgb * view.exposure * 0.22;
            let lit = tint * (sun * (0.35 + 0.65 * round) + world.sky.rgb * view.exposure);
            return vec4(lit * body, body) * strength * shown;
        }
        case SCORCH: {
            let q = in.world_position.xz;
            let ragged = value_noise(q * 2.3 + measure * 40.0) * 0.55 + value_noise(q * 6.1 + measure * 17.0) * 0.3;
            // Soot is thrown outwards in streaks from the middle.
            let way = p / max(r, 1e-3);
            let streak = value_noise(way * (2.6 + r * 0.5) + vec2(measure * 31.0, measure * 57.0)) - 0.5;
            let burnt = smoothstep(1.0, 0.15, r + (ragged - 0.42) * 0.9 + streak * 0.55 * smoothstep(0.15, 0.7, r));
            let ash = smoothstep(0.45, 0.95, value_noise(q * 9.0)) * 0.05 * smoothstep(0.6, 0.1, r);
            let cover = burnt * (0.72 + 0.28 * value_noise(q * 4.3 + 7.0)) * strength * shown;
            return vec4((tint + ash) * cover, cover);
        }
        case TREAD: {
            // Prints of the plates; `measure` is the way along the belt at the lower edge.
            let way = measure + (p.y * 0.5 + 0.5) * in.half_size.y * 2.0;
            let plate = smoothstep(0.2, 0.8, abs(fract(way / 0.17) - 0.5) * 2.0);
            let sides = smoothstep(1.0, 0.6, abs(p.x));
            let worn = 0.45 + 0.55 * smoothstep(0.2, 0.7, value_noise(in.world_position.xz * 1.3));
            let cover = sides * mix(0.62, 1.0, plate) * worn * strength * shown;
            return vec4(tint * cover, cover);
        }
        case RING: {
            // A line of `measure` metres around a box with round corners, with a soft light inside.
            // Around a square the corners are strong and the sides faint.
            let round = in.ground;
            let q = abs(p) * in.half_size - in.half_size + round;
            let edge = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - round + measure;
            let is_square = step(round, 0.5 * in.half_size.x);
            let corner = mix(1.0, 0.4 + 0.6 * smoothstep(0.52, 0.60, min(abs(p.x), abs(p.y))), is_square);
            let line = soft(abs(edge) - measure * 0.5, metre) * corner;
            let glow = min(0.45 * in.half_size.x, 0.5);
            let inside = smoothstep(-glow, 0.0, edge) * step(edge, 0.0) * 0.28 * corner;
            let cover = max(line, inside) * strength;
            return vec4(tint * cover, cover * 0.85);
        }
        case BAR: {
            // Health: `measure` is the share that is left, in fields of equal size.
            let q = p * in.half_size;
            let edge = unit.y * in.half_size.y * 1.2;
            let frame = soft(max(abs(q.x) - in.half_size.x, abs(q.y) - in.half_size.y), metre);
            let inner = soft(max(abs(q.x) - in.half_size.x + edge, abs(q.y) - in.half_size.y + edge), metre);
            let full = step(p.x * 0.5 + 0.5, measure);
            let shine = 0.80 + 0.35 * p.y;
            let filled = mix(vec3(0.05, 0.055, 0.06), tint * shine, full);
            let colour = mix(vec3(0.004), filled, inner);
            return vec4(colour * frame, frame * mix(0.92, 1.0, inner * full)) * strength;
        }
        case DOME: {
            // A shell of energy: bright at the rim, with a grid that runs over it.
            let q = in.world_position.xz * 1.6 + vec2(0.0, globals.time * 0.35);
            let cells = abs(fract(q) - 0.5);
            let grid = smoothstep(0.43, 0.49, max(cells.x, cells.y));
            let rim = pow(clamp(r, 0.0, 1.0), 5.0);
            let body = soft(r - 1.0, share) * (rim * 1.3 + grid * (0.10 + 0.4 * rim) + 0.05);
            return vec4(tint * strength * body * shown, 0.0);
        }
        case DISC: {
            // An area on the ground: a line around it and stripes inside.
            let metres = r * in.half_size.x;
            let line = soft(abs(metres - in.half_size.x + 0.06) - 0.05, metre);
            let q = in.world_position.xz;
            let stripes = smoothstep(0.35, 0.65, abs(fract((q.x + q.y) * 0.45 - globals.time * 0.12) * 2.0 - 1.0));
            let inside = soft(metres - in.half_size.x + 0.05, metre) * (0.05 + 0.10 * stripes) * measure;
            let cover = max(line, inside) * strength;
            return vec4(tint * cover, cover * 0.7);
        }
        case ARROW: {
            // Two chevrons that point to the upper edge.
            let y = p.y + abs(p.x) * 0.9;
            let first = soft(abs(y - 0.72) - 0.17, share * 1.5) * step(abs(p.x), 0.8);
            let second = soft(abs(y - 0.12) - 0.17, share * 1.5) * step(abs(p.x), 0.8) * 0.65;
            let cover = max(first, second) * strength;
            return vec4(tint * cover, cover);
        }
        case DASH: {
            let q = abs(p) * in.half_size;
            let cover = soft(length(vec2(q.x, max(q.y - in.half_size.y + in.half_size.x, 0.0))) - in.half_size.x * 0.9, metre) * strength;
            return vec4(tint * cover, cover * 0.8);
        }
        case CANOPY: {
            // The dome of a parachute above its lines.
            let dome = soft(length(vec2(p.x, max(p.y - 0.1, 0.0) * 1.15 + min(p.y - 0.1, 0.0) * 5.0)) - 0.98, share);
            let folds = 0.72 + 0.28 * abs(sin(p.x * 9.4));
            let lines = soft(abs(abs(p.x) - (p.y + 1.0) * 0.72) - 0.02, share) * step(p.y, 0.1) * 0.8;
            let sun = lights.directional_lights[0].color.rgb * view.exposure * 0.24;
            let lit = tint * folds * (sun * (0.55 + 0.45 * p.y) + world.sky.rgb * view.exposure);
            let cover = max(dome, lines);
            return vec4(mix(vec3(0.05) * lines, lit * dome, dome), cover) * strength * shown;
        }
        default: {
            return vec4(0.0);
        }
    }
}
