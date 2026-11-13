//! Validated glTF 2 importer. Every URI is resolved inside the project root.
use crate::*;
use anyhow::{Context, Result, ensure};
use base64::Engine as _;
use glam::{Mat3, Mat4, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    io::Cursor,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImportOptions {
    pub max_texture_size: u32,
}
impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            max_texture_size: 2048,
        }
    }
}
fn data_uri(uri: &str) -> Result<Option<Vec<u8>>> {
    if !uri.starts_with("data:") {
        return Ok(None);
    }
    let (header, data) = uri
        .split_once(',')
        .context("ASSET_URI: malformed data URI")?;
    ensure!(
        header.ends_with(";base64") && data.len() as u64 <= MAX_SOURCE_BYTES * 4 / 3 + 8,
        "ASSET_URI: unsupported or oversized data URI"
    );
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .context("ASSET_URI: invalid base64")?;
    ensure!(
        bytes.len() as u64 <= MAX_SOURCE_BYTES,
        "ASSET_LIMIT: data URI too large"
    );
    Ok(Some(bytes))
}
fn uri_file(
    root: &Path,
    parent: &Path,
    uri: &str,
    dependencies: &mut BTreeSet<String>,
) -> Result<Vec<u8>> {
    if let Some(bytes) = data_uri(uri)? {
        return Ok(bytes);
    }
    let decoded = percent_encoding::percent_decode_str(uri)
        .decode_utf8()
        .context("ASSET_URI: non-UTF8 path")?;
    ensure!(
        !decoded.contains([':', '\\', '\0', '?', '#']) && !decoded.starts_with('/'),
        "ASSET_URI: network/absolute/invalid URI is unsupported"
    );
    let candidate = parent
        .join(decoded.as_ref())
        .canonicalize()
        .context("ASSET_MISSING: referenced file")?;
    ensure!(
        candidate.starts_with(root) && candidate.is_file(),
        "ASSET_PATH: dependency escapes project"
    );
    let relative = candidate
        .strip_prefix(root)?
        .to_string_lossy()
        .replace('\\', "/");
    validate_relative(&relative)?;
    dependencies.insert(relative);
    read_bounded(&candidate, MAX_SOURCE_BYTES)
}
fn image_png(bytes: &[u8], name: String, max_size: u32) -> Result<ModelTexture> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoded = reader
        .decode()
        .context("ASSET_IMAGE: PNG/JPEG decode failed")?;
    if decoded.width() > max_size || decoded.height() > max_size {
        decoded = decoded.resize(max_size, max_size, image::imageops::FilterType::Lanczos3);
    }
    let (width, height) = (decoded.width(), decoded.height());
    let mut png = Cursor::new(Vec::new());
    decoded
        .to_rgba8()
        .write_to(&mut png, image::ImageFormat::Png)?;
    Ok(ModelTexture {
        name,
        width,
        height,
        png_base64: base64::engine::general_purpose::STANDARD.encode(png.into_inner()),
    })
}
struct Builder<'a> {
    buffers: &'a [Vec<u8>],
    model: ModelAsset,
    visited: BTreeSet<usize>,
}
impl Builder<'_> {
    fn visit(&mut self, node: gltf::Node<'_>, parent: Mat4, depth: u32) -> Result<()> {
        ensure!(
            depth <= 64 && self.visited.insert(node.index()),
            "ASSET_HIERARCHY: cyclic/reused node or depth exceeds 64"
        );
        ensure!(
            node.skin().is_none(),
            "ASSET_UNSUPPORTED: skinned meshes require animation importer"
        );
        let model = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        ensure!(
            model.is_finite()
                && model.determinant().is_finite()
                && model.determinant().abs() > 1e-20,
            "ASSET_TRANSFORM: invalid node matrix"
        );
        let normals = Mat3::from_mat4(model).inverse().transpose();
        if let Some(mesh) = node.mesh() {
            for primitive in mesh.primitives() {
                ensure!(
                    primitive.mode() == gltf::mesh::Mode::Triangles,
                    "ASSET_UNSUPPORTED: only triangle primitives are supported"
                );
                ensure!(
                    primitive.morph_targets().next().is_none(),
                    "ASSET_UNSUPPORTED: morph targets require animation importer"
                );
                let reader = primitive
                    .reader(|buffer| self.buffers.get(buffer.index()).map(|b| b.as_slice()));
                let count = primitive
                    .get(&gltf::Semantic::Positions)
                    .context("ASSET_VERTEX: POSITION missing")?
                    .count();
                ensure!(
                    count > 0 && count <= MAX_VERTICES - self.model.vertices.len(),
                    "ASSET_LIMIT: vertex accessor count"
                );
                for semantic in [gltf::Semantic::Normals, gltf::Semantic::TexCoords(0)] {
                    if let Some(accessor) = primitive.get(&semantic) {
                        ensure!(
                            accessor.count() == count,
                            "ASSET_VERTEX: attribute count mismatch"
                        );
                    }
                }
                if let Some(indices) = primitive.indices() {
                    ensure!(
                        indices.count() <= MAX_INDICES - self.model.indices.len(),
                        "ASSET_LIMIT: index accessor count"
                    );
                }
                let positions: Vec<_> = reader
                    .read_positions()
                    .context("ASSET_VERTEX: POSITION missing")?
                    .collect();
                ensure!(
                    !positions.is_empty()
                        && self.model.vertices.len() + positions.len() <= MAX_VERTICES,
                    "ASSET_LIMIT: vertex count"
                );
                let mut indices: Vec<u32> = reader
                    .read_indices()
                    .map(|i| i.into_u32().collect())
                    .unwrap_or_else(|| (0..positions.len() as u32).collect());
                ensure!(
                    !indices.is_empty()
                        && indices.len().is_multiple_of(3)
                        && indices.iter().all(|i| (*i as usize) < positions.len())
                        && self.model.indices.len() + indices.len() <= MAX_INDICES,
                    "ASSET_INDEX: invalid triangle indices"
                );
                let provided: Option<Vec<_>> = reader.read_normals().map(Iterator::collect);
                let mut generated = vec![Vec3::ZERO; positions.len()];
                if provided.is_none() {
                    for tri in indices.as_chunks::<3>().0 {
                        let [a, b, c] = tri.map(|i| Vec3::from_array(positions[i as usize]));
                        let n = (b - a).cross(c - a);
                        if n.is_finite() {
                            for i in tri {
                                generated[*i as usize] += n;
                            }
                        }
                    }
                }
                let uv: Option<Vec<_>> = reader.read_tex_coords(0).map(|v| v.into_f32().collect());
                ensure!(
                    provided.as_ref().is_none_or(|v| v.len() == positions.len())
                        && uv.as_ref().is_none_or(|v| v.len() == positions.len()),
                    "ASSET_VERTEX: attribute count mismatch"
                );
                let base = self.model.vertices.len() as u32;
                for (i, p) in positions.iter().enumerate() {
                    let n = provided
                        .as_ref()
                        .map(|v| Vec3::from_array(v[i]))
                        .unwrap_or(generated[i]);
                    let mut n = normals * n;
                    if !n.is_finite() || n.length_squared() < 1e-12 {
                        n = Vec3::Y;
                    } else {
                        n = n.normalize();
                    }
                    let p = model.transform_point3(Vec3::from_array(*p));
                    self.model.vertices.push(ModelVertex {
                        position: p.to_array(),
                        normal: n.to_array(),
                        uv: uv.as_ref().map(|v| v[i]).unwrap_or([0.; 2]),
                    });
                }
                if model.determinant() < 0. {
                    for tri in indices.as_chunks_mut::<3>().0 {
                        tri.swap(1, 2);
                    }
                }
                self.model.primitives.push(ModelPrimitive {
                    first_index: self.model.indices.len() as u32,
                    index_count: indices.len() as u32,
                    material: primitive.material().index().map(|i| i + 1).unwrap_or(0),
                    node_name: node.name().unwrap_or("Node").to_string(),
                });
                self.model
                    .indices
                    .extend(indices.into_iter().map(|i| i + base));
            }
        }
        for child in node.children() {
            self.visit(child, model, depth + 1)?;
        }
        Ok(())
    }
}

