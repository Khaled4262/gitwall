//! Shader wallpapers: one WGSL function that gives the colour of every pixel.
//!
//! A shader wallpaper defines
//! ```wgsl
//! fn wallpaper(pixel: vec2f) -> vec3f
//! ```
//! where `pixel` counts from the top-left corner of the monitor. It can read `globals.time`
//! (seconds), `globals.resolution` and `globals.mouse` (both in pixels), `audio(band)` for the
//! sound playing, and its own settings as `settings.<name>`.
use crate::{Globals, Gpu};
use std::sync::Arc;

/// The value of one of a shader's settings, as the panel sets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Setting {
    /// A WGSL `f32`: sliders, checkboxes (0 or 1) and lists (the chosen item, from 0).
    Number(f32),
    /// A WGSL `vec3f`, RGB from 0 to 1.
    Color([f32; 3]),
}

impl Setting {
    fn wgsl(&self) -> &'static str {
        match self {
            Setting::Number(_) => "f32",
            Setting::Color(_) => "vec3f",
        }
    }
}

/// Where each setting goes in the uniform buffer, following WGSL's layout rules (an `f32` aligns
/// to 4 bytes, a `vec3f` to 16), and the buffer's size.
fn layout(settings: &[(String, Setting)]) -> (Vec<usize>, usize) {
    let mut offsets = Vec::new();
    let mut end = 0usize;
    for (_, s) in settings {
        let (align, size) = match s {
            Setting::Number(_) => (4, 4),
            Setting::Color(_) => (16, 12),
        };
        let at = end.next_multiple_of(align);
        offsets.push(at);
        end = at + size;
    }
    (offsets, (end + 4).next_multiple_of(16)) // room for the placeholder that keeps the struct non-empty
}

/// Whether `name` can be used as a WGSL field name.
fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Put before every wallpaper's code: the inputs and a triangle that covers the screen.
const PRELUDE: &str = r#"
struct Globals { resolution: vec2f, mouse: vec2f, time: f32, brightness: f32, audio: array<vec4f, 32> };
@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<uniform> settings: Settings;

// The level of the sound playing in `band`, from 0 (lowest pitch) to 127; mostly 0 to 1.
fn audio(band: i32) -> f32 {
    let b = clamp(band, 0, 127);
    return globals.audio[b / 4][b % 4];
}

@vertex fn gw_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment fn gw_fragment(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    return vec4f(wallpaper(pos.xy) * globals.brightness, 1.0);
}
"#;

pub struct Shader {
    gpu: Arc<Gpu>,
    pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    settings: wgpu::Buffer,
    /// The settings' names, in buffer order, with their byte offsets.
    fields: Vec<(String, usize)>,
    bind: wgpu::BindGroup,
}

