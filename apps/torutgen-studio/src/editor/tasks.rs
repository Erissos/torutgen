use super::*;
#[derive(Default)]
pub(super) struct Panel {
    choices: BTreeMap<Uuid, BTreeSet<usize>>,
    pub(super) focused: Option<Uuid>,
    reveal: Option<Uuid>,
}
impl Editor {
    pub fn focus_task(&mut self, id: Uuid) {
        self.task_panel.focused = Some(id);
        self.task_panel.reveal = Some(id);
    }
}
pub(super) fn show_edits(
    ui: &mut egui::Ui,
    tasks: &[crate::session::tasks::TaskView],
    panel: &mut Panel,
    revision: u64,
    active: bool,
    actions: &mut Vec<Action>,
) {
    use crate::session::tasks::ProposalState;
    panel
        .choices
        .retain(|id, _| tasks.iter().any(|task| task.id == *id));
    panel.focused = panel
        .focused
        .filter(|id| tasks.iter().any(|task| task.id == *id));
    panel.reveal = panel
        .reveal
        .filter(|id| tasks.iter().any(|task| task.id == *id));
    if tasks.is_empty() {
        return;
    }
    ui.separator();
    ui.strong("AI İŞLERİ · TEKLİF VE DEĞİŞİKLİKLER");
    for task in tasks.iter().rev().take(16) {
        let pending = task
            .proposal
            .as_ref()
            .is_some_and(|p| p.state == ProposalState::Pending);
        let cancelled = task
            .proposal
            .as_ref()
            .is_some_and(|p| p.state == ProposalState::Cancelled);
        let reveal = panel.reveal == Some(task.id);
        ui.push_id(task.id,|ui| {
            let response=egui::CollapsingHeader::new(format!("{} · {} · {} alan",task.title,task.actor,task.field_count)).default_open(pending&&panel.focused.is_none()).open(reveal.then_some(true)).show(ui,|ui| {
                ui.label(if pending {format!("Teklif · r{} üzerinde ön denetim yapıldı; sahneye uygulanmadı",task.base_revision)} else if cancelled {"Teklif iptal edildi; sahne değişmedi".into()} else {format!("r{} -> r{} · {}",task.base_revision,task.applied_revision.unwrap(),if let Some(revision)=task.reverted_revision{format!("r{revision} içinde geri alındı")}else if task.saved{"Son proje kaydında var".into()}else{"Uygulandı; son proje kaydında yok".into()})});
                if let Some(proposal)=&task.proposal && proposal.state==ProposalState::Applied {
                    ui.label(format!("{} teklif alanından {} seçildi; {} yeni alan değişikliği uygulandı",proposal.original_fields,proposal.selected_indices.len(),task.field_count));
                }
                if let Some(check)=&task.validation {
                    use crate::checks::Phase;
                    let status=match check.phase {Phase::Queued=>"Denetim sırada",Phase::Running=>"İzole dünyada denetleniyor",Phase::Passed if check.verified_current=>"Denetim geçti · güncel sahne",Phase::Passed=>"Önceki sahnede denetim geçti · yeniden denetleyin",Phase::Failed=>"Denetim başarısız",Phase::Cancelled=>"Denetim iptal edildi · sahne değişmedi"};
                    ui.colored_label(if check.verified_current{ACCENT}else{Color32::from_rgb(248,201,110)},status);
                    if matches!(check.phase,Phase::Queued|Phase::Running){ui.add(egui::ProgressBar::new(check.completed_steps as f32/check.total_steps.max(1) as f32).text(format!("{}/{} adım çağrısı",check.completed_steps,check.total_steps)));}
                    ui.label(format!("Denetlenen kaynak r{} · {} açık beklenti · kaynak kayıt işlemi yapılmadı",check.source_revision,check.spec.assertions.len()));
                    if check.cancellation_requested && matches!(check.phase,Phase::Queued|Phase::Running){ui.label("İptal istendi; güvenli adım sınırı bekleniyor.");}
                    if let Some(error)=&check.error{ui.colored_label(Color32::from_rgb(255,177,160),error);}
                    if let Some(report)=&check.report{ui.label(format!("{} gerçek simülasyon tick'i · {}/{} beklenti geçti",report.runtime_tick,report.assertions.iter().filter(|a|a.passed).count(),report.assertions.len()));for result in &report.assertions {ui.collapsing(format!("{} · {}",if result.passed{"Geçti"}else{"Hata"},assertion_label(&result.expectation)),|ui|{ui.label(format!("Gözlenen: {}",result.actual));});}}
                }
                if task.applied_revision.is_some() && task.reverted_revision.is_none() {
                    let checking=task.validation.as_ref().is_some_and(|v|matches!(v.phase,crate::checks::Phase::Queued|crate::checks::Phase::Running));
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!checking,egui::Button::new("60 adım hata denetimi")).on_hover_text("İzole CPU dünyasında çalışır. Sahne, açık oyun ve kayıt değişmez. Görüntü/oyun tasarımı kabul testi değildir.").clicked(){actions.push(Action::Tool{name:"task_validate".into(),args:serde_json::json!({"project_id":task.project_id,"base_revision":revision,"task_id":task.id,"spec":{"steps":[{"ticks":60}],"assertions":[]}})});}
                        if checking && ui.button("Denetimi iptal et").clicked(){actions.push(Action::Tool{name:"task_cancel_validation".into(),args:serde_json::json!({"project_id":task.project_id,"task_id":task.id})});}
                    });
                }
                let selected=panel.choices.entry(task.id).or_insert_with(||(0..task.fields.len()).collect());
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!task.selectable_entity_ids.is_empty(),egui::Button::new(if pending {"Mevcut teklif nesnelerini seç"}else{"Etkilenen nesneleri seç"})).clicked(){actions.push(Action::Tool{name:"editor_select".into(),args:serde_json::json!({"project_id":task.project_id,"ids":task.selectable_entity_ids})});}
                    if pending {
                        if ui.button("Tüm alanları seç").clicked(){*selected=(0..task.fields.len()).collect();}
                        if ui.button("Seçimi temizle").clicked(){selected.clear();}
                        if ui.add_enabled(!active&&!selected.is_empty(),egui::Button::new(format!("{} alanı uygula",selected.len()))).on_hover_text("Seçilmeyen alanlar uygulanmaz. Aynı alan çatışması veya eksik bağımlılık tüm seçimi reddeder. Kaynak dosyalar yazılmaz.").clicked(){actions.push(Action::Tool{name:"task_apply".into(),args:serde_json::json!({"project_id":task.project_id,"task_id":task.id,"base_revision":revision,"selected_indices":selected})});}
                        if ui.button("Teklifi iptal et").clicked(){actions.push(Action::Tool{name:"task_cancel".into(),args:serde_json::json!({"project_id":task.project_id,"task_id":task.id})});}
                    }else if !cancelled && ui.add_enabled(!active&&task.field_count>0&&task.reverted_revision.is_none(),egui::Button::new("Yalnız bu işi geri al")).on_hover_text("Sonraki farklı alan değişiklikleri korunur. Aynı alan çatışmasında hiçbir alan değişmez. Kaynak dosyalar geri yazılmaz.").clicked(){actions.push(Action::Tool{name:"task_revert".into(),args:serde_json::json!({"project_id":task.project_id,"base_revision":revision,"task_id":task.id})});}
                });
                for (index,field) in task.fields.iter().enumerate() {
                    if pending {let mut checked=selected.contains(&index);if ui.checkbox(&mut checked,&field.label).changed(){if checked {selected.insert(index);}else{selected.remove(&index);}}}else{ui.label(&field.label);}
                    ui.horizontal_wrapped(|ui|{ui.label(RichText::new(&field.before).color(Color32::from_rgb(255,177,160)));ui.label("->");ui.label(RichText::new(&field.after).color(ACCENT));});
                }
                if task.field_count>task.fields.len(){ui.label(format!("İlk {} alan gösteriliyor. task_inspect tam kaydı verir.",task.fields.len()));}
            });
            if reveal {response.header_response.scroll_to_me(Some(egui::Align::Min));panel.reveal=None;}
        });
    }
}
fn assertion_label(assertion: &crate::checks::Assertion) -> String {
    match assertion {
        crate::checks::Assertion::GameValue { key, value } => format!("game.{key} = {value}"),
        crate::checks::Assertion::EntityExists { id, exists } => {
            format!("Nesne {id} var: {exists}")
        }
        crate::checks::Assertion::TransformNear {
            id,
            field,
            value,
            tolerance,
        } => format!(
            "Nesne {id} · {} ≈ {value:?} ± {tolerance}",
            match field {
                crate::checks::TransformField::Position => "konum",
                crate::checks::TransformField::Rotation => "dönüş",
                crate::checks::TransformField::Scale => "ölçek",
            }
        ),
    }
}
pub(super) fn show(ui: &mut egui::Ui, jobs: &[crate::jobs::View], actions: &mut Vec<Action>) {
    if jobs.is_empty() {
        return;
    }
    ui.separator();
    ui.strong("İŞ İLERLEMESİ");
    for job in jobs.iter().rev().take(8) {
        let phase = match job.phase {
            crate::jobs::Phase::Queued => "Sırada",
            crate::jobs::Phase::Importing => "İşleniyor",
            crate::jobs::Phase::Loading => "Doğrulanıyor",
            crate::jobs::Phase::Ready => "Uygulanmaya hazır",
            crate::jobs::Phase::Applied => "Uygulandı",
            crate::jobs::Phase::Conflict => "Çakışma",
            crate::jobs::Phase::Cancelling => "İptal bekleniyor",
            crate::jobs::Phase::Cancelled => "İptal edildi",
            crate::jobs::Phase::Failed => "Hata",
        };
        ui.horizontal_wrapped(|ui| {
            if !job.phase.finished() {
                ui.spinner();
            }
            ui.label(format!(
                "{} · {phase} · {}/{} aşama",
                job.title, job.completed_steps, job.total_steps
            ));
            if !job.phase.finished() && ui.button("İptal iste").clicked() {
                actions.push(Action::Tool {
                    name: "job_cancel".into(),
                    args: serde_json::json!({"job_id":job.id}),
                });
            }
        });
        ui.label(&job.message);
        ui.label(
            RichText::new(format!(
                "{} · Sahneye uygulandı: {} · Son proje kaydında var: {}",
                job.actor,
                if job.scene_applied { "evet" } else { "hayır" },
                if job.scene_saved { "evet" } else { "hayır" }
            ))
            .small()
            .color(MUTED),
        );
        ui.collapsing("İş ayrıntıları", |ui| {
            ui.label(job.project_path.to_string_lossy());
            ui.label(&job.source);
            ui.label(format!("İş {} · başlangıç r{}", job.id, job.base_revision));
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::tasks::{FieldView, ProposalState, ProposalView, TaskView};
    fn frame(
        ctx: &egui::Context,
        task: &TaskView,
        choices: &mut Panel,
        events: Vec<egui::Event>,
    ) -> (egui::FullOutput, Vec<Action>) {
        let mut actions = Vec::new();
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200., 1200.))),
                events,
                ..Default::default()
            },
            |ui| {
                show_edits(
                    ui,
                    std::slice::from_ref(task),
                    choices,
                    7,
                    false,
                    &mut actions,
                )
            },
        );
        (output, actions)
    }
    fn text_position(shapes: &[egui::epaint::ClippedShape], label: &str) -> Pos2 {
        fn find(shape: &egui::epaint::Shape, label: &str) -> Option<Pos2> {
            match shape {
                egui::epaint::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.pos + Vec2::new(3., 5.))
                }
                egui::epaint::Shape::Vec(shapes) => shapes.iter().find_map(|s| find(s, label)),
                _ => None,
            }
        }
        shapes
            .iter()
            .find_map(|s| find(&s.shape, label))
            .unwrap_or_else(|| panic!("missing visible UI text: {label}"))
    }
    fn click(
        ctx: &egui::Context,
        task: &TaskView,
        choices: &mut Panel,
        label: &str,
    ) -> Vec<Action> {
        let (output, _) = frame(ctx, task, choices, vec![]);
        let pos = text_position(&output.shapes, label);
        frame(
            ctx,
            task,
            choices,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame(
            ctx,
            task,
            choices,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        )
        .1
    }
    #[test]
    fn actual_checkboxes_submit_only_selected_proposal_fields_without_os_input() {
        let task = TaskView {
            id: Uuid::new_v4(),
            title: "Review".into(),
            actor: "Test client".into(),
            project_id: Uuid::new_v4(),
            project_path: PathBuf::from("test.scene.json"),
            base_revision: 3,
            applied_revision: None,
            proposal: Some(ProposalView {
                state: ProposalState::Pending,
                original_fields: 10,
                selected_indices: Vec::new(),
                decision_actor: None,
            }),
            validation: None,
            reverted_revision: None,
            field_count: 10,
            entity_ids: BTreeSet::new(),
            selectable_entity_ids: BTreeSet::new(),
            fields: (0..10)
                .map(|i| FieldView {
                    entity_id: None,
                    label: format!("Box {i} · name"),
                    before: "Old".into(),
                    after: "New".into(),
                })
                .collect(),
            saved: false,
        };
        let ctx = egui::Context::default();
        let mut choices = Panel::default();
        frame(&ctx, &task, &mut choices, vec![]);
        frame(&ctx, &task, &mut choices, vec![]);
        assert!(click(&ctx, &task, &mut choices, "Box 0 · name").is_empty());
        assert!(click(&ctx, &task, &mut choices, "Box 2 · name").is_empty());
        let actions = click(&ctx, &task, &mut choices, "8 alanı uygula");
        let Action::Tool { name, args } = &actions[0] else {
            panic!("expected shared task_apply tool")
        };
        assert_eq!(name, "task_apply");
        assert_eq!(args["base_revision"], 7);
        assert_eq!(
            args["selected_indices"],
            serde_json::json!([1, 3, 4, 5, 6, 7, 8, 9])
        );
    }
}
