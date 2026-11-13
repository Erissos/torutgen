//! Immutable mesh/material GPU cache and per-instance transforms.
use anyhow::{Context, Result, ensure};
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec3, Vec4};
use std::{collections::BTreeMap, sync::Arc};
use torutgen_assets::{
    AssetLibrary, ModelAsset, ModelMaterial, ModelPrimitive, ModelTexture, ModelVertex,
};
use torutgen_core::{EntityKind, Scene};
use wgpu::util::DeviceExt;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
}
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct Instance {
    model: [[f32; 4]; 4],
    normal: [[f32; 4]; 3],
    tint: [f32; 4],
    parameters: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaterialUniform {
    base_color: [f32; 4],
    pbr: [f32; 4],
    emissive: [f32; 4],
}
struct Material {
    bind: wgpu::BindGroup,
    double_sided: bool,
}
struct Mesh {
    vertex: wgpu::Buffer,
    index: wgpu::Buffer,
    primitives: Vec<ModelPrimitive>,
    materials: Vec<Material>,
    instances: wgpu::Buffer,
    capacity: usize,
    values: Vec<Instance>,
    bounds_min: Vec3,
    bounds_max: Vec3,
    bytes: u64,
}
#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct MeshStats {
    pub resident_meshes: usize,
    pub visible_instances: u32,
    pub culled_instances: u32,
    pub draw_calls: u32,
    pub triangles: u32,
    pub gpu_bytes_estimate: u64,
    pub mesh_uploads: u64,
    pub instance_upload_bytes: u64,
}
pub struct GpuMeshes {
    library: Arc<AssetLibrary>,
    meshes: BTreeMap<String, Mesh>,
    pipeline: wgpu::RenderPipeline,
    two_sided: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    shadow_two_sided: wgpu::RenderPipeline,
    material_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    pub stats: MeshStats,
}

