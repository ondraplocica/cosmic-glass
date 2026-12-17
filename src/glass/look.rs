//! How a glass looks: the kit's GlassLayer options with its defaults, and the
//! values its shader takes, worked out as `GlassLayer` and the engine do.

use crate::Color;
use crate::tokens::Palette;

/// The shading is designed for glass this tall (design units).
pub const DESIGN_HEIGHT: f32 = 120.0;
/// A press grows the glass this much, and a hover by this share of its height.
pub const PRESS_SCALE: f32 = 1.08;
pub const HOVER_GROW: f32 = 0.08;
/// ...but a press never by more than this many px each side.
pub const MAX_GROW_PX: f32 = 6.0;
/// The rim light's far side, lit by what bounces back (MIRROR.bounce).
const BOUNCE: f32 = 0.6;

/// Clear glass bends the page behind it; tinted glass is painted in a colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Material {
    Clear,
    Tinted(Color),
}

/// A CSS drop shadow under the glass: how far down (px), how blurred (px, as
/// CSS `box-shadow` has it) and how dark (black at this opacity).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drop {
    pub y: f32,
    pub blur: f32,
    pub alpha: f32,
}

/// A flat line on the glass's edge: colour, opacity (0-1) and width (px).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub color: Color,
    pub alpha: f32,
    pub width: f32,
}

/// The look of one glass. Multipliers default to 1 and lengths are px, as in
/// the kit's `GlassOptics`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub material: Material,
    /// The page under the glass.
    pub surface: Color,
    /// Clear glass: how much of the tint covers what shows through (0-1).
    pub tint: f32,
    /// Clear glass: the tint colour (white on a light page, black on a dark one).
    pub tint_color: Color,
    /// Clear glass: a frost of this many px, like CSS `blur()` (0: sharp).
    pub blur: f32,
    pub frost_mix: f32,
    pub frost_edge: f32,
    pub saturation: f32,
    /// Blur of clear glass without frost, in mip levels: middle and rim.
    pub clear_blur: f32,
    pub clear_blur_edge: f32,
    pub refraction: f32,
    pub bend_depth: f32,
    /// How sharply the bend falls off from the rim inwards (an exponent).
    pub bend_curve: f32,
    /// Bend the rim towards the centre by this share of the window (the kit's
    /// `bendMode: 'radial'`, 0.065 on a card), instead of along the rim (0).
    pub radial: f32,
    pub dispersion: f32,
    pub magnify: f32,
    /// Light on the glass, all of it.
    pub light: f32,
    pub rim: f32,
    pub rim_width: f32,
    pub bevel: f32,
    pub fresnel: f32,
    pub inner: f32,
    pub reflection: f32,
    pub caustic: f32,
    pub shadow: f32,
    pub shadow_softness: f32,
    pub shadow_offset: f32,
    /// The shadow begins right at the edge (a card's, a search field's).
    pub shadow_flush: bool,
    /// Drop shadows as CSS draws them, for the kit's surfaces (cards, panes, toasts).
    pub drops: [Option<Drop>; 3],
    pub border: Option<Line>,
    pub outline: Option<Line>,
    /// Swell on hover and grow when pressed.
    pub swell: bool,
    /// The height the glass is shaded for (its own when `None`).
    pub rest_height: Option<f32>,
}

impl Look {
    /// Clear glass, as the kit's Button draws it.
    pub fn clear(palette: &Palette) -> Self {
        Self {
            material: Material::Clear,
            surface: palette.surface,
            tint: palette.clear_tint_amount.clamp(0.0, 1.0),
            tint_color: palette.glass_tint(),
            blur: 0.0,
            frost_mix: 1.0,
            frost_edge: 1.0,
            saturation: 1.0,
            clear_blur: 0.35,
            clear_blur_edge: 2.2,
            refraction: 1.0,
            bend_depth: 1.0,
            bend_curve: 1.6,
            radial: 0.0,
            dispersion: 0.12,
            magnify: 0.0,
            light: 1.0,
            rim: 1.0,
            rim_width: 1.0,
            bevel: 1.0,
            fresnel: 1.0,
            inner: 1.0,
            reflection: 1.0,
            caustic: 1.0,
            shadow: 1.0,
            shadow_softness: 1.0,
            shadow_offset: 1.0,
            shadow_flush: false,
            drops: [None; 3],
            border: None,
            outline: None,
            swell: true,
            rest_height: None,
        }
    }

