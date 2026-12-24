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
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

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
    /// Set once Windows takes the card away, as after a shader that never finishes.
    lost: Arc<AtomicBool>,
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
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        device.set_device_lost_callback(move |reason, _| {
            // `Destroyed` is gitwall letting the card go.
            if reason != wgpu::DeviceLostReason::Destroyed {
                flag.store(true, Ordering::Relaxed);
            }
        });
        Ok(Arc::new(Gpu { instance, adapter, device, queue, lost }))
    }

    /// Whether the card was taken away: nothing draws with this `Gpu` any more, and a new one must
    /// be made.
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Wait until the card has finished what it was given, for at most five seconds. False if it
    /// didn't.
    pub fn finished(&self) -> bool {
        let wait = wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(5)) };
        self.device.poll(wait).is_ok() && !self.lost()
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
        if self.gpu.lost() {
            return;
        }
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

#[cfg(test)]
mod lost_tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D12::ID3D12Device5;
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WS_POPUP};
    use windows::core::{Interface, w};

    // Every device on a card is one and the same to Direct3D, so this would break the other tests.
    #[test]
    #[ignore = "removes the graphics device; scripts/check.ps1 runs it"]
    fn a_removed_graphics_card_is_noticed() {
        // A runner with no graphics card has nothing to take away.
        let Ok(gpu) = Gpu::new() else { return };
        assert!(!gpu.lost());
        // SAFETY: a window of the test's own, shown nowhere, which outlives the canvas.
        let window = unsafe {
            CreateWindowExW(Default::default(), w!("STATIC"), None, WS_POPUP, 0, 0, 64, 64, None, None, None, None)
        }
        .expect("a window");
        let mut canvas = unsafe { Canvas::new(gpu.clone(), window.0 as isize, 64, 64) }.expect("a canvas");
        canvas.draw([0.0; 3], |_| {});
        {
            // SAFETY: only this test's own device is removed, and nothing else uses it.
            let device = unsafe { gpu.device.as_hal::<wgpu::hal::api::Dx12>() }.expect("a DX12 device");
            let device: ID3D12Device5 = device.raw_device().cast().expect("Windows 10 1809 or later");
            unsafe { device.RemoveDevice() };
        }
        // A wallpaper keeps drawing until it hears: that must not panic, which would end gitwall.
        for _ in 0..5 {
            canvas.draw([0.0; 3], |_| {});
        }
        assert!(!gpu.finished() && gpu.lost());
        // Once everything let go of it, a new one works.
        drop((canvas, gpu));
        let gpu = Gpu::new().expect("a new device");
        assert!(!gpu.lost() && gpu.finished());
    }
}
