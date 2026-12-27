// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use super::*;
use sha2::{Digest, Sha256};

const URL: &str = "https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf";
// Full 480 dpi rendering of the one-page PDF. See IMAGERY.md for the input hash.
const PAGE: &[u8] = &[];
const SHA: &str = "a5f1058bd2fad3f017436c24b3df875d281c77d708488409cd80d9275b0e2f28";
pub const DATE: &str = "2017-04-03";
pub const CREDIT: &str = "ASMA 5 Management Plan, Map 4 (2017-04-03)";
#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
pub enum View {
    #[default]
    Photo,
    Plan,
    Carto,
}

// Same 2017 cross, scale bar and 1400px page as tools/register_gallery.py.
// Project the full page (including legend) and clip provenance to the GeoPDF viewport.
fn world(u: f64, v: f64) -> P {
    let scale = 500. / 250.75 * grid_scale(Pole::South, [-89.999, 0.]);
    [
        (u * 1400. - 864.865) * scale,
        (627.715 - v * 1400. * 612. / 792.) * scale,
    ]
}
pub fn bounds() -> [f64; 4] {
    let [l, t] = world(0., 0.);
    let [r, b] = world(1., 1.);
    [l, b, r, t]
}
pub fn covers(area: [f64; 4]) -> bool {
    let [l, t] = world(42.24246 / 792., 1. - 586.7982 / 612.);
    let [r, b] = world(755.804 / 792., 1. - 55.16056 / 612.);
    area[0] < r && area[1] < t && area[2] > l && area[3] > b
}

// The printed key covers part of the map viewport. Do not use it as evidence.
pub fn mapped(point: P) -> bool {
    let [x, y] = point;
    let [right, top] = world(312. / 1100., 419. / 850.);
    covers([x, y, x, y]) && (x > right || y > top)
}
pub struct Plan {
    pub tiles: Vec<Tile>,
    error: String,
    stack: bool,
    active: [bool; 3],
    opacity: f32,
    carto_opacity: f32,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            tiles: vec![],
            error: String::new(),
            stack: false,
            active: [true, false, false],
            opacity: 0.56,
            carto_opacity: 0.75,
        }
    }
}
impl Plan {
    fn load(&mut self, ctx: &egui::Context) -> R<()> {
        if !self.tiles.is_empty() {
            return Ok(());
        }
        if format!("{:x}", Sha256::digest(PAGE)) != SHA {
            return Err("Damaged Map 4 image".into());
        }
        let im = image::load_from_memory_with_format(PAGE, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?
            .into_rgba8();
        if im.dimensions() != (5280, 4080) {
            return Err("Invalid Map 4 size".into());
        }
        self.tiles = tiles(ctx, &im, bounds());
        Ok(())
    }
    fn select(&mut self, base: &mut View, v: View) {
        if !self.stack {
            *base = v;
            return;
        }
        let i = v as usize;
        if !self.active[i] || self.active.iter().filter(|on| **on).count() > 1 {
            self.active[i] = !self.active[i];
        }
        *base = if self.active[0] {
            View::Photo
        } else if self.active[1] {
            View::Plan
        } else {
            View::Carto
        };
    }
}
pub fn tiles(ctx: &egui::Context, im: &image::RgbaImage, [l, b, r, t]: [f64; 4]) -> Vec<Tile> {
    let (w, h) = im.dimensions();
    let mut tiles = vec![];
    let x = |u: u32| l + (r - l) * u as f64 / w as f64;
    let y = |v: u32| t + (b - t) * v as f64 / h as f64;
    let side = ctx.input(|i| i.max_texture_side).clamp(1, 2048) as u32;
    for v in (0..h).step_by(side as usize) {
        for u in (0..w).step_by(side as usize) {
            let (a, d) = ((w - u).min(side), (h - v).min(side));
            let chunk = image::imageops::crop_imm(im, u, v, a, d).to_image();
            let img = ColorImage::from_rgba_unmultiplied([a as usize, d as usize], chunk.as_raw());
            tiles.push(Tile {
                handle: ctx.load_texture("polar view", img, TextureOptions::LINEAR),
                rect: [x(u), y(v + d), x(u + a), y(v)],
            });
        }
    }
    tiles
}
impl App {
    pub(super) fn paint_tiles(&self, p: &egui::Painter, r: Rect, tiles: &[Tile], alpha: u8) {
        for tile in tiles {
            let [l, b, right, t] = tile.rect;
            let tr = Rect::from_two_pos(self.screen(r, [l, t]), self.screen(r, [right, b]));
            if tr.intersects(r) {
                p.image(
                    tile.handle.id(),
                    tr,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                    Color32::from_white_alpha(alpha),
                );
            }
        }
    }