    /// Glass painted in `color`, laid over the page as CSS would.
    pub fn tinted(palette: &Palette, color: Color) -> Self {
        Self {
            material: Material::Tinted(color),
            ..Self::clear(palette)
        }
    }

    /// The kit's Search field: frosted clear glass, 48 px, with a thin outline.
    pub fn search(palette: &Palette) -> Self {
        Self {
            tint: 0.74,
            blur: 3.5,
            outline: Some(Line {
                color: Color::rgb(0, 0, 0),
                alpha: 0.13,
                width: 0.85,
            }),
            inner: 0.25,
            reflection: 0.25,
            caustic: 0.25,
            rim: 0.75,
            saturation: 2.0,
            shadow: 1.74,
            shadow_softness: 4.17,
            shadow_offset: 1.82,
            shadow_flush: true,
            swell: false,
            rest_height: Some(48.0),
            ..Self::clear(palette)
        }
    }

    /// The glass of every surface that opens over the page (the kit's Dialog
    /// pane, Toast and Menu): bent towards the centre at the rim, frosted 10.25 px,
    /// 1.5 times as saturated, under a 60% tint, with a 0.3 px line, no light of
    /// its own and a CSS shadow (none here: each surface brings its own).
    pub fn pane(palette: &Palette) -> Self {
        let dark = is_dark(palette);
        Self {
            tint: 0.6,
            tint_color: if dark { Color::rgb(0, 0, 0) } else { Color::rgb(255, 255, 255) },
            blur: 10.25,
            frost_mix: 0.89,
            frost_edge: 1.15,
            saturation: 1.5,
            radial: 0.065,
            bend_depth: 0.7,
            bend_curve: 12.0,
            dispersion: 0.0,
            magnify: 0.0,
            light: 0.0,
            shadow: 0.0,
            swell: false,
            border: Some(if dark {
                Line {
                    color: Color::rgb(255, 255, 255),
                    alpha: 0.79,
                    width: 0.3,
                }
            } else {
                Line {
                    color: Color::rgb(0, 0, 0),
                    alpha: 0.08,
                    width: 0.3,
                }
            }),
            ..Self::clear(palette)
        }
    }

    /// The kit's Card: frosted 3 px under an 85% white tint (62% of #282828 on a
    /// dark page, with a white line at 45% and a faint black outline), bent
    /// towards the centre, no light, and its CSS shadow.
    pub fn card(palette: &Palette) -> Self {
        let dark = is_dark(palette);
        Self {
            tint: if dark { 0.62 } else { 0.85 },
            tint_color: if dark { Color::rgb(0x28, 0x28, 0x28) } else { Color::rgb(255, 255, 255) },
            blur: 3.0,
            frost_mix: 1.0,
            frost_edge: 1.0,
            saturation: 1.5,
            radial: 0.065,
            bend_depth: 0.7,
            bend_curve: 12.0,
            dispersion: 0.0,
            magnify: 0.0,
            light: 0.0,
            shadow: 0.0,
            swell: false,
            border: dark.then_some(Line {
                color: Color::rgb(255, 255, 255),
                alpha: 0.45,
                width: 0.95,
            }),
            outline: dark.then_some(Line {
                color: Color::rgb(0, 0, 0),
                alpha: 0.17,
                width: 0.1,
            }),
            drops: CARD_DROPS,
            ..Self::clear(palette)
        }
    }

