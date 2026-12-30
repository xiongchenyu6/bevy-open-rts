// Units, buildings and things on the battlefield. One draw call per model: every figure has its own
// pose and state in `figures`, the vertex shader moves the parts.
#import bevy_pbr::{
    mesh_bindings::mesh,
    mesh_functions,
    mesh_view_bindings::{globals, view},
    pbr_functions,
    pbr_types,
    view_transformations::position_world_to_clip,
}
#ifndef PREPASS_PIPELINE
#import "shaders/world.wgsl"::{light, veil, world}
#endif

struct Part {
    pivot: vec3<f32>,
    kind: u32,
    axis: vec3<f32>,
    parent: i32,
    value: f32,
}

struct Figure {
    team: vec4<f32>,    // colour of the owner; light on the outline
    aim: vec4<f32>,     // turret, gun, recoil, seconds of work
    drive: vec4<f32>,   // way of the left side, of the right side, steering, walking cycles; for soldiers the rows of two pictures and the share of the second
    state: vec4<f32>,   // open, damage, flash of a hit, built
    fate: vec4<f32>,    // burnt (1 hot, 2 cold), charge, own number, plan (1 allowed, 2 not allowed)
    shape: vec4<f32>,   // height, style of construction, pieces (1 only the turret, 2 without it), how far it has fallen to pieces
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var paint_map: texture_2d<f32>;    // paint, team colour
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var paint_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var surface_map: texture_2d<f32>;  // roughness, metal, shade, glow
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<storage, read> rules: array<vec4<f32>>;  // three rows for each part, or bones
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<storage, read> figures: array<Figure>;

const TAU: f32 = 6.2831853;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) part: vec4<u32>,   // part; 1 belt, 2 mirrored half, 4 outer edge of the belt, 8 soldier; way along the belt in mm
}

struct Seen {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) rest: vec3<f32>,
    @location(4) belt: vec3<f32>,
    @location(5) @interpolate(flat) slot: u32,
    @location(6) @interpolate(flat) flags: u32,
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    @location(7) unclipped_depth: f32,
#endif
}

struct Posed {
    position: vec3<f32>,
    normal: vec3<f32>,
}

fn turned(v: vec3<f32>, axis: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return v * c + cross(axis, v) * s + axis * dot(axis, v) * (1.0 - c);
}

fn part_at(index: i32) -> Part {
    let a = rules[index * 3];
    let b = rules[index * 3 + 1];
    return Part(a.xyz, u32(a.w), b.xyz, i32(b.w), rules[index * 3 + 2].x);
}

