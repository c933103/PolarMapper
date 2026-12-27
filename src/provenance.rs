// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use super::*;
const SOURCE: &str = "source:geometry";
const DATE: &str = "source:geometry:date";
const FEATURE: (&str, &str) = ("source", "source:date");
const GEOMETRY: (&str, &str) = (SOURCE, DATE);

pub(super) struct Evidence {
    pub id: String,
    pub label: String,
    pub date: String,
    pub corners: [P; 4],
    pub coverage: reference::Coverage,
}
impl Evidence {
    pub(super) fn contains(&self, point: P) -> bool {
        if self.id == "ASMA5-map3" || self.id == "ASMA5-map4" {
            let ops = self.id == "ASMA5-map3";
            let original = if ops {
                plan::OPS_BOUNDS
            } else {
                plan::bounds()
            };
            let pt = add(sub(point, self.corners[0]), [original[0], original[3]]);
            return if ops {
                plan::ops_mapped(pt)
            } else {
                plan::mapped(pt)
            };
        }
        let p = sub(point, self.corners[0]);
        let u = sub(self.corners[1], self.corners[0]);
        let v = sub(self.corners[3], self.corners[0]);
        let cross = |a: P, b: P| a[0] * b[1] - a[1] * b[0];
        let d = cross(u, v);
        let (s, t) = (cross(p, v) / d, cross(u, p) / d);
        let (w, h, mask) = &self.coverage;
        if !(0.0..1.0).contains(&s) || !(0.0..1.0).contains(&t) {
            return false;
        }
        let i = (t * (*h as f64)) as usize * (*w as usize) + (s * (*w as f64)) as usize;
        mask.get(i).copied() == Some(true)
    }
}
fn corners([l, b, r, t]: [f64; 4]) -> [P; 4] {
    [[l, t], [r, t], [r, b], [l, b]]
}
fn points(graph: &Graph, key: Key, pole: Pole) -> Vec<P> {
    let Ok(ids) = graph.selected_nodes(&BTreeSet::from([key]), pole) else {
        return vec![];
    };
    ids.into_iter()
        .filter_map(|id| graph.point(id, pole).ok())
        .collect()
}
fn applicable<'a>(sources: &'a [Evidence], pts: &[P]) -> Vec<&'a Evidence> {
    sources
        .iter()
        .filter(|e| !pts.is_empty() && pts.iter().all(|&pt| e.contains(pt)))
        .collect()
}
fn pair(sources: &[&Evidence]) -> Option<(String, String)> {
    if sources.is_empty() {
        return None;
    }
    let names = sources
        .iter()
        .map(|s| s.label.as_str())
        .collect::<Vec<_>>()
        .join(";");
    let dates = sources
        .iter()
        .map(|s| s.date.as_str())
        .collect::<Vec<_>>()
        .join(";");
    if [&names, &dates]
        .iter()
        .any(|s| s.chars().count() > 255 || s.chars().any(char::is_control))
    {
        return None;
    }
    Some((names, dates))
}
// Never pair a pre-existing source with a different date, or restore a tag the user removed.
fn attach(
    t: &mut Tags,
    old: Option<&Tags>,
    (key, date): (&str, &str),
    values: &(String, String),
) -> bool {
    if old.is_some_and(|o| [key, date].iter().any(|&k| o.get(k) != t.get(k))) {
        return true;
    }
    if t.get(key).is_some_and(|v| v != &values.0) || t.get(date).is_some_and(|v| v != &values.1) {
        return false;
    }
    t.insert(key.into(), values.0.clone());
    t.insert(date.into(), values.1.clone());
    true
}
fn edit_sources(
    old: &Graph,
    g: &mut Graph,
    pole: Pole,
    selected: &BTreeSet<Key>,
    sources: &[Evidence],
    automatic: bool,
) -> R<(Vec<String>, usize)> {
    let mut used = vec![];
    let mut skipped = 0;
    let mut keys = g.changed(old);
    // Moving the nodes of a selected way changes its geometry even if its refs did not change.
    for &k in selected.iter().filter(|k| k.kind == Kind::Way) {
        if g.ways.get(&k.id).is_some_and(|w| {
            w.refs
                .iter()
                .any(|id| g.nodes.get(id).map(|n| n.ll) != old.nodes.get(id).map(|n| n.ll))
        }) {
            keys.insert(k);
        }
    }
    for k in keys {
        let pts = points(if g.tags(k).is_some() { g } else { old }, k, pole);
        for s in sources {
            if pts.iter().any(|&p| s.contains(p)) && !used.contains(&s.label) {
                used.push(s.label.clone());
            }
        }
        if !automatic {
            continue;
        }
        let Some(mut tags) = g.tags(k).cloned() else {
            continue;
        };
        let before = old.tags(k);
        if k.kind == Kind::Node
            && tags.is_empty()
            && (!g.parent_ways(k.id).is_empty() || !g.parent_relations(k).is_empty())
        {
            continue;
        }
        if before.is_some() && !selected.contains(&k) && before == Some(&tags) {
            continue;
        }
        let matching = applicable(sources, &pts);
        if matching.is_empty() {
            continue;
        }
        let Some(values) = pair(&matching) else {
            skipped += 1;
            continue;
        };
        let geometry = match k.kind {
            Kind::Node => old
                .nodes
                .get(&k.id)
                .is_none_or(|o| g.nodes[&k.id].ll != o.ll),
            Kind::Way => old.ways.get(&k.id).is_none_or(|o| {
                g.ways[&k.id].refs != o.refs
                    || o.refs
                        .iter()
                        .any(|id| g.nodes.get(id).map(|n| n.ll) != old.nodes.get(id).map(|n| n.ll))
            }),
            Kind::Relation => false,
        };
        let general = attach(&mut tags, before, FEATURE, &values);
        let specific = !geometry || attach(&mut tags, before, GEOMETRY, &values);
        if !general || !specific {
            skipped += 1;
        }
        if g.tags(k) != Some(&tags) {
            g.set_tags(k, tags)?;
        }
    }
    Ok((used, skipped))
}
impl App {
    pub(super) fn evidence(&self) -> Vec<Evidence> {
        let area = self.view_area();
        let mut shown = vec![];
        if self.plan_alpha() > 0 && plan::intersects(self.plan_bounds(), area) {
            shown.push(Evidence {
                id: self.plan.key().into(),
                label: self.plan.credit().into(),
                date: plan::DATE.into(),
                corners: corners(self.plan_bounds()),
                coverage: (1, 1, vec![true].into()),
            });
        }
        if self.paints_photos() {
            let offset = self.photo_offset();
            if self.pole == Pole::South
                && self
                    .references
                    .credit(alignment::shift(area, mul(offset, -1.)))
                    .is_some()
            {
                if let Some(mut e) = self.references.evidence() {
                    e.corners = e.corners.map(|p| add(p, offset));
                    shown.push(e);
                }
            }
            for (i, l) in self.layers.iter().enumerate() {
                let r = &l.raster;
                let [a, b, c, d] = r.bounds;
                let [u, v] = r.offset;
                if r.visible
                    && !r.test
                    && r.opacity > 0.
                    && a + u < area[2]
                    && c + u > area[0]
                    && b + v < area[3]
                    && d + v > area[1]
                {
                    let date = r.date.replace(';', ",");
                    let label = format!("{} ({})", r.source.replace(';', ","), date);
                    if !shown.iter().any(|s| s.label == label) {
                        shown.push(Evidence {
                            id: format!("layer-{i}"),
                            label,
                            date,
                            corners: corners([a + u, b + v, c + u, d + v]),
                            coverage: l.coverage.clone(),
                        });
                    }
                }
            }
        }
        shown.retain(|e| self.has_visible_pixels(e));
        shown
    }
    // Test the actual rotated viewport against the non-padding part of each layer.
    fn has_visible_pixels(&self, e: &Evidence) -> bool {
        if e.contains(self.center) {
            return true;
        }
        let r = Rect::from_min_size(Pos2::ZERO, self.viewport);
        for i in 0..=16 {
            for j in 0..=16 {
                let u = i as f64 / 16.;
                let v = j as f64 / 16.;
                let pt = add(
                    e.corners[0],
                    add(
                        mul(sub(e.corners[1], e.corners[0]), u),
                        mul(sub(e.corners[3], e.corners[0]), v),
                    ),
                );
                if r.contains(self.screen(r, pt)) && e.contains(pt) {
                    return true;
                }
                if e.contains(self.world(r, Pos2::new(r.width() * u as f32, r.height() * v as f32)))
                {
                    return true;
                }
            }
        }
        false
    }
    pub(super) fn include_visible(&mut self) {
        let names = self.visible_imagery();
        if names.is_empty() {
            self.status="No dated imagery in view. Check layer visibility, opacity and map position. Carto is an OSM preview.".into();
            return;
        }
        let (existing, added): (Vec<_>, Vec<_>) = names.iter().partition(|n| {
            self.history
                .imagery_used
                .split(';')
                .any(|s| s.trim() == n.as_str())
        });
        let mut msg = vec![];
        if !added.is_empty() {
            msg.push(format!(
                "Added {}",
                added.into_iter().cloned().collect::<Vec<_>>().join(" + ")
            ));
        }
        if !existing.is_empty() {
            msg.push(format!(
                "Already included {}",
                existing
                    .into_iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" + ")
            ));
        }
        self.history.include_imagery(names);
        self.sync_sources();
        self.invalidate();
        self.status = msg.join(" • ");
        self.recover_save();
    }
    // Edit history restores imagery_used. Only retract previously generated source entries.
    pub(super) fn sync_sources(&mut self) {
        let used: Vec<_> = self
            .history
            .imagery_used
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let mut fields: Vec<String> = self
            .source
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty() && (!self.auto_sources.contains(*s) || used.contains(s)))
            .map(String::from)
            .collect();
        self.auto_sources.retain(|s| used.contains(&s.as_str()));
        for name in used {
            if !fields.iter().any(|s| s == name) {
                fields.push(name.into());
                self.auto_sources.insert(name.into());
            }
        }
        self.source = fields.join(";");
    }
    pub(super) fn geometry_source_ui(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.strong("Edit sources");
        ui.checkbox(
            &mut self.auto_geo,
            "Attach source and date to edited features",
        );
        let active = self.evidence();
        if active.is_empty() {
            ui.small("No dated map source in view.");
        }
        for e in &active {
            ui.small(format!("{} • {}", e.label, e.date));
        }
        ui.small(
            "Only use layers you relied on. Check rights and current positions before upload.",
        );
        if let Some(&k) = self.selection.first().filter(|_| self.selection.len() == 1) {
            let pts = points(&self.history.graph, k, self.pole);
            if let Some((names, dates)) = pair(&applicable(&active, &pts)) {
                if let Ok(mut t) = parse_tags(&self.tags) {
                    for (keys, label) in [
                        (FEATURE, "Set feature source and date in draft"),
                        (GEOMETRY, "Set geometry source and date in draft"),
                    ] {
                        if ui.button(label).clicked() {
                            t.insert(keys.0.into(), names.clone());
                            t.insert(keys.1.into(), dates.clone());
                            self.tags = tags_text(&t);
                            self.tag_dirty = true;
                            self.invalidate();
                            self.status = "Review and Apply tags to save this source date".into();
                        }
                    }
                }
            }
        }
        ui.collapsing("Data rights and software licence",|ui|{
            ui.label(include_str!("../DATA-RIGHTS.txt"));
            ui.label("Polar Mapper 3.6 code • Polar Mapper Community License 1.1 • see LICENSE and NOTICE");
        });
    }
    pub(super) fn apply<T>(&mut self, name: &str, f: impl FnOnce(&mut Graph) -> R<T>) -> Option<T> {
        let sources = self.evidence();
        let selected = &self.selection;
        let pole = self.pole;
        let automatic = self.auto_geo;
        let result = self
            .history
            .transaction_checked(name, pole, vec![], |old, g| {
                let result = f(g)?;
                let changed = *old != *g;
                let (used, skipped) = if changed && !sources.is_empty() {
                    edit_sources(old, g, pole, selected, &sources, automatic)?
                } else {
                    (vec![], 0)
                };
                Ok((result, used, skipped, changed))
            });
        match result {
            Ok((v, used, skipped, changed)) => {
                if changed {
                    self.history.record_imagery(used);
                    self.sync_sources();
                    if !self.tag_dirty && !self.member_dirty {
                        self.sync_inspector();
                    }
                }
                self.status = if skipped > 0 {
                    format!("{name} • {skipped} source conflicts or long values. Review tags.")
                } else {
                    name.into()
                };
                self.invalidate();
                self.recover_save();
                Some(v)
            }
            Err(e) => {
                self.status = format!("Edit rejected: {e}");
                None
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_source_date_is_atomic_and_survives_export() {
        let tmp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::from_context(&ctx);
        app.recovery = tmp.path().join("recovery.json");
        assert!(app.auto_geo);
        let id = app
            .apply("Add or reuse node", |g| {
                g.add_node(
                    [210., 140.],
                    Pole::South,
                    Tags::from([
                        ("name".into(), "Test station".into()),
                        ("start_date".into(), "1956".into()),
                    ]),
                )
            })
            .unwrap();
        let t = &app.history.graph.nodes[&id].tags;
        assert!(t[SOURCE].contains("#04440"));
        assert_eq!(t[DATE], "2016-10-26");
        assert_eq!(t["start_date"], "1956");
        assert!(!t.contains_key("survey:date") && !t.contains_key("check_date"));
        let out = osm_io::export_with_imagery(
            &app.history.graph,
            &app.history.baseline,
            Pole::South,
            "NASA",
            "Test feature",
            &app.history.imagery_used,
        )
        .unwrap();
        assert!(out.osc.contains(DATE) && out.edited.contains(DATE) && out.level0.contains(DATE));
        assert!(app.history.undo() && !app.history.graph.nodes.contains_key(&id));
        assert!(app.history.redo() && app.history.graph.nodes[&id].tags.contains_key(DATE));
        app.references
            .restore(&ctx, Some("DMS-gallery-2010-11-04"), Some(0.));
        assert!(app.evidence().is_empty());
    }
    #[test]
    fn way_coverage_conflict_and_padding() {
        let mut g = Graph::default();
        let mut e = Evidence {
            id: "a".into(),
            date: "2018-01-01".into(),
            label: "frame".into(),
            coverage: (1, 1, vec![true].into()),
            corners: corners([-100., -100., 100., 100.]),
        };
        let k = g
            .draw(
                &[Anchor::Free([10., 20.]), Anchor::Free([20., 20.])],
                false,
                Pole::South,
                Tags::new(),
            )
            .unwrap();
        let sel = BTreeSet::from([k]);
        let run = |before: &Graph, g: &mut Graph, e: &Evidence| {
            edit_sources(before, g, Pole::South, &sel, std::slice::from_ref(e), true).unwrap()
        };
        assert_eq!(run(&Graph::default(), &mut g, &e).0, ["frame"]);
        assert_eq!(g.tags(k).unwrap()[DATE], e.date);
        assert!(g.nodes.values().all(|n| n.tags.is_empty()));
        assert!(validate_delta(&g, &Graph::default(), Pole::South, true).is_err());
        let t = Tags::from([
            (DATE.into(), "1999".into()),
            ("source".into(), "fieldwork".into()),
        ]);
        g.set_tags(k, t.clone()).unwrap();
        let old = g.clone();
        let ids = g.nodes.keys().copied().collect();
        g.move_nodes(&ids, Pole::South, |p| add(p, [5., 5.]))
            .unwrap();
        assert_eq!(run(&old, &mut g, &e).1, 1);
        assert_eq!(g.tags(k).unwrap(), &t);
        e.coverage = (1, 1, vec![false].into());
        assert!(run(&old, &mut g, &e).0.is_empty());
        e.coverage = (1, 1, vec![true].into());
        g.move_nodes(&ids, Pole::South, |p| add(p, [500., 0.]))
            .unwrap();
        assert!(run(&old, &mut g, &e).0.is_empty());
    }
}
