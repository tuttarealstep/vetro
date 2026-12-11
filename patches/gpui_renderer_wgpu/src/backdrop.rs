//! Backdrop shaders (patch of vetro): a primitive whose fragment shader reads what the
//! window drew beneath it.
//!
//! When a frame holds one, the renderer ends its pass there, copies the part of the target
//! the shader may read into a texture, builds that texture's mip chain, and starts a new
//! pass that keeps what was drawn. Each backdrop sees every backdrop before it.

use gpui::{BACKDROP_PRELUDE, BackdropShader, MAX_BACKDROP_PARAMS, PaintBackdrop};
use gpui_util::collections::FxHashMap;
#[cfg(target_family = "wasm")]
use std::{cell::Cell, rc::Rc};

const MIP_SHADER: &str = r#"
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_mip(@builtin(vertex_index) vertex_id: u32) -> Varying {
    // One triangle that covers the target.
    let uv = vec2<f32>(f32((vertex_id << 1u) & 2u), f32(vertex_id & 2u));
    var out: Varying;
    out.position = vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    out.uv = uv;
    return out;
}

@fragment
fn fs_mip(input: Varying) -> @location(0) vec4<f32> {
    // The bilinear tap at the centre of each 2x2 block averages it.
    return textureSampleLevel(source, source_sampler, input.uv, 0.0);
}
"#;

/// The most mip levels kept: enough for a frost of a few dozen pixels.
const MAX_MIPS: u32 = 7;

/// Bytes of the frame block, padded to the uniform offset alignment of every device.
const FRAME_BLOCK: u64 = 256;
const PARAMS_BLOCK: u64 = (MAX_BACKDROP_PARAMS * 4) as u64;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameUniform {
    viewport_size: [f32; 2],
    origin: [f32; 2],
    size: [f32; 2],
    mask_origin: [f32; 2],
    mask_size: [f32; 2],
    mip_count: f32,
    premultiplied: f32,
}

struct BackdropTexture {
    texture: wgpu::Texture,
    /// One view per level, to render each from the one above.
    level_views: Vec<wgpu::TextureView>,
    /// Level `i` read as the source of level `i + 1`.
    mip_bind_groups: Vec<wgpu::BindGroup>,
    full_view: wgpu::TextureView,
    mips: u32,
}

struct BackdropPipeline {
    pipeline: wgpu::RenderPipeline,
    #[cfg(target_family = "wasm")]
    invalid: Rc<Cell<bool>>,
}

pub(crate) struct BackdropRenderer {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
    mip_layout: wgpu::BindGroupLayout,
    mip_pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    pipelines: FxHashMap<(usize, wgpu::TextureFormat), Option<BackdropPipeline>>,
    texture: Option<BackdropTexture>,
}

/// One backdrop of this frame, ready to record.
pub(crate) struct PreparedBackdrop {
    pipeline_key: (usize, wgpu::TextureFormat),
    bind_group: wgpu::BindGroup,
    /// The part of the target the shader may read: x, y, width, height in device pixels.
    copy: [u32; 4],
}

