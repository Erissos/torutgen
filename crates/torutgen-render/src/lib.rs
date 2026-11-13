//! Indexed GPU geometry, WGSL lighting, depth testing, resize and GPU readback.
use anyhow::{Context, Result, bail, ensure};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
mod meshes;
pub use meshes::MeshStats;
use std::{
    fs::File,
    io::BufWriter,
    path::Path,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};
use torutgen_core::{EntityKind, Scene};
use wgpu::util::DeviceExt;
use winit::window::Window;

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    color: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_projection: [[f32; 4]; 4],
    eye: [f32; 4],
    background: [f32; 4],
    light_directions: [[f32; 4]; 8],
    light_colors: [[f32; 4]; 8],
    shadow_view_projection: [[f32; 4]; 4],
    shadow_parameters: [f32; 4],
}

pub struct Renderer {
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    window: Arc<Window>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    present_modes: Vec<wgpu::PresentMode>,
    pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_group: wgpu::BindGroup,
    shadow_buffer: wgpu::Buffer,
    shadow_group: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    geometry_revision: Option<(uuid::Uuid, u64)>,
    meshes: meshes::GpuMeshes,
    pub show_grid: bool,
    pub camera_override: Option<torutgen_core::Camera>,
    pub prepare_cpu_ms: f64,
    timestamp_queries: Option<wgpu::QuerySet>,
    timestamp_resolve: wgpu::Buffer,
    timestamp_readback: wgpu::Buffer,
    depth: wgpu::TextureView,
    errors: Arc<Mutex<Vec<String>>>,
    pub adapter_info: wgpu::AdapterInfo,
    pub frames: u64,
    pub reconfigurations: u64,
}

pub struct RenderTarget {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    /// Gamma-encoded texels sampled without a second sRGB decode by UI compositors.
    pub display_view: wgpu::TextureView,
    pub depth: wgpu::TextureView,
    pub width: u32,
    pub height: u32,
}

