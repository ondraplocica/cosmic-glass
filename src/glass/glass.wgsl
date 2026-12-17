// Liquid glass, ported from the liquid glass kit's FRAGMENT shader (engine.ts),
// github.com/bilalgursen/liquid-glass at eb79ea7, MIT. See NOTICE.
//
// One rounded body with a radius per corner. Lengths are design units: the
// shading is designed for a body 120 units tall at rest, so `unit` (device px
// per design unit) is its rest height / 120 × the scale factor. Positions are
// relative to the body's centre, +y down. The backdrop is a copy of the frame
// under the glass with its own mip chain, as the kit reads a mipped picture of
// the page. The maths runs on sRGB values, as in the kit; sRGB targets are
// converted on the way in and out.
//
// Left out from the kit: droplets, blobs, glass melting into its neighbours,
// the rim's mirror of the surroundings, the bezel bend, the frost pre-pass.
// Without the mirror, the rim light's bounce is white. Added for surfaces that
// the kit draws over the page with CSS: up to three CSS drop shadows and an
// opacity.

struct Glass {
    // Body centre in frame px (xy), half size in design units (zw).
    body: vec4<f32>,
    // Corner radii (top left, top right, bottom right, bottom left), and the
    // radii the bend follows at each.
    corners: vec4<f32>,
    field_corners: vec4<f32>,
    // The canvas (frame px): the room the glass and its shadow may take.
    canvas: vec4<f32>,
    // Backdrop texture: its origin in the frame (xy) and its size (zw).
    tex: vec4<f32>,
    // Where it holds the frame (texture px): min (xy) and max (zw).
    tex_clamp: vec4<f32>,
    // Device px per design unit, design units per device px, per CSS px, bend band.
    scale: vec4<f32>,
    // Bevel, refraction, magnify, dispersion.
    optics: vec4<f32>,
    // Blur at the centre and at the rim (mip levels), density shift, frost cover (tint).
    blur: vec4<f32>,
    // Frost blur (design units), frost mix, frost at the rim, saturation.
    frost: vec4<f32>,
    // Bend curve, edge band, textured (1 = clear glass), edge clear.
    bend: vec4<f32>,
    // Rim, caustic, inner, top reflection.
    light1: vec4<f32>,
    // Top base, rim width, fresnel, light mix.
    light2: vec4<f32>,
    // Light direction (xy), bounce, sRGB target (w).
    light3: vec4<f32>,
    // Shadow amount, softness, offset, flush.
    shadow: vec4<f32>,
    surface: vec4<f32>,
    // Tint colour (clear glass) or the glass's own colour (tinted).
    color: vec4<f32>,
    // Border line colour and opacity; outline colour and opacity.
    border: vec4<f32>,
    outline: vec4<f32>,
    // Border width, outline width (design units).
    lines: vec4<f32>,
    // Glow of a press: centre, reach, amount (design units).
    glow: vec4<f32>,
    // Pointer light: centre, radius, how white.
    pointer: vec4<f32>,
    // Radial bend per axis (design units; 0: the rim bends along its edge),
    // opacity of the whole glass, and black laid over the page outside the
    // body (a dialog dims the page it covers; the glass bends it undimmed).
    radial: vec4<f32>,
    // CSS drop shadows: offset down, blur (design units), opacity.
    drop1: vec4<f32>,
    drop2: vec4<f32>,
    drop3: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Glass;
@group(0) @binding(1) var back: texture_2d<f32>;
@group(0) @binding(2) var back_sampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // One triangle over the whole viewport; the scissor keeps it to the canvas.
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn srgb_target() -> bool {
    return g.light3.w > 0.5;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Design units (from the body's centre) -> backdrop texture coordinates.
fn to_uv(d: vec2<f32>) -> vec2<f32> {
    let q = g.body.xy + d * g.scale.x - g.tex.xy;
    return clamp(q, g.tex_clamp.xy, g.tex_clamp.zw) / g.tex.zw;
}

fn backdrop(st: vec2<f32>, lod: f32) -> vec3<f32> {
    let c = textureSampleLevel(back, back_sampler, st, max(lod, 0.0)).rgb;
    if (srgb_target()) {
        return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    }
    return c;
}

// Frosted glass: the backdrop under a gaussian blur of deviation sigma (design
// units), gathered from 32 taps on a golden-angle spiral out to 2.5 deviations.
fn frosted(p: vec2<f32>, sigma: f32) -> vec3<f32> {
    let lod = max(log2(sigma * 0.8 * g.scale.x) - 0.5, 0.0);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 32; i++) {
        let f = f32(i) + 0.5;
        let r = sqrt(f / 32.0) * 2.5 * sigma;
        let a = f * 2.39996323;
        let w = exp(-0.5 * r * r / (sigma * sigma));
        sum += backdrop(to_uv(p + r * vec2<f32>(cos(a), sin(a))), lod) * w;
        total += w;
    }
    return sum / total;
}

// Radial bend (the SVG card's): towards the centre, strongest at the rim,
// fading over the half size. The edge band / 0.35 is the bend depth.
fn radial_ratio(d: f32) -> f32 {
    return clamp(1.0 - abs(d) / (min(g.body.z, g.body.w) * g.bend.y / 0.35), 0.0, 1.0);
}

// d = shape(q): the caller has it already.
fn radial_bend(q: vec2<f32>, d: f32) -> vec2<f32> {
    let css_px = g.scale.z;
    let k = pow(radial_ratio(d), g.bend.x) * (1.0 - smoothstep(-0.5 * css_px, 1.5 * css_px, d));
    return -q / max(length(q), 1e-4) * k * g.radial.xy;
}

// Frost after the radial bend: every tap is bent on its own, and taps outside
// the glass are left out, so the rim keeps its colour.
fn frosted_radial(q: vec2<f32>, dq: f32, sigma: f32) -> vec3<f32> {
    let lod = max(log2(sigma * 0.8 * g.scale.x) - 0.5, 0.0);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 32; i++) {
        let f = f32(i) + 0.5;
        let r = sqrt(f / 32.0) * 2.5 * sigma;
        let a = f * 2.39996323;
        let t = q + r * vec2<f32>(cos(a), sin(a));
        let dt = shape(t);
        let w = exp(-0.5 * r * r / (sigma * sigma)) * step(dt, 0.0);
        sum += backdrop(to_uv(t + radial_bend(t, dt)), lod) * w;
        total += w;
    }
    if (total > 1e-4) {
        return sum / total;
    }
    return backdrop(to_uv(q + radial_bend(q, dq)), lod);
}

// erf, to 2.5e-5 (Abramowitz and Stegun 7.1.26).
fn erf(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.3275911 * abs(x));
    let y = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * exp(-x * x);
    return select(-y, y, x >= 0.0);
}

