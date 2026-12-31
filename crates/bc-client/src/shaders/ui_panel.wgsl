// The HUD's panels (`ui_panel.rs`), in the page's look (`docs/UI.md`): dark glass with fine
// scanlines and four corner ticks where a box would have its border (mode 0); or hazard stripes,
// for a caution (mode 1); or an arc of a ring round the sight (mode 2); or a bar (mode 3), each of lit
// segments. The corners can still be cut (the chamfer), for a plate that wants it.

#import bevy_ui::ui_vertex_output::UiVertexOutput

struct Panel {
    // Linear colours, alpha straight: the glass, and its ticks (the stripes' two colours).
    fill: vec4<f32>,
    edge: vec4<f32>,
    // x: chamfer (px); y: mode (0 glass, 1 stripes, 2 an arc, 3 a dial, 4 a bar); z: the ticks'
    // width (px); w: their length (px). (An arc's and a gauge's are their own: below.)
    params: vec4<f32>,
    // An arc's: x which way it fills (1 clockwise, -1 back), z its segments, w half its span.
    more: vec4<f32>,
    // The band under an arc.
    alert: vec4<f32>,
};

@group(1) @binding(0) var<uniform> panel: Panel;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let s = in.size;
    let p = in.uv * s;
    let c = panel.params.x;
    // Distance inside the outline (px): the four sides, and the cut top-right and bottom-left corners.
    let sides = min(min(p.x, s.x - p.x), min(p.y, s.y - p.y));
    var inside = sides;
    if (c > 0.0) {
        let top_right = (p.y - (p.x - (s.x - c))) * 0.7071;
        let bottom_left = ((s.y - p.y) - (c - p.x)) * 0.7071;
        inside = min(sides, min(top_right, bottom_left));
    }
    let cover = clamp(inside + 0.5, 0.0, 1.0);
    if (panel.params.y > 2.5) {
        // A bar (mode 3): z segments left to right, each with a gap after it a fifth of its width.
        let n = panel.params.z;
        let w = s.x / n;
        let k = floor(p.x / w);
        let gap = max(1.0, w * 0.2);
        let on = step(p.x - k * w, w - gap);
        let col = select(panel.edge, panel.fill, (k + 0.5) / n < panel.params.x);
        return vec4(col.rgb, col.a * on);
    }
    if (panel.params.y > 1.5) {
        // An arc (mode 2, `sight.rs`): `half` either side of the angle z round the node's middle, w px
        // thick, its segments lit in `fill` up to x of it and the rest a track in `edge`, over a dark
        // band a little wider.
        let d = p - s * 0.5;
        let th = panel.params.w;
        let half = panel.more.w;
        let radius = min(s.x, s.y) * 0.5 - th * 0.5 - 4.0;
        var a = atan2(d.y, d.x) - panel.params.z;
        a = a - 6.2831853 * round(a / 6.2831853);
        let u = (half + a * panel.more.x) / (2.0 * half);
        let off = abs(length(d) - radius) - th * 0.5;
        let on_ring = clamp(0.5 - off, 0.0, 1.0);
        let in_span = step(0.0, u) * step(u, 1.0);
        let gap = step(fract(u * panel.more.z), 0.82);
        let arc = select(panel.edge, panel.fill, u <= panel.params.x);
        let line = arc.a * on_ring * in_span * gap;
        // The band goes with the arc: a dim ring's is faint.
        let band = panel.alert.a * panel.fill.a * clamp(3.5 - off, 0.0, 1.0) * in_span;
        let alpha = line + band * (1.0 - line);
        return vec4(mix(panel.alert.rgb, arc.rgb, line / max(alpha, 1e-4)), alpha);
    }
    if (panel.params.y > 0.5) {
        let k = fract((p.x + p.y) / 22.0);
        let col = select(panel.fill, panel.edge, k < 0.5);
        return vec4(col.rgb, col.a * cover);
    }
    // The glass, a scanline every third pixel (the page's `--scan`).
    var col = panel.fill;
    let line = 1.0 - step(1.0, fract(p.y / 3.0) * 3.0);
    col = vec4(col.rgb + vec3(0.012, 0.020, 0.028) * line, col.a);
    // The ticks: the outermost `w` px of the outline, within `len` px of a corner.
    let w = panel.params.z;
    let len = panel.params.w;
    let near_x = min(p.x, s.x - p.x) < len;
    let near_y = min(p.y, s.y - p.y) < len;
    let on_x_edge = min(p.y, s.y - p.y) < w && near_x;
    let on_y_edge = min(p.x, s.x - p.x) < w && near_y;
    if (on_x_edge || on_y_edge) {
        col = panel.edge;
    }
    return vec4(col.rgb, col.a * cover);
}
