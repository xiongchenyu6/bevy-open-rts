// The part of a button that has still to wait: dark, and it goes away clockwise.

#import bevy_ui::ui_vertex_output::UiVertexOutput

// Share that is left, darkness.
@group(1) @binding(0) var<uniform> wait: vec4<f32>;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = in.uv - 0.5;
    let turn = fract(atan2(p.x, -p.y) / 6.2831853 + 1.0);
    let gone = 1.0 - wait.x;
    let hidden = smoothstep(gone - 0.004, gone + 0.004, turn);
    let hand = exp(-abs(turn - gone) * 60.0) * step(0.001, wait.x);
    return vec4(vec3(0.02, 0.03, 0.04) + vec3(0.9, 0.8, 0.5) * hand * hidden, hidden * wait.y + hand * hidden * 0.4);
}
