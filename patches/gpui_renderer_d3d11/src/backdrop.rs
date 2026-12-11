use std::{collections::HashMap, ffi::CString, slice};

use anyhow::{Context, Result};
use gpui::{BACKDROP_PRELUDE, BackdropShader, MAX_BACKDROP_PARAMS, PaintBackdrop};
use naga::{ResourceBinding, back::hlsl, valid};
use windows::{
    Win32::Graphics::{
        Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP, Fxc::D3DCompile},
        Direct3D11::{
            D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_RESOURCE_MISC_GENERATE_MIPS, D3D11_TEXTURE2D_DESC,
            ID3D11BlendState, ID3D11Buffer, ID3D11DepthStencilView, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader,
            ID3D11RenderTargetView, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
        },
    },
    core::{PCSTR, s},
};

use super::{create_blend_state_with_source, create_constant_buffer, create_fragment_shader, create_vertex_shader, update_buffer};
use windows::Win32::Graphics::Direct3D11::D3D11_BLEND_ONE;

type Pipeline = (ID3D11VertexShader, ID3D11PixelShader);
type Params = [f32; MAX_BACKDROP_PARAMS];

#[derive(Default)]
pub(super) struct BackdropRenderer {
    pipelines: HashMap<usize, Option<Pipeline>>,
    resources: Option<Resources>,
}

struct Resources {
    texture: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    dimensions: [u32; 2],
    mip_count: u32,
    frame: ID3D11Buffer,
    params: ID3D11Buffer,
    blend: ID3D11BlendState,
}

impl Resources {
    fn new(device: &ID3D11Device, mut desc: D3D11_TEXTURE2D_DESC) -> Result<Self> {
        let dimensions = [desc.Width, desc.Height];
        let mip_count = (32 - desc.Width.max(desc.Height).leading_zeros()).min(7);
        desc.MipLevels = mip_count;
        desc.BindFlags = (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET).0 as u32;
        desc.MiscFlags = D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32;
        let mut texture = None;
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture))? };
        let texture = texture.context("creating Direct3D backdrop texture")?;
        let mut view = None;
        unsafe { device.CreateShaderResourceView(&texture, None, Some(&mut view))? };
        Ok(Self {
            texture,
            view: view.context("creating Direct3D backdrop view")?,
            dimensions,
            mip_count,
            frame: create_constant_buffer::<[f32; 12]>(device)?.context("creating backdrop frame constants")?,
            params: create_constant_buffer::<Params>(device)?.context("creating backdrop effect constants")?,
            blend: create_blend_state_with_source(device, D3D11_BLEND_ONE)?,
        })
    }
}

impl BackdropRenderer {
    pub(super) fn draw(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        target: &ID3D11Texture2D,
        target_view: &ID3D11RenderTargetView,
        depth_view: Option<&ID3D11DepthStencilView>,
        backdrop: &PaintBackdrop,
    ) -> Result<()> {
        let key = backdrop.shader as *const BackdropShader as usize;
        let Some((vertex, pixel)) = self
            .pipelines
            .entry(key)
            .or_insert_with(|| match compile_pipeline(device, backdrop.shader) {
                Ok(pipeline) => Some(pipeline),
                Err(error) => {
                    log::error!("Direct3D backdrop shader {:?}: {error:#}", backdrop.shader.label);
                    None
                }
            })
            .as_ref()
        else {
            return Ok(());
        };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { target.GetDesc(&mut desc) };
        let dimensions = [desc.Width, desc.Height];
        if !self.resources.as_ref().is_some_and(|resources| resources.dimensions == dimensions) {
            self.resources = Some(Resources::new(device, desc)?);
        }
        let resources = self.resources.as_ref().context("missing Direct3D backdrop resources")?;
        let bounds = backdrop.bounds;
        let mask = backdrop.content_mask.bounds;
        let frame = [
            desc.Width as f32,
            desc.Height as f32,
            bounds.origin.x.0,
            bounds.origin.y.0,
            bounds.size.width.0,
            bounds.size.height.0,
            mask.origin.x.0,
            mask.origin.y.0,
            mask.size.width.0,
            mask.size.height.0,
            resources.mip_count as f32,
            1.,
        ];
        let mut params = [0.; MAX_BACKDROP_PARAMS];
        params[..backdrop.params.len()].copy_from_slice(&backdrop.params);
        update_buffer(context, &resources.frame, &frame)?;
        update_buffer(context, &resources.params, &params)?;
        unsafe {
            // The target cannot simultaneously be an output and the source of the snapshot.
            context.OMSetRenderTargets(None, None);
            context.CopySubresourceRegion(&resources.texture, 0, 0, 0, 0, target, 0, None);
            context.GenerateMips(&resources.view);
            // The backdrop is drawn at the batch boundary and needs no depth test or write.
            context.OMSetRenderTargets(Some(&[Some(target_view.clone())]), None);
            context.OMSetBlendState(&resources.blend, None, u32::MAX);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            context.VSSetShader(vertex, None);
            context.PSSetShader(pixel, None);
            context.VSSetConstantBuffers(2, Some(&[Some(resources.frame.clone())]));
            context.PSSetConstantBuffers(2, Some(&[Some(resources.frame.clone()), Some(resources.params.clone())]));
            context.PSSetShaderResources(0, Some(&[Some(resources.view.clone())]));
            context.Draw(4, 0);
            context.PSSetShaderResources(0, Some(&[None]));
            context.OMSetRenderTargets(Some(&[Some(target_view.clone())]), depth_view);
        }
        Ok(())
    }
}

