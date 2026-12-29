// What falls or blows in a storm. Every quad has a random place in a box around the point the
// camera looks at; the box repeats, so the fall never ends and stands still in the world.
#import bevy_pbr::{
    mesh_view_bindings::{globals, view},
    view_transformations::position_world_to_clip,
}

// x: 0 sand, 1 rain, 2 snow, 3 ash; y: strength
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> fall: vec4<f32>;

struct Vertex {
    @location(0) place: vec3<f32>,
    @location(1) own: vec3<f32>,
    @location(2) corner: vec2<f32>,
}

struct Drop {
    @builtin(position) clip: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) colour: vec4<f32>,
}

const SIZE: vec3<f32> = vec3(48.0, 15.0, 40.0);

@vertex
fn vertex(v: Vertex) -> Drop {
    let t = globals.time;
    let kind = i32(fall.x + 0.5);
    let forward = -view.world_from_view[2].xyz;
    let focus = view.world_position + forward * (view.world_position.y / max(-forward.y, 0.1));
    let corner = vec3(focus.x, 0.3, focus.z) - vec3(0.5, 0.0, 0.5) * SIZE;

    var wind = vec3(15.0, -0.5, 3.5);
    var half_size = vec2(0.016, 0.55 + 0.5 * v.own.x);
    var colour = vec4(0.72, 0.50, 0.30, 0.20);
    var sway = 0.0;
    if kind == 1 {
        wind = vec3(3.6, -26.0, 1.5);
        half_size = vec2(0.012, 0.42);
        colour = vec4(0.55, 0.62, 0.70, 0.34);
    } else if kind == 2 {
        wind = vec3(3.2, -2.4, 0.9);
        half_size = vec2(0.020 + 0.022 * v.own.x);
        colour = vec4(0.86, 0.90, 0.96, 0.85);
        sway = 0.5;
    } else if kind == 3 {
        wind = vec3(1.7, -0.9, 0.5);
        half_size = vec2(0.018 + 0.030 * v.own.x);
        colour = vec4(0.05, 0.045, 0.045, 0.75);
        sway = 0.7;
        if v.own.z > 0.86 {
            wind = vec3(1.2, 1.3, 0.3);
            half_size *= 0.6;
            colour = vec4(vec3(2.6, 0.62, 0.09) * (0.6 + 0.4 * sin(t * 5.0 + v.own.x * 40.0)), 0.9);
        }
    }
    var at = v.place * SIZE + wind * t * (0.8 + 0.4 * v.own.y);
    at += sway * vec3(sin(t * 1.1 + v.own.x * 30.0), 0.0, cos(t * 0.8 + v.own.z * 30.0));
    at = corner + fract((at - corner) / SIZE) * SIZE;

    let along = select(view.world_from_view[1].xyz, normalize(wind), kind < 2);
    let side = normalize(cross(along, view.world_position - at));
    let shown = step(v.own.y, fall.y);
    let p = at + (side * v.corner.x * half_size.x + along * v.corner.y * half_size.y) * shown;

    var out: Drop;
    out.clip = position_world_to_clip(p);
    out.corner = v.corner;
    out.colour = colour;
    return out;
}

@fragment
fn fragment(in: Drop) -> @location(0) vec4<f32> {
    let streak = (1.0 - abs(in.corner.x)) * (1.0 - in.corner.y * in.corner.y);
    let flake = smoothstep(1.0, 0.35, length(in.corner));
    return vec4(in.colour.rgb, in.colour.a * select(flake, streak, fall.x < 1.5));
}
