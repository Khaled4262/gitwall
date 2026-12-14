//! Textured, tinted, rotated rectangles: what scenes are drawn with. A whole frame of sprites
//! goes to the GPU in one buffer and is drawn in as few calls as the textures allow.
use crate::{Globals, Gpu};
use std::sync::Arc;

const CODE: &str = r#"
struct Globals { resolution: vec2f, mouse: vec2f, time: f32, brightness: f32 };
@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct Sprite { @location(0) center: vec2f, @location(1) size: vec2f, @location(2) rotation: f32, @location(3) color: vec4f };
struct Out { @builtin(position) pos: vec4f, @location(0) uv: vec2f, @location(1) color: vec4f };

@vertex fn vs(@builtin(vertex_index) i: u32, s: Sprite) -> Out {
    let corner = vec2f(f32(i & 1u), f32((i >> 1u) & 1u));
    let local = (corner - 0.5) * s.size;
    let c = cos(s.rotation);
    let n = sin(s.rotation);
    let p = s.center + vec2f(local.x * c - local.y * n, local.x * n + local.y * c);
    var o: Out;
    o.pos = vec4f(p.x / globals.resolution.x * 2.0 - 1.0, 1.0 - p.y / globals.resolution.y * 2.0, 0.0, 1.0);
    o.uv = corner;
    o.color = s.color;
    return o;
}

// Textures hold premultiplied alpha, so soft edges blend without dark fringes.
@fragment fn fs(i: Out) -> @location(0) vec4f {
    let t = textureSample(tex, samp, i.uv);
    return vec4f(t.rgb * i.color.rgb * i.color.a * globals.brightness, t.a * i.color.a);
}
"#;

/// An image uploaded to the GPU.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Texture(usize);

/// One rectangle to draw, in pixels from the top-left corner.
#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    pub texture: Texture,
    pub center: [f32; 2],
    pub size: [f32; 2],
    /// Radians, clockwise.
    pub rotation: f32,
    /// Multiplies the texture's colour and alpha.
    pub color: [f32; 4],
    /// Adds light instead of covering what is behind (glows, sparks).
    pub additive: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Instance {
    center: [f32; 2],
    size: [f32; 2],
    rotation: f32,
    color: [f32; 4],
}

pub struct Sprites {
    gpu: Arc<Gpu>,
    blend: wgpu::RenderPipeline,
    add: wgpu::RenderPipeline,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    textures: Vec<wgpu::BindGroup>,
    globals: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    instances: wgpu::Buffer,
}

impl Sprites {
    pub fn new(gpu: &Arc<Gpu>, format: wgpu::TextureFormat) -> Sprites {
        let device = &gpu.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sprites"),
            source: wgpu::ShaderSource::Wgsl(CODE.into()),
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&globals_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let pipeline = |blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sprites"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Instance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32, 3 => Float32x4],
                    })],
                    compilation_options: Default::default(),
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let glow = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        Sprites {
            gpu: gpu.clone(),
            blend: pipeline(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            add: pipeline(wgpu::BlendState { color: glow, alpha: glow }),
            texture_layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            textures: Vec::new(),
            globals,
            globals_bind,
            instances: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sprites"),
                size: 0,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    /// Upload an image: `rgba` holds `width * height` pixels of 4 bytes, alpha not premultiplied.
    pub fn texture(&mut self, width: u32, height: u32, rgba: &[u8]) -> Texture {
        let bind = self.upload(width, height, rgba);
        self.textures.push(bind);
        Texture(self.textures.len() - 1)
    }

    /// Put a new image in place of `texture`.
    pub fn replace(&mut self, texture: Texture, width: u32, height: u32, rgba: &[u8]) {
        self.textures[texture.0] = self.upload(width, height, rgba);
    }

    fn upload(&self, width: u32, height: u32, rgba: &[u8]) -> wgpu::BindGroup {
        let premultiplied: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| [r, g, b].map(|c| (c as u16 * a as u16 / 255) as u8).into_iter().chain([a]))
            .collect();
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.gpu.queue.write_texture(
            texture.as_image_copy(),
            &premultiplied,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None },
            size,
        );
        let view = texture.create_view(&Default::default());
        self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.texture_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        })
    }

    /// Draw `sprites` in order, back to front.
    pub fn draw(&mut self, pass: &mut wgpu::RenderPass<'_>, globals: &Globals, sprites: &[Sprite]) {
        if sprites.is_empty() {
            return;
        }
        let data: Vec<Instance> = sprites
            .iter()
            .map(|s| Instance { center: s.center, size: s.size, rotation: s.rotation, color: s.color })
            .collect();
        // SAFETY: `Instance` is plain `repr(C)` floats.
        let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), size_of_val(data.as_slice())) };
        if self.instances.size() < bytes.len() as u64 {
            self.instances = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sprites"),
                size: (bytes.len() as u64).next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        self.gpu.queue.write_buffer(&self.instances, 0, bytes);
        self.gpu.queue.write_buffer(&self.globals, 0, globals.bytes());
        pass.set_bind_group(0, &self.globals_bind, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        // Consecutive sprites that share a texture and blending go in one call.
        let mut start = 0;
        while start < sprites.len() {
            let (tex, add) = (sprites[start].texture, sprites[start].additive);
            let end = sprites[start..]
                .iter()
                .position(|s| s.texture != tex || s.additive != add)
                .map_or(sprites.len(), |n| start + n);
            pass.set_pipeline(if add { &self.add } else { &self.blend });
            pass.set_bind_group(1, &self.textures[tex.0], &[]);
            pass.draw(0..4, start as u32..end as u32);
            start = end;
        }
    }
}
