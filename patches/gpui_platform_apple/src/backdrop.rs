use std::{collections::HashMap, mem, ptr};

use anyhow::{Context, Result};
use gpui::{BACKDROP_PRELUDE, BackdropShader, MAX_BACKDROP_PARAMS, PaintBackdrop};
use naga::{ResourceBinding, back::msl, valid};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_foundation::NSString;
use objc2_metal::{
    MTLBlendFactor, MTLBlitCommandEncoder, MTLCommandBuffer, MTLCommandEncoder, MTLDevice, MTLOrigin, MTLPixelFormat, MTLPrimitiveType,
    MTLRenderCommandEncoder, MTLRenderPipelineState, MTLSamplerAddressMode, MTLSamplerDescriptor, MTLSamplerMinMagFilter,
    MTLSamplerMipFilter, MTLSamplerState, MTLSize, MTLStorageMode, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};

use super::build_pipeline_state_with_source_blend;

type Texture = Retained<ProtocolObject<dyn MTLTexture>>;
type Pipeline = Retained<ProtocolObject<dyn MTLRenderPipelineState>>;

// These slots are separate from GPUI's scene-wide vertex bindings.
const FRAME_SLOT: u8 = 8;
const PARAMS_SLOT: u8 = 9;

#[derive(Default)]
pub(super) struct BackdropRenderer {
    pipelines: HashMap<(usize, usize), Option<Pipeline>>,
    texture: Option<Texture>,
    sampler: Option<Retained<ProtocolObject<dyn MTLSamplerState>>>,
}

impl BackdropRenderer {
    pub(super) fn pipeline(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        shader: &'static BackdropShader,
        format: MTLPixelFormat,
    ) -> Option<Pipeline> {
        let key = (shader as *const BackdropShader as usize, format.0);
        self.pipelines
            .entry(key)
            .or_insert_with(|| match compile_pipeline(device, shader, format) {
                Ok(pipeline) => Some(pipeline),
                Err(error) => {
                    log::error!("Metal backdrop shader {:?}: {error:#}", shader.label);
                    None
                }
            })
            .clone()
    }

    pub(super) fn capture(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        command_buffer: &ProtocolObject<dyn MTLCommandBuffer>,
        target: &ProtocolObject<dyn MTLTexture>,
    ) -> Result<()> {
        let width = target.width();
        let height = target.height();
        let format = target.pixelFormat();
        if self.sampler.is_none() {
            let descriptor = MTLSamplerDescriptor::new();
            descriptor.setMinFilter(MTLSamplerMinMagFilter::Linear);
            descriptor.setMagFilter(MTLSamplerMinMagFilter::Linear);
            descriptor.setMipFilter(MTLSamplerMipFilter::Linear);
            descriptor.setSAddressMode(MTLSamplerAddressMode::ClampToEdge);
            descriptor.setTAddressMode(MTLSamplerAddressMode::ClampToEdge);
            self.sampler = Some(device.newSamplerStateWithDescriptor(&descriptor).context("creating Metal backdrop sampler")?);
        }
        if !self
            .texture
            .as_ref()
            .is_some_and(|texture| texture.width() == width && texture.height() == height && texture.pixelFormat() == format)
        {
            let descriptor = MTLTextureDescriptor::new();
            unsafe {
                descriptor.setWidth(width);
                descriptor.setHeight(height);
                descriptor.setMipmapLevelCount(((usize::BITS - width.max(height).leading_zeros()) as usize).min(7));
            }
            descriptor.setPixelFormat(format);
            descriptor.setStorageMode(MTLStorageMode::Private);
            descriptor.setUsage(MTLTextureUsage::ShaderRead);
            self.texture = Some(device.newTextureWithDescriptor(&descriptor).context("creating Metal backdrop texture")?);
        }
        let texture = self.texture.as_ref().context("missing Metal backdrop snapshot")?;
        let blit = command_buffer.blitCommandEncoder().context("creating backdrop blit encoder")?;
        let origin = MTLOrigin { x: 0, y: 0, z: 0 };
        let size = MTLSize { width, height, depth: 1 };
        unsafe {
            blit.copyFromTexture_sourceSlice_sourceLevel_sourceOrigin_sourceSize_toTexture_destinationSlice_destinationLevel_destinationOrigin(
                target, 0, 0, origin, size, texture, 0, 0, origin,
            );
        }
        if texture.mipmapLevelCount() > 1 {
            blit.generateMipmapsForTexture(texture);
        }
        blit.endEncoding();
        Ok(())
    }