pub fn decode_gltf(
    root: &Path,
    relative: &str,
    options: &ImportOptions,
) -> Result<(ModelAsset, Vec<String>)> {
    ensure!(
        (64..=4096).contains(&options.max_texture_size),
        "ASSET_OPTIONS: texture size must be 64..4096"
    );
    let root = root.canonicalize()?;
    let path = scoped_path(&root, relative)?;
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    ensure!(
        ["gltf", "glb"].contains(&extension.as_str()),
        "ASSET_FORMAT: expected glTF/GLB"
    );
    let bytes = read_bounded(&path, MAX_SOURCE_BYTES)?;
    crate::preflight::gltf(&bytes)?;
    let gltf = gltf::Gltf::from_slice(&bytes).context("ASSET_GLTF: invalid glTF 2 document")?;
    let document = &gltf.document;
    for name in document
        .nodes()
        .filter_map(|n| n.name())
        .chain(document.meshes().filter_map(|m| m.name()))
        .chain(document.materials().filter_map(|m| m.name()))
        .chain(document.images().filter_map(|i| i.name()))
    {
        ensure!(
            name.len() <= 256,
            "ASSET_LIMIT: resource name exceeds 256 bytes"
        );
    }
    let parent = path.parent().context("ASSET_PATH")?;
    ensure!(
        document.nodes().count() <= 4096
            && document.buffers().count() <= 64
            && document.images().count() <= 128
            && document.materials().count() <= 255,
        "ASSET_LIMIT: document counts"
    );
    ensure!(
        document.extensions_required().next().is_none(),
        "ASSET_UNSUPPORTED: required glTF extension"
    );
    let mut dependencies = BTreeSet::from([relative.to_string()]);
    let mut buffers = Vec::new();
    let mut buffer_bytes = 0;
    for buffer in document.buffers() {
        let data = match buffer.source() {
            gltf::buffer::Source::Bin => {
                gltf.blob.clone().context("ASSET_BUFFER: missing GLB BIN")?
            }
            gltf::buffer::Source::Uri(uri) => uri_file(&root, parent, uri, &mut dependencies)?,
        };
        ensure!(
            data.len() >= buffer.length(),
            "ASSET_BUFFER: declared length exceeds resource"
        );
        buffer_bytes += data.len();
        ensure!(
            buffer_bytes as u64 <= MAX_SOURCE_BYTES,
            "ASSET_LIMIT: total buffer data"
        );
        buffers.push(data);
    }
    let mut textures = Vec::new();
    let mut decoded_pixels = 0u64;
    let mut texture_bytes = 0usize;
    for image in document.images() {
        let data = match image.source() {
            gltf::image::Source::View { view, .. } => {
                let bytes = buffers
                    .get(view.buffer().index())
                    .context("ASSET_IMAGE: missing buffer")?;
                let end = view
                    .offset()
                    .checked_add(view.length())
                    .context("ASSET_IMAGE: offset overflow")?;
                bytes
                    .get(view.offset()..end)
                    .context("ASSET_IMAGE: view out of bounds")?
                    .to_vec()
            }
            gltf::image::Source::Uri { uri, .. } => {
                uri_file(&root, parent, uri, &mut dependencies)?
            }
        };
        let texture = image_png(
            &data,
            image.name().unwrap_or("Texture").into(),
            options.max_texture_size,
        )?;
        texture_bytes += texture.png_base64.len();
        ensure!(
            texture_bytes <= 128 * 1024 * 1024,
            "ASSET_LIMIT: encoded texture payload"
        );
        decoded_pixels += texture.width as u64 * texture.height as u64;
        ensure!(
            decoded_pixels <= 64 * 1024 * 1024,
            "ASSET_LIMIT: decoded texture pixels"
        );
        textures.push(texture);
    }
    let mut materials = vec![ModelMaterial::default()];
    for m in document.materials() {
        let p = m.pbr_metallic_roughness();
        ensure!(
            m.alpha_mode() != gltf::material::AlphaMode::Blend,
            "ASSET_UNSUPPORTED: transparent BLEND material"
        );
        for uv in [
            p.base_color_texture().map(|t| t.tex_coord()),
            p.metallic_roughness_texture().map(|t| t.tex_coord()),
            m.normal_texture().map(|t| t.tex_coord()),
            m.emissive_texture().map(|t| t.tex_coord()),
        ]
        .into_iter()
        .flatten()
        {
            ensure!(uv == 0, "ASSET_UNSUPPORTED: only TEXCOORD_0 is supported");
        }
        materials.push(ModelMaterial {
            name: m.name().unwrap_or("Material").into(),
            base_color: p.base_color_factor(),
            metallic: p.metallic_factor(),
            roughness: p.roughness_factor(),
            emissive: m.emissive_factor(),
            base_color_texture: p.base_color_texture().map(|t| t.texture().source().index()),
            normal_texture: m.normal_texture().map(|t| t.texture().source().index()),
            normal_scale: m.normal_texture().map(|t| t.scale()).unwrap_or(1.),
            metallic_roughness_texture: p
                .metallic_roughness_texture()
                .map(|t| t.texture().source().index()),
            emissive_texture: m.emissive_texture().map(|t| t.texture().source().index()),
            double_sided: m.double_sided(),
            alpha_cutoff: (m.alpha_mode() == gltf::material::AlphaMode::Mask)
                .then(|| m.alpha_cutoff().unwrap_or(0.5)),
        });
    }
    let mut builder = Builder {
        buffers: &buffers,
        model: ModelAsset {
            schema_version: MODEL_SCHEMA,
            vertices: Vec::new(),
            indices: Vec::new(),
            primitives: Vec::new(),
            materials,
            textures,
            bounds_min: [0.; 3],
            bounds_max: [0.; 3],
            warnings: Vec::new(),
        },
        visited: BTreeSet::new(),
    };
    if document.animations().next().is_some() {
        builder
            .model
            .warnings
            .push("Animation clips are not imported in this version".into());
    }
    if document.extensions_used().next().is_some() {
        builder.model.warnings.push("Optional glTF extensions are not interpreted; only core static triangle/PBR data is compiled".into());
    }
    if document.samplers().next().is_some() {
        builder.model.warnings.push(
            "Texture sampling uses repeat/linear filtering without mipmaps in this version".into(),
        );
    }
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next())
        .context("ASSET_SCENE: no scene defined")?;
    for node in scene.nodes() {
        builder.visit(node, Mat4::IDENTITY, 0)?;
    }
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for v in &builder.model.vertices {
        let p = Vec3::from_array(v.position);
        min = min.min(p);
        max = max.max(p);
    }
    builder.model.bounds_min = min.to_array();
    builder.model.bounds_max = max.to_array();
    builder.model.validate()?;
    Ok((builder.model, dependencies.into_iter().collect()))
}

