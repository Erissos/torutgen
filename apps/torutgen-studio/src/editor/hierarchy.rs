//! Cached hierarchy order and visible-row rendering. Simulation order remains UUID based.
use super::*;
use std::{cmp::Ordering, collections::BTreeMap};
#[derive(Default)]
pub(super) struct Hierarchy {
    key: Option<(Uuid, u64, usize, String, u64)>,
    rows: Vec<(Uuid, usize)>,
    parents: BTreeSet<Uuid>,
    folded: BTreeSet<Uuid>,
    fold_revision: u64,
    selected: Option<Uuid>,
    pub reveal: bool,
    pub rendered_rows: usize,
    pub rebuilds: u64,
}
impl Hierarchy {
    fn update(&mut self, scene: &Scene, filter: &str) {
        let key = (
            scene.project_id,
            scene.revision,
            scene.entities.len(),
            filter.to_lowercase(),
            self.fold_revision,
        );
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.rebuilds += 1;
        let search = key.3.clone();
        let mut children: BTreeMap<Option<Uuid>, Vec<Uuid>> = BTreeMap::new();
        let mut names = BTreeMap::new();
        for entity in scene.entities.values() {
            children.entry(entity.parent).or_default().push(entity.id);
            names.insert(entity.id, entity.name.to_lowercase());
        }
        for siblings in children.values_mut() {
            siblings.sort_by(|a, b| natural_cmp(&names[a], &names[b]).then_with(|| a.cmp(b)));
        }
        self.parents = children.keys().flatten().copied().collect();
        self.folded.retain(|id| self.parents.contains(id));
        let mut visible = BTreeSet::new();
        if !search.is_empty() {
            for entity in scene
                .entities
                .values()
                .filter(|entity| matches_filter(entity, &search))
            {
                visible.insert(entity.id);
                let mut parent = entity.parent;
                let mut visited = BTreeSet::new();
                while let Some(id) = parent {
                    if !visited.insert(id) {
                        break;
                    }
                    visible.insert(id);
                    parent = scene.entities.get(&id).and_then(|e| e.parent);
                }
            }
        }
        self.rows.clear();
        let mut stack = children
            .get(&None)
            .into_iter()
            .flatten()
            .rev()
            .map(|id| (*id, 0usize))
            .collect::<Vec<_>>();
        let mut visited = BTreeSet::new();
        while let Some((id, depth)) = stack.pop() {
            if !visited.insert(id) {
                continue;
            }
            if !search.is_empty() && !visible.contains(&id) {
                continue;
            }
            self.rows.push((id, depth));
            if (search.is_empty() && self.folded.contains(&id)) || depth >= 256 {
                continue;
            }
            if let Some(nested) = children.get(&Some(id)) {
                stack.extend(nested.iter().rev().map(|id| (*id, depth + 1)));
            }
        }
        self.key = Some(key);
    }
    fn toggle(&mut self, id: Uuid) {
        if !self.folded.insert(id) {
            self.folded.remove(&id);
        }
        self.fold_revision = self.fold_revision.wrapping_add(1);
    }
    pub fn total(&self) -> usize {
        self.rows.len()
    }
}
fn matches_filter(entity: &Entity, filter: &str) -> bool {
    filter.split_whitespace().all(|token| {
        if let Some(tag) = token.strip_prefix("tag:") {
            entity
                .user_data
                .as_ref()
                .is_some_and(|data| data.tags.iter().any(|value| value.to_lowercase() == tag))
        } else if let Some(kind) = token.strip_prefix("has:") {
            serde_json::from_value::<ComponentType>(serde_json::json!(kind))
                .is_ok_and(|kind| entity.components.has(kind))
        } else {
            entity.name.to_lowercase().contains(token)
        }
    })
}
fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut x, mut y) = (0, 0);
    while x < a.len() && y < b.len() {
        if a[x].is_ascii_digit() && b[y].is_ascii_digit() {
            let (start_x, start_y) = (x, y);
            while x < a.len() && a[x].is_ascii_digit() {
                x += 1
            }
            while y < b.len() && b[y].is_ascii_digit() {
                y += 1
            }
            let (mut p, mut q) = (start_x, start_y);
            while p < x && a[p] == b'0' {
                p += 1
            }
            while q < y && b[q] == b'0' {
                q += 1
            }
            let order = (x - p).cmp(&(y - q)).then_with(|| a[p..x].cmp(&b[q..y]));
            if order != Ordering::Equal {
                return order;
            }
        } else {
            let order = a[x].cmp(&b[y]);
            if order != Ordering::Equal {
                return order;
            }
            x += 1;
            y += 1;
        }
    }
    (a.len() - x).cmp(&(b.len() - y))
}
pub(super) fn row_label(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    visible: bool,
    folder: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new((ui.available_width() - 22.).max(40.), 22.),
        Sense::click_and_drag(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, label)
    });
    if selected || response.hovered() {
        ui.painter().rect_filled(
            rect,
            2.,
            if selected {
                ui.visuals().selection.bg_fill
            } else {
                ui.visuals().widgets.hovered.bg_fill
            },
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            2.,
            egui::Stroke::new(1., ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    let painter = ui.painter().with_clip_rect(rect);
    let icon = Rect::from_center_size(rect.left_center() + Vec2::new(9., 0.), Vec2::new(10., 9.));
    let stroke = egui::Stroke::new(1., if folder { MUTED } else { ACCENT });
    painter.rect_stroke(icon, 1., stroke, egui::StrokeKind::Inside);
    if folder {
        painter.line_segment(
            [
                icon.left_top() + Vec2::new(1., -2.),
                icon.left_top() + Vec2::new(5., -2.),
            ],
            stroke,
        );
    } else {
        painter.line_segment([icon.left_top(), icon.right_bottom()], stroke);
    }

    painter.text(
        rect.left_center() + Vec2::new(20., 0.),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.),
        if visible {
            ui.visuals().text_color()
        } else {
            MUTED
        },
    );
    response
}
impl Editor {
    pub(super) fn hierarchy_rows(
        &mut self,
        ui: &mut egui::Ui,
        scene: &Scene,
        actions: &mut Vec<Action>,
    ) {
        // Expand the selected branch once when selection changes, not on every frame.
        if self.hierarchy.selected != self.primary {
            self.hierarchy.selected = self.primary;
            let mut parent = self
                .primary
                .and_then(|id| scene.entities.get(&id))
                .and_then(|e| e.parent);
            while let Some(id) = parent {
                self.hierarchy.folded.remove(&id);
                parent = scene.entities.get(&id).and_then(|e| e.parent);
            }
            self.hierarchy.fold_revision = self.hierarchy.fold_revision.wrapping_add(1);
        }
        self.hierarchy.update(scene, &self.filter);
        self.hierarchy.rendered_rows = 0;
        let root = ui.add_sized(
            [ui.available_width(), 24.],
            egui::Button::new("Sahne kökü").frame(false),
        );
        match drag_drop::target(
            &root,
            ui,
            scene,
            &self.production.scope,
            None,
            None,
            self.in_runtime,
        ) {
            Ok(Some(action)) => actions.push(action),
            Ok(None) => (),
            Err(e) => self.transition_error = Some(format!("{e:#}")),
        }
        root.context_menu(|ui| {
            if self.in_runtime {
                ui.disable();
            }
            if ui.button("Boş kök nesnesi oluştur").clicked() {
                actions.push(Action::Spawn(EntityKind::Empty));
                ui.close();
            }
        });
        let row_height = 25.;
        let mut scroll = egui::ScrollArea::vertical().id_salt("hierarchy-scroll");
        if std::mem::take(&mut self.hierarchy.reveal)
            && let Some(index) = self
                .hierarchy
                .rows
                .iter()
                .position(|(id, _)| Some(*id) == self.primary)
        {
            scroll = scroll.vertical_scroll_offset(
                index.saturating_sub(4) as f32 * (row_height + ui.spacing().item_spacing.y),
            );
        }
        scroll.show_rows(ui, row_height, self.hierarchy.rows.len(), |ui, range| {
                for index in range {
                    let (id, depth) = self.hierarchy.rows[index];
                    let Some(entity) = scene.entities.get(&id) else { continue; };
                    self.hierarchy.rendered_rows += 1;
                    ui.push_id(id, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x=2.;
                            ui.add_space(depth.min(32) as f32 * 13.);
                            let (rect,disclosure)=ui.allocate_exact_size(Vec2::new(16.,22.),Sense::click());
                            if self.hierarchy.parents.contains(&id) {
                                disclosure.widget_info(||egui::WidgetInfo::labeled(egui::Role::Button,ui.is_enabled(),format!("Alt nesneleri aç/kapat: {}",entity.name)));
                                let c=rect.center();let points=if self.hierarchy.folded.contains(&id){vec![c+Vec2::new(-2.,-4.),c+Vec2::new(3.,0.),c+Vec2::new(-2.,4.)]}else{vec![c+Vec2::new(-4.,-2.),c+Vec2::new(4.,-2.),c+Vec2::new(0.,3.)]};
                                ui.painter().add(egui::Shape::convex_polygon(points,MUTED,egui::Stroke::NONE));
                                if disclosure.on_hover_text("Alt nesneleri aç / kapat").clicked(){self.hierarchy.toggle(id);}
                            }
                            let row=row_label(ui,&entity.name,self.selection.contains(&id),scene.is_visible(id),entity.kind()==EntityKind::Empty);
                            let (eye_rect,eye)=ui.allocate_exact_size(Vec2::new(18.,22.),Sense::click());
                            eye.widget_info(||egui::WidgetInfo::labeled(egui::Role::Button,ui.is_enabled()&&!self.in_runtime,format!("Görünürlük: {}",entity.name)));
                            let center=eye_rect.center();ui.painter().circle_stroke(center,4.,egui::Stroke::new(1.,MUTED));
                            if !entity.visible {ui.painter().line_segment([center-Vec2::splat(5.),center+Vec2::splat(5.)],egui::Stroke::new(1.,MUTED));}
                            if eye.on_hover_text(if entity.visible{"Nesneyi ve alt nesnelerini gizle"}else{"Nesneyi göster"}).clicked()&&!self.in_runtime{actions.push(Action::Commands{base:scene.revision,commands:vec![Command::SetVisible{id,visible:!entity.visible}]});}
                            if !self.in_runtime {
                                let ids=if self.selection.contains(&id){self.selection.iter().copied().collect()}else{vec![id]};
                                row.dnd_set_drag_payload(drag_drop::Payload::new(scene,&self.production.scope,drag_drop::Content::Entities(ids)));
                            }
                            if row.clicked() {
                                let modifiers=ui.input(|i|i.modifiers);
                                let anchor=self.primary.and_then(|id|self.hierarchy.rows.iter().position(|(row,_)|*row==id));
                                if modifiers.shift && let Some(anchor)=anchor {
                                    if !modifiers.command&&!modifiers.ctrl{self.selection.clear();}
                                    for i in anchor.min(index)..=anchor.max(index){self.selection.insert(self.hierarchy.rows[i].0);}
                                } else {
                                    if !modifiers.command&&!modifiers.ctrl{self.selection.clear();}
                                    if !self.selection.insert(id){self.selection.remove(&id);}
                                    self.primary=if self.selection.contains(&id){Some(id)}else{self.selection.iter().next().copied()};
                                }
                                self.draft=None;
                            }
                            if row.double_clicked(){actions.push(Action::Focus);}
                            match drag_drop::target(&row,ui,scene,&self.production.scope,Some(id),None,self.in_runtime) {
                                Ok(Some(action))=>{self.hierarchy.folded.remove(&id);self.hierarchy.fold_revision=self.hierarchy.fold_revision.wrapping_add(1);actions.push(action)},Ok(None)=>(),Err(e)=>self.transition_error=Some(format!("{e:#}")),
                            }
                            row.clone().context_menu(|ui|{
                                if !self.selection.contains(&id){self.selection=BTreeSet::from([id]);self.primary=Some(id);self.draft=None;}
                                ui.label(&entity.name);ui.separator();
                                if ui.button("Odaklan · F").clicked(){actions.push(Action::Focus);ui.close();}
                                ui.add_enabled_ui(!self.in_runtime,|ui|{
                                    if ui.button("Altına boş nesne oluştur").clicked(){actions.push(Action::Commands{base:scene.revision,commands:vec![Command::SpawnEntity{id:Uuid::new_v4(),name:"Empty".into(),kind:EntityKind::Empty,parent:Some(id),transform:Transform::default(),color:[1.;3]}]});self.hierarchy.folded.remove(&id);self.hierarchy.fold_revision+=1;ui.close();}
                                    if ui.button("Boş ebeveynle grupla").clicked(){
                                        let group=Uuid::new_v4();actions.push(Action::Commands{base:scene.revision,commands:vec![Command::SpawnEntity{id:group,name:"Group".into(),kind:EntityKind::Empty,parent:entity.parent,transform:Transform::default(),color:[1.;3]},Command::Reparent{ids:self.selection.iter().copied().collect(),parent:Some(group),keep_world:true}]});ui.close();
                                    }
                                    if ui.add_enabled(entity.parent.is_some(),egui::Button::new("Ebeveynden ayır · dünya konumunu koru")).clicked(){actions.push(Action::Commands{base:scene.revision,commands:vec![Command::Reparent{ids:self.selection.iter().copied().collect(),parent:None,keep_world:true}]});ui.close();}
                                    ui.separator();
                                    if ui.button("Çoğalt · Ctrl+D").clicked(){actions.push(Action::Duplicate);ui.close();}
                                    if ui.button("Sil · Delete").clicked(){actions.push(Action::Delete);ui.close();}
                                });
                            });
                            row.on_hover_text(format!("{}\nEbeveyn: {}\nSürükle: nesneye bağla · Sahne kökü: ayır\nSağ tık: nesne işlemleri",entity.name,entity.parent.and_then(|id|scene.entities.get(&id)).map(|e|e.name.as_str()).unwrap_or("Sahne kökü")));
                        });
                    });
                }
            });
        if self.hierarchy.rows.is_empty() {
            ui.label(if scene.entities.is_empty() {
                "Boş sahne. Sağ tıkla nesne oluşturun."
            } else {
                "Sonuç yok. Filtreyi temizleyin."
            });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn natural_sort_and_filters_keep_parent_context_without_touching_scene() {
        let mut scene = Scene::default();
        let group = Uuid::from_u128(20);
        let mut parent = scene.entities[&torutgen_core::STARTER_CUBE].clone();
        parent.id = group;
        parent.name = "Group".into();
        parent.mesh_renderer = None;
        scene.entities.insert(group, parent);
        for (number, id) in [(10, 30u128), (2, 40u128)] {
            let mut entity = scene.entities[&torutgen_core::STARTER_CUBE].clone();
            entity.id = Uuid::from_u128(id);
            entity.name = format!("Item {number}");
            entity.parent = Some(group);
            scene.entities.insert(entity.id, entity);
        }
        let original = scene.clone();
        let mut hierarchy = Hierarchy::default();
        hierarchy.update(&scene, "");
        let children = hierarchy
            .rows
            .iter()
            .filter(|(_, depth)| *depth == 1)
            .map(|(id, _)| scene.entities[id].name.clone())
            .collect::<Vec<_>>();
        assert_eq!(children, ["Item 2", "Item 10"]);
        let count = hierarchy.rebuilds;
        hierarchy.update(&scene, "");
        assert_eq!(hierarchy.rebuilds, count);
        hierarchy.update(&scene, "item 10");
        assert_eq!(hierarchy.rows, vec![(group, 0), (Uuid::from_u128(30), 1)]);
        assert_eq!(scene, original);
    }
    #[test]
    fn folding_hides_children_but_search_can_still_find_them() {
        let mut scene = Scene::default();
        let parent = torutgen_core::STARTER_CUBE;
        let mut child = scene.entities[&parent].clone();
        child.id = Uuid::from_u128(99);
        child.parent = Some(parent);
        child.name = "Needle".into();
        scene.entities.insert(child.id, child);
        let mut hierarchy = Hierarchy::default();
        hierarchy.update(&scene, "");
        hierarchy.toggle(parent);
        hierarchy.update(&scene, "");
        assert_eq!(hierarchy.total(), 1);
        hierarchy.update(&scene, "needle");
        assert_eq!(hierarchy.total(), 2);
    }
}
