//! The glass on the GPU: each glass copies the part of the frame its canvas
//! covers into a texture of its own, builds that texture's mip chain (the kit
//! reads a mipped picture of the page) and draws itself over the frame.
//!
//! The controls' lens (`crate::controls`) is drawn the same way, with a shader
//! of its own.
//!
//! Copying the frame needs a window surface that is a copy source: see the
//! `backdrop-copy` branch of github.com/ondraplocica/iced. Without it the glass
//! is not drawn, and a warning is logged once.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use cosmic::iced::Rectangle;
use cosmic::iced::wgpu;
use cosmic::iced::widget::shader::{self, Viewport};

use super::look::{Backdrop, Frame, Look, UNIFORM_FLOATS};
use crate::controls::{LENS_FLOATS, LensDraw};

/// Mip levels a backdrop keeps at most: the kit's blur reaches about level 4.
const MAX_LEVELS: u32 = 6;

static WARNED_NO_COPY: AtomicBool = AtomicBool::new(false);

/// Floats in a slot's uniform buffer: room for either shader's.
const SLOT_FLOATS: usize = if UNIFORM_FLOATS > LENS_FLOATS { UNIFORM_FLOATS } else { LENS_FLOATS };

/// One frame of one glass, or of one control's lens.
#[derive(Debug)]
pub struct Primitive {
    pub(crate) id: u64,
    pub(crate) shader: Shader,
}

#[derive(Debug)]
pub(crate) enum Shader {
    Glass { look: Look, frame: Frame },
    Lens(LensDraw),
}

impl Primitive {
    /// The room it draws in (logical px): x, y, width, height.
    fn canvas(&self) -> [f32; 4] {
        match &self.shader {
            Shader::Glass { frame, .. } => frame.canvas,
            Shader::Lens(lens) => lens.canvas,
        }
    }
}

struct Texture {
    texture: wgpu::Texture,
    size: (u32, u32),
    /// The mip passes: each level's view as a target, and the level above as its source.
    targets: Vec<wgpu::TextureView>,
    sources: Vec<wgpu::BindGroup>,
    glass: wgpu::BindGroup,
}

struct Slot {
    uniforms: wgpu::Buffer,
    texture: Option<Texture>,
    /// The part of the frame copied this frame (physical px).
    region: Rectangle<u32>,
    used: bool,
}

pub struct Pipeline {
    glass: wgpu::RenderPipeline,
    lens: wgpu::RenderPipeline,
    glass_layout: wgpu::BindGroupLayout,
    mip: wgpu::RenderPipeline,
    mip_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    mip_sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    slots: HashMap<u64, Slot>,
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn render_pipeline(
    device: &wgpu::Device,
    label: &str,
    source: &str,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[layout],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let glass_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cosmic_glass.glass"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(1),
                sampler_entry(2),
            ],
        });
        let mip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cosmic_glass.mip"),
            entries: &[texture_entry(0), sampler_entry(1)],
        });
        let glass = render_pipeline(
            device,
            "cosmic_glass.glass",
            include_str!("glass.wgsl"),
            &glass_layout,
            format,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let lens = render_pipeline(
            device,
            "cosmic_glass.lens",
            include_str!("../controls/lens.wgsl"),
            &glass_layout,
            format,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let mip = render_pipeline(device, "cosmic_glass.mip", include_str!("mip.wgsl"), &mip_layout, format, None);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cosmic_glass.backdrop"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let mip_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cosmic_glass.mip"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            glass,
            lens,
            glass_layout,
            mip,
            mip_layout,
            sampler,
            mip_sampler,
            format,
            slots: HashMap::new(),
        }
    }

    fn trim(&mut self) {
        self.slots.retain(|_, slot| std::mem::take(&mut slot.used));
    }
}

impl Pipeline {
    fn texture(&self, device: &wgpu::Device, uniforms: &wgpu::Buffer, size: (u32, u32)) -> Texture {
        let levels = (32 - size.0.min(size.1).max(1).leading_zeros()).min(MAX_LEVELS);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cosmic_glass.backdrop"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let level = |i: u32| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: i,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let views: Vec<_> = (0..levels).map(level).collect();
        let sources = views[..views.len() - 1]
            .iter()
            .map(|view| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("cosmic_glass.mip"),
                    layout: &self.mip_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.mip_sampler),
                        },
                    ],
                })
            })
            .collect();
        let all = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let glass = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cosmic_glass.glass"),
            layout: &self.glass_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&all),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        Texture {
            texture,
            size,
            targets: views.into_iter().skip(1).collect(),
            sources,
            glass,
        }
    }
}

