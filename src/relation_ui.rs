// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use super::*;

pub(super) struct Draft {
    tags: String,
    members: String,
    error: String,
}

impl App {
    pub(super) fn start_relation(&mut self) {
        if self.tag_dirty || self.member_dirty || !self.draft.is_empty() || self.drag.is_some() {
            self.status =
                "Apply inspector changes and finish drawing before creating a relation.".into();
            return;
        }
        self.relation_draft = Some(Draft {
            tags: "type=".into(),
            members: self
                .selection
                .iter()
                .map(Key::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
            error: String::new(),
        });
    }
    // Keep editing, refresh application and keyboard shortcuts paused while
    // a draft refers to IDs in this particular project.
    pub(super) fn relation_form(&mut self, ctx: &egui::Context) -> bool {
        let Some(mut draft) = self.relation_draft.take() else {
            return false;
        };
        let mut keep = true;
        egui::CentralPanel::default().show(ctx,|ui|{
            egui::ScrollArea::vertical().show(ui,|ui|{
                ui.set_max_width(760.);
                ui.heading("Create relation");
                ui.label("Tags • one key=value per line, including type");
                ui.add(egui::TextEdit::multiline(&mut draft.tags).desired_rows(4).desired_width(f32::INFINITY));
                ui.label("Ordered members • one node, way or relation per line");
                ui.label("Enter the object type, ID and optional role, for example way 123 outer. The initial list is sorted by type and ID. Reorder lines as needed.");
                ui.add(egui::TextEdit::multiline(&mut draft.members).desired_rows(10).desired_width(f32::INFINITY));
                ui.small("Check route order, transport modes and turn rules manually. Validation covers only common structures.");
                if !draft.error.is_empty(){ui.colored_label(ui.visuals().error_fg_color,&draft.error);}
                ui.horizontal(|ui|{
                    if ui.button("Create relation").clicked(){
                        let members=parse_members(&draft.members);
                        let tags=parse_tags(&draft.tags);
                        if let Some(k)=self.apply("Create relation",|g|g.set_relation(None,members?,tags?)){
                            self.set_result_selection(k);
                            keep=false;
                        }else{ draft.error=self.status.clone(); }
                    }
                    if ui.button("Cancel").clicked(){keep=false;}
                });
            });
        });
        if keep {
            self.relation_draft = Some(draft);
        }
        true
    }
    pub(super) fn relation_links(&mut self, ui: &mut egui::Ui) {
        if ui.button("New relation from selection").clicked() {
            self.start_relation();
        }
        if self.selection.len() != 1 {
            return;
        }
        let k = *self.selection.iter().next().unwrap();
        let g = &self.history.graph;
        let mut open = None;
        for id in g.parent_relations(k) {
            let r = &g.relations[&id];
            let roles = r
                .members
                .iter()
                .enumerate()
                .filter(|(_, m)| m.key == k)
                .map(|(i, m)| {
                    format!(
                        "#{} {}",
                        i + 1,
                        if m.role.is_empty() {
                            "(no role)"
                        } else {
                            &m.role
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            let kind = r.tags.get("type").map(String::as_str).unwrap_or("relation");
            if ui
                .small_button(format!("Open parent {id} • {kind} • {roles}"))
                .clicked()
            {
                open = Some(Key::rel(id));
            }
        }
        if k.kind == Kind::Relation {
            if let Some(r) = g.relations.get(&k.id) {
                ui.collapsing("Browse saved members", |ui| {
                    for (i, m) in r.members.iter().enumerate() {
                        let exists = g.tags(m.key).is_some();
                        let label = format!(
                            "{}  {}  {}{}",
                            i + 1,
                            m.key,
                            m.role,
                            if exists { "" } else { " (missing)" }
                        );
                        if ui
                            .add_enabled(exists, egui::Button::new(label).small())
                            .clicked()
                        {
                            open = Some(m.key);
                        }
                    }
                });
            }
        }
        if let Some(key) = open {
            self.select(Some(key), false);
        }
    }
}

// Traverse nested relations once, even with repeated members or an imported cycle.
pub(super) fn highlighted(g: &Graph, selection: &BTreeSet<Key>) -> BTreeSet<Key> {
    let mut seen = BTreeSet::new();
    let mut pending: Vec<Key> = selection
        .iter()
        .copied()
        .filter(|k| k.kind == Kind::Relation)
        .collect();
    while let Some(k) = pending.pop() {
        if !seen.insert(k) {
            continue;
        }
        if k.kind == Kind::Relation {
            if let Some(r) = g.relations.get(&k.id) {
                pending.extend(r.members.iter().map(|m| m.key));
            }
        }
    }
    seen
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_highlight_and_ordered_member_editor() {
        let mut g = Graph::default();
        let inner = g
            .set_relation(
                None,
                parse_members("way 1 first\nnode 1\nway 1 last role").unwrap(),
                Tags::new(),
            )
            .unwrap();
        let s = members_text(&g.relations[&inner.id]);
        assert_eq!(s, "way 1 first\nnode 1\nway 1 last role");
        let outer = g
            .set_relation(
                None,
                parse_members(&inner.to_string()).unwrap(),
                Tags::new(),
            )
            .unwrap();
        let found = highlighted(&g, &BTreeSet::from([outer]));
        assert_eq!(
            found,
            BTreeSet::from([inner, outer, Key::way(1), Key::node(1)])
        );
    }
}