pub(crate) fn artifact_output(root: &Path, id: Uuid, filename: &str) -> Result<PathBuf> {
    let root = root.canonicalize()?;
    let mut parent = root.clone();
    for part in [
        ".torutgen".to_string(),
        "assets".to_string(),
        id.to_string(),
    ] {
        parent.push(part);
        if !parent.exists() {
            std::fs::create_dir(&parent)?;
        }
        ensure!(
            parent.canonicalize()?.starts_with(&root),
            "ASSET_PATH: cache directory escapes project"
        );
    }
    Ok(parent.join(filename))
}
pub fn import_model(
    root: &Path,
    source: &str,
    id: Uuid,
    name: String,
    license: AssetLicense,
    options: &ImportOptions,
    revision: u64,
) -> Result<AssetRecord> {
    validate_relative(source)?;
    license.validate()?;
    ensure!(
        !id.is_nil() && !name.trim().is_empty() && name.len() <= 256,
        "ASSET_RECORD: invalid identity/name"
    );
    let (model, paths) = decode_gltf(root, source, options)?;
    let (fingerprint, dependencies) = source_fingerprint(root, &paths)?;
    let source_sha256 = hash(&serde_json::to_vec(&(fingerprint, options))?);
    let artifact = serde_json::to_vec(&model)?;
    ensure!(
        artifact.len() as u64 <= MAX_ARTIFACT_BYTES,
        "ASSET_LIMIT: compiled model too large"
    );
    let artifact_sha256 = hash(&artifact);
    let filename = format!("{artifact_sha256}.model.json");
    let path = artifact_output(root, id, &filename)?;
    if path.exists() {
        ensure!(
            hash(&read_bounded(&path, MAX_ARTIFACT_BYTES)?) == artifact_sha256,
            "ASSET_CACHE_CONFLICT: immutable artifact was modified"
        );
    } else {
        atomic_write(&path, &artifact)?;
    }
    let metadata = AssetMetadata {
        vertices: model.vertices.len(),
        triangles: model.indices.len() / 3,
        textures: model.textures.len(),
        bounds_min: model.bounds_min,
        bounds_max: model.bounds_max,
        warnings: model.warnings.clone(),
        ..Default::default()
    };
    let record = AssetRecord {
        id,
        name,
        kind: AssetKind::Model,
        source_path: source.into(),
        source_sha256,
        artifact_path: format!(".torutgen/assets/{id}/{filename}"),
        artifact_sha256,
        dependencies,
        license,
        revision,
        metadata,
    };
    record.validate()?;
    Ok(record)
}
pub fn load_model(root: &Path, record: &AssetRecord) -> Result<ModelAsset> {
    record.validate()?;
    ensure!(
        record.kind == AssetKind::Model,
        "ASSET_KIND: expected model"
    );
    let data = read_bounded(
        &scoped_path(root, &record.artifact_path)?,
        MAX_ARTIFACT_BYTES,
    )?;
    ensure!(
        hash(&data) == record.artifact_sha256,
        "ASSET_HASH_MISMATCH: compiled artifact changed"
    );
    crate::preflight::model(&data)?;
    let model: ModelAsset = serde_json::from_slice(&data)?;
    model.validate()?;
    ensure!(
        record.metadata.vertices == model.vertices.len()
            && record.metadata.triangles == model.indices.len() / 3
            && record.metadata.textures == model.textures.len()
            && record.metadata.bounds_min == model.bounds_min
            && record.metadata.bounds_max == model.bounds_max,
        "ASSET_METADATA_MISMATCH: model statistics/bounds differ from its artifact"
    );
    Ok(model)
}