impl Renderer {
    pub async fn new(window: Arc<Window>, backend: &str, software: bool) -> Result<Self> {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = match backend {
            "auto" => wgpu::Backends::DX12 | wgpu::Backends::VULKAN,
            "dx12" => wgpu::Backends::DX12,
            "vulkan" => wgpu::Backends::VULKAN,
            _ => bail!("UNSUPPORTED_BACKEND: choose auto, dx12 or vulkan"),
        };
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance
            .create_surface(window.clone())
            .context("GPU surface creation failed")?;
        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface), force_fallback_adapter: software, ..Default::default()
        }).await.context("GPU_UNAVAILABLE: no compatible adapter; update the display driver or try --backend vulkan / --software")?;
        let adapter_info = adapter.get_info();
        let timing = adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("TÖRÜTGEN GPU"),
                required_features: if timing {
                    wgpu::Features::TIMESTAMP_QUERY
                } else {
                    wgpu::Features::empty()
                },
                ..Default::default()
            })
            .await
            .context("GPU device creation failed")?;
        let timestamp_queries = timing.then(|| {
            device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Shadow and main GPU times"),
                ty: wgpu::QueryType::Timestamp,
                count: 4,
            })
        });
        let timestamp_resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU timing resolve"),
            size: 256,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let timestamp_readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU timing readback"),
            size: 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let errors = Arc::new(Mutex::new(Vec::new()));
        let error_sink = errors.clone();
        device.on_uncaptured_error(Arc::new(move |error| {
            eprintln!("GPU_VALIDATION: {error}");
            if let Ok(mut errors) = error_sink.lock() {
                errors.push(error.to_string());
            }
        }));
        let lost_sink = errors.clone();
        device.set_device_lost_callback(move |reason, message| {
            if reason != wgpu::DeviceLostReason::Destroyed
                && let Ok(mut errors) = lost_sink.lock()
            {
                errors.push(format!("GPU_DEVICE_LOST: {reason:?}: {message}"));
            }
        });
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .context("Unsupported GPU surface")?;
        let capabilities = surface.get_capabilities(&adapter);
        let present_modes = capabilities.present_modes;
        if let Some(format) = capabilities
            .formats
            .into_iter()
            .find(wgpu::TextureFormat::is_srgb)
        {
            config.format = format;
        }
        config.view_formats = vec![config.format];
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Camera"),
            contents: bytemuck::bytes_of(&CameraUniform::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shadow_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("Directional shadow map"),
                size: wgpu::Extent3d {
                    width: 2048,
                    height: 2048,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("PCF shadow sampler"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shadow_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Shadow camera"),
            contents: bytemuck::bytes_of(&CameraUniform::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shadow camera layout"),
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
        let shadow_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shadow camera group"),
            layout: &shadow_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: shadow_buffer.as_entire_binding(),
            }],
        });
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Camera layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let camera_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Camera bind group"),
            layout: &camera_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Scene layout"),
            bind_group_layouts: &[Some(&camera_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("scene.wgsl"));
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("TÖRÜTGEN indexed 3D pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(config.format.into())],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 4,
            usage: wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        });
        let indices = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 4,
            usage: wgpu::BufferUsages::INDEX,
            mapped_at_creation: false,
        });
        let depth = depth_texture(&device, config.width, config.height);
        let meshes = meshes::GpuMeshes::new(&device, config.format, &camera_layout, &shadow_layout);
        let renderer = Self {
            instance,
            surface,
            window,
            device,
            queue,
            config,
            present_modes,
            pipeline,
            camera_buffer,
            camera_group,
            shadow_buffer,
            shadow_group,
            shadow_view,
            vertices,
            indices,
            index_count: 0,
            geometry_revision: None,
            meshes,
            show_grid: true,
            camera_override: None,
            prepare_cpu_ms: 0.,
            timestamp_queries,
            timestamp_resolve,
            timestamp_readback,
            depth,
            errors,
            adapter_info,
            frames: 0,
            reconfigurations: 0,
        };
        renderer.check_errors()?;
        Ok(renderer)
    }

    pub fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }
    pub fn triangle_count(&self) -> u32 {
        self.index_count / 3 + self.meshes.stats.triangles
    }
    pub fn set_assets(&mut self, library: Arc<torutgen_assets::AssetLibrary>) {
        self.meshes.set_library(library);
    }
    pub fn mesh_stats(&self) -> &MeshStats {
        &self.meshes.stats
    }
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }
    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }
    pub fn target(&self, width: u32, height: u32) -> RenderTarget {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Studio render target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[self.config.format.remove_srgb_suffix()],
        });
        let view = texture.create_view(&Default::default());
        let display_view = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.config.format.remove_srgb_suffix()),
            ..Default::default()
        });
        let depth = depth_texture(&self.device, width, height);
        RenderTarget {
            texture,
            view,
            display_view,
            depth,
            width,
            height,
        }
    }
    pub fn render_target(
        &mut self,
        scene: &Scene,
        target: &RenderTarget,
        force: bool,
    ) -> Result<wgpu::CommandBuffer> {
        if force {
            self.geometry_revision = None;
        }
        self.prepare(scene, target.width, target.height)?;
        // A gesture preview shares the canonical revision but has different geometry.
        // Invalidate after preparing it so cancellation cannot leave preview geometry cached.
        if force {
            self.geometry_revision = None;
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.paint(&mut encoder, &target.view, &target.depth, scene);
        Ok(encoder.finish())
    }
    pub fn read_target(&self, target: &RenderTarget, path: &Path) -> Result<()> {
        let (width, height) = (target.width, target.height);
        let pitch = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Studio screenshot readback"),
            size: pitch as u64 * height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            target.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pitch),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let (sender, receiver) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        self.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(10)),
        })?;
        receiver.recv_timeout(Duration::from_secs(10))??;
        let mapped = buffer.slice(..).get_mapped_range()?;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        let bgra = matches!(
            self.config.format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        for row in mapped.chunks(pitch as usize).take(height as usize) {
            for pixel in row[..(width * 4) as usize].as_chunks::<4>().0 {
                if bgra {
                    rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
                } else {
                    rgba.extend_from_slice(pixel);
                }
            }
        }
        drop(mapped);
        buffer.unmap();
        self.check_errors()?;
        let mut png = png::Encoder::new(BufWriter::new(File::create(path)?), width, height);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()?.write_image_data(&rgba)?;
        Ok(())
    }
    pub fn acquire(&mut self) -> Result<Option<wgpu::SurfaceTexture>> {
        self.check_errors()?;
        if self.window.inner_size().width == 0 || self.window.inner_size().height == 0 {
            return Ok(None);
        }
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Ok(Some(frame)),
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                Ok(None)
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.resize(self.config.width, self.config.height);
                Ok(None)
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.surface = self.instance.create_surface(self.window.clone())?;
                self.resize(self.config.width, self.config.height);
                Ok(None)
            }
            wgpu::CurrentSurfaceTexture::Validation => bail!("GPU_SURFACE_VALIDATION"),
        }
    }
    pub fn present(
        &mut self,
        frame: wgpu::SurfaceTexture,
        commands: impl IntoIterator<Item = wgpu::CommandBuffer>,
    ) {
        self.queue.submit(commands);
        self.window.pre_present_notify();
        self.queue.present(frame);
        self.frames += 1;
    }
    pub fn check_errors(&self) -> Result<()> {
        let errors = self
            .errors
            .lock()
            .map_err(|_| anyhow::anyhow!("GPU diagnostic lock failed"))?;
        ensure!(errors.is_empty(), "GPU_ERROR: {}", errors.join("; "));
        Ok(())
    }
    pub fn set_vsync(&mut self, enabled: bool) {
        let mode = if enabled {
            wgpu::PresentMode::Fifo
        } else if self.present_modes.contains(&wgpu::PresentMode::Immediate) {
            wgpu::PresentMode::Immediate
        } else if self.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };
        if self.config.present_mode != mode {
            self.config.present_mode = mode;
            self.surface.configure(&self.device, &self.config);
            self.reconfigurations += 1;
        }
    }
    pub fn presentation(&self) -> serde_json::Value {
        serde_json::json!({"mode":format!("{:?}",self.config.present_mode),"available_modes":self.present_modes.iter().map(|mode|format!("{mode:?}")).collect::<Vec<_>>()})
    }
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.depth = depth_texture(&self.device, width, height);
        self.reconfigurations += 1;
    }
    pub fn draw(&mut self, scene: &Scene) -> Result<bool> {
        self.check_errors()?;
        if self.window.inner_size().width == 0 || self.window.inner_size().height == 0 {
            return Ok(false);
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.resize(self.config.width, self.config.height);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.surface = self.instance.create_surface(self.window.clone())?;
                self.resize(self.config.width, self.config.height);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                bail!("GPU_SURFACE_VALIDATION: presentation failed")
            }
        };
        self.prepare(scene, self.config.width, self.config.height)?;
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.paint(&mut encoder, &view, &self.depth, scene);
        self.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        self.queue.present(frame);
        self.frames += 1;
        Ok(true)
    }
    pub fn scene_frame(
        &mut self,
        scene: &Scene,
        frame: &wgpu::SurfaceTexture,
    ) -> Result<wgpu::CommandBuffer> {
        self.prepare(scene, self.config.width, self.config.height)?;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.paint(
            &mut encoder,
            &frame.texture.create_view(&Default::default()),
            &self.depth,
            scene,
        );
        Ok(encoder.finish())
    }
    fn prepare(&mut self, scene: &Scene, width: u32, height: u32) -> Result<()> {
        let started = std::time::Instant::now();
        if self.index_count == 0 {
            let (vertices, indices) = grid_geometry();
            self.vertices = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Scene vertices"),
                    contents: bytemuck::cast_slice(&vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
            self.indices = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Scene indices"),
                    contents: bytemuck::cast_slice(&indices),
                    usage: wgpu::BufferUsages::INDEX,
                });
            self.index_count = indices.len() as u32;
            self.geometry_revision = Some((scene.project_id, scene.revision));
        }
        let camera = self.camera_override.as_ref().unwrap_or(&scene.camera);
        let (yaw, pitch) = (
            camera.yaw_degrees.to_radians(),
            camera.pitch_degrees.to_radians(),
        );
        let target = Vec3::from_array(camera.target);
        let eye = target
            + camera.distance
                * Vec3::new(
                    yaw.sin() * pitch.cos(),
                    pitch.sin(),
                    yaw.cos() * pitch.cos(),
                );
        let projection = glam::camera::rh::proj::directx::perspective(
            camera.fov_degrees.to_radians(),
            width as f32 / height.max(1) as f32,
            0.01,
            200_000.0,
        );
        let mut light_directions = [[0.; 4]; 8];
        let mut light_colors = [[0.; 4]; 8];
        let mut count = 0;
        for entity in scene.entities.values().filter(|e| scene.is_visible(e.id)) {
            if let Some(light) = &entity.directional_light {
                if count == 8 {
                    break;
                }
                light_directions[count] = Vec3::from_array(light.direction)
                    .normalize()
                    .extend(0.)
                    .to_array();
                light_colors[count] = [
                    light.color[0],
                    light.color[1],
                    light.color[2],
                    light.intensity,
                ];
                count += 1;
            }
        }
        if count == 0 {
            light_directions[0] = Vec3::new(-0.4, 0.9, 0.6).normalize().extend(0.).to_array();
            light_colors[0] = [1.; 4];
        }
        let direction = Vec3::from_array([
            light_directions[0][0],
            light_directions[0][1],
            light_directions[0][2],
        ]);
        let span = (camera.distance * 0.7).clamp(8., 100.);
        let shadow_projection =
            glam::camera::rh::proj::directx::orthographic(-span, span, -span, span, 0.1, 250.);
        let shadow_matrix = shadow_projection
            * glam::camera::rh::view::look_at_mat4(
                target + direction * 100.,
                target,
                if direction.dot(Vec3::Y).abs() > 0.99 {
                    Vec3::Z
                } else {
                    Vec3::Y
                },
            );
        let uniform = CameraUniform {
            view_projection: (projection
                * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y))
            .to_cols_array_2d(),
            eye: eye.extend(1.0).to_array(),
            background: [
                scene.background[0],
                scene.background[1],
                scene.background[2],
                1.0,
            ],
            light_directions,
            light_colors,
            shadow_view_projection: shadow_matrix.to_cols_array_2d(),
            shadow_parameters: [1. / 2048., 0.0006, 1., 0.],
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));
        let shadow_uniform = CameraUniform {
            view_projection: shadow_matrix.to_cols_array_2d(),
            ..uniform
        };
        self.queue
            .write_buffer(&self.shadow_buffer, 0, bytemuck::bytes_of(&shadow_uniform));
        self.meshes.prepare(
            &self.device,
            &self.queue,
            scene,
            glam::Mat4::from_cols_array_2d(&uniform.view_projection),
            shadow_matrix,
        )?;
        self.prepare_cpu_ms = started.elapsed().as_secs_f64() * 1000.;
        Ok(())
    }
    fn paint(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        scene: &Scene,
    ) {
        self.meshes.paint_shadow(
            encoder,
            &self.shadow_view,
            &self.shadow_group,
            self.timestamp_queries.as_ref(),
        );
        let bg = scene.background;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Scene + depth"),
            timestamp_writes: self.timestamp_queries.as_ref().map(|q| {
                wgpu::RenderPassTimestampWrites {
                    query_set: q,
                    beginning_of_pass_write_index: Some(2),
                    end_of_pass_write_index: Some(3),
                }
            }),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: bg[0] as f64,
                        g: bg[1] as f64,
                        b: bg[2] as f64,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.camera_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        if self.show_grid {
            pass.draw_indexed(0..self.index_count, 0, 0..1);
        }
        self.meshes.paint(&mut pass, &self.camera_group);
        drop(pass);
        if let Some(queries) = &self.timestamp_queries {
            encoder.resolve_query_set(queries, 0..4, &self.timestamp_resolve, 0);
            encoder.copy_buffer_to_buffer(
                &self.timestamp_resolve,
                0,
                &self.timestamp_readback,
                0,
                32,
            );
        }
    }
    /// Explicit benchmark readback. Normal frames never block on timing queries.
    pub fn gpu_times(&self) -> Result<Option<[f64; 3]>> {
        if self.timestamp_queries.is_none() {
            return Ok(None);
        }
        let (sender, receiver) = mpsc::channel();
        self.timestamp_readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        self.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(10)),
        })?;
        receiver.recv_timeout(Duration::from_secs(10))??;
        let data = self.timestamp_readback.slice(..).get_mapped_range()?;
        let values: Vec<u64> = data[..32]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| u64::from_le_bytes(*c))
            .collect();
        let scale = self.queue.get_timestamp_period() as f64 / 1e6;
        let shadow = values[1].saturating_sub(values[0]) as f64 * scale;
        let main = values[3].saturating_sub(values[2]) as f64 * scale;
        drop(data);
        self.timestamp_readback.unmap();
        Ok(Some([shadow, main, shadow + main]))
    }
    pub fn capture(&mut self, scene: &Scene, path: &Path, width: u32, height: u32) -> Result<()> {
        ensure!(
            (1..=4096).contains(&width) && (1..=4096).contains(&height),
            "INVALID_ARGUMENT: capture dimensions 1..4096"
        );
        self.check_errors()?;
        self.prepare(scene, width, height)?;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Agent snapshot"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let pitch = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU readback"),
            size: pitch as u64 * height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.paint(
            &mut encoder,
            &texture.create_view(&Default::default()),
            &depth_texture(&self.device, width, height),
            scene,
        );
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pitch),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let (sender, receiver) = mpsc::channel();
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        self.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(10)),
        })?;
        receiver.recv_timeout(Duration::from_secs(10))??;
        let mapped = readback.slice(..).get_mapped_range()?;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        let bgra = matches!(
            self.config.format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        for row in mapped.chunks(pitch as usize).take(height as usize) {
            for pixel in row[..(width * 4) as usize].as_chunks::<4>().0 {
                if bgra {
                    rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
                } else {
                    rgba.extend_from_slice(pixel);
                }
            }
        }
        drop(mapped);
        readback.unmap();
        self.check_errors()?;
        let mut png = png::Encoder::new(BufWriter::new(File::create(path)?), width, height);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.write_header()?.write_image_data(&rgba)?;
        Ok(())
    }
}

