// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use super::*;
use sha2::{Digest, Sha256};

const OPS_PAGE: &[u8] = &[];
const OPS_SHA: &str = "f56ad97a97a9d31459fb8bdb5676718f590c3452bfe766eb6cd1fe4137ac917f";
const OPS_URL: &str = "https://documents.ats.aq/ATCM40/att/ATCM40_att015_e.pdf";
pub const OPS_CREDIT: &str = "ASMA 5 Operations Zone, Map 3 (2017-04-03)";
// Full page extents in EPSG:3031 derived from the original GeoPDF
// viewport and four GPTS corners. See tools/check_plans.py.
const OPS_BOUNDS: [f64; 4] = [-2167.5914, -3970.8428, 2242.5688, 1736.8795];
const STATION_BOUNDS: [f64; 4] = [-1678.1704, -883.0817, 1039.5190, 1216.9872];
const SKIWAY: [f64; 4] = [-2450., -3800., 150., 550.];
const BANNER: &str = "This plan is distributed under CC BY 4.0. You may redistribute it freely with attribution. Compatibility with OpenStreetMap’s licence remains unconfirmed. For now, please do not trace from this plan.";
const RED: Color32 = Color32::from_rgb(177, 19, 30);
const URL: &str = "https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf";
// Full 480 dpi rendering of the one-page PDF. See IMAGERY.md for the input hash.
const PAGE: &[u8] = &[];
const SHA: &str = "a5f1058bd2fad3f017436c24b3df875d281c77d708488409cd80d9275b0e2f28";
pub const CREDIT: &str = "ASMA 5 Station, Map 4 (2017-04-03)";
#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
pub enum View {
    #[default]
    Photo,
    Plan,
    Carto,
}