    pub(super) fn draw(
        &self,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        pipeline: &ProtocolObject<dyn MTLRenderPipelineState>,
        backdrop: &PaintBackdrop,
    ) -> Result<()> {
        let texture = self.texture.as_ref().context("missing Metal backdrop snapshot")?;
        let sampler = self.sampler.as_ref().context("missing Metal backdrop sampler")?;
        let bounds = backdrop.bounds;
        let mask = backdrop.content_mask.bounds;
        let frame = [
            texture.width() as f32,
            texture.height() as f32,
            bounds.origin.x.0,
            bounds.origin.y.0,
            bounds.size.width.0,
            bounds.size.height.0,
            mask.origin.x.0,
            mask.origin.y.0,
            mask.size.width.0,
            mask.size.height.0,
            texture.mipmapLevelCount() as f32,
            1.,
        ];
        let mut params = [0.; MAX_BACKDROP_PARAMS];
        params[..backdrop.params.len()].copy_from_slice(&backdrop.params);
        encoder.setRenderPipelineState(pipeline);
        // Binding indices match the shader translation's entry-point resources.
        unsafe {
            encoder.setVertexBytes_length_atIndex(ptr::NonNull::from(&frame).cast(), mem::size_of_val(&frame), usize::from(FRAME_SLOT));
            encoder.setFragmentBytes_length_atIndex(ptr::NonNull::from(&frame).cast(), mem::size_of_val(&frame), usize::from(FRAME_SLOT));
            encoder.setFragmentBytes_length_atIndex(
                ptr::NonNull::from(&params).cast(),
                mem::size_of_val(&params),
                usize::from(PARAMS_SLOT),
            );
            encoder.setFragmentTexture_atIndex(Some(texture), 0);
            encoder.setFragmentSamplerState_atIndex(Some(sampler), 0);
            encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::TriangleStrip, 0, 4);
        }
        Ok(())
    }
}

fn compile_pipeline(device: &ProtocolObject<dyn MTLDevice>, shader: &BackdropShader, format: MTLPixelFormat) -> Result<Pipeline> {
    let source = format!("{BACKDROP_PRELUDE}\n{}", shader.source);
    let module = naga::front::wgsl::parse_str(&source).map_err(|error| anyhow::anyhow!("{}", error.emit_to_string(&source)))?;
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty()).validate(&module)?;
    let resources = msl::EntryPointResources {
        resources: [
            msl::BindTarget { buffer: Some(FRAME_SLOT), ..Default::default() },
            msl::BindTarget { buffer: Some(PARAMS_SLOT), ..Default::default() },
            msl::BindTarget { texture: Some(0), ..Default::default() },
            msl::BindTarget { sampler: Some(msl::BindSamplerTarget::Resource(0)), ..Default::default() },
        ]
        .into_iter()
        .enumerate()
        .map(|(binding, target)| (ResourceBinding { group: 0, binding: binding as u32 }, target))
        .collect(),
        ..Default::default()
    };
    let options = msl::Options {
        lang_version: (2, 0),
        fake_missing_bindings: false,
        per_entry_point_map: [("vs_backdrop".into(), resources.clone()), ("fs_main".into(), resources)].into_iter().collect(),
        ..Default::default()
    };
    let (source, translation) = msl::write_string(&module, &info, &options, &msl::PipelineOptions::default())?;
    let entry = |name| -> Result<&str> {
        let index = module.entry_points.iter().position(|point| point.name == name).context("missing backdrop entry point")?;
        translation.entry_point_names[index].as_deref().map_err(|error| anyhow::anyhow!("{error}"))
    };
    let library =
        device.newLibraryWithSource_options_error(&NSString::from_str(&source), None).context("compiling Metal backdrop shader")?;
    build_pipeline_state_with_source_blend(
        device,
        &library,
        shader.label,
        entry("vs_backdrop")?,
        entry("fs_main")?,
        format,
        true,
        MTLBlendFactor::One,
    )
}