fn depth_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Depth32"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn grid_geometry() -> (Vec<Vertex>, Vec<u32>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for position in [
        [-40.0, -1.02, 40.0],
        [40.0, -1.02, 40.0],
        [40.0, -1.02, -40.0],
        [-40.0, -1.02, -40.0],
    ] {
        vertices.push(Vertex {
            position,
            normal: [0.0, 1.0, 0.0],
            color: [0.04, 0.05, 0.07, 0.0],
        });
    }
    indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    (vertices, indices)
}

type Mesh = (Vec<Vertex>, Vec<u32>);
fn primitive_mesh(kind: EntityKind) -> &'static Mesh {
    use std::sync::OnceLock;
    static CUBE: OnceLock<Mesh> = OnceLock::new();
    static SPHERE: OnceLock<Mesh> = OnceLock::new();
    static PLANE: OnceLock<Mesh> = OnceLock::new();
    static EMPTY: OnceLock<Mesh> = OnceLock::new();
    match kind {
        EntityKind::Cube => CUBE.get_or_init(|| {
            let faces = [
                (
                    [0., 0., 1.],
                    [[-1., -1., 1.], [1., -1., 1.], [1., 1., 1.], [-1., 1., 1.]],
                ),
                (
                    [0., 0., -1.],
                    [
                        [1., -1., -1.],
                        [-1., -1., -1.],
                        [-1., 1., -1.],
                        [1., 1., -1.],
                    ],
                ),
                (
                    [1., 0., 0.],
                    [[1., -1., 1.], [1., -1., -1.], [1., 1., -1.], [1., 1., 1.]],
                ),
                (
                    [-1., 0., 0.],
                    [
                        [-1., -1., -1.],
                        [-1., -1., 1.],
                        [-1., 1., 1.],
                        [-1., 1., -1.],
                    ],
                ),
                (
                    [0., 1., 0.],
                    [[-1., 1., 1.], [1., 1., 1.], [1., 1., -1.], [-1., 1., -1.]],
                ),
                (
                    [0., -1., 0.],
                    [
                        [-1., -1., -1.],
                        [1., -1., -1.],
                        [1., -1., 1.],
                        [-1., -1., 1.],
                    ],
                ),
            ];
            let mut v = Vec::new();
            let mut i = Vec::new();
            for (normal, points) in faces {
                let base = v.len() as u32;
                for position in points {
                    v.push(Vertex {
                        position,
                        normal,
                        color: [1.; 4],
                    });
                }
                i.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            (v, i)
        }),
        EntityKind::Sphere => SPHERE.get_or_init(|| {
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            const LAT: u32 = 24;
            const LON: u32 = 32;
            for y in 0..=LAT {
                let phi = std::f32::consts::PI * y as f32 / LAT as f32;
                for x in 0..=LON {
                    let theta = std::f32::consts::TAU * x as f32 / LON as f32;
                    let p = [phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin()];
                    vertices.push(Vertex {
                        position: p,
                        normal: p,
                        color: [1.; 4],
                    });
                }
            }
            for y in 0..LAT {
                for x in 0..LON {
                    let a = y * (LON + 1) + x;
                    let b = a + LON + 1;
                    indices.extend([a, a + 1, b, a + 1, b + 1, b]);
                }
            }
            (vertices, indices)
        }),
        EntityKind::Plane => PLANE.get_or_init(|| {
            let vertices = [[-1., 0., 1.], [1., 0., 1.], [1., 0., -1.], [-1., 0., -1.]]
                .into_iter()
                .map(|position| Vertex {
                    position,
                    normal: [0., 1., 0.],
                    color: [1.; 4],
                })
                .collect();
            (vertices, vec![0, 1, 2, 0, 2, 3])
        }),
        EntityKind::Empty => EMPTY.get_or_init(|| (Vec::new(), Vec::new())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primitive_indices_normals_and_winding_are_valid() {
        for kind in [EntityKind::Cube, EntityKind::Sphere, EntityKind::Plane] {
            let (v, i) = primitive_mesh(kind);
            assert!(!v.is_empty() && !i.is_empty());
            for tri in i.as_chunks::<3>().0 {
                let a = &v[tri[0] as usize];
                let b = &v[tri[1] as usize];
                let c = &v[tri[2] as usize];
                let cross = (Vec3::from_array(b.position) - Vec3::from_array(a.position))
                    .cross(Vec3::from_array(c.position) - Vec3::from_array(a.position));
                if cross.length_squared() > 1e-10 {
                    assert!(cross.dot(Vec3::from_array(a.normal)) > 0.0);
                }
            }
        }
    }
}