    /// Glass on its way from `a` (t = 0) to `b` (t = 1): a clear control's
    /// glass giving way to a surface's, as a menu grows out of its button.
    /// Both are clear glass; `b` decides what is not a number.
    pub fn mix(a: &Look, b: &Look, t: f32) -> Look {
        let t = t.clamp(0.0, 1.0);
        let f = |x: f32, y: f32| x + (y - x) * t;
        let c = |x: Color, y: Color| {
            let g = |p: u8, q: u8| (f(f32::from(p), f32::from(q))).round().clamp(0.0, 255.0) as u8;
            Color::rgba(g(x.r, y.r), g(x.g, y.g), g(x.b, y.b), g(x.a, y.a))
        };
        let line = |x: Option<Line>, y: Option<Line>| match (x, y) {
            (None, None) => None,
            (x, y) => {
                let x = x.unwrap_or(Line { alpha: 0.0, ..y.unwrap() });
                let y = y.unwrap_or(Line { alpha: 0.0, ..x });
                Some(Line {
                    color: c(x.color, y.color),
                    alpha: f(x.alpha, y.alpha),
                    width: f(x.width, y.width),
                })
            }
        };
        let drop = |x: Option<Drop>, y: Option<Drop>| match (x, y) {
            (None, None) => None,
            (x, y) => {
                let x = x.unwrap_or(Drop { alpha: 0.0, ..y.unwrap() });
                let y = y.unwrap_or(Drop { alpha: 0.0, ..x });
                Some(Drop {
                    y: f(x.y, y.y),
                    blur: f(x.blur, y.blur),
                    alpha: f(x.alpha, y.alpha),
                })
            }
        };
        Look {
            material: b.material,
            surface: b.surface,
            tint: f(a.tint, b.tint),
            tint_color: c(a.tint_color, b.tint_color),
            blur: f(a.blur, b.blur),
            frost_mix: f(a.frost_mix, b.frost_mix),
            frost_edge: f(a.frost_edge, b.frost_edge),
            saturation: f(a.saturation, b.saturation),
            clear_blur: f(a.clear_blur, b.clear_blur),
            clear_blur_edge: f(a.clear_blur_edge, b.clear_blur_edge),
            refraction: f(a.refraction, b.refraction),
            bend_depth: f(a.bend_depth, b.bend_depth),
            bend_curve: f(a.bend_curve, b.bend_curve),
            radial: f(a.radial, b.radial),
            dispersion: f(a.dispersion, b.dispersion),
            magnify: f(a.magnify, b.magnify),
            light: f(a.light, b.light),
            rim: f(a.rim, b.rim),
            rim_width: f(a.rim_width, b.rim_width),
            bevel: f(a.bevel, b.bevel),
            fresnel: f(a.fresnel, b.fresnel),
            inner: f(a.inner, b.inner),
            reflection: f(a.reflection, b.reflection),
            caustic: f(a.caustic, b.caustic),
            shadow: f(a.shadow, b.shadow),
            shadow_softness: f(a.shadow_softness, b.shadow_softness),
            shadow_offset: f(a.shadow_offset, b.shadow_offset),
            shadow_flush: b.shadow_flush,
            drops: [0, 1, 2].map(|i| drop(a.drops[i], b.drops[i])),
            border: line(a.border, b.border),
            outline: line(a.outline, b.outline),
            swell: b.swell,
            rest_height: b.rest_height,
        }
    }

    pub fn drops(mut self, drops: [Option<Drop>; 3]) -> Self {
        self.drops = drops;
        self
    }

    pub fn swell(mut self, swell: bool) -> Self {
        self.swell = swell;
        self
    }

    pub fn tint(mut self, tint: f32) -> Self {
        self.tint = tint;
        self
    }

    pub fn blur(mut self, blur: f32) -> Self {
        self.blur = blur;
        self
    }

    fn strength(&self) -> f32 {
        self.light.clamp(0.0, 3.0).max(1e-4)
    }

    /// Room the canvas keeps around a body of `width` × `height` px: beside it,
    /// above it and below it, for the swell and the drop shadow.
    pub fn room(&self, width: f32, height: f32) -> (f32, f32, f32) {
        let sh = self.rest_height.unwrap_or(height).max(1.0);
        let swell_room = if self.swell {
            (width * (PRESS_SCALE - 1.0) / 2.0).min(MAX_GROW_PX) + height * HOVER_GROW
        } else {
            0.0
        };
        let cast = self.shadow > 0.0;
        let softly = if self.swell { 34.0 } else { 34.0 * 0.6 } * self.shadow_softness.max(0.05) * 1.5;
        let below_share = ((if self.swell { 22.0 } else { 22.0 * 0.5 }) * self.shadow_offset.max(0.0) * 1.6
            + softly)
            / DESIGN_HEIGHT;
        let beside = if cast && self.shadow_softness > 1.0 {
            (sh * softly / DESIGN_HEIGHT).ceil() + 8.0
        } else {
            0.0
        };
        let mut x = 8f32.max((swell_room + 2.0).ceil()).max(beside);
        let mut above = 10f32.max((swell_room + 2.0).ceil()).max((beside / 3.0).ceil());
        let mut below = if cast {
            (sh * below_share.max(0.8) + 4.0).round()
        } else {
            above
        }
        .max(above);
        // A CSS shadow reaches three deviations (one and a half blurs) past its box.
        for drop in self.drops.iter().flatten() {
            let reach = (drop.blur * 1.5).ceil() + 2.0;
            x = x.max(reach);
            above = above.max(reach - drop.y);
            below = below.max(reach + drop.y);
        }
        (x, above, below)
    }
}