impl GpuMeshes {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        camera: &wgpu::BindGroupLayout,
        shadow_camera: &wgpu::BindGroupLayout,
    ) -> Self {
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Mesh material layout"),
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
                texture(1),
                texture(2),
                texture(3),
                texture(4),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Instanced PBR mesh layout"),
            bind_group_layouts: &[Some(camera), Some(&material_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("mesh.wgsl"));
        let va = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2];
        let ia = wgpu::vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4,8=>Float32x4,9=>Float32x4,10=>Float32x4,11=>Float32x4];
        let make = |cull| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Instanced textured PBR"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[
                        Some(wgpu::VertexBufferLayout {
                            array_stride: size_of::<Vertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &va,
                        }),
                        Some(wgpu::VertexBufferLayout {
                            array_stride: size_of::<Instance>() as u64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &ia,
                        }),
                    ],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline = make(Some(wgpu::Face::Back));
        let two_sided = make(None);
        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Shadow mesh layout"),
            bind_group_layouts: &[Some(shadow_camera), Some(&material_layout)],
            immediate_size: 0,
        });
        let make_shadow = |cull| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Directional shadow caster"),
                layout: Some(&shadow_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[
                        Some(wgpu::VertexBufferLayout {
                            array_stride: size_of::<Vertex>() as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &va,
                        }),
                        Some(wgpu::VertexBufferLayout {
                            array_stride: size_of::<Instance>() as u64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &ia,
                        }),
                    ],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_shadow"),
                    compilation_options: Default::default(),
                    targets: &[],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.,
                        clamp: 0.,
                    },
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let shadow_pipeline = make_shadow(Some(wgpu::Face::Back));
        let shadow_two_sided = make_shadow(None);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Material sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Self {
            library: Arc::new(AssetLibrary::default()),
            meshes: BTreeMap::new(),
            pipeline,
            two_sided,
            shadow_pipeline,
            shadow_two_sided,
            material_layout,
            sampler,
            stats: MeshStats::default(),
        }
    }
    pub fn set_library(&mut self, library: Arc<AssetLibrary>) {
        self.library = library;
        let hashes: std::collections::BTreeSet<_> = self
            .library
            .models
            .values()
            .map(|m| format!("asset:{}", m.hash))
            .collect();
        self.meshes
            .retain(|key, _| key.starts_with("builtin:") || hashes.contains(key));
    }
    fn texture(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: Option<&ModelTexture>,
        fallback: [u8; 4],
        srgb: bool,
    ) -> Result<(wgpu::TextureView, u64)> {
        let (rgba, w, h) = if let Some(t) = texture {
            let image = t.decode()?;
            (image.into_raw(), t.width, t.height)
        } else {
            (fallback.to_vec(), 1, 1)
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Model texture"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if srgb {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            texture.as_image_copy(),
            &rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        Ok((
            texture.create_view(&Default::default()),
            w as u64 * h as u64 * 4,
        ))
    }
    fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        model: &ModelAsset,
    ) -> Result<Mesh> {
        let vertices: Vec<_> = model
            .vertices
            .iter()
            .map(|v| Vertex {
                position: v.position,
                normal: v.normal,
                uv: v.uv,
            })
            .collect();
        let vertex = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Immutable model vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Immutable model indices"),
            contents: bytemuck::cast_slice(&model.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let mut materials = Vec::new();
        let mut bytes = (vertices.len() * size_of::<Vertex>() + model.indices.len() * 4) as u64;
        let mut texture_cache: BTreeMap<(Option<usize>, [u8; 4], bool), wgpu::TextureView> =
            BTreeMap::new();
        for m in &model.materials {
            let uniform = MaterialUniform {
                base_color: m.base_color,
                pbr: [
                    m.metallic,
                    m.roughness,
                    m.alpha_cutoff.unwrap_or(-1.),
                    m.normal_scale,
                ],
                emissive: [m.emissive[0], m.emissive[1], m.emissive[2], 0.],
            };
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Material factors"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let mut views = Vec::new();
            for (i, fallback, srgb) in [
                (m.base_color_texture, [255; 4], true),
                (m.normal_texture, [128, 128, 255, 255], false),
                (m.metallic_roughness_texture, [255; 4], false),
                (m.emissive_texture, [255; 4], true),
            ] {
                let key = (i, fallback, srgb);
                let view = if let Some(view) = texture_cache.get(&key) {
                    view.clone()
                } else {
                    let (view, b) = self.texture(
                        device,
                        queue,
                        i.and_then(|i| model.textures.get(i)),
                        fallback,
                        srgb,
                    )?;
                    bytes += b;
                    texture_cache.insert(key, view.clone());
                    view
                };
                views.push(view);
            }
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("PBR material"),
                layout: &self.material_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&views[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&views[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&views[2]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&views[3]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            materials.push(Material {
                bind,
                double_sided: m.double_sided,
            });
        }
        let capacity = 1;
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Mesh instances"),
            size: size_of::<Instance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Mesh {
            vertex,
            index,
            primitives: model.primitives.clone(),
            materials,
            instances,
            capacity,
            values: Vec::new(),
            bounds_min: Vec3::from_array(model.bounds_min),
            bounds_max: Vec3::from_array(model.bounds_max),
            bytes,
        })
    }
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
        view_projection: Mat4,
        shadow_projection: Mat4,
    ) -> Result<()> {
        let mut grouped: BTreeMap<String, Vec<Instance>> = BTreeMap::new();
        let worlds = worlds(scene)?;
        let mut visible = 0;
        let mut culled = 0;
        for entity in scene.entities.values() {
            let Some(mesh) = &entity.mesh_renderer else {
                continue;
            };
            if !scene.is_visible(entity.id) {
                continue;
            }
            let key = if let Some(id) = mesh.asset {
                format!(
                    "asset:{}",
                    self.library
                        .models
                        .get(&id)
                        .with_context(|| format!("ASSET_NOT_LOADED: {id}"))?
                        .hash
                )
            } else {
                format!("builtin:{:?}", mesh.primitive)
            };
            if !self.meshes.contains_key(&key) {
                let model = if let Some(id) = mesh.asset {
                    self.library.models[&id].model.clone()
                } else {
                    Arc::new(builtin(mesh.primitive))
                };
                let uploaded = self.upload(device, queue, &model)?;
                self.meshes.insert(key.clone(), uploaded);
                self.stats.mesh_uploads += 1;
            }
            let gpu = &self.meshes[&key];
            let world = worlds[&entity.id];
            if !in_frustum(view_projection * world, gpu.bounds_min, gpu.bounds_max)
                && !in_frustum(shadow_projection * world, gpu.bounds_min, gpu.bounds_max)
            {
                culled += 1;
                continue;
            }
            let normal = Mat3::from_mat4(world).inverse().transpose();
            let n = normal.to_cols_array_2d();
            let value = Instance {
                model: world.to_cols_array_2d(),
                normal: [
                    Vec3::from_array(n[0]).extend(0.).to_array(),
                    Vec3::from_array(n[1]).extend(0.).to_array(),
                    Vec3::from_array(n[2]).extend(0.).to_array(),
                ],
                tint: [mesh.color[0], mesh.color[1], mesh.color[2], 1.],
                parameters: [
                    mesh.metallic.unwrap_or(-1.),
                    mesh.roughness.unwrap_or(-1.),
                    0.,
                    0.,
                ],
            };
            grouped.entry(key).or_default().push(value);
            visible += 1;
        }
        self.stats.visible_instances = visible;
        self.stats.culled_instances = culled;
        self.stats.instance_upload_bytes = 0;
        self.stats.triangles = 0;
        self.stats.draw_calls = 0;
        self.stats.gpu_bytes_estimate = 0;
        for (key, gpu) in &mut self.meshes {
            let values = grouped.remove(key).unwrap_or_default();
            if values.len() > gpu.capacity {
                gpu.capacity = values.len().next_power_of_two();
                gpu.instances = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Growing instance buffer"),
                    size: (gpu.capacity * size_of::<Instance>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                gpu.values.clear();
            }
            if values != gpu.values {
                if !values.is_empty() {
                    let ranges = changed_ranges(&gpu.values, &values);
                    for range in ranges {
                        queue.write_buffer(
                            &gpu.instances,
                            (range.start * size_of::<Instance>()) as u64,
                            bytemuck::cast_slice(&values[range.clone()]),
                        );
                        self.stats.instance_upload_bytes +=
                            (range.len() * size_of::<Instance>()) as u64;
                    }
                }
                gpu.values = values;
            }
            let instances = gpu.values.len() as u32;
            self.stats.triangles += gpu
                .primitives
                .iter()
                .map(|p| p.index_count / 3)
                .sum::<u32>()
                * instances;
            if instances > 0 {
                self.stats.draw_calls += gpu.primitives.len() as u32;
            }
            self.stats.gpu_bytes_estimate +=
                gpu.bytes + (gpu.capacity * size_of::<Instance>()) as u64;
        }
        self.stats.resident_meshes = self.meshes.len();
        Ok(())
    }
    pub fn paint_shadow(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        camera: &wgpu::BindGroup,
        queries: Option<&wgpu::QuerySet>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Directional shadow depth"),
            timestamp_writes: queries.map(|q| wgpu::RenderPassTimestampWrites {
                query_set: q,
                beginning_of_pass_write_index: Some(0),
                end_of_pass_write_index: Some(1),
            }),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, camera, &[]);
        for mesh in self.meshes.values() {
            if mesh.values.is_empty() {
                continue;
            }
            pass.set_vertex_buffer(0, mesh.vertex.slice(..));
            pass.set_vertex_buffer(1, mesh.instances.slice(..));
            pass.set_index_buffer(mesh.index.slice(..), wgpu::IndexFormat::Uint32);
            for p in &mesh.primitives {
                let mat = &mesh.materials[p.material];
                pass.set_pipeline(if mat.double_sided {
                    &self.shadow_two_sided
                } else {
                    &self.shadow_pipeline
                });
                pass.set_bind_group(1, &mat.bind, &[]);
                pass.draw_indexed(
                    p.first_index..p.first_index + p.index_count,
                    0,
                    0..mesh.values.len() as u32,
                );
            }
        }
    }
    pub fn paint<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, camera: &'a wgpu::BindGroup) {
        pass.set_bind_group(0, camera, &[]);
        for mesh in self.meshes.values() {
            if mesh.values.is_empty() {
                continue;
            }
            pass.set_vertex_buffer(0, mesh.vertex.slice(..));
            pass.set_vertex_buffer(1, mesh.instances.slice(..));
            pass.set_index_buffer(mesh.index.slice(..), wgpu::IndexFormat::Uint32);
            for primitive in &mesh.primitives {
                let mat = &mesh.materials[primitive.material];
                pass.set_pipeline(if mat.double_sided {
                    &self.two_sided
                } else {
                    &self.pipeline
                });
                pass.set_bind_group(1, &mat.bind, &[]);
                pass.draw_indexed(
                    primitive.first_index..primitive.first_index + primitive.index_count,
                    0,
                    0..mesh.values.len() as u32,
                );
            }
        }
    }
}
fn changed_ranges(old: &[Instance], new: &[Instance]) -> Vec<std::ops::Range<usize>> {
    if old.len() != new.len() {
        return std::iter::once(0..new.len()).collect();
    }
    let mut ranges = Vec::new();
    let mut start = None;
    for i in 0..new.len() {
        if old[i] != new[i] {
            start.get_or_insert(i);
        } else if let Some(begin) = start.take() {
            ranges.push(begin..i);
        }
    }
    if let Some(begin) = start {
        ranges.push(begin..new.len());
    }
    // Many disjoint writes cost more than a single small instance-buffer transfer.
    if ranges.len() > 32 {
        std::iter::once(0..new.len()).collect()
    } else {
        ranges
    }
}
fn builtin(kind: EntityKind) -> ModelAsset {
    let (v, i) = crate::primitive_mesh(kind);
    let vertices = v
        .iter()
        .map(|v| ModelVertex {
            position: v.position,
            normal: v.normal,
            uv: [0.; 2],
        })
        .collect();
    ModelAsset {
        schema_version: 1,
        vertices,
        indices: i.clone(),
        primitives: vec![ModelPrimitive {
            first_index: 0,
            index_count: i.len() as u32,
            material: 0,
            node_name: "Primitive".into(),
        }],
        materials: vec![ModelMaterial::default()],
        textures: Vec::new(),
        bounds_min: [-1.; 3],
        bounds_max: [1.; 3],
        warnings: Vec::new(),
    }
}
fn worlds(scene: &Scene) -> Result<BTreeMap<uuid::Uuid, Mat4>> {
    let mut cache = BTreeMap::new();
    for id in scene.entities.keys() {
        if cache.contains_key(id) {
            continue;
        }
        let mut chain = Vec::new();
        let mut next = Some(*id);
        let mut parent = Mat4::IDENTITY;
        while let Some(id) = next {
            if let Some(world) = cache.get(&id) {
                parent = *world;
                break;
            }
            ensure!(chain.len() < 128, "HIERARCHY_DEPTH");
            let e = scene.entities.get(&id).context("ENTITY_NOT_FOUND")?;
            chain.push((id, e.transform.matrix()));
            next = e.parent;
        }
        for (id, local) in chain.into_iter().rev() {
            parent *= local;
            cache.insert(id, parent);
        }
    }
    Ok(cache)
}
fn in_frustum(matrix: Mat4, min: Vec3, max: Vec3) -> bool {
    let corners: Vec<_> = (0..8)
        .map(|i| {
            matrix
                * Vec4::new(
                    if i & 1 == 0 { min.x } else { max.x },
                    if i & 2 == 0 { min.y } else { max.y },
                    if i & 4 == 0 { min.z } else { max.z },
                    1.,
                )
        })
        .collect();
    ![(0, 1.), (0, -1.), (1, 1.), (1, -1.), (2, 1.)]
        .into_iter()
        .any(|(axis, sign)| corners.iter().all(|p| p[axis] * sign > p.w))
        && !corners.iter().all(|p| p.z < 0.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frustum_rejects_outside_and_keeps_intersections() {
        let m = Mat4::IDENTITY;
        assert!(in_frustum(m, Vec3::new(-0.1, -0.1, 0.1), Vec3::splat(0.2)));
        assert!(!in_frustum(m, Vec3::new(2., 0., 0.), Vec3::new(3., 1., 1.)));
        assert!(in_frustum(
            m,
            Vec3::new(-2., -2., 0.2),
            Vec3::new(2., 2., 0.8)
        ));
    }
    #[test]
    fn hierarchy_world_cache_matches_canonical() {
        let s = Scene::default();
        for (id, m) in worlds(&s).unwrap() {
            assert_eq!(m, s.world_matrix(id).unwrap());
        }
    }
    #[test]
    fn one_changed_instance_does_not_upload_the_whole_batch() {
        let value = Instance::zeroed();
        let old = vec![value; 5000];
        let mut new = old.clone();
        new[3000].tint[0] = 1.;
        let ranges = changed_ranges(&old, &new);
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0], 3000..3001);
        assert!(changed_ranges(&old, &old).is_empty());
    }
}