impl BackdropRenderer {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let uniform = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("backdrop_layout"),
            entries: &[uniform(0), uniform(1), texture(2), sampler(3)],
        });
        let mip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("backdrop_mip_layout"),
            entries: &[texture(0), sampler(1)],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("backdrop_pipeline_layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("backdrop_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Self {
            layout,
            pipeline_layout,
            sampler,
            mip_layout,
            mip_pipeline: None,
            pipelines: FxHashMap::default(),
            texture: None,
        }
    }

    fn pipeline(
        &mut self,
        device: &wgpu::Device,
        shader: &'static BackdropShader,
        format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> (usize, wgpu::TextureFormat) {
        let key = (shader as *const BackdropShader as usize, format);
        if self.pipelines.contains_key(&key) {
            return key;
        }
        let source = format!("{BACKDROP_PRELUDE}\n{}", shader.source);
        // Keep shader validation errors separate from drawing errors.
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(shader.label),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(shader.label),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_backdrop"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let validation = scope.pop();
        #[cfg(not(target_family = "wasm"))]
        let cached = match pollster_block_on(validation) {
            Some(error) => {
                log::error!("backdrop shader {:?} failed: {error}", shader.label);
                None
            }
            None => Some(BackdropPipeline { pipeline }),
        };
        #[cfg(target_family = "wasm")]
        let cached = {
            // WebGPU queues validation in the same order as rendering, but JavaScript
            // must regain control before the promise can report an invalid pipeline.
            let invalid = Rc::new(Cell::new(false));
            let result = Rc::clone(&invalid);
            wasm_bindgen_futures::spawn_local(async move {
                if let Some(error) = validation.await {
                    result.set(true);
                    log::error!("backdrop shader {:?} failed: {error}", shader.label);
                }
            });
            Some(BackdropPipeline { pipeline, invalid })
        };
        self.pipelines.insert(key, cached);
        key
    }

    fn ensure_texture(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, width: u32, height: u32) {
        if let Some(texture) = &self.texture
            && texture.texture.width() == width
            && texture.texture.height() == height
            && texture.texture.format() == format
        {
            return;
        }
        let mips = (32 - width.max(height).leading_zeros()).clamp(1, MAX_MIPS);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("backdrop_texture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let level_views: Vec<_> = (0..mips)
            .map(|level| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let mip_bind_groups = level_views[..level_views.len() - 1]
            .iter()
            .map(|view| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("backdrop_mip"),
                    layout: &self.mip_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    ],
                })
            })
            .collect();
        let full_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.texture = Some(BackdropTexture { texture, level_views, mip_bind_groups, full_view, mips });
    }

    fn ensure_mip_pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        if self.mip_pipeline.as_ref().is_some_and(|(f, _)| *f == format) {
            return;
        }
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("backdrop_mip"),
            source: wgpu::ShaderSource::Wgsl(MIP_SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("backdrop_mip"),
            bind_group_layouts: &[Some(&self.mip_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("backdrop_mip"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_mip"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_mip"),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        self.mip_pipeline = Some((format, pipeline));
    }

    /// Compiles what the frame's backdrops need and writes their uniforms. Returns nothing
    /// when the target cannot be copied from, in which case the backdrops are skipped.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        target: &wgpu::Texture,
        depth_format: wgpu::TextureFormat,
        premultiplied: bool,
        backdrops: &[PaintBackdrop],
    ) -> Option<Vec<Option<PreparedBackdrop>>> {
        if backdrops.is_empty() || !target.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            return None;
        }
        let format = target.format();
        let (width, height) = (target.width(), target.height());
        self.ensure_texture(device, format, width, height);
        self.ensure_mip_pipeline(device, format);
        let mips = self.texture.as_ref()?.mips;

        let prepared = backdrops
            .iter()
            .map(|backdrop| {
                let key = self.pipeline(device, backdrop.shader, format, depth_format);
                let _pipeline = self.pipelines.get(&key)?.as_ref()?;
                #[cfg(target_family = "wasm")]
                if _pipeline.invalid.get() {
                    return None;
                }
                let bounds = backdrop.bounds;
                let reach = backdrop.reach.0.max(0.);
                let clamp_x = |v: f32| v.floor().clamp(0., width as f32) as u32;
                let clamp_y = |v: f32| v.floor().clamp(0., height as f32) as u32;
                let (x0, y0) = (clamp_x(bounds.origin.x.0 - reach), clamp_y(bounds.origin.y.0 - reach));
                let (x1, y1) = (
                    clamp_x((bounds.origin.x.0 + bounds.size.width.0 + reach).ceil()),
                    clamp_y((bounds.origin.y.0 + bounds.size.height.0 + reach).ceil()),
                );
                if x1 <= x0 || y1 <= y0 {
                    return None;
                }
                let mask = backdrop.content_mask.bounds;
                let frame = FrameUniform {
                    viewport_size: [width as f32, height as f32],
                    origin: [bounds.origin.x.0, bounds.origin.y.0],
                    size: [bounds.size.width.0, bounds.size.height.0],
                    mask_origin: [mask.origin.x.0, mask.origin.y.0],
                    mask_size: [mask.size.width.0, mask.size.height.0],
                    mip_count: mips as f32,
                    premultiplied: if premultiplied { 1. } else { 0. },
                };
                let mut bytes = vec![0u8; (FRAME_BLOCK + PARAMS_BLOCK) as usize];
                bytes[..size_of::<FrameUniform>()].copy_from_slice(bytemuck::bytes_of(&frame));
                let params: &[u8] = bytemuck::cast_slice(&backdrop.params);
                let start = FRAME_BLOCK as usize;
                bytes[start..start + params.len()].copy_from_slice(params);
                let buffer = wgpu::util::DeviceExt::create_buffer_init(
                    device,
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("backdrop_uniforms"),
                        contents: &bytes,
                        usage: wgpu::BufferUsages::UNIFORM,
                    },
                );
                let texture = self.texture.as_ref()?;
                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("backdrop"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &buffer,
                                offset: 0,
                                size: wgpu::BufferSize::new(FRAME_BLOCK),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &buffer,
                                offset: FRAME_BLOCK,
                                size: wgpu::BufferSize::new(PARAMS_BLOCK),
                            }),
                        },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&texture.full_view) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    ],
                });
                Some(PreparedBackdrop { pipeline_key: key, bind_group, copy: [x0, y0, x1 - x0, y1 - y0] })
            })
            .collect();
        Some(prepared)
    }

    /// Copies what the backdrop may read from `target` and builds the mip chain over it.
    /// Must be called with no render pass open on `encoder`.
    pub(crate) fn capture(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::Texture, prepared: &PreparedBackdrop) {
        let Some(texture) = &self.texture else { return };
        let [x, y, width, height] = prepared.copy;
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: target,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &texture.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        let Some((_, mip_pipeline)) = &self.mip_pipeline else { return };
        for level in 1..texture.mips {
            let level_width = (texture.texture.width() >> level).max(1);
            let level_height = (texture.texture.height() >> level).max(1);
            // Only the copied region (and one texel around it) changes.
            let sx = (x >> level).saturating_sub(1);
            let sy = (y >> level).saturating_sub(1);
            let ex = ((x + width) >> level).saturating_add(2).min(level_width);
            let ey = ((y + height) >> level).saturating_add(2).min(level_height);
            if ex <= sx || ey <= sy {
                continue;
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("backdrop_mip"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &texture.level_views[level as usize],
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    depth_slice: None,
                })],
                ..Default::default()
            });
            pass.set_scissor_rect(sx, sy, ex - sx, ey - sy);
            pass.set_pipeline(mip_pipeline);
            pass.set_bind_group(0, &texture.mip_bind_groups[level as usize - 1], &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Draws one prepared backdrop in an open pass.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, prepared: &PreparedBackdrop) {
        let Some(Some(pipeline)) = self.pipelines.get(&prepared.pipeline_key) else { return };
        pass.set_pipeline(&pipeline.pipeline);
        pass.set_bind_group(0, &prepared.bind_group, &[]);
        pass.draw(0..4, 0..1);
    }
}

/// Waits on a future that the device resolves synchronously on native backends.
#[cfg(not(target_family = "wasm"))]
fn pollster_block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::task::{Context, Poll, Wake, Waker};
    struct Noop;
    impl Wake for Noop {
        fn wake(self: std::sync::Arc<Self>) {}
    }
    let waker = Waker::from(std::sync::Arc::new(Noop));
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
        std::thread::yield_now();
    }
}
