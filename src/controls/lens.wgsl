// The controls' lens (switch knob, checkbox cap, slider thumb), ported from
// the liquid glass kit's controls renderer: FRAGMENT in controls/glass/runtime.ts,
// github.com/bilalgursen/liquid-glass at eb79ea7, MIT. See NOTICE.
//
// In the kit each control paints what lies under its glass (track, fill, mark)
// into a layer of its own, and the lens refracts that layer. Here the control
// paints it into the frame, and the lens reads a copy of the frame under its
// canvas, with the same mip chain the kit's layer gets. Where the kit's layer
// is empty it shows `surface`, the page the control sits on; the frame copy
// already holds that page.
//
// Lengths are design units unless named px (device px). Positions are from
// the canvas's top left, +y down. The maths runs on sRGB values, as the kit's
// does; sRGB targets are converted on the way in and out. Left out: the
// foreground layer (none of these controls draw one), and the canvas's own
// see-through edge (the shadow here darkens the frame instead).

struct Lens {
    // The canvas in the frame (px): origin, size.
    canvas: vec4<f32>,
    // The backdrop texture: its origin in the frame and its size (px).
    tex: vec4<f32>,
    // Where it holds the frame (texture px): min, max.
    tex_clamp: vec4<f32>,
    // px per design unit, design units per px, blur shift (mip levels), sRGB target.
    scale: vec4<f32>,
    // uCenter (xy), uHalf (zw).
    body: vec4<f32>,
    // uRadius, uBevel, uRefract, uMag.
    shape: vec4<f32>,
    // uStretch (xy), uShift (zw).
    motion: vec4<f32>,
    // uDisp, uBlurC, uBlurE, uFrost.
    optics: vec4<f32>,
    // uRim, uCaustic, uInner, uTopRefl.
    shade: vec4<f32>,
    // uShOp, uShSoft, uShOff, uLensOn.
    shadow: vec4<f32>,
    frost_center: vec4<f32>,
    frost_edge: vec4<f32>,
    surface: vec4<f32>,
    // uLightDir (xy), uLightMix, opacity of the whole control.
    light_dir: vec4<f32>,
    // uLight: the pointer light's centre from the lens centre, radius, amount.
    pointer: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Lens;
@group(0) @binding(1) var back: texture_2d<f32>;
@group(0) @binding(2) var back_sampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn srgb_target() -> bool {
    return u.scale.w > 0.5;
}

// GLSL's smoothstep, which the kit also runs with its edges reversed.
fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = clamp((x - a) / (b - a), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// The rounded box's distance for a q of ( abs( local ) - half ) + radius.
fn box_dist(q: vec2<f32>, radius: f32) -> f32 {
    return (length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0)) - radius;
}

// The bevel's height field: 0 at the rim, 1 across the flat middle.
fn height(q: vec2<f32>, radius: f32, bevel: f32) -> f32 {
    return sqrt(1.0 - pow(1.0 - pow(clamp(-box_dist(q, radius) / bevel, 0.0, 1.0), 0.7142857142857143), 2.0));
}

// The backdrop at canvas px `at`, clamped as the kit clamps its layer.
fn sample(at: vec2<f32>, lod: f32) -> vec4<f32> {
    let q = clamp(u.canvas.xy + at - u.tex.xy, u.tex_clamp.xy, u.tex_clamp.zw) / u.tex.zw;
    let c = textureSampleLevel(back, back_sampler, q, max(lod, 0.0));
    if (srgb_target() && c.a > 0.0) {
        return vec4<f32>(pow(max(c.rgb / c.a, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)) * c.a, c.a);
    }
    return c;
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let size = u.canvas.zw;
    let unit = u.scale.x;
    let device_px = u.scale.y;
    let blur_shift = u.scale.z;
    let center = u.body.xy;
    let half = u.body.zw;
    let radius = u.shape.x;
    let bevel = u.shape.y;
    let refract_k = u.shape.z;
    let mag = u.shape.w;
    let stretch = u.motion.xy;
    let shift = u.motion.zw;
    let disp_k = u.optics.x;
    let blur_c = u.optics.y;
    let blur_e = u.optics.z;
    let frost = u.optics.w;
    let rim_k = u.shade.x;
    let caustic = u.shade.y;
    let inner = u.shade.z;
    let top_refl = u.shade.w;
    let sh_op = u.shadow.x;
    let sh_soft = u.shadow.y;
    let sh_off = u.shadow.z;
    let lens_on = u.shadow.w;
    let light_dir = u.light_dir.xy;
    let light_mix = u.light_dir.z;

    let px = position.xy - u.canvas.xy;
    let p = px / vec2<f32>(unit);

    // The lens: this pixel from its centre, and how far outside its edge (negative inside).
    let local = (p - center) / stretch;
    let q = (abs(local) - half) + vec2<f32>(radius);
    let dist = box_dist(q, radius);
    // (Derivatives in uniform control flow.)
    let aa = max(fwidth(dist), 0.0001);

    // Surface normal from the bevel height field.
    let h = height(q, radius, bevel);
    let q_hx = (abs(local + vec2<f32>(1.25, 0.0)) - half) + vec2<f32>(radius);
    let q_hy = (abs(local + vec2<f32>(0.0, 1.25)) - half) + vec2<f32>(radius);
    let normal = normalize(vec3<f32>(
        -((vec2<f32>(height(q_hx, radius, bevel) - h, height(q_hy, radius, bevel) - h) / vec2<f32>(1.25)) * vec2<f32>(42.0)),
        1.0,
    ));
    let depth = clamp(1.0 - h, 0.0, 1.0);
    let edge = ss(bevel * 0.35, 0.0, -dist);
    // On the diagonal of a box's flat middle the slope is ( 0, 0 ): the glass faces nowhere.
    let sdf_slope = vec2<f32>(box_dist(q_hx, radius) - dist, box_dist(q_hy, radius) - dist);
    var sdf_dir = vec2<f32>(0.0);
    if (dot(sdf_slope, sdf_slope) > 0.0) {
        sdf_dir = normalize(sdf_slope);
    }

    // Refraction with chromatic dispersion.
    let refr = -((sdf_dir * vec2<f32>(refract_k)) * vec2<f32>(pow(edge, 1.6)));
    let origin = center + shift;
    let magnified = local * vec2<f32>(1.0 / ((mag * h) + 1.0));
    let disp = disp_k * 0.35;
    let lod = max(mix(blur_c, blur_e, pow(edge, 1.3)) + blur_shift, 0.0);
    let texel_r = sample(((origin + magnified) + (refr * vec2<f32>(disp + 1.0))) * vec2<f32>(unit), lod);
    let texel_g = sample(((origin + magnified) + refr) * vec2<f32>(unit), lod);
    let texel_b = sample(((origin + magnified) + (refr * vec2<f32>(1.0 - disp))) * vec2<f32>(unit), lod);
    let surface = u.surface.rgb;
    var glass = vec3<f32>(
        (texel_r.xyz + vec3<f32>(1.0 - texel_r.w) * surface).x,
        (texel_g.xyz + vec3<f32>(1.0 - texel_g.w) * surface).y,
        (texel_b.xyz + vec3<f32>(1.0 - texel_b.w) * surface).z,
    );

    // Top reflection.
    let nx = local.x / half.x;
    glass = glass * pow(
        clamp(
            vec3<f32>(1.0) - vec3<f32>(1.0, 1.0, 0.72) * vec3<f32>(((ss(0.75, -0.05, local.y / half.y) * ((nx * -0.12) + 1.0)) * top_refl) * 0.6 + 0.02),
            vec3<f32>(0.0),
            vec3<f32>(1.0),
        ),
        vec3<f32>(0.45454545454545453),
    );

    // Frosted resting state.
    glass = mix(glass, mix(u.frost_center.rgb, u.frost_edge.rgb, pow(depth, 1.6)), frost);

    // Inner shading.
    let up = clamp(-sdf_dir.y, 0.0, 1.0);
    let left = clamp(-sdf_dir.x, 0.0, 1.0);
    let right = clamp(sdf_dir.x, 0.0, 1.0);
    let down = clamp(sdf_dir.y, 0.0, 1.0);
    glass = glass * vec3<f32>(pow(clamp(1.0 - ((ss(bevel * -0.19, bevel * -0.024, dist) * (((up + left * 0.6) + right * 0.3) + down * 0.15)) * inner) * 2.2, 0.0, 1.0), 0.45454545454545453));
    glass = glass * vec3<f32>(pow(clamp(1.0 - ((ss(bevel * -0.73, bevel * -0.13, dist) * left) * inner) * 2.0, 0.0, 1.0), 0.45454545454545453));
    glass = glass * vec3<f32>(pow(clamp(1.0 - ((exp(-pow(abs((dist + bevel * 0.45) / (bevel * 0.26)), 2.0)) * ((((right * 0.9) + up * 0.5) + left * 0.4) + down * 0.3)) * inner) * 1.5, 0.0, 1.0), 0.45454545454545453));

    // Rim light and fresnel, leaning a little towards the cursor.
    let light_cos = dot(sdf_dir, light_dir);
    let facing = clamp(light_cos, 0.0, 1.0);
    var rim_col = mix(vec3<f32>(1.0), mix(vec3<f32>(0.82, 0.9, 1.08), vec3<f32>(1.2, 0.95, 0.78), ss(0.1, -0.5, nx)), down * 0.6);
    let away = clamp(-light_cos, 0.0, 1.0);
    let lean = light_mix * 0.4;
    rim_col = mix(rim_col, vec3<f32>(0.12, 0.6, 1.2), mix(left, away, lean) * 0.85);
    let rim_w = max(device_px * 1.1, 1.0);
    let studio = ((pow(right, 2.0) * exp(-pow(abs(local.y / 30.0), 2.0))) * 0.9 + pow(down, 2.0) * 0.2) + pow(left, 2.0) * 0.55;
    let lit = pow(facing, 2.0) * 0.9 + pow(away, 2.0) * 0.55;
    glass = glass + rim_col * vec3<f32>(
        (ss(rim_w * 1.6, 0.0, abs(dist + rim_w * 1.8)) * mix(studio, lit, lean)) * rim_k
        + (pow(clamp(1.0 - normal.z, 0.0, 1.0), 6.0) * mix(right, facing, lean)) * 0.02,
    );

    // Caustic.
    glass = glass + vec3<f32>(1.0, 0.92, 0.86) * vec3<f32>((ss(0.72, 0.98, depth) * down) * caustic);

    // Pointer light: white laid over the glass, strongest under the press.
    glass = mix(glass, vec3<f32>(1.0), u.pointer.w * max(1.0 - length((p - center) - u.pointer.xy) / max(u.pointer.z, 0.001), 0.0));

    // The edge of the lens, one pixel soft.
    let mask = ss(aa, -aa, dist) * lens_on;

    // Drop shadow (tight + ambient), close to the glass and faded at the canvas border.
    let q_near = (abs(local - vec2<f32>(0.0, sh_off)) - half) + vec2<f32>(radius);
    let q_far = (abs(local - vec2<f32>(0.0, sh_off * 1.6)) - half) + vec2<f32>(radius);
    let shadow_cast = ((1.0 - ss(-6.0, sh_soft, box_dist(q_near, radius))) * sh_op)
        + ((1.0 - ss(-10.0, sh_soft * 1.5, box_dist(q_far, radius))) * sh_op);
    let border = ss(0.0, 14.0, min(min(px.x, px.y), min(size.x - px.x, size.y - px.y)));
    let keep = pow(
        clamp(1.0 - (clamp((shadow_cast * (ss(-0.1, 0.9, local.y / half.y) * 0.92 + 0.08)) * ss(-4.0, 14.0, dist), 0.0, 0.85) * border) * lens_on, 0.0, 1.0),
        0.45454545454545453,
    );

    // Outside the lens the frame under its shadow, inside it the glass:
    // mix( base * keep, glass, mask ), drawn over the frame (premultiplied).
    let opacity = u.light_dir.w;
    var out = vec4<f32>(clamp(glass, vec3<f32>(0.0), vec3<f32>(1.0)) * mask, 1.0 - (1.0 - mask) * keep) * opacity;
    if (srgb_target() && out.a > 0.0) {
        out = vec4<f32>(pow(out.rgb / out.a, vec3<f32>(2.2)) * out.a, out.a);
    }
    return max(out, vec4<f32>(0.0));
}