/// What the shader is told about one frame of one glass. Lengths are logical
/// px, positions in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// The body as drawn (swollen), and the height it is shaded for.
    pub center: [f32; 2],
    pub half: [f32; 2],
    pub rest_height: f32,
    /// Corner radii (top left, top right, bottom right, bottom left); `None` is a pill.
    pub corners: Option<[f32; 4]>,
    /// The room the glass and its shadow take: x, y, width, height.
    pub canvas: [f32; 4],
    /// How far a press has gone in (0-1, a spring: it may swing past).
    pub press: f32,
    /// Light of a press: centre from the body's centre, and how white (0-1).
    pub pointer: Option<([f32; 2], f32)>,
    /// How much of the glass shows, shadow and all (0-1).
    pub opacity: f32,
    /// Black at this opacity over the rest of the canvas (a dialog's dim).
    pub dim: f32,
}

impl Frame {
    /// Glass at rest in `bounds`: no press, no light, shown whole.
    pub fn still(look: &Look, bounds: [f32; 4], corners: Option<[f32; 4]>) -> Self {
        let [x, y, w, h] = bounds;
        let (beside, above, below) = look.room(w, h);
        Self {
            center: [x + w / 2.0, y + h / 2.0],
            half: [w / 2.0, h / 2.0],
            rest_height: h,
            corners,
            canvas: [x - beside, y - above, w + 2.0 * beside, h + above + below],
            press: 0.0,
            pointer: None,
            opacity: 1.0,
            dim: 0.0,
        }
    }
}

/// Floats in the shader's uniform block: 26 vec4s, see `Glass` in glass.wgsl.
pub const UNIFORM_FLOATS: usize = 104;

/// The kit's Card's shadow: `0 16.5px 36px rgba(0,0,0,.08), 0 26.4px 55.9px rgba(0,0,0,.08)`.
pub const CARD_DROPS: [Option<Drop>; 3] = [
    Some(Drop {
        y: 16.5,
        blur: 36.0,
        alpha: 0.08,
    }),
    Some(Drop {
        y: 26.4,
        blur: 55.9,
        alpha: 0.08,
    }),
    None,
];

/// Whether glass on this palette is dark glass: the page is darker than mid-grey.
pub fn is_dark(palette: &Palette) -> bool {
    luma(rgb(palette.surface)) < 0.5
}

/// Where the backdrop texture lies in the frame (physical px).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Backdrop {
    pub origin: [f32; 2],
    pub size: [f32; 2],
    /// The part of it that holds the frame.
    pub min: [f32; 2],
    pub max: [f32; 2],
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rgb(c: Color) -> [f32; 3] {
    [c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0]
}

fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

