//! Asset inspection is independent of source entities/camera/history.
use super::*;
use torutgen_assets::{AssetKind, AssetRecord};
pub(super) fn model_scene(asset: &AssetRecord) -> Result<torutgen_core::Scene> {
    ensure!(asset.kind == AssetKind::Model, "ASSET_PREVIEW_KIND");
    asset.validate()?;
    let min = glam::Vec3::from_array(asset.metadata.bounds_min);
    let max = glam::Vec3::from_array(asset.metadata.bounds_max);
    let center = (min + max) * 0.5;
    let scale = (2. / (max - min).max_element().max(0.001)).clamp(0.001, 1000.);
    let mut scene = torutgen_core::Scene::default();
    scene.assets.insert(asset.id, asset.clone());
    let entity = scene
        .entities
        .get_mut(&torutgen_core::STARTER_CUBE)
        .unwrap();
    entity.name = "Asset preview".into();
    entity.transform = Transform {
        position: (-center * scale).to_array(),
        scale: [scale; 3],
        ..Default::default()
    };
    let mesh = entity.mesh_renderer.as_mut().unwrap();
    mesh.asset = Some(asset.id);
    mesh.color = [1.; 3];
    mesh.metallic = None;
    mesh.roughness = None;
    scene.camera = Camera {
        target: [0.; 3],
        distance: 4.5,
        yaw_degrees: 35.,
        pitch_degrees: 20.,
        fov_degrees: 40.,
    };
    scene.background = [0.035, 0.045, 0.065];
    scene.validate()?;
    Ok(scene)
}
impl App {
    pub(super) fn asset_preview(&mut self, args: &Value) -> Result<Value> {
        self.check_project(args)?;
        let id: Uuid = serde_json::from_value(args["asset_id"].clone())?;
        let asset = self
            .engine
            .scene()
            .assets
            .get(&id)
            .context("ASSET_NOT_FOUND")?
            .clone();
        ensure!(
            matches!(asset.kind, AssetKind::Model | AssetKind::Texture),
            "ASSET_PREVIEW_KIND: image preview supports model/texture assets"
        );
        let directory = self.options.output.join("asset-previews");
        fs::create_dir_all(&directory)?;
        ensure!(
            directory
                .canonicalize()?
                .starts_with(self.options.output.canonicalize()?),
            "PREVIEW_PATH: output directory escapes capture root"
        );
        let path = directory.join(format!(
            "{}-{}-{}.png",
            self.engine.scene().project_id,
            id,
            asset.artifact_sha256
        ));
        let (width, height) = if asset.kind == AssetKind::Model {
            let scene = model_scene(&asset)?;
            let renderer = self
                .renderer
                .as_mut()
                .context("GPU_REQUIRED: model preview needs native Studio")?;
            let grid = renderer.show_grid;
            renderer.show_grid = false;
            let result = renderer.capture(&scene, &path, 512, 512);
            renderer.show_grid = grid;
            result?;
            (512, 512)
        } else {
            let bytes = torutgen_assets::load_bytes(self.project.path.parent().unwrap(), &asset)?;
            let mut reader =
                image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(4096);
            limits.max_image_height = Some(4096);
            limits.max_alloc = Some(128 * 1024 * 1024);
            reader.limits(limits);
            let image = reader.decode()?.thumbnail(512, 512);
            image.save_with_format(&path, image::ImageFormat::Png)?;
            (image.width(), image.height())
        };
        Ok(
            json!({"project_id":self.engine.scene().project_id,"asset_id":id,"artifact_sha256":asset.artifact_sha256,"path":path,"width":width,"height":height,"asset_revision":asset.revision,"source_scene_unchanged":true,"preview_only":true}),
        )
    }
}
