// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use super::*;

pub(super) struct Draft {
    tools: route_tools::Tools,
    target: Option<Id>,
    tags: String,
    rows: Vec<Member>,
    raw: Option<String>,
    query: String,
    error: String,
    download: Option<member_download::Download>,
    notice: String,
}

#[derive(Clone, Copy)]
enum Action {
    Remove(usize),
    Duplicate(usize),
    Move(usize, usize),
    Replace(usize, Key),
}

fn change(rows: &mut Vec<Member>, action: Action) {
    match action {
        Action::Remove(i) => {
            rows.remove(i);
        }
        Action::Duplicate(i) => rows.insert(i + 1, rows[i].clone()),
        Action::Move(src, dst) => {
            let m = rows.remove(src);
            rows.insert(dst, m);
        }
        Action::Replace(i, key) => rows[i].key = key,
    }
}

fn object_label(g: &Graph, k: Key, names: &map_controls::Names) -> String {
    if g.tags(k).is_none() {
        return format!("{k} (missing)");
    }
    let s = label(g, k, names);
    if s.chars().count() > 48 {
        format!("{}…", s.chars().take(47).collect::<String>())
    } else {
        s
    }
}
impl Draft {
    fn from_graph(g: &Graph, target: Option<Id>, append: Vec<Key>) -> Self {
        let existing = target.and_then(|id| g.relations.get(&id));
        let mut rows = existing.map(|r| r.members.clone()).unwrap_or_default();
        rows.extend(append.into_iter().map(|key| Member {
            key,
            role: String::new(),
        }));
        Self {
            tools: Default::default(),
            target,
            rows,
            tags: existing
                .map(|r| tags_text(&r.tags))
                .unwrap_or_else(|| "type=".into()),
            raw: None,
            query: String::new(),
            error: String::new(),
            download: None,
            notice: String::new(),
        }
    }
    fn result(&self) -> R<(Vec<Member>, Tags)> {
        let rows = match &self.raw {
            Some(s) => parse_members(s)?,
            None => self.rows.clone(),
        };
        let tags = parse_tags(&self.tags)?;
        if !tags.contains_key("type") {
            return Err("Set the relation type first.".into());
        }
        Ok((rows, tags))
    }
    fn editor(&mut self, ui: &mut egui::Ui, g: &Graph, names: &map_controls::Names, pole: Pole) {
        ui.heading(
            self.target
                .map(|id| format!("Edit relation {id}"))
                .unwrap_or_else(|| "Create relation".into()),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Tags • one key=value per line");
            if self.target.is_none() && (self.tags == "type=" || self.tags.is_empty()) {
                ui.menu_button("Start with a type", |ui| {
                    for (name, t) in [
                        ("Multipolygon", "type=multipolygon"),
                        ("Aerodrome perimeter", "type=multipolygon\naeroway=aerodrome"),
                        ("Site", "type=site"),
                        ("Boundary", "type=boundary\nboundary="),
                        ("Route", "type=route\nroute="),
                        ("Route master", "type=route_master\nroute_master="),
                        ("Superroute", "type=superroute\nroute="),
                        ("Turn restriction", "type=restriction\nrestriction="),
                        (
                            "Stop area",
                            "type=public_transport\npublic_transport=stop_area",
                        ),
                    ] {
                        if ui.button(name).clicked() {
                            self.tags = t.to_owned();
                            ui.close_menu();
                        }
                    }
                });
            }
        });
        ui.add(
            egui::TextEdit::multiline(&mut self.tags)
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        ui.separator();
        if let Some(text) = &mut self.raw {
            ui.label("One member per line • type, ID, optional role");
            ui.add(
                egui::TextEdit::multiline(text)
                    .desired_rows(12)
                    .desired_width(f32::INFINITY),
            );
            if ui.button("Return to rows").clicked() {
                match parse_members(text) {
                    Ok(m) => {
                        self.rows = m;
                        self.raw = None;
                        self.error.clear();
                    }
                    Err(e) => self.error = e,
                }
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Ordered members ({})", self.rows.len()));
            if ui.button("Edit as text").clicked() {
                self.raw = Some(
                    self.rows
                        .iter()
                        .map(|m| format!("{} {}", m.key, m.role))
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
        });
        let tags = parse_tags(&self.tags).unwrap_or_default();
        let gaps = self
            .tools
            .show(ui, g, pole, &mut self.rows, &tags, &mut self.error);
        ui.small("Drag a row, use the arrows or change its number. Click an object to zoom. Repeated members are allowed.");
        let mut action = None;
        let n = self.rows.len();
        let height = (ui.ctx().screen_rect().height() * 0.35).clamp(100., 420.);
        let mut table = egui::ScrollArea::both();
        if let Some(i) = self.tools.jump.take() {
            table = table.vertical_scroll_offset(
                i.saturating_sub(1) as f32 * (26. + ui.spacing().item_spacing.y),
            );
        }
        table
            .id_salt("members")
            .max_height(height)
            .auto_shrink([false, true])
            .show_rows(ui, 26., n, |ui, range| {
                for i in range {
                    ui.push_id(i, |ui| {
                        let row = ui
                            .horizontal(|ui| {
                                ui.add(egui::Label::new("Drag").sense(egui::Sense::drag()))
                                    .on_hover_cursor(egui::CursorIcon::Grab)
                                    .dnd_set_drag_payload(i);
                                if gaps.contains(&i) {
                                    ui.colored_label(ui.visuals().warn_fg_color, "Gap");
                                }
                                let m = &mut self.rows[i];
                                let mut pos = i + 1;
                                if ui
                                    .add(egui::DragValue::new(&mut pos).range(1..=n))
                                    .changed()
                                {
                                    action = Some(Action::Move(i, pos - 1));
                                }
                                if ui.add_enabled(i > 0, egui::Button::new("↑")).clicked() {
                                    action = Some(Action::Move(i, i - 1));
                                }
                                if ui.add_enabled(i + 1 < n, egui::Button::new("↓")).clicked() {
                                    action = Some(Action::Move(i, i + 1));
                                }
                                ui.add(
                                    egui::TextEdit::singleline(&mut m.role)
                                        .hint_text("role")
                                        .desired_width(114.),
                                );
                                ui.menu_button("Roles", |ui| {
                                    for role in [
                                        "",
                                        "outer",
                                        "inner",
                                        "from",
                                        "via",
                                        "to",
                                        "forward",
                                        "backward",
                                        "stop",
                                        "platform",
                                        "stop_entry_only",
                                        "stop_exit_only",
                                        "platform_entry_only",
                                        "platform_exit_only",
                                        "admin_centre",
                                        "label",
                                        "subarea",
                                    ] {
                                        if ui
                                            .button(if role.is_empty() { "(empty)" } else { role })
                                            .clicked()
                                        {
                                            m.role = role.into();
                                            ui.close_menu();
                                        }
                                    }
                                });
                                if ui.button("Duplicate").clicked() {
                                    action = Some(Action::Duplicate(i));
                                }
                                if ui.button("Remove").clicked() {
                                    action = Some(Action::Remove(i));
                                }
                                ui.menu_button("Replace", |ui| {
                                    ui.text_edit_singleline(&mut self.query);
                                    for k in self.matches(g, names).into_iter().take(30) {
                                        if ui.button(object_label(g, k, names)).clicked() {
                                            action = Some(Action::Replace(i, k));
                                            self.query.clear();
                                            ui.close_menu();
                                        }
                                    }
                                });
                                if script::label(
                                    ui,
                                    &object_label(g, self.rows[i].key, names),
                                    false,
                                )
                                .clicked()
                                {
                                    self.tools.zoom(i);
                                }
                            })
                            .response;
                        if row.dnd_hover_payload::<usize>().is_some() {
                            ui.painter().line_segment(
                                [row.rect.left_bottom(), row.rect.right_bottom()],
                                Stroke::new(2_f32, ui.visuals().selection.stroke.color),
                            );
                        }
                        if let Some(src) = row.dnd_release_payload::<usize>() {
                            if *src < n && *src != i {
                                action = Some(Action::Move(*src, i));
                            }
                        }
                    });
                }
            });
        if let Some(a) = action {
            change(&mut self.rows, a);
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Add members");
            if let Some(i) = self.tools.insert {
                ui.label(format!("Insert at row {}", i.min(self.rows.len()) + 1));
                if ui.button("Append instead").clicked() {
                    self.tools.insert = None;
                }
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Search by type, ID, name or tag")
                    .desired_width(300.),
            );
        });
        egui::ScrollArea::vertical()
            .id_salt("catalog")
            .max_height(123.)
            .show(ui, |ui| {
                for k in self.matches(g, names) {
                    if script::label(ui, &format!("+ {}", object_label(g, k, names)), false)
                        .clicked()
                    {
                        let i = self
                            .tools
                            .insert
                            .unwrap_or(self.rows.len())
                            .min(self.rows.len());
                        self.rows.insert(
                            i,
                            Member {
                                key: k,
                                role: String::new(),
                            },
                        );
                        self.tools.jump = Some(i);
                        if self.tools.insert.is_some() {
                            self.tools.insert = Some(i + 1)
                        }
                    }
                }
            });
    }
    fn matches(&self, g: &Graph, names: &map_controls::Names) -> Vec<Key> {
        let q = self.query.to_lowercase();
        let mut matches = Vec::new();
        for k in g.keys() {
            if k.kind == Kind::Relation && self.target == Some(k.id) {
                continue;
            }
            if k.to_string() == q {
                matches.insert(0, k);
                break;
            }
            if matches.len() < 200
                && (q.is_empty()
                    || label(g, k, names).to_lowercase().contains(&q)
                    || g.tags(k)
                        .unwrap()
                        .iter()
                        .any(|(k, v)| format!("{k}={v}").to_lowercase().contains(&q)))
            {
                matches.push(k);
            }
        }
        matches
    }
}
impl App {
    fn open_relation(&mut self, target: Option<Id>, append: bool) {
        if self.tag_dirty || self.member_dirty || !self.draft.is_empty() || self.drag.is_some() {
            self.status = "Apply the inspector changes and finish drawing first.".into();
            return;
        }
        let mut keys = Vec::new();
        if append {
            for &k in self.selection_order.iter().chain(self.selection.iter()) {
                if self.selection.contains(&k)
                    && !keys.contains(&k)
                    && !(k.kind == Kind::Relation && target == Some(k.id))
                {
                    keys.push(k);
                }
            }
        }
        self.relation_draft = Some(Draft::from_graph(&self.history.graph, target, keys));
    }
    pub(super) fn relation_form(&mut self, ctx: &egui::Context) -> bool {
        let Some(mut d) = self.relation_draft.take() else {
            return false;
        };
        if let Some(result) = d.download.as_ref().and_then(|task| task.poll(self)) {
            d.download = None;
            match result {
                Err(e) => d.error = e,
                Ok(n) => {
                    d.error.clear();
                    d.notice=format!("Loaded {n} reference objects. These stay in the project if you cancel the edit.");
                    self.carto = Default::default();
                    self.refresh.standalone = false;
                    self.snapshot = Some("Mixed OSM versions • downloaded member context".into());
                    self.invalidate();
                    self.recover_save();
                }
            }
        }
        let mut keep = true;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(d.download.is_none(),egui::Button::new(if d.target.is_some() {
                        "Apply relation"
                    } else {
                        "Create relation"
                    }))
                    .clicked()
                {
                    match d.result() {
                        Ok((m, t)) => {
                            if let Some(key) =
                                self.apply("Save relation", |g| g.set_relation(d.target, m, t))
                            {
                                self.set_result_selection(key);
                                keep = false;
                            } else {
                                d.error = self.status.clone();
                            }
                        }
                        Err(e) => d.error = e,
                    }
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
                if d.download.is_some(){ui.spinner();ui.label("Downloading missing members…");}
                else if d.raw.is_none(){
                    let keys=member_download::missing(&self.history.graph,&d.rows);
                    if !keys.is_empty() && ui.button(format!("Download {} missing",keys.len())).on_hover_text("Send missing public object IDs to Overpass. Existing edits and versions are kept.").clicked(){
                        d.notice.clear();d.error.clear();
                        d.download=Some(member_download::Download::start(keys,ctx.clone()));
                    }else if !keys.is_empty(){
                        let selected=member_download::missing(&self.history.graph,d.tools.range(&d.rows));
                        if !selected.is_empty() && selected!=keys && ui.button(format!("Download {} missing in range",selected.len())).clicked(){
                            d.notice.clear();d.error.clear();
                            d.download=Some(member_download::Download::start(selected,ctx.clone()));
                        }
                    }
                }
                if !d.notice.is_empty(){ui.label(&d.notice);}
                if !d.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &d.error);
                }
            });
            egui::ScrollArea::vertical()
                .id_salt("relation-edit")
                .show(ui, |ui| d.editor(ui, &self.history.graph, &self.names,self.pole));
        });
        if keep {
            self.relation_draft = Some(d);
        }
        true
    }
    pub(super) fn relation_links(&mut self, ui: &mut egui::Ui) {
        let single = self
            .selection
            .iter()
            .next()
            .copied()
            .filter(|_| self.selection.len() == 1);
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("New relation")
                .on_hover_text("Use the selection as initial members")
                .clicked()
            {
                self.open_relation(None, true);
            }
            if let Some(k) = single.filter(|k| k.kind == Kind::Relation) {
                if ui.button("Edit relation").clicked() {
                    self.open_relation(Some(k.id), false);
                }
                if ui.button("Duplicate relation").clicked() {
                    self.open_relation(Some(k.id), false);
                    if let Some(d) = &mut self.relation_draft {
                        d.target = None;
                    }
                }
            }
            if !self.selection.is_empty() && !self.history.graph.relations.is_empty() {
                ui.menu_button("Add to relation", |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(300.)
                        .show(ui, |ui| {
                            for id in self
                                .history
                                .graph
                                .relations
                                .keys()
                                .copied()
                                .collect::<Vec<_>>()
                            {
                                if self.selection.contains(&Key::rel(id)) {
                                    continue;
                                }
                                if ui
                                    .button(object_label(
                                        &self.history.graph,
                                        Key::rel(id),
                                        &self.names,
                                    ))
                                    .clicked()
                                {
                                    self.open_relation(Some(id), true);
                                    ui.close_menu();
                                }
                            }
                        });
                });
            }
        });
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
    fn row_actions_and_raw_mode_preserve_occurrences() {
        let mut d = Draft::from_graph(
            &Graph::default(),
            None,
            vec![Key::node(7), Key::way(7), Key::rel(7)],
        );
        d.tags = "type=site".into();
        d.rows[0].role = "first".into();
        change(&mut d.rows, Action::Duplicate(0));
        d.rows[1].role = "repeat".into();
        change(&mut d.rows, Action::Move(1, 3));
        change(&mut d.rows, Action::Replace(1, Key::way(9)));
        change(&mut d.rows, Action::Remove(2));
        let (m, _) = d.result().unwrap();
        d.raw = Some("node 7 first\nway 9\nnode 7 repeat".into());
        assert_eq!(d.result().unwrap().0, m);
        assert_eq!(m[1].key, Key::way(9));
    }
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
