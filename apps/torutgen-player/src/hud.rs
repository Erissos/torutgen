//! A small game overlay; it has no dependency on Studio or its command server.
use anyhow::Result;
use egui::{Align2, Color32, RichText, Vec2};
use egui_wgpu::wgpu;
use serde_json::{Map, Value};
use torutgen_render::Renderer;
pub struct Hud {
    context: egui::Context,
    gpu: egui_wgpu::Renderer,
}
impl Hud {
    pub fn new(r: &Renderer) -> Self {
        Self {
            context: egui::Context::default(),
            gpu: egui_wgpu::Renderer::new(
                r.device(),
                r.format(),
                egui_wgpu::RendererOptions {
                    dithering: false,
                    ..Default::default()
                },
            ),
        }
    }
    pub fn paint(
        &mut self,
        r: &Renderer,
        view: &wgpu::TextureView,
        size: [u32; 2],
        game: &Map<String, Value>,
    ) -> Vec<wgpu::CommandBuffer> {
        let get = |key: &str| {
            game.get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let title = get("title");
        let hud = get("hud");
        let phase = get("phase");
        let output = self.context.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(size[0] as f32, size[1] as f32),
                )),
                ..Default::default()
            },
            |root| {
                let context = root.ctx().clone();
                egui::Area::new(egui::Id::unique("game-status"))
                    .anchor(Align2::LEFT_TOP, [24., 24.])
                    .show(&context, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(12, 20, 32, 230))
                            .corner_radius(12)
                            .inner_margin(18.)
                            .show(ui, |ui| {
                                ui.set_width((size[0] as f32 - 84.).clamp(120., 340.));
                                ui.label(
                                    RichText::new(if title.is_empty() {
                                        "TÖRÜTGEN"
                                    } else {
                                        &title
                                    })
                                    .size(24.)
                                    .strong()
                                    .color(Color32::from_rgb(84, 218, 186)),
                                );
                                ui.add_space(5.);
                                let status =
                                    [("score", "SCORE"), ("health", "HEALTH"), ("time", "TIME")]
                                        .into_iter()
                                        .filter_map(|(key, label)| {
                                            game.get(key).map(|value| {
                                                let value = if key == "time" {
                                                    format!("{:.1}s", value.as_f64().unwrap_or(0.))
                                                } else {
                                                    value.to_string()
                                                };
                                                format!("{label}  {value}")
                                            })
                                        })
                                        .collect::<Vec<_>>()
                                        .join("    ");
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(status).size(17.).color(Color32::WHITE),
                                    )
                                    .wrap(),
                                );
                            });
                    });
                egui::Area::new(egui::Id::unique("game-help"))
                    .anchor(Align2::LEFT_BOTTOM, [24., -24.])
                    .show(&context, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(12, 20, 32, 235))
                            .corner_radius(8)
                            .inner_margin(14.)
                            .show(ui, |ui| {
                                ui.set_max_width(size[0] as f32 - 80.);
                                ui.label(
                                    RichText::new(&hud)
                                        .size(16.)
                                        .color(Color32::from_rgb(210, 222, 238)),
                                );
                            });
                    });
                if phase == "won" || phase == "lost" {
                    egui::Area::new(egui::Id::unique("game-result"))
                        .anchor(Align2::CENTER_CENTER, [0., 0.])
                        .show(&context, |ui| {
                            egui::Frame::new()
                                .fill(Color32::from_rgba_unmultiplied(10, 18, 28, 245))
                                .corner_radius(16)
                                .inner_margin(36.)
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(if phase == "won" {
                                            "YOU WON"
                                        } else {
                                            "TRY AGAIN"
                                        })
                                        .size(42.)
                                        .strong()
                                        .color(
                                            if phase == "won" {
                                                Color32::from_rgb(84, 218, 186)
                                            } else {
                                                Color32::from_rgb(255, 147, 122)
                                            },
                                        ),
                                    );
                                    ui.add_space(12.);
                                    ui.label(
                                        RichText::new("Press R to restart · Esc to close")
                                            .size(19.)
                                            .color(Color32::WHITE),
                                    );
                                });
                        });
                }
            },
        );
        for (id, deltas) in &output.textures_delta.set {
            for delta in deltas {
                self.gpu.update_texture(r.device(), r.queue(), *id, delta);
            }
        }
        let jobs = self
            .context
            .tessellate(output.shapes, output.pixels_per_point);
        let descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: size,
            pixels_per_point: output.pixels_per_point,
        };
        let mut encoder = r.device().create_command_encoder(&Default::default());
        let mut commands =
            self.gpu
                .update_buffers(r.device(), r.queue(), &mut encoder, &jobs, &descriptor);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Player HUD"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.gpu
                .render(&mut pass.forget_lifetime(), &jobs, &descriptor);
        }
        commands.push(encoder.finish());
        for id in &output.textures_delta.free {
            self.gpu.free_texture(id);
        }
        commands
    }
    pub fn draw(
        &mut self,
        r: &mut Renderer,
        scene: &torutgen_core::Scene,
        game: &Map<String, Value>,
    ) -> Result<bool> {
        let Some(frame) = r.acquire()? else {
            return Ok(false);
        };
        let commands = r.scene_frame(scene, &frame)?;
        let overlay = self.paint(
            r,
            &frame.texture.create_view(&Default::default()),
            r.size(),
            game,
        );
        r.present(frame, std::iter::once(commands).chain(overlay));
        Ok(true)
    }
    pub fn capture(
        &mut self,
        r: &mut Renderer,
        scene: &torutgen_core::Scene,
        game: &Map<String, Value>,
        path: &std::path::Path,
    ) -> Result<()> {
        let target = r.target(1280, 800);
        let scene = r.render_target(scene, &target, false)?;
        let commands = self.paint(r, &target.view, [1280, 800], game);
        r.queue().submit(std::iter::once(scene).chain(commands));
        r.read_target(&target, path)
    }
}