impl Shader {
    /// Compile `code` for a canvas of `format`, with `settings` to start with. Settings whose
    /// names WGSL can't use are left out. A mistake in the code comes back as the compiler's
    /// message, with line numbers counted in `code`.
    pub fn new(
        gpu: &Arc<Gpu>,
        format: wgpu::TextureFormat,
        code: &str,
        settings: &[(String, Setting)],
    ) -> Result<Shader, String> {
        let device = &gpu.device;
        let settings: Vec<_> = settings.iter().filter(|(name, _)| is_name(name)).cloned().collect();
        let fields: String = settings.iter().map(|(name, s)| format!("{name}: {}, ", s.wgsl())).collect();
        let prelude = format!("struct Settings {{ {fields}_gitwall: f32 }};\n{PRELUDE}");
        let source = format!("{prelude}\n{code}");
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("wallpaper"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let failed = pollster::block_on(scope.pop()).is_some();
        let errors = compile_errors(&pollster::block_on(module.get_compilation_info()), prelude.lines().count() + 1);
        if failed || !errors.is_empty() {
            return Err(if errors.is_empty() { "The shader could not be compiled.".into() } else { errors });
        }
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (offsets, size) = layout(&settings);
        let settings_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("settings"),
            size: size as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[uniform(0), uniform(1)],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: settings_buffer.as_entire_binding() },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = gpu.checked(|| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("wallpaper"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("gw_vertex"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("gw_fragment"),
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        })?;
        let fields = settings.iter().zip(offsets).map(|((name, _), at)| (name.clone(), at)).collect();
        let shader = Shader { gpu: gpu.clone(), pipeline, globals, settings: settings_buffer, fields, bind };
        shader.set(&settings);
        Ok(shader)
    }

    /// Change settings; names the shader doesn't have are ignored.
    pub fn set(&self, settings: &[(String, Setting)]) {
        for (name, value) in settings {
            let Some((_, at)) = self.fields.iter().find(|(n, _)| n == name) else { continue };
            let floats: Vec<f32> = match *value {
                Setting::Number(n) => vec![n],
                Setting::Color(c) => c.to_vec(),
            };
            let bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
            self.gpu.queue.write_buffer(&self.settings, *at as u64, &bytes);
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, globals: &Globals) {
        self.gpu.queue.write_buffer(&self.globals, 0, globals.bytes());
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// The compiler's errors, with line numbers counted from the wallpaper's first line: the
/// prelude's `offset` lines come first in what is compiled.
fn compile_errors(info: &wgpu::CompilationInfo, offset: usize) -> String {
    info.messages
        .iter()
        .filter(|m| m.message_type == wgpu::CompilationMessageType::Error)
        .map(|m| {
            // The message is a whole report quoting the code; its first line says what is wrong.
            let first = m.message.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
            let what = first.split_once(" error: ").map_or(first, |(_, w)| w).trim();
            match &m.location {
                Some(at) if at.line_number as usize > offset => {
                    format!("line {}: {what}", at.line_number as usize - offset)
                }
                _ => what.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_point_at_the_wallpapers_own_lines() {
        let gpu = Gpu::new().expect("a graphics adapter");
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let settings = [
            ("speed".to_string(), Setting::Number(1.0)),
            ("tint".to_string(), Setting::Color([1.0, 0.5, 0.0])),
            ("not a name".to_string(), Setting::Number(0.0)),
        ];
        let ok = "fn wallpaper(pixel: vec2f) -> vec3f { return settings.tint * sin(globals.time * settings.speed); }";
        assert!(Shader::new(&gpu, format, ok, &settings).is_ok());
        let broken = "fn wallpaper(pixel: vec2f) -> vec3f {\n    return nonsense;\n}";
        let error = Shader::new(&gpu, format, broken, &settings).err().expect("an error");
        assert!(error.starts_with("line 2: ") && error.ends_with("`nonsense`"), "{error}");
    }

    #[test]
    fn the_cookbook_recipes_compile() {
        let gpu = Gpu::new().expect("a graphics adapter");
        let book = include_str!("../../../docs/cookbook.md");
        let settings = [("speed".to_string(), Setting::Number(1.0)), ("tint".to_string(), Setting::Color([1.0; 3]))];
        let recipes: Vec<&str> = book.split("```wgsl\n").skip(1).filter_map(|r| r.split("```").next()).collect();
        assert!(recipes.len() >= 5);
        for code in recipes {
            if let Err(e) = Shader::new(&gpu, wgpu::TextureFormat::Bgra8Unorm, code, &settings) {
                panic!("{e} in\n{code}");
            }
        }
    }

    #[test]
    fn settings_follow_wgsl_layout() {
        let n = |v| ("n".to_string(), Setting::Number(v));
        let c = ("c".to_string(), Setting::Color([0.0; 3]));
        assert_eq!(layout(&[]), (vec![], 16));
        assert_eq!(layout(&[n(1.0), c.clone(), n(2.0)]), (vec![0, 16, 28], 48));
        assert_eq!(layout(&[c.clone(), c]), (vec![0, 16], 32));
        assert!(is_name("glow_2") && !is_name("2glow") && !is_name("fish count") && !is_name(""));
    }
}
