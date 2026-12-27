// Polar Mapper 3.6 • changed 2026-12-27 • LicenseRef-PolarMapper-Community-1.1 • see NOTICE
use super::*;

pub(super) fn snapshot(pole: Pole) -> R<(Graph, &'static str)> {
    let (text, label) = match pole {
        Pole::South => (
            include_str!("../assets/South-Pole.osm"),
            "South • 2026-12-21 • 89.10°S to pole",
        ),
        Pole::North => (
            include_str!("../assets/North-Pole.osm"),
            "North • 2026-12-21 • 89.98°N to pole",
        ),
    };
    let graph = osm_io::read_osm(text)?;
    if graph.nodes.is_empty()
        || graph
            .keys()
            .iter()
            .any(|&k| k.id <= 0 || graph.entity(k).and_then(|o| o.version()).unwrap_or(0) == 0)
    {
        return Err("Bundled OSM snapshot invalid".into());
    }
    Ok((graph, label))
}
impl App {
    pub(super) fn load_snapshot(&mut self) {
        match snapshot(self.pole) {
            Err(e) => self.status = e,
            Ok((g, label)) => {
                self.auto_geo = None;
                self.snapshot = Some(label.into());
                self.history = History::new(g.clone(), g);
                self.status =
                    format!("Offline • {label} • verify current conditions before editing");
            }
        }
    }
    pub(super) fn reset_snapshot(&mut self) {
        if !self.draft.is_empty() || self.drag.is_some() {
            self.status = "Finish or cancel the drawing first".into();
            return;
        }
        if let Err(e) = snapshot(self.pole) {
            self.status = e;
            return;
        }
        if !self.replace_ok()||!ask("Restore packaged OSM?", "Replace map data and changeset fields with the dated snapshot? Imagery layers stay in place."){return}
        self.refresh=Default::default();
        self.refresh.standalone=true;
        self.carto=Default::default();
        self.load_snapshot();
        self.mode(Mode::Select);
        self.selection.clear();
        self.sync_inspector();
        self.project_path = None;
        self.source.clear();
        self.comment.clear();
        self.center = [0., 0.];
        self.zoom = 0.18;
        self.invalidate();
        self.recover_save();
    }
    pub(super) fn visible_imagery(&self) -> Vec<String> {
        let [x, y] = self.center;
        let dx = self.viewport.x as f64 / (2. * self.zoom);
        let dy = self.viewport.y as f64 / (2. * self.zoom);
        let area = [x - dx, y - dy, x + dx, y + dy];
        let mut shown = vec![];
        if self.view==View::Carto {return vec![]}
        if self.view==View::Plan && !self.plan.tiles.is_empty() && plan::covers(area){shown.push(plan::CREDIT.into());}
        if self.pole == Pole::South && (self.view==View::Photo || self.plan.blend) {
            if let Some(name) = self.references.credit(area) {
                shown.push(name)
            }
        }
        for l in &self.layers {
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
                shown.push(format!(
                    "{} ({})",
                    r.source.replace(';', ","),
                    r.date.replace(';', ",")
                ));
            }
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use polar_mapper::changeset::{Changeset, EDITOR};
    #[test]
    fn snapshots_preserve_real_ids_versions_and_geometry() {
        let (s, _) = snapshot(Pole::South).unwrap();
        assert_eq!((s.nodes.len(), s.ways.len(), s.relations.len()), (6, 0, 0));
        assert_eq!(s.nodes[&436012592].version, Some(46));
        assert_eq!(s.nodes[&436012592].ll, [-90., 0.]);
        assert!(s.nodes.values().all(|n| Pole::South.local(n.ll).is_ok()));
        let (n, _) = snapshot(Pole::North).unwrap();
        assert_eq!((n.nodes.len(), n.ways.len()), (4, 2));
        assert!(n
            .ways
            .values()
            .all(|w| w.refs.iter().all(|id| n.nodes.contains_key(id))));
        assert_eq!(n.nodes[&269538499].version, Some(52));
        assert!(n.nodes.values().all(|n| Pole::North.local(n.ll).is_ok()));
    }
    #[test]
    fn packaged_workspace_to_public_metadata() {
        let tmp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut a = App::from_context(&ctx);
        a.recovery = tmp.path().join("test.json");
        assert!(a.snapshot.is_some() && a.comment.is_empty() && a.history.imagery_used.is_empty());
        let result = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1240., 850.))),
                ..Default::default()
            },
            |ctx| {
                a.top(ctx);
                a.sidebar(ctx);
                a.canvas(ctx);
            },
        );
        assert!(!result.shapes.is_empty());
        assert!(result.textures_delta.set.iter().all(|(_, v)| v
            .image
            .size()
            .into_iter()
            .all(|d| d <= 2048)));
        let add_point = |g: &mut Graph| {
            g.add_node(
                [405., 305.],
                Pole::South,
                Tags::from([("name".into(), "Test".into())]),
            )
        };
        a.apply("point", add_point).unwrap();
        let first = a.history.imagery_used.clone();
        assert!(first.contains("2016-10-26") && first.contains("L1B") && first.contains("#04440"));
        a.references
            .restore(&ctx, Some("DMS-gallery-2010-11-04"), Some(0.));
        assert!(a.visible_imagery().is_empty());
        a.references
            .restore(&ctx, Some("DMS-gallery-2010-11-04"), Some(0.5));
        assert_eq!(a.history.imagery_used, first);
        a.apply("second", |g| {
            g.add_node(
                [500., 120.],
                Pole::South,
                Tags::from([("name".into(), "Two".into())]),
            )
        })
        .unwrap();
        let both = a.history.imagery_used.clone();
        assert!(both.contains("2010-11-04") && both.starts_with(&first));
        a.undo();
        assert_eq!(a.history.imagery_used, first);
        a.redo();
        assert_eq!(a.history.imagery_used, both);
        a.source = "survey & aerial".into();
        a.comment = "Map A < B & \"snow\" #9 = Å".into();
        a.recover_save();
        let p = project::read(&a.recovery).unwrap();
        assert_eq!(p.imagery_used, both);
        let upload = Changeset::from_project(&p).unwrap().xml();
        let export = osm_io::export_with_imagery(
            &p.graph,
            &p.baseline,
            p.pole,
            &p.source,
            &p.comment,
            &p.imagery_used,
        )
        .unwrap();
        assert_eq!(upload, export.changeset);
        assert!(upload.contains("A &lt; B &amp; &quot;snow&quot; #9 = Å"));
        assert!(
            export.level0.contains(&p.comment)
                && export.level0.contains(&both)
                && export.level0.contains(EDITOR)
        );
        assert!(export.osc.contains(EDITOR) && !export.osc.contains("imagery_used"));
        assert!(
            polar_mapper::online::upload_xml(&p.graph, &p.baseline, p.pole, 5)
                .unwrap()
                .contains(EDITOR)
        );
        assert_eq!(export.counts, [2, 0, 0]);
        a.install(&ctx, p).unwrap();
        assert_eq!(
            a.references.saved_id().as_deref(),
            Some("DMS-gallery-2010-11-04")
        );
        assert_eq!(a.references.opacity(), 0.5);
        a.center = [85000., 0.];
        assert!(a.visible_imagery().is_empty());
    }
}