impl Look {
    /// The shader's values for `frame` at `scale` (device px per logical px), in a
    /// window of `window` logical px.
    pub fn uniforms(
        &self,
        frame: &Frame,
        scale: f32,
        backdrop: &Backdrop,
        srgb_target: bool,
        window: [f32; 2],
    ) -> [f32; UNIFORM_FLOATS] {
        let sh = self.rest_height.unwrap_or(frame.rest_height).max(1.0);
        let unit = sh / DESIGN_HEIGHT;
        let pc = frame.press.clamp(0.0, 1.0);
        let strength = self.strength();
        let [hx, hy] = frame.half;
        let clear = matches!(self.material, Material::Clear);

        let bevel_base = lerp(DESIGN_HEIGHT * 0.42, 62.0, pc);
        let corner = frame.corners.map(|c| c.iter().copied().fold(0.0f32, f32::max));
        let bevel = match corner {
            None => bevel_base,
            Some(r) => bevel_base.min(r / unit * 1.2),
        } * self.bevel.max(0.05);
        let band = if clear && corner.is_some() {
            bevel_base * 0.35 * self.bend_depth.max(0.05)
        } else {
            0.0
        };
        let to_du = |c: f32| (c.min(hx - 0.5).min(hy - 0.5) / unit).max(0.0);
        let radius = to_du(corner.unwrap_or(999.0));
        let corners = frame.corners.map_or([radius; 4], |c| c.map(to_du));
        let field_max = ((hx.min(hy) - 0.5) / unit).max(0.0);
        let field = |c: f32| c.max(band).min(field_max);

        let shadow = 0.12 * lerp(0.55, 1.0, pc) * self.shadow.max(0.0);
        let shadow_soft = 34.0 * lerp(0.6, 1.0, pc) * self.shadow_softness.max(0.05);
        let shadow_offset = 22.0 * lerp(0.5, 1.0, pc) * self.shadow_offset.max(0.0);

        let surface = rgb(self.surface);
        let color = match self.material {
            Material::Clear => rgb(self.tint_color),
            Material::Tinted(fill) => {
                let a = fill.a as f32 / 255.0;
                let f = rgb(fill);
                [0, 1, 2].map(|i| surface[i] + (f[i] - surface[i]) * a)
            }
        };

        let line = |l: Option<Line>| l.filter(|l| l.alpha > 0.0);
        let outline = line(self.outline);
        let outlined = outline.map_or(0.0, |o| o.width.max(0.0));
        let border = line(self.border);
        let border_width = border.map_or(0.0, |b| (b.width.max(0.0) + outlined) / unit);
        let border_rgba = border.map_or([color[0], color[1], color[2], 0.0], |b| {
            let c = rgb(b.color);
            [c[0], c[1], c[2], (b.alpha * b.color.a as f32 / 255.0).clamp(0.0, 1.0)]
        });
        let outline_rgba = outline.map_or([0.0; 4], |o| {
            let c = rgb(o.color);
            [c[0], c[1], c[2], (o.alpha * o.color.a as f32 / 255.0).clamp(0.0, 1.0)]
        });

        let pointer = frame.pointer.map_or([0.0, 0.0, 1.0, 0.0], |(at, shine)| {
            let page = luma(surface);
            let span = (crate::motion::light::SIZE * 2.0 * hx.max(hy))
                .clamp(crate::motion::light::SIZE_MIN, crate::motion::light::SIZE_MAX);
            let white = shine.clamp(0.0, 1.0)
                * lerp(
                    crate::motion::light::STRENGTH_DARK,
                    crate::motion::light::STRENGTH,
                    smooth(0.25, 0.6, page),
                )
                .clamp(0.0, 1.0);
            [at[0] / unit, at[1] / unit, span / unit, white]
        });

        let radial = if clear { self.radial.max(0.0) } else { 0.0 };
        let drop = |d: Option<Drop>| {
            d.filter(|d| d.alpha > 0.0)
                .map_or([0.0; 4], |d| [d.y / unit, d.blur.max(0.0) / unit, d.alpha.clamp(0.0, 1.0), 0.0])
        };
        let [d1, d2, d3] = self.drops.map(drop);

        let device_unit = unit * scale;
        [
            // body
            frame.center[0] * scale,
            frame.center[1] * scale,
            (hx / unit).max(0.5),
            (hy / unit).max(0.5),
            // corners, field_corners
            corners[0],
            corners[1],
            corners[2],
            corners[3],
            field(corners[0]),
            field(corners[1]),
            field(corners[2]),
            field(corners[3]),
            // canvas
            frame.canvas[0] * scale,
            frame.canvas[1] * scale,
            frame.canvas[2] * scale,
            frame.canvas[3] * scale,
            // tex, tex_clamp
            backdrop.origin[0],
            backdrop.origin[1],
            backdrop.size[0],
            backdrop.size[1],
            backdrop.min[0],
            backdrop.min[1],
            backdrop.max[0],
            backdrop.max[1],
            // scale
            device_unit,
            1.0 / device_unit,
            1.0 / unit,
            band,
            // optics
            bevel.max(2.0),
            if clear { lerp(44.0, 37.0, pc) * self.refraction.max(0.0) } else { 0.0 },
            if clear { self.magnify.max(0.0) } else { 0.0 },
            if clear { self.dispersion.max(0.0) } else { 0.0 },
            // blur
            if clear { self.clear_blur.max(0.0) } else { 0.0 },
            if clear { self.clear_blur_edge.max(0.0) } else { 0.0 },
            (device_unit / 2.27).max(1e-3).log2(),
            if clear { self.tint.clamp(0.0, 1.0) } else { 0.0 },
            // frost
            if clear { self.blur.max(0.0) / unit } else { 0.0 },
            self.frost_mix.clamp(0.0, 1.0),
            self.frost_edge.max(0.05),
            self.saturation.max(0.0),
            // bend
            self.bend_curve.max(0.05),
            0.35 * self.bend_depth.max(0.05),
            if clear { 1.0 } else { 0.0 },
            0.2,
            // light1: rim, caustic, inner, top reflection
            0.55 * strength * self.rim,
            0.08 * strength * self.caustic,
            0.1 * strength * self.inner,
            0.3 * strength * self.reflection,
            // light2: top base, rim width, fresnel, light mix
            0.02 * strength * self.reflection,
            self.rim_width.max(0.05),
            0.02 * self.fresnel,
            0.0,
            // light3: light direction (straight up), bounce, sRGB target
            0.0,
            -1.0,
            BOUNCE,
            if srgb_target { 1.0 } else { 0.0 },
            // shadow
            shadow,
            shadow_soft,
            shadow_offset,
            if self.shadow_flush { 1.0 } else { 0.0 },
            // surface, color
            surface[0],
            surface[1],
            surface[2],
            1.0,
            color[0],
            color[1],
            color[2],
            1.0,
            // border, outline
            border_rgba[0],
            border_rgba[1],
            border_rgba[2],
            border_rgba[3],
            outline_rgba[0],
            outline_rgba[1],
            outline_rgba[2],
            outline_rgba[3],
            // lines
            border_width,
            outlined / unit,
            0.0,
            0.0,
            // glow
            0.0,
            0.0,
            0.0,
            0.0,
            // pointer
            pointer[0],
            pointer[1],
            pointer[2],
            pointer[3],
            // radial, opacity
            radial * window[0] / unit,
            radial * window[1] / unit,
            frame.opacity.clamp(0.0, 1.0),
            frame.dim.clamp(0.0, 1.0),
            // drops
            d1[0],
            d1[1],
            d1[2],
            d1[3],
            d2[0],
            d2[1],
            d2[2],
            d2[3],
            d3[0],
            d3[1],
            d3[2],
            d3[3],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tokens;

    fn frame(width: f32, height: f32) -> Frame {
        Frame {
            center: [100.0, 50.0],
            half: [width / 2.0, height / 2.0],
            rest_height: height,
            corners: None,
            canvas: [0.0, 0.0, 200.0, 100.0],
            press: 0.0,
            pointer: None,
            opacity: 1.0,
            dim: 0.0,
        }
    }

    const WINDOW: [f32; 2] = [1000.0, 800.0];

    const BACKDROP: Backdrop = Backdrop {
        origin: [0.0, 0.0],
        size: [200.0, 100.0],
        min: [0.5, 0.5],
        max: [199.5, 99.5],
    };

    #[test]
    fn a_48px_button_at_rest_has_the_kits_values() {
        let tokens = Tokens::default();
        let look = Look::clear(tokens.palette(true));
        let u = look.uniforms(&frame(96.0, 48.0), 1.0, &BACKDROP, false, WINDOW);
        // 0.4 px per design unit; the pill's radius is its half height.
        assert!((u[24] - 0.4).abs() < 1e-6);
        assert!((u[3] - 60.0).abs() < 1e-4);
        assert!((u[4] - (23.5 / 0.4)).abs() < 1e-3);
        // bevel 120 × 0.42, refraction 44, tint 0.6, rim 0.55.
        assert!((u[28] - 50.4).abs() < 1e-4);
        assert!((u[29] - 44.0).abs() < 1e-6);
        assert!((u[35] - 0.6).abs() < 1e-6);
        assert!((u[44] - 0.55).abs() < 1e-6);
        // Tinted with the page's colour (the kit's is black on a dark page).
        let surface = tokens.palette(true).surface;
        let expected = [surface.r, surface.g, surface.b].map(|c| f32::from(c) / 255.0);
        assert_eq!(&u[68..71], &expected);
    }

    #[test]
    fn tinted_glass_does_not_bend() {
        let tokens = Tokens::default();
        let look = Look::tinted(tokens.palette(false), Color::rgb(0x32, 0x91, 0xff));
        let u = look.uniforms(&frame(96.0, 48.0), 2.0, &BACKDROP, false, WINDOW);
        assert_eq!(u[42], 0.0);
        assert_eq!(u[29], 0.0);
        assert_eq!(u[35], 0.0);
    }

    #[test]
    fn edge_glass_has_no_radial_bend_and_shows_whole() {
        let tokens = Tokens::default();
        let u = Look::clear(tokens.palette(true)).uniforms(&frame(96.0, 48.0), 1.0, &BACKDROP, false, WINDOW);
        assert_eq!(&u[88..91], &[0.0, 0.0, 1.0]);
        assert_eq!(&u[92..104], &[0.0; 12]);
    }

    #[test]
    fn a_pane_bends_towards_its_centre_by_a_share_of_the_window() {
        let tokens = Tokens::default();
        let look = Look::pane(tokens.palette(true));
        // A 120 px pane: one px per design unit, so 6.5% of the window in px.
        let u = look.uniforms(&frame(400.0, 120.0), 1.0, &BACKDROP, false, WINDOW);
        assert!((u[88] - 65.0).abs() < 1e-3);
        assert!((u[89] - 52.0).abs() < 1e-3);
        // Frost 10.25, mix 0.89, rim 1.15, saturation 1.5; no light; a white 79% line on dark glass.
        assert!((u[36] - 10.25).abs() < 1e-4);
        assert_eq!(&u[37..40], &[0.89, 1.15, 1.5]);
        assert!(u[44] < 1e-3);
        assert!((u[71] - 0.79).abs() < 1e-6);
        assert_eq!(&u[64..67], &[0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_light_card_casts_its_css_shadow() {
        let tokens = Tokens::default();
        let look = Look::card(tokens.palette(false));
        let u = look.uniforms(&frame(240.0, 120.0), 1.0, &BACKDROP, false, WINDOW);
        assert_eq!(&u[92..95], &[16.5, 36.0, 0.08]);
        assert_eq!(&u[96..99], &[26.4, 55.9, 0.08]);
        // White tint at 85%, no line on light glass.
        assert!((u[35] - 0.85).abs() < 1e-6);
        assert_eq!(&u[64..67], &[1.0, 1.0, 1.0]);
        assert_eq!(u[71], 0.0);
        // Room for it below: 26.4 + 1.5 × 55.9.
        let (_, above, below) = look.room(240.0, 120.0);
        assert!(below >= 26.4 + 1.5 * 55.9, "{below}");
        assert!(above >= 1.5 * 55.9 - 26.4, "{above}");
    }

    #[test]
    fn mixing_glass_runs_from_one_look_to_the_other() {
        let tokens = Tokens::default();
        let palette = tokens.palette(false);
        let (a, b) = (Look::clear(palette), Look::pane(palette));
        assert_eq!(Look::mix(&a, &b, 0.0).tint, a.tint);
        assert_eq!(Look::mix(&a, &b, 1.0), b);
        let half = Look::mix(&a, &b, 0.5);
        assert!((half.blur - 10.25 / 2.0).abs() < 1e-5);
        assert!((half.radial - 0.0325).abs() < 1e-6);
        // The pane's line comes in from nothing.
        assert!((half.border.unwrap().alpha - 0.04).abs() < 1e-6);
    }

    #[test]
    fn room_keeps_space_for_the_shadow_below() {
        let tokens = Tokens::default();
        let (x, above, below) = Look::clear(tokens.palette(false)).room(96.0, 48.0);
        assert!(x >= 8.0 && above >= 10.0);
        assert!(below >= 0.8 * 48.0, "{below}");
    }
}
