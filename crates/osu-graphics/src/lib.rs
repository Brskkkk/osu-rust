use raw_window_handle::{
    AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle,
    WaylandDisplayHandle, WaylandWindowHandle, Win32WindowHandle, XlibDisplayHandle,
    XlibWindowHandle,
};
use std::ffi::{c_ulong, c_void};
use std::num::NonZeroIsize;
use std::ptr;
use std::ptr::NonNull;
use std::sync::Mutex;

pub const BACKEND_AUTO: u32 = 0;
pub const BACKEND_VULKAN: u32 = 1;
pub const BACKEND_OPENGL: u32 = 2;
pub const BACKEND_OPENGLES: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsBackend {
    Auto,
    Vulkan,
    OpenGL,
    OpenGLES,
}

impl GraphicsBackend {
    pub fn parse(value: u32) -> Option<Self> {
        match value {
            BACKEND_AUTO => Some(Self::Auto),
            BACKEND_VULKAN => Some(Self::Vulkan),
            BACKEND_OPENGL => Some(Self::OpenGL),
            BACKEND_OPENGLES => Some(Self::OpenGLES),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphicsCapabilities {
    pub backend_name: [u8; 32],
    pub backend_name_len: usize,
    pub adapter_name_len: usize,
    pub has_surface: bool,
}

static ENGINE: Mutex<Option<GraphicsEngine>> = Mutex::new(None);

pub struct GraphicsEngine {
    pub backend: GraphicsBackend,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: Option<wgpu::Surface<'static>>,
    surface_config: Option<wgpu::SurfaceConfiguration>,
}

impl GraphicsEngine {
    pub fn create(backend: GraphicsBackend) -> Result<Self, String> {
        let requested = match backend {
            GraphicsBackend::Auto => {
                wgpu::Backends::VULKAN
                    | wgpu::Backends::GL
                    | wgpu::Backends::METAL
                    | wgpu::Backends::DX12
            }
            GraphicsBackend::Vulkan => wgpu::Backends::VULKAN,
            GraphicsBackend::OpenGL | GraphicsBackend::OpenGLES => wgpu::Backends::GL,
        };

        let mut instance_descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        instance_descriptor.backends = requested;
        let instance = wgpu::Instance::new(instance_descriptor);

        let adapter =
            match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })) {
                Ok(adapter) => adapter,
                Err(error) => return Err(format!("failed to request graphics adapter: {error}")),
            };

        let backend_info = adapter.get_info().backend;
        let actual = match backend_info {
            wgpu::Backend::Vulkan => GraphicsBackend::Vulkan,
            wgpu::Backend::Gl => {
                if cfg!(target_os = "android") {
                    GraphicsBackend::OpenGLES
                } else {
                    GraphicsBackend::OpenGL
                }
            }
            _ => backend,
        };

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("osu-rust graphics"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            memory_hints: wgpu::MemoryHints::Performance,
            ..Default::default()
        }))
        .map_err(|error| format!("failed to create graphics device: {error}"))?;

        Ok(Self {
            backend: actual,
            instance,
            adapter,
            device,
            queue,
            surface: None,
            surface_config: None,
        })
    }

    pub fn attach_surface(
        &mut self,
        platform: u32,
        display: *mut c_void,
        window: *mut c_void,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        let (raw_display, raw_window) = match platform {
            1 => {
                let hwnd = NonZeroIsize::new(window as isize)
                    .ok_or_else(|| "invalid Win32 window handle".to_owned())?;
                let hinstance = if display.is_null() {
                    None
                } else {
                    NonZeroIsize::new(display as isize)
                };
                let mut handle = Win32WindowHandle::new(hwnd);
                handle.hinstance = hinstance;
                (None, RawWindowHandle::Win32(handle))
            }
            2 => {
                let display_ptr = if display.is_null() {
                    None
                } else {
                    NonNull::new(display)
                };
                let display_handle = XlibDisplayHandle::new(display_ptr, 0);
                let window_id = c_ulong::try_from(window as usize)
                    .map_err(|_| "invalid X11 window handle".to_owned())?;
                let mut window_handle = XlibWindowHandle::new(window_id);
                window_handle.visual_id = 0;
                (
                    Some(RawDisplayHandle::Xlib(display_handle)),
                    RawWindowHandle::Xlib(window_handle),
                )
            }
            3 => {
                let display_handle =
                    NonNull::new(display).ok_or_else(|| "invalid Wayland display".to_owned())?;
                let surface_handle =
                    NonNull::new(window).ok_or_else(|| "invalid Wayland surface".to_owned())?;
                (
                    Some(RawDisplayHandle::Wayland(WaylandDisplayHandle::new(
                        display_handle,
                    ))),
                    RawWindowHandle::Wayland(WaylandWindowHandle::new(surface_handle)),
                )
            }
            4 => {
                let native_window = NonNull::new(window)
                    .ok_or_else(|| "invalid Android native window".to_owned())?;
                (
                    Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
                    RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(native_window)),
                )
            }
            _ => return Err("unsupported native platform".to_owned()),
        };

        let surface = unsafe {
            self.instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                    raw_display_handle: raw_display,
                    raw_window_handle: raw_window,
                })
        }
        .map_err(|error| format!("failed to create native surface: {error}"))?;

        let capabilities = surface.get_capabilities(&self.adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(|format| {
                matches!(
                    format,
                    wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb
                )
            })
            .or_else(|| capabilities.formats.first().copied())
            .ok_or_else(|| "surface has no supported texture format".to_owned())?;

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: width.max(1),
            height: height.max(1),
            present_mode: capabilities
                .present_modes
                .iter()
                .copied()
                .find(|mode| *mode == wgpu::PresentMode::Mailbox)
                .unwrap_or(wgpu::PresentMode::Fifo),
            desired_maximum_frame_latency: 2,
            alpha_mode: capabilities
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Opaque),
            view_formats: vec![],
        };
        surface.configure(&self.device, &config);
        self.surface = Some(surface);
        self.surface_config = Some(config);
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn osu_graphics_init(backend_value: u32) -> i32 {
    let backend = match GraphicsBackend::parse(backend_value) {
        Some(value) => value,
        None => return -1,
    };

    match GraphicsEngine::create(backend) {
        Ok(engine) => match ENGINE.lock() {
            Ok(mut slot) => {
                *slot = Some(engine);
                0
            }
            Err(_) => -3,
        },
        Err(_) => -2,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn osu_graphics_init_surface(
    backend_value: u32,
    platform: u32,
    display: *mut c_void,
    window: *mut c_void,
    width: u32,
    height: u32,
) -> i32 {
    let backend = match GraphicsBackend::parse(backend_value) {
        Some(value) => value,
        None => return -1,
    };

    let mut engine = match GraphicsEngine::create(backend) {
        Ok(engine) => engine,
        Err(_) => return -2,
    };

    if engine
        .attach_surface(platform, display, window, width, height)
        .is_err()
    {
        return -4;
    }

    match ENGINE.lock() {
        Ok(mut slot) => {
            *slot = Some(engine);
            0
        }
        Err(_) => -3,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn osu_graphics_frame(width: u32, height: u32) -> i32 {
    if width == 0 || height == 0 {
        return -1;
    }

    match ENGINE.lock() {
        Ok(mut slot) => match slot.as_mut() {
            Some(engine) => {
                if let (Some(surface), Some(config)) =
                    (engine.surface.as_ref(), engine.surface_config.as_mut())
                {
                    if config.width != width || config.height != height {
                        config.width = width;
                        config.height = height;
                        surface.configure(&engine.device, config);
                    }

                    let frame = match surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(frame)
                        | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                        _ => return -4,
                    };
                    let view = frame
                        .texture
                        .create_view(&wgpu::TextureViewDescriptor::default());
                    let mut encoder =
                        engine
                            .device
                            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                                label: Some("osu-rust frame"),
                            });
                    {
                        let _render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("osu-rust clear"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &view,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color {
                                        r: 0.04,
                                        g: 0.05,
                                        b: 0.08,
                                        a: 1.0,
                                    }),
                                    store: wgpu::StoreOp::Store,
                                },
                                depth_slice: None,
                            })],
                            depth_stencil_attachment: None,
                            occlusion_query_set: None,
                            timestamp_writes: None,
                            multiview_mask: None,
                        });
                    }
                    engine.queue.submit(Some(encoder.finish()));
                    engine.queue.present(frame);
                    0
                } else {
                    -2
                }
            }
            None => -2,
        },
        Err(_) => -3,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn osu_graphics_shutdown() {
    if let Ok(mut slot) = ENGINE.lock() {
        *slot = None;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn osu_graphics_backend_name(output: *mut c_void, output_len: usize) -> i32 {
    if output.is_null() || output_len == 0 {
        return -1;
    }

    let name = match ENGINE.lock() {
        Ok(slot) => match slot.as_ref() {
            Some(engine) => match engine.backend {
                GraphicsBackend::Auto => "auto",
                GraphicsBackend::Vulkan => "Vulkan",
                GraphicsBackend::OpenGL => "OpenGL",
                GraphicsBackend::OpenGLES => "OpenGL ES",
            },
            None => "uninitialized",
        },
        Err(_) => return -2,
    };

    let bytes = name.as_bytes();
    let copy_len = bytes.len().min(output_len - 1);
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), output.cast::<u8>(), copy_len);
        output.cast::<u8>().add(copy_len).write(0);
    }
    copy_len as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_supported_backends() {
        assert_eq!(
            GraphicsBackend::parse(BACKEND_AUTO),
            Some(GraphicsBackend::Auto)
        );
        assert_eq!(
            GraphicsBackend::parse(BACKEND_VULKAN),
            Some(GraphicsBackend::Vulkan)
        );
        assert_eq!(
            GraphicsBackend::parse(BACKEND_OPENGLES),
            Some(GraphicsBackend::OpenGLES)
        );
        assert_eq!(GraphicsBackend::parse(99), None);
    }
}
