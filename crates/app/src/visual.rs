//! The animated background, drawn by a custom GPU shader.

use std::time::{Duration, Instant};

use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{Color, Rectangle, mouse};
use pomodoro_core::settings::Visual;

use crate::levels::{BANDS, Levels};
use crate::theme::Look;
use crate::tokens::motion;

/// Everything the shaders draw from. The time and the sound levels are read
/// when a picture is drawn, not when the interface is built, so the
/// background keeps moving without the rest of the window being rebuilt.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub visual: Visual,
    /// When the app started; the shaders run on seconds since then.
    pub started: Instant,
    pub levels: &'a Levels,
    pub progress: f32,
    pub look: Look,
    /// Whether the window can be seen. While it cannot, nothing moves.
    pub shown: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    rect: [f32; 4],
    params: [f32; 4],
    extra: [f32; 4],
    color_a: [f32; 4],
    color_b: [f32; 4],
    background: [f32; 4],
    bands: [[f32; 4]; 4],
}

fn rgba(color: Color, a: f32) -> [f32; 4] {
    [color.r, color.g, color.b, a]
}

impl Scene<'_> {
    fn uniforms(&self) -> Uniforms {
        let spectrum = self.levels.eased();
        let time = self.started.elapsed().as_secs_f32();
        let mut bands = [[0.0; 4]; 4];
        for (i, value) in spectrum.bands.iter().enumerate().take(BANDS) {
            bands[i / 4][i % 4] = *value;
        }
        let mode = match self.visual {
            Visual::Aurora | Visual::Off => 0.0,
            Visual::Ripples => 1.0,
            Visual::Bars => 2.0,
            Visual::Waves => 3.0,
            Visual::Stars => 4.0,
        };
        Uniforms {
            rect: [0.0; 4],
            params: [time, mode, spectrum.level, self.progress],
            extra: [0.0, f32::from(u8::from(!self.look.dark)), 0.0, 0.0],
            color_a: rgba(self.look.accent, 1.0),
            color_b: rgba(self.look.accent_alt, 1.0),
            // Alpha carries how strongly the glow is laid over the background.
            background: rgba(
                self.look.background,
                if self.look.dark { 0.55 } else { 0.50 },
            ),
            bands,
        }
    }
}

/// The whole-window backdrop.
#[derive(Clone, Copy, Debug)]
pub struct Backdrop<'a>(pub Scene<'a>);

/// The glow behind the clock. Give it a square area.
#[derive(Clone, Copy, Debug)]
pub struct Halo<'a>(pub Scene<'a>);

impl<Message> shader::Program<Message> for Backdrop<'_> {
    type State = ();
    type Primitive = BackdropFrame;

    fn update(
        &self,
        _state: &mut (),
        event: &iced::Event,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Option<shader::Action<Message>> {
        // Each picture asks for the next one. Nothing else in the window is
        // rebuilt for it, and it stops by itself when the window is not shown.
        match event {
            iced::Event::Window(iced::window::Event::RedrawRequested(now)) if self.0.shown => {
                Some(shader::Action::request_redraw_at(
                    *now + Duration::from_micros(1_000_000 / motion::FRAMES_PER_SECOND),
                ))
            }
            _ => None,
        }
    }

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> BackdropFrame {
        BackdropFrame(self.0.uniforms())
    }
}

impl<Message> shader::Program<Message> for Halo<'_> {
    type State = ();
    type Primitive = HaloFrame;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> HaloFrame {
        HaloFrame(self.0.uniforms())
    }
}

/// One frame of the backdrop.
#[derive(Clone, Copy, Debug)]
pub struct BackdropFrame(Uniforms);

/// One frame of the halo.
#[derive(Clone, Copy, Debug)]
pub struct HaloFrame(Uniforms);

/// The GPU objects for one of the two shaders.
struct Layer {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    linear_target: bool,
}

impl Layer {
    fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        fragment: &'static str,
        blend: Option<wgpu::BlendState>,
    ) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("visual shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("visual.wgsl").into()),
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("visual uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("visual layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visual bind group"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("visual pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("visual pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fragment),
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
            multiview: None,
            cache: None,
        });
        Self {
            pipeline,
            uniforms,
            bind_group,
            linear_target: format.is_srgb(),
        }
    }

    fn prepare(
        &self,
        queue: &wgpu::Queue,
        mut uniforms: Uniforms,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor();
        uniforms.rect = [
            bounds.x * scale,
            bounds.y * scale,
            (bounds.width * scale).max(1.0),
            (bounds.height * scale).max(1.0),
        ];
        uniforms.extra[0] = f32::from(u8::from(self.linear_target));
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &self.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

pub struct BackdropPipeline(Layer);

impl shader::Pipeline for BackdropPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        Self(Layer::new(device, format, "fs_backdrop", None))
    }
}

pub struct HaloPipeline(Layer);

impl shader::Pipeline for HaloPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        Self(Layer::new(
            device,
            format,
            "fs_halo",
            Some(wgpu::BlendState::ALPHA_BLENDING),
        ))
    }
}

impl shader::Primitive for BackdropFrame {
    type Pipeline = BackdropPipeline;

    fn prepare(
        &self,
        pipeline: &mut BackdropPipeline,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        pipeline.0.prepare(queue, self.0, bounds, viewport);
    }

    fn draw(&self, pipeline: &BackdropPipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        pipeline.0.draw(render_pass)
    }
}

impl shader::Primitive for HaloFrame {
    type Pipeline = HaloPipeline;

    fn prepare(
        &self,
        pipeline: &mut HaloPipeline,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        pipeline.0.prepare(queue, self.0, bounds, viewport);
    }

    fn draw(&self, pipeline: &HaloPipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        pipeline.0.draw(render_pass)
    }
}
