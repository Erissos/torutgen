//! Canonical render-ready model; imported source files are not embedded in scene JSON.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

pub const MODEL_SCHEMA: u32 = 1;
pub const MAX_VERTICES: usize = 500_000;
pub const MAX_INDICES: usize = 1_500_000;
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelPrimitive {
    pub first_index: u32,
    pub index_count: u32,
    pub material: usize,
    pub node_name: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelMaterial {
    pub name: String,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub base_color_texture: Option<usize>,
    pub normal_texture: Option<usize>,
    #[serde(default = "normal_scale")]
    pub normal_scale: f32,
    pub metallic_roughness_texture: Option<usize>,
    pub emissive_texture: Option<usize>,
    pub double_sided: bool,
    pub alpha_cutoff: Option<f32>,
}
impl Default for ModelMaterial {
    fn default() -> Self {
        Self {
            name: "Default".into(),
            base_color: [1.; 4],
            metallic: 0.,
            roughness: 1.,
            emissive: [0.; 3],
            base_color_texture: None,
            normal_texture: None,
            normal_scale: 1.,
            metallic_roughness_texture: None,
            emissive_texture: None,
            double_sided: false,
            alpha_cutoff: None,
        }
    }
}
fn normal_scale() -> f32 {
    1.
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelTexture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub png_base64: String,
}
impl ModelTexture {
    pub fn decode(&self) -> Result<image::RgbaImage> {
        use base64::Engine as _;
        ensure!(
            (1..=4096).contains(&self.width)
                && (1..=4096).contains(&self.height)
                && self.png_base64.len() <= 32 * 1024 * 1024,
            "ASSET_TEXTURE: dimensions/size"
        );
        let bytes = base64::engine::general_purpose::STANDARD.decode(&self.png_base64)?;
        let mut reader =
            image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(self.width);
        limits.max_image_height = Some(self.height);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        let image = reader.decode()?.to_rgba8();
        ensure!(
            image.width() == self.width && image.height() == self.height,
            "ASSET_TEXTURE: compiled dimensions mismatch"
        );
        Ok(image)
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelAsset {
    pub schema_version: u32,
    pub vertices: Vec<ModelVertex>,
    pub indices: Vec<u32>,
    pub primitives: Vec<ModelPrimitive>,
    pub materials: Vec<ModelMaterial>,
    pub textures: Vec<ModelTexture>,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub warnings: Vec<String>,
}
impl ModelAsset {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == MODEL_SCHEMA,
            "ASSET_VERSION: unsupported model schema"
        );
        ensure!(
            !self.vertices.is_empty()
                && self.vertices.len() <= MAX_VERTICES
                && !self.indices.is_empty()
                && self.indices.len() <= MAX_INDICES
                && self.indices.len().is_multiple_of(3),
            "ASSET_LIMIT: invalid mesh size"
        );
        ensure!(
            self.materials.len() <= 256
                && !self.materials.is_empty()
                && self.textures.len() <= 128
                && self.primitives.len() <= 4096,
            "ASSET_LIMIT: material/texture/primitive count"
        );
        ensure!(
            self.indices
                .iter()
                .all(|i| (*i as usize) < self.vertices.len()),
            "ASSET_INDEX: index out of bounds"
        );
        for v in &self.vertices {
            ensure!(
                (0..3).all(|i| v.position[i] >= self.bounds_min[i] - 0.001
                    && v.position[i] <= self.bounds_max[i] + 0.001),
                "ASSET_BOUNDS: vertex outside bounds"
            );
            ensure!(
                v.position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.uv)
                    .all(|x| x.is_finite() && x.abs() <= 1e6),
                "ASSET_VERTEX: nonfinite or unbounded vertex"
            );
            ensure!(
                glam::Vec3::from_array(v.normal).length_squared() > 0.1,
                "ASSET_NORMAL: degenerate normal"
            );
        }
        for p in &self.primitives {
            ensure!(p.node_name.len() <= 256, "ASSET_LIMIT: primitive name");
            ensure!(
                p.index_count > 0
                    && p.index_count.is_multiple_of(3)
                    && (p.first_index as usize)
                        .checked_add(p.index_count as usize)
                        .is_some_and(|end| end <= self.indices.len())
                    && p.material < self.materials.len(),
                "ASSET_PRIMITIVE: invalid range/material"
            );
        }
        for m in &self.materials {
            ensure!(m.name.len() <= 256, "ASSET_LIMIT: material name");
            ensure!(
                m.normal_scale.is_finite() && (0.0..=10.).contains(&m.normal_scale),
                "ASSET_MATERIAL: normal scale outside 0..10"
            );
            ensure!(
                m.base_color
                    .iter()
                    .all(|v| v.is_finite() && (0.0..=1.).contains(v))
                    && m.emissive
                        .iter()
                        .all(|v| v.is_finite() && (0.0..=100.).contains(v))
                    && (0.0..=1.).contains(&m.metallic)
                    && (0.0..=1.).contains(&m.roughness),
                "ASSET_MATERIAL: invalid factor"
            );
            for i in [
                m.base_color_texture,
                m.normal_texture,
                m.metallic_roughness_texture,
                m.emissive_texture,
            ]
            .into_iter()
            .flatten()
            {
                ensure!(
                    i < self.textures.len(),
                    "ASSET_TEXTURE: index out of bounds"
                );
            }
            if let Some(c) = m.alpha_cutoff {
                ensure!(
                    c.is_finite() && (0.0..=1.).contains(&c),
                    "ASSET_ALPHA: invalid cutoff"
                );
            }
        }
        let mut pixels = 0u64;
        let mut encoded_bytes = 0usize;
        for t in &self.textures {
            encoded_bytes += t.png_base64.len();
            ensure!(
                t.name.len() <= 256 && encoded_bytes <= 128 * 1024 * 1024,
                "ASSET_LIMIT: texture metadata/payload"
            );
            pixels += t.width as u64 * t.height as u64;
            ensure!(
                pixels <= 64 * 1024 * 1024,
                "ASSET_TEXTURE: aggregate pixel budget"
            );
            ensure!(
                (1..=4096).contains(&t.width)
                    && (1..=4096).contains(&t.height)
                    && t.png_base64.len() <= 32 * 1024 * 1024,
                "ASSET_TEXTURE: invalid dimensions/size"
            );
        }
        ensure!(
            self.bounds_min
                .iter()
                .chain(&self.bounds_max)
                .all(|x| x.is_finite())
                && (0..3).all(|i| self.bounds_min[i] <= self.bounds_max[i]),
            "ASSET_BOUNDS: invalid bounds"
        );
        Ok(())
    }
}
