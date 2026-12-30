// Trees, shrubs and grass: cut-out cards that move in the wind. Vertex colour: shade, and how much the wind moves the point.
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_functions,
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_vertex_output,
    view_transformations::position_world_to_clip,
}
#import "shaders/world.wgsl"::{hash21, light, value_noise, veil}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var cards: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var cards_sampler: sampler;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(v.position, 1.0));
    let t = globals.time;
    let root = world_from_local[3].xyz;
    let gust = value_noise(root.xz * 0.12 - vec2(t * 0.45, t * 0.3));
    let shiver = sin(t * 3.1 + p.x * 4.0 + p.z * 3.0) * 0.012;
    let bend = v.color.a * (gust * 0.13 + shiver);
    p.x += bend;
    p.z += bend * 0.6;
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, v.instance_index);
    out.uv = v.uv;
    // every plant has its own tint
    let own = hash21(root.xz * 3.7);
    out.color = vec4(v.color.rgb * mix(vec3(0.82, 0.86, 0.80), vec3(1.12, 1.06, 0.94), own), 1.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let card = textureSampleBias(cards, cards_sampler, in.uv, -0.4);
    let alpha = clamp((card.a - 0.45) / max(fwidth(card.a), 0.001) + 0.5, 0.0, 1.0);
    if alpha < 0.02 { discard; }
    var pbr = pbr_input_from_vertex_output(in, true, false);
    let leaf = mix(vec3(dot(card.rgb, vec3(0.2126, 0.7152, 0.0722))), card.rgb, 0.78) * 0.80;
    pbr.material.base_color = vec4(leaf * in.color.rgb, 1.0);
    pbr.material.perceptual_roughness = 0.85;
    pbr.material.reflectance = vec3(0.25);
    pbr.diffuse_occlusion = vec3(in.color.r);
    pbr.N = normalize(in.world_normal);
    return vec4(veil(light(pbr), in.world_position.xyz), alpha);
}