impl shader::Primitive for Primitive {
    type Pipeline = Pipeline;

    fn prepare(
        &self,
        pipeline: &mut Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor() as f32;
        let physical = viewport.physical_size();
        let [x, y, w, h] = self.canvas();
        // The canvas in the frame, snapped outwards to whole pixels.
        let left = (x * scale).floor().clamp(0.0, physical.width as f32) as u32;
        let top = (y * scale).floor().clamp(0.0, physical.height as f32) as u32;
        let right = ((x + w) * scale).ceil().clamp(0.0, physical.width as f32) as u32;
        let bottom = ((y + h) * scale).ceil().clamp(0.0, physical.height as f32) as u32;
        let region = Rectangle {
            x: left,
            y: top,
            width: right.saturating_sub(left),
            height: bottom.saturating_sub(top),
        };

        let mut slot = pipeline.slots.remove(&self.id).unwrap_or_else(|| Slot {
            uniforms: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("cosmic_glass.uniforms"),
                size: (SLOT_FLOATS * 4) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            texture: None,
            region,
            used: true,
        });
        slot.used = true;
        slot.region = region;
        let size = (region.width, region.height);
        if size.0 > 0 && size.1 > 0 {
            if slot.texture.as_ref().is_none_or(|t| t.size != size) {
                slot.texture = Some(pipeline.texture(device, &slot.uniforms, size));
            }
            let backdrop = Backdrop {
                origin: [region.x as f32, region.y as f32],
                size: [size.0 as f32, size.1 as f32],
                min: [0.5, 0.5],
                max: [size.0 as f32 - 0.5, size.1 as f32 - 0.5],
            };
            let srgb = pipeline.format.is_srgb();
            let data = match &self.shader {
                Shader::Glass { look, frame } => {
                    let window = viewport.logical_size();
                    look.uniforms(frame, scale, &backdrop, srgb, [window.width, window.height])
                        .to_vec()
                }
                Shader::Lens(lens) => lens.uniforms(scale, &backdrop, srgb).to_vec(),
            };
            let bytes: Vec<u8> = data.iter().flat_map(|f| f.to_ne_bytes()).collect();
            queue.write_buffer(&slot.uniforms, 0, &bytes);
        }
        pipeline.slots.insert(self.id, slot);
    }

    fn render(
        &self,
        pipeline: &Pipeline,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        clip_bounds: &Rectangle<u32>,
    ) {
        let Some(slot) = pipeline.slots.get(&self.id) else {
            return;
        };
        let Some(texture) = &slot.texture else {
            return;
        };
        let region = slot.region;
        if region.width == 0 || region.height == 0 || (region.width, region.height) != texture.size {
            return;
        }

        let source = target.texture();
        if !source.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            if !WARNED_NO_COPY.swap(true, Ordering::Relaxed) {
                log::warn!("cosmic-glass: the window surface cannot be copied, so glass is not drawn");
            }
            return;
        }
        if source.format() != pipeline.format
            || region.x + region.width > source.width()
            || region.y + region.height > source.height()
        {
            return;
        }

        // What is drawn so far under the canvas becomes the backdrop...
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: source,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: region.x,
                    y: region.y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &texture.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: region.width,
                height: region.height,
                depth_or_array_layers: 1,
            },
        );

        // ...with its mip chain...
        for (target, source) in texture.targets.iter().zip(&texture.sources) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cosmic_glass.mip"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipeline.mip);
            pass.set_bind_group(0, source, &[]);
            pass.draw(0..3, 0..1);
        }

        // ...and the glass is drawn over it, within the clip.
        let Some(clip) = intersect(clip_bounds, &region) else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cosmic_glass.glass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_scissor_rect(clip.x, clip.y, clip.width, clip.height);
        pass.set_pipeline(match self.shader {
            Shader::Glass { .. } => &pipeline.glass,
            Shader::Lens(_) => &pipeline.lens,
        });
        pass.set_bind_group(0, &texture.glass, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn intersect(a: &Rectangle<u32>, b: &Rectangle<u32>) -> Option<Rectangle<u32>> {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    (right > x && bottom > y).then(|| Rectangle {
        x,
        y,
        width: right - x,
        height: bottom - y,
    })
}