fn compile_pipeline(device: &ID3D11Device, shader: &BackdropShader) -> Result<Pipeline> {
    let (source, entries) = translate(shader)?;
    let vertex = compile(&source, &entries[0], s!("vs_5_0"))?;
    let pixel = compile(&source, &entries[1], s!("ps_5_0"))?;
    Ok((create_vertex_shader(device, &vertex)?, create_fragment_shader(device, &pixel)?))
}

fn translate(shader: &BackdropShader) -> Result<(String, [String; 2])> {
    // Naga's HLSL sampler heaps use DX12 bindings. Do the same linear filtering
    // with texture loads so the generated shader runs on Shader Model 5.0.
    let prelude = BACKDROP_PRELUDE
        .replace(
            "return textureSampleLevel(backdrop_texture, backdrop_sampler, device / frame.viewport_size, lod);",
            include_str!("backdrop_sample.wgsl"),
        )
        .replace("@group(0) @binding(3) var backdrop_sampler: sampler;", "");
    let source = format!("{prelude}\n{}", shader.source);
    let module = naga::front::wgsl::parse_str(&source).map_err(|error| anyhow::anyhow!("{}", error.emit_to_string(&source)))?;
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty()).validate(&module)?;
    let options = hlsl::Options {
        shader_model: hlsl::ShaderModel::V5_0,
        fake_missing_bindings: false,
        binding_map: [(0, 2), (1, 3), (2, 0)]
            .into_iter()
            .map(|(binding, register)| (ResourceBinding { group: 0, binding }, hlsl::BindTarget { register, ..Default::default() }))
            .collect(),
        ..Default::default()
    };
    let mut output = String::new();
    let pipeline = hlsl::PipelineOptions::default();
    let reflection = hlsl::Writer::new(&mut output, &options, &pipeline).write(&module, &info, None)?;
    let entry = |name| -> Result<String> {
        let index = module.entry_points.iter().position(|point| point.name == name).context("missing backdrop entry point")?;
        Ok(reflection.entry_point_names[index].clone()?)
    };
    Ok((output, [entry("vs_backdrop")?, entry("fs_main")?]))
}

fn compile(source: &str, entry: &str, profile: PCSTR) -> Result<Vec<u8>> {
    let entry = CString::new(entry)?;
    let mut code = None;
    let mut diagnostics = None;
    unsafe {
        let result = D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            PCSTR::null(),
            None,
            None,
            PCSTR(entry.as_ptr().cast()),
            profile,
            0,
            0,
            &mut code,
            Some(&mut diagnostics),
        );
        result.with_context(|| {
            diagnostics
                .as_ref()
                .map(|blob| {
                    let bytes = slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
                    String::from_utf8_lossy(bytes).into_owned()
                })
                .unwrap_or_else(|| "compiling Direct3D backdrop shader".into())
        })?;
        let code = code.context("Direct3D shader compiler returned no bytecode")?;
        Ok(slice::from_raw_parts(code.GetBufferPointer().cast::<u8>(), code.GetBufferSize()).to_vec())
    }
}