    pub(super) fn showing(&self, v: View) -> bool {
        if v == View::Plan && self.pole != Pole::South {
            return false;
        }
        if self.plan.stack {
            self.plan.active[v as usize]
        } else {
            self.view == v
        }
    }
    fn stacked(&self) -> bool {
        self.plan.stack && self.plan.active.iter().filter(|s| **s).count() > 1
    }
    pub(super) fn plan_alpha(&self) -> u8 {
        if !self.showing(View::Plan) || self.plan.tiles.is_empty() {
            0
        } else if self.showing(View::Photo) {
            (255. * self.plan.opacity).round() as u8
        } else {
            255
        }
    }
    pub(super) fn paints_photos(&self) -> bool {
        self.showing(View::Photo) && self.plan_alpha() < 255
    }
    pub(super) fn paint_views(&self, p: &egui::Painter, r: Rect) {
        if self.paints_photos() {
            self.paint_reference(p, r);
            for layer in &self.layers {
                let a = &layer.raster;
                if !a.visible || a.opacity <= 0. {
                    continue;
                }
                for tile in &layer.tiles {
                    let [x0, y0, x1, y1] = tile.rect;
                    let tr = Rect::from_two_pos(
                        self.screen(r, add([x0, y1], a.offset)),
                        self.screen(r, add([x1, y0], a.offset)),
                    );
                    if tr.intersects(r) {
                        p.image(
                            tile.handle.id(),
                            tr,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                            Color32::from_white_alpha((a.opacity.clamp(0., 1.) * 255.) as u8),
                        );
                    }
                }
            }
        }
        let alpha = self.plan_alpha();
        if alpha > 0 {
            self.paint_tiles(p, r, &self.plan.tiles, alpha);
        }
        if self.showing(View::Carto) {
            let mut layer = p.clone();
            if self.stacked() {
                layer.multiply_opacity(self.plan.carto_opacity);
            }
            self.paint_carto(&layer, r, self.stacked());
        }
    }
    pub(super) fn view_bar(&mut self, ui: &mut egui::Ui) {
        let before = (
            self.view,
            self.plan.stack,
            self.plan.active,
            self.plan.opacity,
            self.plan.carto_opacity,
        );
        let had_plan = self.showing(View::Plan);
        ui.horizontal_wrapped(|ui| {
            if ui
                .checkbox(&mut self.plan.stack, "Overlay")
                .on_hover_text("Toggle multiple views together. Turn off to return to one view.")
                .changed()
            {
                self.plan.active = [false; 3];
                self.plan.active[self.view as usize] = true;
            }
            for (v, title) in [
                (View::Photo, "Imagery"),
                (View::Plan, "2017 plan"),
                (View::Carto, "OSM Carto"),
            ] {
                if v == View::Plan && self.pole != Pole::South {
                    continue;
                }
                if ui.selectable_label(self.showing(v), title).clicked() {
                    self.plan.select(&mut self.view, v);
                }
            }
            ui.separator();
            self.refresh_ui(ui);
        });
        if self.showing(View::Plan) {
            if self.plan.tiles.is_empty() && self.plan.error.is_empty() {
                if let Err(e) = self.plan.load(ui.ctx()) {
                    self.plan.error = e;
                }
            }
            if !had_plan && (!self.stacked() || !covers(self.view_area())) {
                self.fit_pending = Some(bounds());
            }
            ui.horizontal_wrapped(|ui| {
                if !self.plan.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &self.plan.error);
                }
                if ui.button("Fit plan").clicked() {
                    self.fit_pending = Some(bounds());
                }
                if self.showing(View::Photo) {
                    ui.add(
                        egui::Slider::new(&mut self.plan.opacity, 0.0..=1.0).text("Plan opacity"),
                    );
                }
                ui.hyperlink_to("ASMA 5 • Map 4 • 2017-04-03 (PDF)", URL);
                ui.small("Historical grid • no ice correction");
            });
        }
        if self.showing(View::Carto) {
            ui.horizontal_wrapped(|ui| {
                if self.stacked() {
                    ui.add(
                        egui::Slider::new(&mut self.plan.carto_opacity, 0.0..=0.95)
                            .text("Carto opacity"),
                    );
                }
                self.carto_ui(ui);
            });
        }
        if self.showing(View::Photo) {
            self.reference_bar(ui);
        }
        if before
            != (
                self.view,
                self.plan.stack,
                self.plan.active,
                self.plan.opacity,
                self.plan.carto_opacity,
            )
        {
            self.invalidate();
            self.drag = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_matches_geopdf() {
        for (x, y, ll) in [
            (42.24246, 586.7982, [-89.98247, -53.60031]),
            (755.804, 55.16056, [-89.98943, 127.16501]),
        ] {
            let p = world(x / 792., 1. - y / 612.);
            assert!(dist(p, Pole::South.project(ll).unwrap()) < 4., "{p:?}");
        }
        assert!(covers([-10., -10., 10., 10.]));
        assert!(!covers([5000., 5000., 5100., 5100.]));
        assert!(mapped([0., 0.]));
        assert!(!mapped(world(0.15, 0.70)));
        let ctx = egui::Context::default();
        let mut plan = Plan::default();
        plan.load(&ctx).unwrap();
        assert!(plan.tiles.len() >= 6);
        let mut v = View::Photo;
        plan.stack = true;
        plan.select(&mut v, View::Plan);
        plan.select(&mut v, View::Carto);
        assert_eq!(v, View::Photo);
        assert_eq!(plan.active, [true, true, true]);
        plan.select(&mut v, View::Photo);
        assert_eq!(v, View::Plan);
        plan.select(&mut v, View::Plan);
        assert_eq!(v, View::Carto);
    }
    #[test]
    fn offline_plan_is_painted_and_credited_with_other_layers() {
        let tmp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut a = App::from_context(&ctx);
        a.recovery = tmp.path().join("test.json");
        a.view = View::Plan;
        a.fit_pending = Some(bounds());
        let frame = |a: &mut App| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1250., 880.))),
                    ..Default::default()
                },
                |ctx| {
                    a.top(ctx);
                    a.sidebar(ctx);
                    a.canvas(ctx);
                },
            )
        };
        frame(&mut a);
        let out = frame(&mut a);
        assert!(!a.plan.tiles.is_empty());
        for tile in &a.plan.tiles {
            assert!(out
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Mesh(m) if m.texture_id==tile.handle.id())));
        }
        assert_eq!(a.visible_imagery(), [CREDIT]);
        assert!(a.source.is_empty() && a.history.imagery_used.is_empty());
        a.source = "survey".into();
        a.comment = "Check station feature".into();
        let point = |g: &mut Graph| {
            g.add_node(
                [210., 140.],
                Pole::South,
                Tags::from([("name".into(), "Station test".into())]),
            )
        };
        let id = a.apply("Add or reuse node", point).unwrap();
        let t = &a.history.graph.nodes[&id].tags;
        assert_eq!(t["source"], CREDIT);
        assert_eq!(t["source:date"], DATE);
        assert_eq!(t["source:geometry:date"], DATE);
        assert_eq!(a.source, format!("survey;{CREDIT}"));
        a.undo();
        assert_eq!(a.source, "survey");
        a.redo();
        assert_eq!(a.source, format!("survey;{CREDIT}"));
        a.plan.stack = true;
        a.plan.active = [true, true, true];
        a.view = View::Photo;
        frame(&mut a);
        assert_eq!(a.visible_imagery().len(), 2);
        let id = a.apply("Add or reuse node", point).unwrap();
        let t = &a.history.graph.nodes[&id].tags;
        assert_eq!(t["source:date"], "2017-04-03;2016-10-26");
        assert!(t["source"].contains("#04440") && t["source"].contains(CREDIT));
        assert_eq!(a.source.matches(CREDIT).count(), 1);
        assert!(a.source.contains("#04440"));
        let p = project::read(&a.recovery).unwrap();
        let out = osm_io::export_with_imagery(
            &p.graph,
            &p.baseline,
            p.pole,
            &p.source,
            &p.comment,
            &p.imagery_used,
        )
        .unwrap();
        assert!(
            out.changeset.contains(CREDIT)
                && out.osc.contains(CREDIT)
                && out.level0.contains(CREDIT)
        );
        assert_eq!(
            out.changeset,
            polar_mapper::changeset::Changeset::from_project(&p)
                .unwrap()
                .xml()
        );
        a.plan.opacity = 0.;
        assert!(!a.visible_imagery().contains(&CREDIT.into()));
        a.plan.opacity = 1.;
        assert_eq!(a.visible_imagery(), [CREDIT]);
        a.auto_geo = false;
        let id = a.apply("Add or reuse node", point).unwrap();
        assert!(!a.history.graph.nodes[&id].tags.contains_key("source"));
        a.auto_geo = true;
        let k = Key::node(id);
        a.select(Some(k), false);
        let mut t = a.history.graph.nodes[&id].tags.clone();
        t.insert("name".into(), "Tag edit".into());
        a.apply("Apply tags", |g| g.set_tags(k, t)).unwrap();
        let t = &a.history.graph.nodes[&id].tags;
        assert_eq!(t["source"], CREDIT);
        assert!(!t.contains_key("source:geometry"));
    }
}
