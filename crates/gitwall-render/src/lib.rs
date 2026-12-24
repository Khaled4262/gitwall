//! Native GPU drawing for gitwall wallpapers, through wgpu on Direct3D 12.
//!
//! One [`Gpu`] is shared by every monitor. Each monitor's window gets a [`Canvas`], and a
//! wallpaper draws into it: a [`Shader`] (a WGSL function of the pixel and the time) or a
//! [`Sprites`] list built by a scene.
mod shader;
mod sprites;

pub use shader::{Setting, Shader};
pub use sprites::{Sprite, Sprites, Texture};
pub use wgpu::{RenderPass, TextureFormat};

use raw_window_handle::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};
use std::num::NonZeroIsize;
use std::sync::Arc;

/// What every wallpaper's shaders can read each frame, in pixels and seconds.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Globals {
    pub resolution: [f32; 2],
    /// The mouse, from the top-left corner of this monitor.
    pub mouse: [f32; 2],
    pub time: f32,
    /// 0.1 to 1: the panel's brightness setting.
    pub brightness: f32,
    pub _pad: [f32; 2],
    /// Levels of the sound playing, 128 bands from low to high, four to an element.
    pub audio: [[f32; 4]; 32],
}

impl Globals {
    fn bytes(&self) -> &[u8] {
        // SAFETY: plain `repr(C)` floats without padding bytes.
        unsafe { std::slice::from_raw_parts((self as *const Self).cast(), size_of::<Self>()) }
    }
}

/// The graphics card, shared by all monitors.
pub struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

impl Gpu {
    /// The power-saving adapter when there are two (the integrated one on a laptop).
    pub fn new() -> Result<Arc<Gpu>, String> {
        // FXC is d3dcompiler_47.dll, part of Windows. wgpu's default would first look for DXC's
        // dxcompiler.dll, which Windows doesn't have, wherever DLLs are searched for.
        let dx12 = wgpu::Dx12BackendOptions { shader_compiler: wgpu::Dx12Compiler::Fxc, ..Default::default() };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            backend_options: wgpu::BackendOptions { dx12, ..Default::default() },
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("gitwall"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        // A broken wallpaper must not take the app down; errors are reported where they happen.
        device.on_uncaptured_error(Arc::new(|e| eprintln!("gitwall-render: {e}")));
        Ok(Arc::new(Gpu { instance, adapter, device, queue }))
    }

    /// A buffer of `size` bytes that shaders read and the CPU rewrites.
    fn uniform_buffer(&self, label: &str, size: u64) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Runs `create` and returns the validation error it caused, if any.
    fn checked<T>(&self, create: impl FnOnce() -> T) -> Result<T, String> {
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let made = create();
        match pollster::block_on(scope.pop()) {
            Some(e) => Err(e.to_string()),
            None => Ok(made),
        }
    }
}

/// A window to draw into.
pub struct Canvas {
    gpu: Arc<Gpu>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl Canvas {
    /// # Safety
    /// `hwnd` must be a valid window that outlives the canvas.
    pub unsafe fn new(gpu: Arc<Gpu>, hwnd: isize, width: u32, height: u32) -> Result<Canvas, String> {
        let handle = Win32WindowHandle::new(NonZeroIsize::new(hwnd).ok_or("no window")?);
        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(RawDisplayHandle::Windows(WindowsDisplayHandle::new())),
            raw_window_handle: RawWindowHandle::Win32(handle),
        };
        let surface = unsafe { gpu.instance.create_surface_unsafe(target) }.map_err(|e| e.to_string())?;
        let caps = surface.get_capabilities(&gpu.adapter);
        // Shaders write display colours directly, as on Shadertoy, so the target is not sRGB.
        let format = caps.formats.iter().copied().find(|f| f.remove_srgb_suffix() == *f).ok_or("no surface format")?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 1,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            view_formats: vec![],
            ..surface.get_default_config(&gpu.adapter, 1, 1).ok_or("surface not supported")?
        };
        surface.configure(&gpu.device, &config);
        Ok(Canvas { gpu, surface, config })
    }

    pub fn gpu(&self) -> &Arc<Gpu> {
        &self.gpu
    }

    pub fn format(&self) -> TextureFormat {
        self.config.format
    }

    /// Draw one frame with `paint`, which records into a pass cleared to `background` (RGB).
    pub fn draw(&mut self, background: [f32; 3], paint: impl FnOnce(&mut wgpu::RenderPass<'_>)) {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.gpu.device, &self.config);
                return;
            }
            _ => return, // timed out or hidden: skip this frame
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: background[0] as f64,
                            g: background[1] as f64,
                            b: background[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            paint(&mut pass);
        }
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.queue.present(frame);
    }
}