// A CSS drop shadow (offset down, blur, opacity) at p: the body, moved down
// and blurred by a gaussian of half the blur, as a browser draws it.
fn drop_shadow(p: vec2<f32>, d: vec4<f32>) -> f32 {
    if (d.z <= 0.0) {
        return 0.0;
    }
    let sigma = max(d.y * 0.5, 1e-3);
    let at = shape(p - vec2<f32>(0.0, d.x));
    return d.z * 0.5 * (1.0 - erf(at / (sigma * 1.41421356)));
}

// The sharp bend: the backdrop at p pushed by bend, its colours split slightly.
fn bent(p: vec2<f32>, bend: vec2<f32>, split: f32, lod: f32) -> vec3<f32> {
    return vec3<f32>(
        backdrop(to_uv(p + bend * (1.0 + split)), lod).r,
        backdrop(to_uv(p + bend), lod).g,
        backdrop(to_uv(p + bend * (1.0 - split)), lod).b,
    );
}

fn round_rect(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + r;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// The body: a rounded box with a radius of its own in each corner.
fn body_rect(p: vec2<f32>, r: vec4<f32>) -> f32 {
    var radius = r.z;
    if (p.x < 0.0) {
        radius = select(r.w, r.x, p.y < 0.0);
    } else {
        radius = select(r.z, r.y, p.y < 0.0);
    }
    return round_rect(p, g.body.zw, radius);
}

fn shape(p: vec2<f32>) -> f32 {
    return body_rect(p, g.corners);
}

// The body with corners at least as round as the bend is deep.
fn field(p: vec2<f32>) -> f32 {
    return body_rect(p, g.field_corners);
}

// The reference darkens linear colour; on sRGB values the same factor is k^(1/2.2).
fn dim(k: f32) -> f32 {
    return pow(clamp(k, 0.0, 1.0), 1.0 / 2.2);
}

fn dim3(k: vec3<f32>) -> vec3<f32> {
    return pow(clamp(k, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
}

fn height(p: vec2<f32>, bevel: f32) -> f32 {
    let t = pow(clamp(-shape(p) / bevel, 0.0, 1.0), 1.0 / 1.4);
    return sqrt(1.0 - (1.0 - t) * (1.0 - t));
}

fn finish(c: vec4<f32>) -> vec4<f32> {
    // c is premultiplied. On an sRGB target the blend runs on linear values.
    if (srgb_target() && c.a > 0.0) {
        let straight = c.rgb / c.a;
        return vec4<f32>(pow(straight, vec3<f32>(2.2)) * c.a, c.a);
    }
    return c;
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let px = position.xy;
    let unit = g.scale.x;
    let device_px = g.scale.y;
    let band = g.scale.w;
    let half = g.body.zw;
    let local = (px - g.body.xy) / unit;
    let dist = shape(local);
    // (Derivatives in uniform control flow, before anything returns.)
    let aa = max(fwidth(dist), 1e-4);

    let scale = 1.0;
    let bevel = g.optics.x;
    let refract = g.optics.y;
    let blur_shift = g.blur.z;
    let ny = local.y / half.y;
    let nx = local.x / half.x;
    let ly = local.y;
    let light_dir = g.light3.xy;
    let line_color = g.border.rgb;
    let line_alpha = step(1e-4, g.lines.x) * g.border.a;
    let line_width = g.lines.x;

    // Drop shadow: tight + ambient, kept near the glass, faded before the canvas edge.
    let v_fade = smoothstep(-0.1, 0.9, ny) * 0.92 + 0.08;
    let outside = mix(smoothstep(-4.0 * scale, 14.0 * scale, dist), 1.0, g.shadow.w);
    let near = 1.0 - smoothstep(-6.0 * scale, g.shadow.y, shape(local - vec2<f32>(0.0, g.shadow.z)));
    let far = 1.0 - smoothstep(-10.0 * scale, g.shadow.y * 1.5, shape(local - vec2<f32>(0.0, g.shadow.z * 1.6)));
    let edge_room = min(
        min(px.x - g.canvas.x, px.y - g.canvas.y),
        min(g.canvas.x + g.canvas.z - px.x, g.canvas.y + g.canvas.w - px.y),
    );
    let room_fade = smoothstep(0.0, 14.0, edge_room);
    let sh = clamp((near + far) * g.shadow.x * v_fade * outside, 0.0, 0.85) * room_fade;
    // CSS drop shadows lie under the glass and over each other.
    let css = 1.0
        - (1.0 - drop_shadow(local, g.drop1))
        * (1.0 - drop_shadow(local, g.drop2))
        * (1.0 - drop_shadow(local, g.drop3));
    let veil = clamp(g.radial.w, 0.0, 1.0);
    let outside_col = vec4<f32>(0.0, 0.0, 0.0, 1.0 - (1.0 - veil) * dim(1.0 - sh) * (1.0 - css * room_fade));
    let opacity = clamp(g.radial.z, 0.0, 1.0);

    // Glow of a press: its strength here.
    var glow_at = 0.0;
    if (g.glow.w > 0.0) {
        let gd = (local - g.glow.xy) / max(g.glow.z, 1.0);
        glow_at = g.glow.w * exp(-dot(gd, gd));
    }

    let mask = 1.0 - smoothstep(-aa, aa, dist);
    if (mask <= 0.0) {
        return finish(outside_col * opacity);
    }

    let frost_cover = g.blur.w;
    let frost_blur = g.frost.x;
    let bend_curve = g.bend.x;
    let edge_band = g.bend.y;
    let textured = g.bend.z > 0.5;

    // Surface normal from the bevel height field.
    let e = 1.25 * scale;
    let h = height(local, bevel);
    let grad = vec2<f32>(
        height(local + vec2<f32>(e, 0.0), bevel) - h,
        height(local + vec2<f32>(0.0, e), bevel) - h,
    ) / e;
    let normal = normalize(vec3<f32>(-grad * 42.0 * scale, 1.0));
    let depth = clamp(1.0 - h, 0.0, 1.0);
    let edge = 1.0 - smoothstep(0.0, bevel * edge_band, -dist);
    let dir = normalize(vec2<f32>(
        shape(local + vec2<f32>(e, 0.0)) - dist,
        shape(local + vec2<f32>(0.0, e)) - dist,
    ) + vec2<f32>(1e-6));

    var glass: vec3<f32>;
    if (textured && (g.radial.x > 0.0 || g.radial.y > 0.0)) {
        // Radial bend, then frost: the card's rim.
        let ratio = radial_ratio(dist);
        let sharp_lod = max(blur_shift, 0.0);
        let bend = radial_bend(local, dist);
        let split = g.optics.w * 0.35;
        if (frost_blur > 0.0 && dist < 1.0) {
            let frost = frosted_radial(local, dist, frost_blur * mix(1.0, g.frost.z, pow(ratio, 1.3)));
            if (g.frost.y < 1.0) {
                glass = mix(bent(local, bend, split, sharp_lod), frost, g.frost.y);
            } else {
                glass = frost;
            }
        } else {
            glass = bent(local, bend, split, sharp_lod);
        }
        let vivid = g.frost.w;
        if (vivid != 1.0) {
            glass = max(mix(vec3<f32>(luma(glass)), glass, vivid), vec3<f32>(0.0));
        }
    } else if (textured) {
        // Refraction: magnify the middle, bend inwards at the rim, split colours slightly.
        // A lens with square corners (band > 0) bends deeper than its corner radius: the
        // bend then follows a shape whose corners are at least that round.
        var bend_edge = edge;
        var bend_dir = dir;
        if (band > 0.0) {
            let fd = field(local);
            bend_dir = normalize(vec2<f32>(
                field(local + vec2<f32>(e, 0.0)) - fd,
                field(local + vec2<f32>(0.0, e)) - fd,
            ) + vec2<f32>(1e-6));
            bend_edge = 1.0 - smoothstep(0.0, band, -fd);
        }
        let magnified = local / (g.optics.z * h + 1.0);
        let bend = -bend_dir * refract * pow(bend_edge, bend_curve);
        let split = g.optics.w * 0.35;
        let lod = max(mix(g.blur.x, g.blur.y, pow(bend_edge, 1.3)) + blur_shift, 0.0);
        let at = magnified;
        if (frost_blur > 0.0 && dist < 1.0) {
            // Frosted: the frost hides the colour split, so one bent point is enough;
            // the frost mix lets the sharp bend show through.
            let frost = frosted(at + bend, frost_blur * mix(1.0, g.frost.z, pow(bend_edge, 1.3)));
            if (g.frost.y < 1.0) {
                glass = mix(bent(at, bend, split, lod), frost, g.frost.y);
            } else {
                glass = frost;
            }
        } else {
            glass = bent(at, bend, split, lod);
        }
        // Vibrancy: what shows through, more (or less) saturated.
        let vivid = g.frost.w;
        if (vivid != 1.0) {
            glass = max(mix(vec3<f32>(luma(glass)), glass, vivid), vec3<f32>(0.0));
        }
    } else {
        // Tinted glass: its own colour in the middle, thinning towards the rim.
        glass = mix(g.surface.rgb, g.color.rgb, 1.0 - edge * g.bend.w);
    }

    // Top reflection.
    let top = (1.0 - smoothstep(-0.05, 0.75, ny)) * (1.0 - nx * 0.12) * g.light1.w * 0.6 + g.light2.x;
    let top_dim = dim3(vec3<f32>(1.0) - vec3<f32>(1.0, 1.0, 0.72) * top);
    glass *= top_dim;

    // Frosted resting state: clear glass is covered by its tint this much.
    glass = mix(glass, g.color.rgb, frost_cover * select(0.0, 1.0, textured));

    // Inner shading: just inside the rim, a wide band on the left, a deep ring.
    let up = clamp(-dir.y, 0.0, 1.0);
    let right = clamp(dir.x, 0.0, 1.0);
    let left = clamp(-dir.x, 0.0, 1.0);
    let down = clamp(dir.y, 0.0, 1.0);
    let inner = g.light1.z;
    let inner_band = smoothstep(bevel * -0.19, bevel * -0.024, dist);
    glass *= dim(1.0 - inner_band * (up + left * 0.6 + right * 0.3 + down * 0.15) * inner * 2.2);
    let deep_band = smoothstep(bevel * -0.73, bevel * -0.13, dist);
    glass *= dim(1.0 - deep_band * left * inner * 2.0);
    let hx = (dist + bevel * 0.45) / (bevel * 0.26);
    let ring = exp(-hx * hx);
    glass *= dim(1.0 - ring * (right * 0.9 + up * 0.5 + left * 0.4 + down * 0.3) * inner * 1.5);

    // Rim light + fresnel; leans a little towards the cursor when there is one.
    let fresnel = pow(clamp(1.0 - normal.z, 0.0, 1.0), 6.0);
    let rim_w = max(device_px * 1.1, scale) * g.light2.y;
    let rim_line = 1.0 - smoothstep(0.0, rim_w * 1.6, abs(dist + rim_w * 1.8));
    let fall = exp(-(ly / (30.0 * scale)) * (ly / (30.0 * scale)));
    let studio = right * right * fall * 0.9 + down * down * 0.2 + left * left * 0.55;
    let light_cos = dot(dir, light_dir);
    let facing = clamp(light_cos, 0.0, 1.0);
    let away = clamp(-light_cos, 0.0, 1.0);
    let aimed = facing * facing * 0.9 + away * away * 0.55;
    let lean = g.light2.w * 0.4;
    let rim_dir = mix(studio, aimed, lean);
    let front = mix(right, facing, lean);
    let back_side = mix(left, away, lean);
    // The light is white where it lands; the far side is lit by what bounces back.
    let rim_col = mix(vec3<f32>(1.0), vec3<f32>(g.light3.z), back_side * 0.85);
    glass += rim_col * (rim_line * rim_dir * g.light1.x + fresnel * front * g.light2.z * step(0.001, g.light1.x));

    // Glow: light let in at one point, fading smoothly with distance.
    let glass_l = max(luma(glass), 1e-4);
    glass *= pow(glass_l, 1.0 / (1.0 + glow_at)) / glass_l;

    // Pointer light: white laid over the glass, strongest where the press landed.
    if (g.pointer.w > 0.0) {
        let white = g.pointer.w * max(1.0 - length(local - g.pointer.xy) / max(g.pointer.z, 1e-3), 0.0);
        glass = mix(glass, vec3<f32>(1.0), min(white, 1.0));
    }

    // Caustic: warm light gathering inside the bottom edge.
    glass += vec3<f32>(1.0, 0.92, 0.86) * smoothstep(0.72, 0.98, depth) * down * g.light1.y;

    // Bordered body: a flat line just inside the edge, and an outline on the very edge.
    glass = mix(glass, line_color, smoothstep(-line_width - aa, -line_width + aa, dist) * line_alpha);
    let outline_width = g.lines.y;
    if (outline_width > 0.0) {
        glass = mix(glass, g.outline.rgb, smoothstep(-outline_width - aa, -outline_width + aa, dist) * g.outline.a);
    }

    let col = mix(outside_col, vec4<f32>(clamp(glass, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0), mask);
    return finish(col * opacity);
}