pub struct Plan {
    pub tiles: Vec<Tile>,
    ops: bool,
    error: String,
    stack: bool,
    active: [bool; 3],
    carto_opacity: f32,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            tiles: vec![],
            ops: false,
            error: String::new(),
            stack: false,
            active: [true, false, false],
            carto_opacity: 0.75,
        }
    }
}
impl Plan {
    pub(super) fn credit(&self) -> &'static str {
        if self.ops {
            OPS_CREDIT
        } else {
            CREDIT
        }
    }
    pub(super) fn sheet_bounds(&self) -> [f64; 4] {
        if self.ops {
            OPS_BOUNDS
        } else {
            STATION_BOUNDS
        }
    }
    fn sheet(&mut self, ops: bool) {
        if self.ops != ops {
            self.tiles.clear();
            self.error.clear();
            self.ops = ops;
        }
    }

    fn load(&mut self, ctx: &egui::Context) -> R<()> {
        if !self.tiles.is_empty() {
            return Ok(());
        }
        let (page, digest, size) = if self.ops {
            (OPS_PAGE, OPS_SHA, (4080, 5280))
        } else {
            (PAGE, SHA, (5280, 4080))
        };
        if format!("{:x}", Sha256::digest(page)) != digest {
            return Err("Damaged plan image".into());
        }
        let im = image::load_from_memory_with_format(page, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?
            .into_rgba8();
        if im.dimensions() != size {
            return Err("Invalid plan size".into());
        }
        self.tiles = tiles(ctx, &im, self.sheet_bounds());
        Ok(())
    }
    fn select(&mut self, base: &mut View, v: View) {
        // A plan is a document view, never an overlay, in either direction.
        if v == View::Plan || *base == View::Plan || !self.stack {
            self.stack = false;
            self.active = [false; 3];
            self.active[v as usize] = true;
            *base = v;
            return;
        }
        let i = v as usize;
        if !self.active[i] || self.active.iter().filter(|on| **on).count() > 1 {
            self.active[i] = !self.active[i];
        }
        *base = if self.active[0] {
            View::Photo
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
        self.paint_offset_tiles(p, r, tiles, alpha, [0., 0.]);
    }
    pub(super) fn plan_bounds(&self) -> [f64; 4] {
        self.plan.sheet_bounds()
    }
    pub(super) fn saved_camera(&self) -> project::Camera {
        let mut c = self.camera.clone();
        c.layers = Some([
            self.showing(View::Photo),
            self.showing(View::Plan),
            self.showing(View::Carto),
        ]);
        c.overlay = self.plan.stack;
        c.operations = self.plan.ops;
        c.plan_opacity = None;
        c.carto_opacity = Some(self.plan.carto_opacity);
        c.contrast = self.references.contrast;
        c
    }
    pub(super) fn restore_camera(&mut self, ctx: &egui::Context, c: project::Camera) -> R<()> {
        self.adjust = None;
        self.camera = c;
        // Old manual offsets must never alter the geographic reference.
        self.camera.offsets.remove("ASMA5-map3");
        self.camera.offsets.remove("ASMA5-map4");
        self.camera.plan_opacity = None;
        self.plan.sheet(self.camera.operations);
        let mut active = self.camera.layers.unwrap_or([true, false, false]);
        if self.pole == Pole::North {
            active[1] = false;
        } else if active[1] {
            // Preserve the selected sheet, drop legacy mixed-layer state.
            active = [false, true, false];
        }
        if !active.iter().any(|v| *v) {
            active[0] = true;
        }
        self.view = if active[0] {
            View::Photo
        } else if active[1] {
            View::Plan
        } else {
            View::Carto
        };
        self.plan.stack = self.camera.overlay && !active[1];
        self.plan.active = active;
        self.camera.layers = Some(active);
        self.camera.overlay = self.plan.stack;
        self.plan.carto_opacity = self.camera.carto_opacity.unwrap_or(0.75).min(0.95);
        if self.showing(View::Plan) {
            self.plan.load(ctx)?;
        }
        Ok(())
    }
    pub(super) fn skiway(&mut self, ctx: &egui::Context) -> Option<[f64; 4]> {
        if self.view == View::Plan {
            self.plan.sheet(true);
            if let Err(e) = self.plan.load(ctx) {
                self.plan.error = e;
            }
            return Some(self.plan_bounds());
        }
        if let Err(e) = self.references.skiway(ctx) {
            self.status = e;
            return None;
        }
        self.view = View::Photo;
        self.plan.active = [true, false, self.plan.stack && self.plan.active[2]];
        self.adjust = None;
        self.drag = None;
        self.invalidate();
        self.status =
            "Full skiway • NASA DMS #04311 • 26 Oct 2014 • verify present position".into();
        Some(self.shift_photo(SKIWAY))
    }
    pub(super) fn showing(&self, v: View) -> bool {
        if self.view == View::Plan || v == View::Plan {
            return self.pole == Pole::South && self.view == View::Plan && v == View::Plan;
        }
        if self.plan.stack {
            self.plan.active[v as usize]
        } else {
            self.view == v
        }
    }
    fn stacked(&self) -> bool {
        self.view != View::Plan
            && self.plan.stack
            && self.plan.active.iter().filter(|s| **s).count() > 1
    }
    pub(super) fn paints_photos(&self) -> bool {
        self.showing(View::Photo)
    }

    // The warning floats in screen space so it stays visible at any zoom or bearing.
    pub(super) fn plan_banner(&self, ui: &mut egui::Ui) {
        let painter = ui.painter().clone();
        let r = ui.available_rect_before_wrap();
        let text = painter.layout(
            BANNER.into(),
            FontId::proportional(16.),
            Color32::WHITE,
            (r.width() - 60.).clamp(80., 790.),
        );
        let box_rect = Rect::from_center_size(
            r.center_top() + Vec2::new(0., 22. + text.size().y / 2.),
            text.size() + Vec2::new(32., 20.),
        );
        ui.add_space(box_rect.bottom() - r.top() + 12.);
        painter.rect_filled(box_rect, 7., RED);
        painter.galley(box_rect.min + Vec2::new(16., 10.), text, Color32::WHITE);
    }

    pub(super) fn paint_views(&self, p: &egui::Painter, r: Rect) {
        if self.view == View::Plan {
            if self.pole == Pole::South {
                self.paint_tiles(p, r, &self.plan.tiles, 255);
            }
            return;
        }
        if self.paints_photos() {
            self.paint_reference(p, r);
            for layer in &self.layers {
                let a = &layer.raster;
                if !a.visible || a.opacity <= 0. {
                    continue;
                }
                self.paint_offset_tiles(
                    p,
                    r,
                    &layer.tiles,
                    (a.opacity.clamp(0., 1.) * 255.) as u8,
                    a.offset,
                );
            }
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
            self.plan.carto_opacity,
        );
        let had_plan = self.showing(View::Plan);
        ui.horizontal_wrapped(|ui| {
            if !had_plan
                && ui
                    .checkbox(&mut self.plan.stack, "Overlay")
                    .on_hover_text(
                        "Combine imagery with OSM Carto. The plan always opens separately.",
                    )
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
            if self.view == View::Plan {
                ui.strong("Read-only");
                ui.hyperlink_to("CC BY 4.0", "https://creativecommons.org/licenses/by/4.0/");
            } else {
                self.refresh_ui(ui);
            }
        });
        if self.showing(View::Plan) {
            let mut ops = self.plan.ops;
            ui.horizontal_wrapped(|ui| {
                ui.label("Sheet");
                ui.selectable_value(&mut ops, false, "Map 4 • Station");
                ui.selectable_value(&mut ops, true, "Map 3 • Full skiway");
            });
            let changed = ops != self.plan.ops;
            if changed {
                self.plan.sheet(ops);
                self.adjust = None;
                self.invalidate();
            }
            if self.plan.tiles.is_empty() && self.plan.error.is_empty() {
                if let Err(e) = self.plan.load(ui.ctx()) {
                    self.plan.error = e;
                }
            }
            if changed || !had_plan {
                self.fit_pending = Some(self.plan_bounds());
            }
            ui.horizontal_wrapped(|ui| {
                if !self.plan.error.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &self.plan.error);
                }
                if ui.button("Fit plan").clicked() {
                    self.fit_pending = Some(self.plan_bounds());
                }
                ui.hyperlink_to(
                    self.plan.credit(),
                    if self.plan.ops { OPS_URL } else { URL },
                );
                ui.small("US Antarctic Program · Environmental Research & Assessment");
                ui.hyperlink_to(
                    "© Antarctic Treaty Secretariat",
                    "https://www.ats.aq/e/copyright.html",
                );
                ui.small("PDF rendered as PNG · 2017 positions");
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
        if self.stacked() {
            let visible = self.visible_imagery();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Include visible imagery")
                    .on_hover_text("Add visible source credits to both public changeset fields")
                    .clicked()
                {
                    self.include_visible();
                }
                if visible.is_empty() {
                    ui.small("No dated imagery in view");
                }
                for name in &visible {
                    let included = self
                        .history
                        .imagery_used
                        .split(';')
                        .any(|n| n.trim() == name);
                    ui.small(format!(
                        "{} • {name}",
                        if included { "Included" } else { "Visible" }
                    ));
                }
                if self.showing(View::Carto) {
                    ui.small("Carto • OSM preview only");
                }
            });
        }
        if before
            != (
                self.view,
                self.plan.stack,
                self.plan.active,
                self.plan.carto_opacity,
            )
        {
            self.invalidate();
            self.drag = None;
            self.adjust = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geopdf_matches_printed_geographic_pole_and_scale() {
        let k = grid_scale(Pole::South, [-89.999, 0.]);
        for ([l, b, r, t], w, h, x, y, bar, ground) in [
            (OPS_BOUNDS, 4080., 5280., 2006., 1608., 901., 1000.),
            (STATION_BOUNDS, 5280., 4080., 3262., 2367., 946., 500.),
        ] {
            let sx = (r - l) / w;
            let sy = (t - b) / h;
            assert!(norm([l + sx * x, t - sy * y]) < 2.);
            assert!((bar * sx / (ground * k) - 1.).abs() < 0.002);
            assert!((sx / sy - 1.).abs() < 0.001);
        }
    }

    #[test]
    fn plan_is_exclusive_in_both_directions() {
        for other in [View::Photo, View::Carto] {
            let mut v = View::Photo;
            let mut plan = Plan::default();
            plan.stack = true;
            plan.select(&mut v, View::Carto);
            assert_eq!(plan.active, [true, false, true]);
            plan.select(&mut v, View::Plan);
            assert!(!plan.stack);
            assert_eq!(plan.active, [false, true, false]);
            assert_eq!(v, View::Plan);
            plan.select(&mut v, other);
            assert_eq!(v, other);
            assert!(!plan.active[1] && !plan.stack);
        }
    }

    #[test]
    fn restored_plan_blocks_edits_and_draws_only_the_sheet_and_warning() {
        let ctx = egui::Context::default();
        let mut a = App::from_context(&ctx);
        let tmp = tempfile::tempdir().unwrap();
        a.recovery = tmp.path().join("test.json");
        let mut old = a.saved_camera();
        old.overlay = true;
        old.layers = Some([true, true, true]);
        old.plan_opacity = Some(0.1);
        for key in ["ASMA5-map3", "ASMA5-map4"] {
            old.offsets.insert(key.into(), [23., -42.]);
        }
        let photo = a.references.saved_id();
        a.restore_camera(&ctx, old.clone()).unwrap();
        let c = a.saved_camera();
        assert_eq!(c.layers, Some([false, true, false]));
        assert!(!c.overlay && c.plan_opacity.is_none() && c.offsets.is_empty());
        a.mode(Mode::Point);
        let frame = |a: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900., 600.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    a.top(ctx);
                    a.shortcuts(ctx);
                    a.canvas(ctx);
                },
            )
        };
        a.fit_pending = Some(a.plan_bounds());
        for ops in [false, true] {
            if ops {
                a.fit_pending = a.skiway(&ctx);
            }
            assert_eq!(a.plan.ops, ops);
            assert_eq!(a.references.saved_id(), photo);
            frame(&mut a, vec![]);
            let out = frame(&mut a, vec![]);
            assert!(out
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Rect(r) if r.fill==RED)));
            assert!(out
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==BANNER)));
            assert!(a.plan.tiles.len() >= 6);
            for tile in &a.plan.tiles {
                assert!(out
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.shape,Shape::Mesh(m) if m.texture_id==tile.handle.id())));
            }
            for s in &out.shapes {
                if let Shape::Mesh(m) = &s.shape {
                    assert!(
                        m.texture_id == egui::TextureId::default()
                            || a.plan
                                .tiles
                                .iter()
                                .any(|tile| tile.handle.id() == m.texture_id)
                    );
                }
            }
            frame(
                &mut a,
                vec![egui::Event::Key {
                    key: egui::Key::L,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                }],
            );
            assert_eq!(a.mode, Mode::Point);
            let pos = Pos2::new(460., 405.);
            for pressed in [true, false] {
                frame(
                    &mut a,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
            assert!(a.history.graph == a.history.baseline);
            assert_eq!(
                a.apply::<()>("blocked", |_| panic!("ran mutation in plan")),
                None
            );
            assert!(a.evidence().is_empty() && a.visible_imagery().is_empty());
            assert!(a.source.is_empty() && a.history.imagery_used.is_empty());
        }
        a.pole = Pole::North;
        a.restore_camera(&ctx, old).unwrap();
        assert!(!a.showing(View::Plan));
        assert_eq!(a.saved_camera().layers, Some([true, false, true]));
    }

    #[test]
    fn skiway_and_saved_photo_offsets_do_not_credit_either_plan() {
        let ctx = egui::Context::default();
        let mut a = App::from_context(&ctx);
        let tmp = tempfile::tempdir().unwrap();
        a.recovery = tmp.path().join("skiway.json");
        a.camera.bearing = 32.;
        a.fit_pending = a.skiway(&ctx);
        assert_eq!(a.fit_pending, Some(SKIWAY));
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1250., 820.))),
                ..Default::default()
            },
            |ctx| a.canvas(ctx),
        );
        let views = a.evidence();
        assert_eq!(views.len(), 1);
        assert!(views[0].label.contains("#04311"));
        a.source = "survey".into();
        a.include_visible();
        a.include_visible();
        assert!(a.history.graph == a.history.baseline);
        for s in [&a.source, &a.history.imagery_used] {
            assert_eq!(s.matches("#04311").count(), 1);
            assert!(!s.contains("ASMA"));
        }
        let id = a.references.saved_id().unwrap();
        a.camera.offsets.insert(id.clone(), [12., -50.]);
        let shifted = a.evidence();
        assert_eq!(sub(shifted[0].corners[0], views[0].corners[0]), [12., -50.]);
        a.recover_save();
        let p = project::read(&a.recovery).unwrap();
        a.install(&ctx, p).unwrap();
        assert_eq!(a.camera.bearing, 32.);
        assert_eq!(a.photo_offset(), [12., -50.]);
        assert_eq!(a.visible_imagery().len(), 1);
        a.camera.offsets.insert(id, [50000., 0.]);
        assert!(a.visible_imagery().is_empty());
    }
}