fn turned_by(v: vec3<f32>, q: vec4<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// Soldiers: every corner hangs on two bones. The first row holds the waist, about which the bones from its fourth number on are
// lifted with the weapon; then come turn and shift of each bone. The same rules as `Bones::place` in src/bones.rs.
fn boned(position: vec3<f32>, normal: vec3<f32>, bones: u32, share: f32, figure: Figure) -> Posed {
    var out = Posed(vec3(0.0), vec3(0.0));
    let waist = rules[0];
    let kick = figure.aim.z;
    for (var i = 0u; i < 2u; i++) {
        let bone = (bones >> (8u * i)) & 255u;
        let weight = select(1.0 - share, share, i == 0u);
        let first = u32(figure.drive.x) + bone * 2u;
        let second = u32(figure.drive.y) + bone * 2u;
        let a = rules[first];
        let b = rules[second];
        let turn = normalize(mix(a, select(-b, b, dot(a, b) >= 0.0), figure.drive.z));
        var p = turned_by(position, turn) + mix(rules[first + 1u].xyz, rules[second + 1u].xyz, figure.drive.z);
        var n = turned_by(normal, turn);
        if f32(bone) >= waist.w {
            let lift = figure.aim.y + kick * 0.09;
            p = turned(p - waist.xyz, vec3(1.0, 0.0, 0.0), lift) + waist.xyz + vec3(0.0, 0.0, kick * 0.03);
            n = turned(n, vec3(1.0, 0.0, 0.0), lift);
        }
        out.position += p * weight;
        out.normal += n * weight;
    }
    return out;
}

// The same rules as `Part::motion` in src/model.rs and `own` in tools/art/motion.py.
fn pose_of(position: vec3<f32>, normal: vec3<f32>, first: u32, mirrored: bool, figure: Figure) -> Posed {
    var p = position;
    var n = normal;
    var next = i32(first);
    let work = figure.aim.w;
    for (var depth = 0; depth < 6 && next >= 0; depth++) {
        let part = part_at(next);
        next = part.parent;
        if part.kind == 0u { continue; }
        let side = select(1.0, -1.0, mirrored && abs(part.pivot.x) > 1e-4);
        let pivot = part.pivot * vec3(side, 1.0, 1.0);
        let way = select(figure.drive.y, figure.drive.x, pivot.x < 0.0);
        let phase = (figure.drive.w + part.value + select(0.0, 0.5, side < 0.0)) * TAU;
        let swing = 0.38397 * sin(phase);
        let bend = -0.66323 * max(cos(phase), 0.0);
        // The mirrored half moves as in a mirror.
        let mirror_axis = part.axis * vec3(side, 1.0, 1.0);
        var axis = part.axis;
        var angle = 0.0;
        var shift = vec3(0.0);
        p -= pivot;
        switch part.kind {
            case 1u: { angle = figure.aim.x; }
            case 2u: {
                angle = figure.aim.y;
                shift = turned(vec3(0.0, 0.0, figure.aim.z * part.value), axis, angle);
            }
            case 3u: { angle = -way / part.value; }
            case 4u: {
                p = turned(p, axis, -way / part.value);
                n = turned(n, axis, -way / part.value);
                axis = vec3(0.0, 1.0, 0.0);
                angle = figure.drive.z;
            }
            case 6u: { axis = mirror_axis; angle = side * TAU * fract(part.value * work); }
            case 7u: { angle = swing; }
            case 8u: { angle = bend; }
            case 9u: { angle = -swing - bend; }
            case 10u: { axis = mirror_axis; angle = side * radians(part.value) * sin(TAU * 0.35 * work); }
            case 11u: { shift = mirror_axis * part.value * (0.5 - 0.5 * cos(TAU * 0.8 * work)); }
            case 12u: {
                axis = mirror_axis;
                angle = side * radians(30.0) * work;
                shift = mirror_axis * part.value * sin(TAU * 0.25 * work);
            }
            case 13u: { shift = mirror_axis * part.value * figure.state.x; }
            case 14u: { axis = mirror_axis; angle = side * radians(part.value) * figure.state.x; }
            default: {}
        }
        p = turned(p, axis, angle) + pivot + shift;
        n = turned(n, axis, angle);
    }
    return Posed(p, n);
}

fn hash33(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}

// A building that comes down: its blocks tilt, slide apart and end in a heap.
fn crumbled(posed: Posed, amount: f32, own: f32) -> Posed {
    let size = 0.62;
    let block = floor(posed.position / size + own * 7.0);
    let middle = (block + 0.5 - own * 7.0) * size;
    let chance = hash33(block + 3.0);
    let axis = normalize(chance - 0.5 + vec3(0.001));
    let fall = clamp(amount * (1.5 - 0.5 * chance.x), 0.0, 1.0);
    var p = turned(posed.position - middle, axis, fall * (chance.y - 0.3) * 1.9);
    let heap = middle.y * 0.10 + 0.02 + chance.z * 0.16;
    var centre = middle;
    centre.y = mix(middle.y, heap, fall);
    centre += vec3(chance.x - 0.5, 0.0, chance.z - 0.5) * fall * (0.25 + middle.y * 0.5);
    return Posed(vec3(centre.x + p.x, max(centre.y + p.y * mix(1.0, 0.55, fall), 0.0), centre.z + p.z), turned(posed.normal, axis, fall * (chance.y - 0.3) * 1.9));
}

@vertex
fn vertex(v: Vertex) -> Seen {
    var out: Seen;
    let slot = mesh_functions::get_tag(v.instance_index);
    let figure = figures[slot];
    let first = v.part.x;
    let mirrored = (v.part.y & 2u) != 0u;
    let is_soldier = (v.part.y & 8u) != 0u;
    var posed: Posed;
    if is_soldier {
        posed = boned(v.position, v.normal, first, f32(v.part.z) / 65535.0, figure);
    } else {
        posed = pose_of(v.position, v.normal, first, mirrored, figure);
    }
    if figure.shape.w > 0.0 {
        posed = crumbled(posed, figure.shape.w, figure.fate.z);
    }
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
#ifdef PREPASS_PIPELINE
    // Only what is built throws a shadow.
    posed.position.y = min(posed.position.y, front_height(figure));
#endif
    let pieces = figure.shape.z;
    if pieces > 0.0 {
        // 1 on the turret and what it carries.
        let upper = rules[first * 3u + 2u].y;
        if (pieces == 1.0) != (upper == 1.0) {
            posed.position = vec3(0.0);
        }
    }
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(posed.position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(posed.normal, v.instance_index);
    out.uv = v.uv;
    out.rest = select(vec3(v.position.x, posed.position.y, v.position.z), v.position, is_soldier);
    let way = select(figure.drive.y, figure.drive.x, posed.position.x < 0.0);
    out.belt = vec3(f32(v.part.z) * 0.001 - way, f32((v.part.y >> 2u) & 1u), f32(v.part.y & 1u));
    out.slot = slot;
    out.flags = mesh[v.instance_index].flags;
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
#endif
    return out;
}

// How far up a building under construction has grown.
fn front_height(figure: Figure) -> f32 {
    return select(mix(-0.05, figure.shape.x + 0.3, figure.state.w), 1000.0, figure.state.w >= 1.0);
}

#ifdef PREPASS_PIPELINE

#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
@fragment
fn fragment(in: Seen) -> @builtin(frag_depth) f32 {
    return in.unclipped_depth;
}
#else
@fragment
fn fragment(in: Seen) {}
#endif

#else

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let low = mix(
        mix(hash31(i), hash31(i + vec3(1.0, 0.0, 0.0)), u.x),
        mix(hash31(i + vec3(0.0, 1.0, 0.0)), hash31(i + vec3(1.0, 1.0, 0.0)), u.x), u.y);
    let high = mix(
        mix(hash31(i + vec3(0.0, 0.0, 1.0)), hash31(i + vec3(1.0, 0.0, 1.0)), u.x),
        mix(hash31(i + vec3(0.0, 1.0, 1.0)), hash31(i + vec3(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(low, high, u.z);
}

// The colour of the owner as paint on steel: darker and less pure than on a screen.
fn livery(team: vec3<f32>) -> vec3<f32> {
    let grey = dot(team, vec3(0.3, 0.5, 0.2));
    return mix(vec3(grey), team, 0.86) * 0.58;
}

// Colour of the energy a faction builds with.
fn craft(style: f32) -> vec3<f32> {
    if style < 0.5 { return vec3(0.16, 0.62, 1.0); }
    if style < 1.5 { return vec3(1.0, 0.30, 0.04); }
    return vec3(0.08, 1.0, 0.70);
}

@fragment
fn fragment(in: Seen) -> @location(0) vec4<f32> {
    let figure = figures[in.slot];
    let paint = textureSampleBias(paint_map, paint_sampler, in.uv, -0.4);
    let surface = textureSampleBias(surface_map, paint_sampler, in.uv, -0.4);
    let line_width = fwidth(in.rest.y);
    var pbr = pbr_types::pbr_input_new();
    pbr.flags = in.flags;
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.world_normal = normalize(in.world_normal);
    pbr.N = pbr.world_normal;
    pbr.V = pbr_functions::calculate_view(in.world_position, false);
    let rim = pow(1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0), 2.5);

    let plan = figure.fate.w;
    if plan > 0.0 {
        let hue = select(vec3(1.0, 0.10, 0.06), vec3(0.12, 0.85, 1.0), plan < 1.5);
        let line = smoothstep(0.72, 0.95, abs(fract(in.rest.y * 7.0 - globals.time * 0.5) * 2.0 - 1.0));
        let solid = dot(paint.rgb, vec3(0.3, 0.5, 0.2));
        return vec4(hue * (0.35 + 0.9 * solid + 1.6 * rim + 0.7 * line), 0.30 + 0.45 * rim + 0.22 * line);
    }

    let own = figure.fate.z;
    let rough_noise = noise3(in.rest * 2.3 + own * 91.0) * 0.62 + noise3(in.rest * 6.7 + own * 37.0) * 0.38;
    var glow_from_below = vec3(0.0);
    if figure.state.w < 1.0 {
        let style = figure.shape.y;
        let ragged = select(0.05, 0.55, style > 1.5) * (rough_noise - 0.5);
        let above = in.rest.y - front_height(figure) + ragged;
        let hue = craft(style);
        if above > 0.0 {
            // The part that is still to come: thin lines of light. On a level face a line would be the whole face.
            let level = abs(fract(in.rest.y * 4.0 - globals.time * 0.25) - 0.5) * 0.25;
            let is_line = level < max(line_width * 0.9, 0.006) && abs(pbr.N.y) < 0.95;
            if !is_line && rim < 0.55 { discard; }
            return vec4(veil(hue * (0.45 + 1.1 * rim), in.world_position.xyz), 1.0);
        }
        let depth = select(9.0, 2.2, style > 0.5 && style < 1.5);
        glow_from_below = hue * (exp(above * depth) * 2.4 + exp(above * 60.0) * 6.0);
    }

    var colour = paint.rgb * mix(vec3(1.0), livery(figure.team.rgb), paint.a);
    var roughness = surface.r;
    var metal = surface.g;
    var shade = surface.b;
    // Weather: faded patches, dirt that has run down the walls, dust from the ground.
    let level_face = smoothstep(0.35, 0.95, pbr.N.y);
    let run = noise3(vec3(in.rest.x * 5.3, in.rest.y * 0.8, in.rest.z * 5.3) + own * 17.0);
    let dirt = 0.34 * smoothstep(0.45, 0.85, run) * (1.0 - level_face) + 0.24 * smoothstep(0.52, 0.80, rough_noise);
    colour *= (0.96 - dirt) * mix(0.72, 1.0, shade);
    let near_ground = smoothstep(0.62, 0.0, in.rest.y);
    let settled = world.dust.w * level_face * smoothstep(0.30, 0.72, rough_noise);
    let dusty = clamp(near_ground * near_ground * (0.35 + 0.7 * rough_noise) + settled, 0.0, 0.85) * (1.0 - surface.a);
    colour = mix(colour, world.dust.rgb, dusty);
    roughness = mix(roughness, 0.95, dusty);
    metal *= 1.0 - dusty;
    var glow = surface.a * (1.0 + 2.5 * figure.fate.y);

    if in.belt.z > 0.5 {
        // Plates of a tank track, with a gap between them and a groove along the middle.
        let plate = abs(fract(in.belt.x / 0.115) - 0.5) * 2.0;
        let raised = smoothstep(0.98, 0.72, plate);
        let across = abs(in.belt.y - 0.5) * 2.0;
        let pad = raised * smoothstep(0.03, 0.12, across) * smoothstep(1.0, 0.92, across);
        colour = mix(colour * 0.22, colour * 1.5 + 0.02, pad);
        shade *= mix(0.45, 1.0, pad);
        roughness = mix(0.95, roughness, pad);
    }

    let damage = figure.state.y;
    let burnt = figure.fate.x;
    // The living get patches of soot and keep the colour of their owner. Only wrecks are black all over.
    let patchy = smoothstep(0.80 - 0.30 * damage, 0.96 - 0.28 * damage, rough_noise) * smoothstep(0.05, 0.5, damage);
    let sooty = max(0.62 * patchy * (1.0 - 0.85 * paint.a), min(burnt, 1.0));
    let char = mix(vec3(0.018, 0.017, 0.016), vec3(0.092, 0.083, 0.075), smoothstep(0.42, 0.85, rough_noise));
    colour = mix(colour, char + colour * 0.10, 0.90 * sooty);
    // On what lies there for long dust settles.
    let old = clamp(burnt - 1.0, 0.0, 1.0);
    colour = mix(colour, world.dust.rgb * 0.75, old * level_face * (0.20 + 0.50 * rough_noise));
    roughness = mix(roughness, 0.92, sooty);
    metal *= 1.0 - 0.8 * sooty;
    glow *= 1.0 - sooty;
    // Coals that still glow in a fresh wreck.
    let coals = smoothstep(0.66, 0.80, noise3(in.rest * 12.0 + own * 13.0));
    let patches = smoothstep(0.48, 0.70, noise3(in.rest * 1.9 + own * 7.0));
    let heat = clamp(2.0 - burnt, 0.0, 1.0) * min(burnt, 1.0);
    let ember = coals * patches * sooty * heat * (0.6 + 0.4 * sin(globals.time * 4.0 + rough_noise * 40.0));

    pbr.material.base_color = vec4(colour, 1.0);
    pbr.material.perceptual_roughness = clamp(roughness, 0.08, 1.0);
    pbr.material.metallic = metal;
    pbr.material.reflectance = vec3(0.5);
    pbr.diffuse_occlusion = vec3(mix(1.0, shade, 0.85));
    var lit = light(pbr);
    lit += (paint.rgb * glow * 9000.0 + vec3(1.0, 0.24, 0.03) * ember * 5200.0) * view.exposure;
    lit += glow_from_below * 1800.0 * view.exposure;
    lit = mix(lit, vec3(1.0, 0.93, 0.80), 0.55 * figure.state.z);
    lit += figure.team.rgb * rim * figure.team.a * 1.2;
    return vec4(veil(lit, in.world_position.xyz), 1.0);
}

#endif
