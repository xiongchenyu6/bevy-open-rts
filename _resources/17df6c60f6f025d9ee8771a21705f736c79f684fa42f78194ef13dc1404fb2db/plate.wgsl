// The body of everything in the interface: a metal plate with cut corners and a bevelled rim.

#import bevy_ui::ui_vertex_output::UiVertexOutput

struct Plate {
    // Face at the upper and the lower edge.
    top: vec4<f32>,
    bottom: vec4<f32>,
    rim: vec4<f32>,
    // Light from inside; w is its strength.
    glow: vec4<f32>,
    // Corners cut off: top left, top right, bottom right, bottom left, in logical pixels.
    cuts: vec4<f32>,
    // Pressed in, width of the rim, brushed grain, physical pixels per logical one.
    shape: vec4<f32>,
}

@group(1) @binding(0) var<uniform> plate: Plate;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2(0.1031, 0.1137));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

// Distance to the outline, negative inside.
fn outline(p: vec2<f32>, half: vec2<f32>, cuts: vec4<f32>) -> f32 {
    let box = max(abs(p.x) - half.x, abs(p.y) - half.y);
    let right = p.x > 0.0;
    let cut = select(select(cuts.x, cuts.y, right), select(cuts.w, cuts.z, right), p.y > 0.0);
    let corner = (abs(p.x) - half.x + abs(p.y) - half.y + cut) * 0.70711;
    return max(box, corner);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let scale = max(plate.shape.w, 0.5);
    let size = in.size / scale;
    let p = (in.uv - 0.5) * size;
    let half = size * 0.5;
    let d = outline(p, half, plate.cuts);
    let pixel = 1.0 / scale;
    let cover = clamp(0.5 - d / pixel, 0.0, 1.0);
    if cover <= 0.0 {
        discard;
    }

    // Which way the bevel faces at this place.
    let e = 0.5;
    let slope = vec2(
        outline(p + vec2(e, 0.0), half, plate.cuts) - outline(p - vec2(e, 0.0), half, plate.cuts),
        outline(p + vec2(0.0, e), half, plate.cuts) - outline(p - vec2(0.0, e), half, plate.cuts),
    );
    let facing = slope / max(length(slope), 0.001);
    let pressed = plate.shape.x;
    let lit = dot(facing, normalize(vec2(-0.45, -1.0))) * (1.0 - 2.0 * pressed);

    let down = clamp(in.uv.y + pressed * 0.35, 0.0, 1.0);
    var face = mix(plate.top, plate.bottom, down);
    let grain = hash(vec2(floor(p.y * 1.4), floor(p.x * 0.045))) + hash(floor(p * 1.5)) * 0.6 - 0.8;
    face = vec4(face.rgb * (1.0 + grain * plate.shape.z), face.a);

    // Light from inside, strongest along the rim.
    let inner = exp(d / 9.0);
    face = vec4(face.rgb + plate.glow.rgb * plate.glow.w * (0.16 + 0.84 * inner), max(face.a, plate.glow.w * inner * 0.6));

    // The rim: bright on the side of the light, then a dark groove.
    let width = plate.shape.y;
    let on_rim = clamp((d + width) / pixel + 0.5, 0.0, 1.0);
    let in_groove = clamp((d + width + 1.2) / pixel + 0.5, 0.0, 1.0) - on_rim;
    let rim = plate.rim.rgb * (0.72 + 0.62 * lit);
    var colour = mix(face, vec4(face.rgb * 0.45, max(face.a, 0.8)), in_groove * 0.8 * step(0.01, width));
    colour = mix(colour, vec4(rim, plate.rim.a), on_rim * step(0.01, width));
    return vec4(colour.rgb, colour.a * cover);
}
