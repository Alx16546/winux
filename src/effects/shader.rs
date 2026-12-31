use crate::effects::{BlackHolePalette, DesktopFrame};
use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu::{self, wgpu, CallbackResources, CallbackTrait, ScreenDescriptor};
use std::sync::Arc;

pub const SHUTDOWN_FX_WGSL: &str = include_str!("shaders/shutdown_fx.wgsl");

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct ShutdownUniforms {
    /// (res_x, res_y, origin_x, origin_y)
    pub params0: [f32; 4],
    /// (progress, intensity, effect_id, time_sec)
    pub params1: [f32; 4],
    /// (is_srgb_target, 0.0, 0.0, 0.0)
    pub params2: [f32; 4],
    pub core_glow: [f32; 4],
    pub inner_col: [f32; 4],
    pub mid_col: [f32; 4],
    pub outer_col: [f32; 4],
    pub star_col: [f32; 4],
}

pub struct UniformParams {
    pub width: f32,
    pub height: f32,
    pub origin_norm: [f32; 2],
    pub progress: f32,
    pub intensity: f32,
    pub effect_id: f32,
    pub time_sec: f32,
    pub palette: BlackHolePalette,
    pub is_srgb_target: bool,
}

impl ShutdownUniforms {
    pub fn build(p: &UniformParams) -> Self {
        let pal = p.palette.colors();
        let to_f4 = |c: [u8; 3]| [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0];
        Self {
            params0: [
                p.width.max(1.0),
                p.height.max(1.0),
                p.origin_norm[0],
                p.origin_norm[1],
            ],
            params1: [
                p.progress.clamp(0.0, 1.0),
                p.intensity.clamp(0.5, 2.0),
                p.effect_id,
                p.time_sec,
            ],
            params2: [if p.is_srgb_target { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
            core_glow: to_f4(pal.core_glow),
            inner_col: to_f4(pal.inner),
            mid_col: to_f4(pal.mid),
            outer_col: to_f4(pal.outer),
            star_col: to_f4(pal.star),
        }
    }
}

pub struct ShutdownGpuPipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    uniform_buffer: wgpu::Buffer,
    sampler: wgpu::Sampler,
    desktop_texture: Option<wgpu::Texture>,
    bind_group: Option<wgpu::BindGroup>,
    last_uploaded_gen: u64,
    tex_format: wgpu::TextureFormat,
    pub target_is_srgb: bool,
}

impl ShutdownGpuPipeline {
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let target_is_srgb = target_format.is_srgb();
        let tex_format = if target_is_srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("winux_shutdown_fx_shader"),
            source: wgpu::ShaderSource::Wgsl(SHUTDOWN_FX_WGSL.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("winux_shutdown_fx_bgl"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("winux_shutdown_fx_pl"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("winux_shutdown_fx_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("winux_shutdown_fx_uniforms"),
            size: std::mem::size_of::<ShutdownUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("winux_shutdown_fx_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        Self {
            pipeline,
            bind_group_layout,
            uniform_buffer,
            sampler,
            desktop_texture: None,
            bind_group: None,
            last_uploaded_gen: 0,
            tex_format,
            target_is_srgb,
        }
    }

    pub fn ensure_desktop_uploaded(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &DesktopFrame,
    ) {
        if self.last_uploaded_gen == frame.generation && self.bind_group.is_some() {
            return;
        }
        let size = wgpu::Extent3d {
            width: frame.width.max(1),
            height: frame.height.max(1),
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("winux_desktop_capture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.tex_format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &frame.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * frame.width.max(1)),
                rows_per_image: Some(frame.height.max(1)),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("winux_shutdown_fx_bg"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.desktop_texture = Some(texture);
        self.bind_group = Some(bind_group);
        self.last_uploaded_gen = frame.generation;
    }

    pub fn update_uniforms(&self, queue: &wgpu::Queue, uniforms: &ShutdownUniforms) {
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(uniforms));
    }

    pub fn render(&self, render_pass: &mut wgpu::RenderPass<'static>) {
        if let Some(bg) = &self.bind_group {
            render_pass.set_pipeline(&self.pipeline);
            render_pass.set_bind_group(0, bg, &[]);
            render_pass.draw(0..3, 0..1);
        }
    }
}

pub struct ShutdownPaintCallback {
    pub desktop: Arc<DesktopFrame>,
    pub origin_norm: [f32; 2],
    pub progress: f32,
    pub intensity: f32,
    pub effect_id: f32,
    pub time_sec: f32,
    pub palette: BlackHolePalette,
    pub target_format: wgpu::TextureFormat,
}

impl CallbackTrait for ShutdownPaintCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen_descriptor: &ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if !callback_resources.contains::<ShutdownGpuPipeline>() {
            let pipeline = ShutdownGpuPipeline::new(device, self.target_format);
            callback_resources.insert(pipeline);
        }
        if let Some(pipeline) = callback_resources.get_mut::<ShutdownGpuPipeline>() {
            pipeline.ensure_desktop_uploaded(device, queue, &self.desktop);
            let uniforms = ShutdownUniforms::build(&UniformParams {
                width: screen_descriptor.size_in_pixels[0] as f32,
                height: screen_descriptor.size_in_pixels[1] as f32,
                origin_norm: self.origin_norm,
                progress: self.progress,
                intensity: self.intensity,
                effect_id: self.effect_id,
                time_sec: self.time_sec,
                palette: self.palette,
                is_srgb_target: pipeline.target_is_srgb,
            });
            pipeline.update_uniforms(queue, &uniforms);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: eframe::egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        if let Some(pipeline) = callback_resources.get::<ShutdownGpuPipeline>() {
            pipeline.render(render_pass);
        }
    }
}

/// Initializes the WGSL pipeline eagerly when the wgpu render state is available.
pub fn init_gpu_pipeline(render_state: &egui_wgpu::RenderState) {
    let mut renderer = render_state.renderer.write();
    if !renderer.callback_resources.contains::<ShutdownGpuPipeline>() {
        let pipeline = ShutdownGpuPipeline::new(&render_state.device, render_state.target_format);
        renderer.callback_resources.insert(pipeline);
    }
}

/// Compiles the WGSL pipeline (if missing) and pre-uploads the desktop capture texture
/// into VRAM so playback begins smoothly on frame 1 with zero stall.
pub fn prewarm_gpu_pipeline_and_desktop(
    render_state: &egui_wgpu::RenderState,
    desktop: &DesktopFrame,
) {
    let mut renderer = render_state.renderer.write();
    if !renderer.callback_resources.contains::<ShutdownGpuPipeline>() {
        let pipeline = ShutdownGpuPipeline::new(&render_state.device, render_state.target_format);
        renderer.callback_resources.insert(pipeline);
    }
    if let Some(pipeline) = renderer
        .callback_resources
        .get_mut::<ShutdownGpuPipeline>()
    {
        pipeline.ensure_desktop_uploaded(&render_state.device, &render_state.queue, desktop);
    }
}
