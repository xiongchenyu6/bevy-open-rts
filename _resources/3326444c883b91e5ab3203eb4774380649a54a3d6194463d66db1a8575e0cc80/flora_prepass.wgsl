// Shadows of the cut-out cards.
#import bevy_pbr::prepass_io::{FragmentOutput, VertexOutput}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var cards: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var cards_sampler: sampler;

fn cut(uv: vec2<f32>) {
    if textureSampleLevel(cards, cards_sampler, uv, 1.0).a < 0.4 { discard; }
}

#ifdef PREPASS_FRAGMENT
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    cut(in.uv);
    var out: FragmentOutput;
#ifdef NORMAL_PREPASS
    out.normal = vec4(in.world_normal * 0.5 + vec3(0.5), 1.0);
#endif
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.frag_depth = in.unclipped_depth;
#endif
    return out;
}
#else
@fragment
fn fragment(in: VertexOutput) {
    cut(in.uv);
}
#endif
