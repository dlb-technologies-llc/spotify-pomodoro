//! The animated background, drawn by a custom GPU shader.

use iced::wgpu;
use iced::widget::shader::{self, Viewport};
use iced::{Color, Rectangle, mouse};
use pomodoro_core::settings::Visual;

use crate::levels::{BANDS, Spectrum};
use crate::theme::Look;

/// Everything the shader needs for one frame.
#[derive(Clone, Copy, Debug)]
pub struct Background {
    pub visual: Visual,
    /// Seconds since the app started.
    pub time: f32,
    pub spectrum: Spectrum,
    pub progress: f32,
    pub look: Look,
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

impl<Message> shader::Program<Message> for Background {
    type State = ();
    type Primitive = Frame;

    fn draw(&self, _state: &(), _cursor: mouse::Cursor, _bounds: Rectangle) -> Frame {
        let mut bands = [[0.0; 4]; 4];
        for (i, value) in self.spectrum.bands.iter().enumerate().take(BANDS) {
            bands[i / 4][i % 4] = *value;
        }
        let mode = match self.visual {
            Visual::Aurora | Visual::Off => 0.0,
            Visual::Rings => 1.0,
            Visual::Bars => 2.0,
        };
        Frame(Uniforms {
            rect: [0.0; 4],
            params: [self.time, mode, self.spectrum.level, self.progress],
            extra: [0.0; 4],
            color_a: rgba(self.look.accent, 1.0),
            color_b: rgba(self.look.accent_alt, 1.0),
            // Alpha carries how strongly the glow is laid over the background.
            background: rgba(
                self.look.background,
                if self.look.dark { 0.55 } else { 0.30 },
            ),
            bands,
        })
    }
}

/// One frame's worth of shader inputs.
#[derive(Clone, Copy, Debug)]
pub struct Frame(Uniforms);

pub struct Pipeline {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    linear_target: bool,
}

impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("background shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("visual.wgsl").into()),
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("background uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("background layout"),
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
            label: Some("background bind group"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("background pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("background pipeline"),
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
                    blend: None,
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
}

impl shader::Primitive for Frame {
    type Pipeline = Pipeline;

    fn prepare(
        &self,
        pipeline: &mut Pipeline,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let scale = viewport.scale_factor();
        let mut uniforms = self.0;
        uniforms.rect = [
            bounds.x * scale,
            bounds.y * scale,
            (bounds.width * scale).max(1.0),
            (bounds.height * scale).max(1.0),
        ];
        uniforms.extra[0] = f32::from(u8::from(pipeline.linear_target));
        queue.write_buffer(&pipeline.uniforms, 0, bytemuck::bytes_of(&uniforms));
    }

    fn draw(&self, pipeline: &Pipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        render_pass.set_pipeline(&pipeline.pipeline);
        render_pass.set_bind_group(0, &pipeline.bind_group, &[]);
        render_pass.draw(0..3, 0..1);
        true
    }
}
