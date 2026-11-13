use super::*;
impl Editor {
    pub fn init_accessibility(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        window: &Window,
        proxy: winit::event_loop::EventLoopProxy<crate::Event>,
    ) {
        self.input.init_accesskit(event_loop, window, proxy);
    }
    pub fn on_accessibility(&mut self, event: egui_winit::accesskit_winit::Event) {
        use egui_winit::accesskit_winit::WindowEvent;
        match event.window_event {
            WindowEvent::InitialTreeRequested => self.context.enable_accesskit(),
            WindowEvent::AccessibilityDeactivated => self.context.disable_accesskit(),
            WindowEvent::ActionRequested(request) => {
                self.input.on_accesskit_action_request(request)
            }
        }
        self.context.request_repaint();
    }

    pub fn set_preferences(
        &mut self,
        scale: Option<f32>,
        contrast: Option<bool>,
        reduced_motion: Option<bool>,
    ) -> Result<()> {
        if let Some(scale) = scale {
            anyhow::ensure!(
                scale.is_finite() && (1.0..=2.0).contains(&scale),
                "UI_SCALE: use 1.0..2.0"
            );
            self.layout.ui_scale = scale;
        }
        if let Some(value) = contrast {
            self.layout.high_contrast = value;
        }
        if let Some(value) = reduced_motion {
            self.layout.reduced_motion = value;
        }
        if let Some(layout) = &mut self.focus_layout {
            layout.ui_scale = self.layout.ui_scale;
            layout.high_contrast = self.layout.high_contrast;
            layout.reduced_motion = self.layout.reduced_motion;
        }
        self.context.set_zoom_factor(self.layout.ui_scale);
        configure(
            &self.context,
            self.layout.high_contrast,
            self.layout.reduced_motion,
        );
        Ok(())
    }
    pub fn presentation(&self) -> (bool, u32) {
        (self.layout.vsync, self.layout.max_fps)
    }
    pub fn set_presentation(&mut self, vsync: Option<bool>, max_fps: Option<u32>) -> Result<()> {
        if let Some(fps) = max_fps {
            anyhow::ensure!(
                fps == 0 || (15..=1000).contains(&fps),
                "FPS_LIMIT: use 0 (unlimited) or 15..1000"
            );
            self.layout.max_fps = fps;
        }
        if let Some(vsync) = vsync {
            self.layout.vsync = vsync;
        }
        if let Some(layout) = &mut self.focus_layout {
            layout.vsync = self.layout.vsync;
            layout.max_fps = self.layout.max_fps;
        }
        Ok(())
    }
    pub fn accepts_game_input(&self) -> bool {
        self.views.input_gate(
            self.game_focus && self.viewport_visible,
            !self.home_open
                && !self.preferences_open
                && self.pending_transition.is_none()
                && !self.picker.busy
                && self.file_dialog.is_none()
                && !self.production.preview_overlay_open()
                && !self.palette
                && !self.context.egui_wants_keyboard_input(),
        )
    }
    pub(super) fn preferences_dialog(&mut self, root: &egui::Ui) {
        if !self.preferences_open {
            return;
        }
        let mut scale = self.layout.ui_scale;
        let mut contrast = self.layout.high_contrast;
        let mut reduced = self.layout.reduced_motion;
        let mut vsync = self.layout.vsync;
        let mut max_fps = self.layout.max_fps;
        let mut changed = false;
        egui::Modal::new(egui::Id::unique("studio-preferences")).show(root.ctx(),|ui|{
            ui.set_width(450f32.min((ui.ctx().content_rect().width()-64.).max(220.)));ui.heading("Editör ayarları");
            egui::ScrollArea::vertical().max_height((ui.ctx().content_rect().height()-120.).max(100.)).show(ui,|ui|{
                changed|=ui.add(egui::Slider::new(&mut scale,1.0..=2.0).text("Arayüz ölçeği").step_by(0.05)).changed();
                changed|=ui.checkbox(&mut contrast,"Yüksek kontrast").changed();changed|=ui.checkbox(&mut reduced,"Arayüz animasyonlarını azalt").changed();
                ui.separator();ui.strong("Kare hızı");
                ui.checkbox(&mut vsync,"VSync · ekranla eşitle").on_hover_text("Açıkken ekranın yenileme hızı üst sınır olabilir.");
                egui::ComboBox::from_id_salt("editor-fps-limit").selected_text(if max_fps==0{"FPS sınırı: sınırsız".into()}else{format!("FPS sınırı: {max_fps}")}).show_ui(ui,|ui|{for limit in [0,30,60,120,144,165,240,360]{ui.selectable_value(&mut max_fps,limit,if limit==0{"Sınırsız".into()}else{limit.to_string()});}});
                ui.label("Ayarlar bu cihazdaki Studio profilinde saklanır. Oyun görünümünün ve projenin verileri değişmez.");
                ui.label("F11: sahneye odaklan / önceki panellere dön. Ctrl+S: çalışma kopyaları ve sahneyi kaydet.");
                if ui.button("Varsayılan görünüm").clicked(){scale=1.;contrast=false;reduced=false;vsync=true;max_fps=0;changed=true;}
            });
            if ui.button("Düzenlemeye dön").clicked(){self.preferences_open=false;}
        });
        if let Err(error) = self.set_presentation(Some(vsync), Some(max_fps)) {
            self.transition_error = Some(format!("{error:#}"));
        }
        if changed
            && let Err(error) = self.set_preferences(Some(scale), Some(contrast), Some(reduced))
        {
            self.transition_error = Some(format!("{error:#}"));
        }
    }
}
pub(super) fn configure(context: &egui::Context, high_contrast: bool, reduced: bool) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = Color32::from_rgb(37, 38, 43);
    visuals.extreme_bg_color = Color32::from_rgb(22, 23, 27);
    visuals.faint_bg_color = Color32::from_rgb(34, 35, 40);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1., BORDER);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(43, 45, 51);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(57, 61, 70);
    visuals.selection.bg_fill = Color32::from_rgb(30, 65, 101);
    visuals.selection.stroke = egui::Stroke::new(2., ACCENT);
    visuals.override_text_color = Some(Color32::from_rgb(230, 235, 242));
    visuals.widgets.active.bg_stroke = egui::Stroke::new(2., ACCENT);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5, ACCENT);
    if high_contrast {
        visuals.override_text_color = Some(Color32::WHITE);
        visuals.extreme_bg_color = Color32::BLACK;
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1., Color32::from_gray(145));
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1., Color32::from_gray(160));
    }
    visuals.window_corner_radius = egui::CornerRadius::same(4);
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(2);
    }
    context.set_theme(egui::Theme::Dark);
    context.set_visuals(visuals);
    context.style_mut_of(egui::Theme::Dark, |style| {
        style.spacing.item_spacing = Vec2::new(6., 4.);
        style.spacing.button_padding = Vec2::new(8., 4.);
        style.spacing.interact_size.y = 24.;
        style.animation_time = if reduced { 0. } else { 0.1 };
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(13.));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(13.));
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(11.));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::proportional(16.));
    });
}
