// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use super::*;

pub(super) fn install_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    script::install_editor_fonts(&mut defs);
    for (name, bytes) in script::FONTS {
        defs.font_data
            .insert(name.into(), egui::FontData::from_static(bytes).into());
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            defs.families.entry(family).or_default().push(name.into());
        }
    }
    ctx.set_fonts(defs);
}

#[derive(Default, Clone, PartialEq, Eq)]
pub(super) enum Names {
    Local,
    Japanese,
    Arabic,
    Korean,
    Nan,
    Other(String),
    #[default]
    Both,
}
impl Names {
    fn title(&self) -> &str {
        match self {
            Self::Both => "Local + 日本語",
            Self::Local => "Local",
            Self::Japanese => "日本語",
            Self::Arabic => "Arabic",
            Self::Korean => "한국어",
            Self::Nan => "Bân-lâm-gú",
            Self::Other(key) => key,
        }
    }
    fn extra_keys(g: &Graph) -> BTreeSet<String> {
        // Scan only while the menu is open. Keep the original key, including
        // region/script subtags, without maintaining a language registry.
        g.nodes
            .values()
            .map(|n| &n.tags)
            .chain(g.ways.values().map(|w| &w.tags))
            .chain(g.relations.values().map(|r| &r.tags))
            .flat_map(|t| t.iter())
            .filter(|(k, v)| {
                !v.trim().is_empty()
                    && k.strip_prefix("name:").is_some_and(|suffix| {
                        !suffix.is_empty() && !matches!(suffix, "ar" | "ko" | "nan" | "ja")
                    })
            })
            .map(|(k, _)| k.clone())
            .collect()
    }
    pub(super) fn display(&self, t: &Tags) -> Option<String> {
        let local = t.get("name").filter(|s| !s.trim().is_empty());
        if let Some(key) = match self {
            Self::Arabic => Some("name:ar"),
            Self::Korean => Some("name:ko"),
            Self::Nan => Some("name:nan"),
            Self::Other(key) => Some(key.as_str()),
            _ => None,
        } {
            return t
                .get(key)
                .filter(|s| !s.trim().is_empty())
                .or(local)
                .cloned();
        }
        let ja = t.get("name:ja").filter(|s| !s.trim().is_empty());
        match (self, local, ja) {
            (Self::Both, Some(a), Some(b)) if a != b => Some(format!("{a} · {b}")),
            (Self::Japanese, _, Some(b)) => Some(b.clone()),
            _ => local.or(ja).cloned(),
        }
    }
}

const MIN: f64 = 0.003;
const MAX: f64 = 250.;

fn change_view(
    center: P,
    zoom: f64,
    r: Rect,
    previous: Pos2,
    current: Pos2,
    factor: f64,
    phi: f64,
) -> (P, f64) {
    if !(factor.is_finite() && factor > 0. && previous.is_finite() && current.is_finite()) {
        return (center, zoom);
    }
    let new = (zoom * factor).clamp(MIN, MAX);
    let offset = |p: Pos2, z: f64| {
        let v = p - r.center();
        rot([v.x as f64 / z, -v.y as f64 / z], -phi)
    };
    (
        add(center, sub(offset(previous, zoom), offset(current, new))),
        new,
    )
}

fn fitted(view: Vec2, [l, b, r, t]: [f64; 4], phi: f64) -> (P, f64) {
    let [w, h] = extent([r - l, t - b], phi);
    let scale = (view.x as f64 / w.max(1.)).min(view.y as f64 / h.max(1.));
    ([(l + r) / 2., (b + t) / 2.], (0.94 * scale).clamp(MIN, MAX))
}

pub(super) fn extent([w, h]: P, phi: f64) -> P {
    let (s, c) = phi.sin_cos();
    [w * c.abs() + h * s.abs(), w * s.abs() + h * c.abs()]
}
impl App {
    // EPSG:3413 points the prime meridian down and right. EPSG:3031 already points it up.
    pub(super) fn phi(&self) -> f64 {
        let native = if self.pole == Pole::North { 135. } else { 0. };
        (native - self.camera.bearing).to_radians()
    }
    pub(super) fn grid_delta(&self, v: Vec2) -> P {
        rot(
            [v.x as f64 / self.zoom, -v.y as f64 / self.zoom],
            -self.phi(),
        )
    }
    fn dial(&mut self, ui: &mut egui::Ui) {
        let (r, response) = ui.allocate_exact_size(Vec2::new(76., 30.), Sense::click());
        if response.double_clicked() {
            self.camera.bearing = 0.;
        }
        response.on_hover_text(
            "Prime meridian • right-drag the map to rotate • double-click here for 0° longitude up",
        );
        let p = ui.painter();
        let c = r.left_center() + Vec2::new(15., 0.);
        let fg = ui.visuals().text_color();
        let accent = if ui.visuals().dark_mode {
            Color32::from_rgb(111, 213, 235)
        } else {
            Color32::from_rgb(0, 96, 130)
        };
        p.circle_stroke(c, 12., Stroke::new(1_f32, fg));
        p.circle_filled(c, 2., fg);
        let (s, co) = (self.camera.bearing as f32).to_radians().sin_cos();
        let v = Vec2::new(s, -co);
        p.line_segment([c, c + v * 12.], Stroke::new(2_f32, accent));
        p.circle_filled(c + v * 12., 3., accent);
        p.text(
            r.right_center(),
            Align2::RIGHT_CENTER,
            format!("{:.0}°", self.camera.bearing.round().rem_euclid(360.)),
            FontId::monospace(13.),
            fg,
        );
    }

    pub(super) fn zoom_bar(&mut self, ui: &mut egui::Ui) {
        let mut factor = 1.;
        let mut fit = None;
        ui.horizontal_wrapped(|ui| {
            self.dial(ui);
            ui.strong("Zoom");
            if ui.button("−").on_hover_text("Zoom out (−)").clicked() {
                factor = 0.5
            }
            let mut z = self.zoom.log2();
            let slider = egui::Slider::new(&mut z, MIN.log2()..=MAX.log2()).show_value(false);
            if ui
                .add(slider)
                .on_hover_text("Drag to change map scale")
                .changed()
            {
                self.zoom = z.exp2().clamp(MIN, MAX);
            }
            if ui.button("+").on_hover_text("Zoom in (+)").clicked() {
                factor = 2.
            }
            ui.monospace(format!("{:.2} m/pt", self.zoom.recip()));
            if self.pole == Pole::South && self.view != View::Plan {
                if let Some(bounds) = self
                    .references
                    .frame_bounds()
                    .filter(|_| self.view == View::Photo)
                {
                    if ui.button("Full frame").clicked() {
                        fit = Some(self.shift_photo(bounds));
                    }
                }
                if ui
                    .button("Station")
                    .on_hover_text("Return to the station area")
                    .clicked()
                {
                    fit = Some([-1550., -1350., 1350., 1350.]);
                }
            }
            ui.separator();
            if self.pole==Pole::South && ui.button("Skiway").on_hover_text("Open Map 3 in plan view or NASA frame #04311 in the editor").clicked(){fit=self.skiway(ui.ctx());}
            if self.view == View::Plan { return; }
            self.align_button(ui);
            ui.label("Names");
            egui::ComboBox::from_id_salt("map-name-language")
                .width(114.)
                .selected_text(self.names.title())
                .show_ui(ui, |ui| {
                    for mode in [
                        Names::Both,
                        Names::Local,
                        Names::Japanese,
                        Names::Arabic,
                        Names::Korean,
                        Names::Nan,
                    ] {
                        let title = mode.title().to_owned();
                        ui.selectable_value(&mut self.names, mode, title);
                    }
                    let graph = if self.view == View::Carto {
                        self.carto_graph()
                    } else {
                        &self.history.graph
                    };
                    for key in Names::extra_keys(graph) {
                        ui.selectable_value(&mut self.names, Names::Other(key.clone()), key);
                    }
                });
        });
        if !ui.ctx().wants_keyboard_input() && self.drag.is_none() {
            ui.input(|i| {
                if !i.modifiers.command && !i.modifiers.alt {
                    if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                        factor = 2.;
                    }
                    if i.key_pressed(egui::Key::Minus) {
                        factor = 0.5;
                    }
                }
            });
        }
        if factor != 1. {
            self.zoom = (self.zoom * factor).clamp(MIN, MAX);
        }
        if self.view == View::Plan { self.plan_banner(ui); }
        if let Some(b) = fit.or(self.fit_pending.take()) {
            (self.center, self.zoom) = fitted(ui.available_size(), b, self.phi());
        }
    }
    // Consume an entire multi-touch sequence, including the last finger's release.
    // A pinch over a POI must never commit a node drag or a point placement.
    pub(super) fn map_input(&mut self, ctx: &egui::Context, resp: &egui::Response) -> bool {
        let (touch, held, zoom, scroll, pointer) = ctx.input(|i| {
            (
                i.multi_touch(),
                i.any_touches(),
                i.zoom_delta(),
                i.smooth_scroll_delta.y,
                i.pointer.hover_pos(),
            )
        });
        let r = resp.rect;
        if let Some(m) = touch {
            if !self.pinching {
                self.pinch_map =
                    r.contains(m.start_pos) && ctx.layer_id_at(m.start_pos) == Some(resp.layer_id);
            }
            self.pinching = true;
            self.drag = None;
            if self.pinch_map {
                (self.center, self.zoom) = change_view(
                    self.center,
                    self.zoom,
                    r,
                    m.center_pos - m.translation_delta,
                    m.center_pos,
                    zoom as f64,
                    self.phi(),
                );
            }
            return true;
        }
        if self.pinching {
            self.pinching = held;
            self.drag = None;
            return true;
        }
        if resp.dragged_by(PointerButton::Secondary) {
            self.drag = None;
            self.camera.bearing =
                (self.camera.bearing + resp.drag_delta().x as f64 * 0.4).rem_euclid(360.);
            return true;
        }
        if resp.hovered() && self.drag.is_none() && (scroll != 0. || zoom != 1.) {
            let at = pointer.unwrap_or(r.center());
            let factor = if zoom != 1. {
                zoom as f64
            } else {
                (scroll as f64 * 0.004).exp()
            };
            (self.center, self.zoom) =
                change_view(self.center, self.zoom, r, at, at, factor, self.phi());
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinch_keeps_the_world_point_under_the_moving_midpoint() {
        let r = Rect::from_min_size(Pos2::new(10., 20.), Vec2::new(700., 300.));
        let a = Pos2::new(200., 50.);
        let b = Pos2::new(300., 90.);
        let (center, z) = change_view([1., -2.], 0.5, r, a, b, 2., 0.);
        assert_eq!(z, 1.);
        assert_eq!(center, [-259., 158.]);
        assert_eq!(change_view(center, z, r, b, b, 1e-8, 0.).1, MIN);
        assert_eq!(change_view(center, z, r, b, b, 1e8, 0.).1, MAX);
        assert_eq!(change_view(center, z, r, b, b, f64::NAN, 0.), (center, z));
    }
    #[test]
    fn fit_is_limited_by_both_dimensions() {
        for v in [Vec2::new(300., 900.), Vec2::new(1300., 400.)] {
            let (c, z) = fitted(v, [-5000., -3000., 7000., 5000.], 0.);
            assert_eq!(c, [1000., 1000.]);
            assert!(12000. * z < v.x as f64 && 8000. * z < v.y as f64);
        }
    }
    #[test]
    fn imported_name_keys_are_discovered_and_fall_back_to_local() {
        let (mut g, _) = offline::snapshot(Pole::South).unwrap();
        let key = "name:chr".to_owned();
        g.nodes
            .get_mut(&5249487917)
            .unwrap()
            .tags
            .insert(key.clone(), "Ꭰ".into());
        let keys = Names::extra_keys(&g);
        assert!(keys.contains(&key));
        assert!(!keys.contains("name:ja"));
        let mode = Names::Other(key);
        assert_eq!(
            mode.display(&g.nodes[&5249487917].tags).as_deref(),
            Some("Ꭰ")
        );
        let tags = Tags::from([("name".into(), "Local".into())]);
        assert_eq!(mode.display(&tags).as_deref(), Some("Local"));
    }
    #[test]
    fn packaged_japanese_label_has_glyphs_in_map_and_editor() {
        let (g, _) = offline::snapshot(Pole::South).unwrap();
        let t = &g.nodes[&5249487917].tags;
        let jp = Names::Japanese.display(t).unwrap();
        assert_eq!(jp, "アイスキューブ・ニュートリノ観測所");
        assert!(Names::Both.display(t).unwrap().contains(&jp));
        assert_eq!(Names::Local.display(t).unwrap(), t["name"]);
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            ctx.fonts(|f| {
                for face in [FontId::proportional(13.), FontId::monospace(13.)] {
                    assert!(f.has_glyphs(&face, &jp));
                    for c in "Ꭰཀกअ𐐀𓀀𰀀한국어العربيةLâm-ke̍k".chars() {
                        assert!(f.has_glyph(&face, c), "{c}");
                    }
                }
            })
        });
    }
    #[test]
    fn gestures_in_point_mode_and_inspector_edits() {
        use egui::{Event, TouchPhase::*};
        let tmp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::from_context(&ctx);
        app.recovery = tmp.path().join("test.json");
        app.mode(Mode::Point);
        let count = app.history.graph.nodes.len();
        let start_zoom = app.zoom;
        let frame = |app: &mut App, events| {
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200., 800.))),
                    ..Default::default()
                },
                |ctx| {
                    app.sidebar(ctx);
                    app.canvas(ctx);
                },
            );
        };
        let at = Pos2::new(300., 400.);
        let touch = |id, phase, x| Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(id),
            phase,
            pos: Pos2::new(x, 400.),
            force: None,
        };
        let press = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(&mut app, vec![]);
        frame(
            &mut app,
            vec![Event::PointerMoved(at), press(true), touch(1, Start, 300.)],
        );
        frame(&mut app, vec![touch(2, Start, 400.)]);
        frame(&mut app, vec![touch(2, Move, 500.)]);
        assert!((app.zoom / start_zoom - 2.).abs() < 1e-5);
        frame(&mut app, vec![touch(2, End, 500.)]);
        frame(&mut app, vec![touch(1, End, 300.), press(false)]);
        assert_eq!(app.history.graph.nodes.len(), count);
        assert!(!app.pinching);
        frame(&mut app, vec![Event::PointerMoved(at), Event::Zoom(1.25)]);
        assert!((app.zoom / start_zoom - 2.5).abs() < 1e-5);
        let k = Key::node(5249487917);
        app.select(Some(k), false);
        let old = app.tags.clone();
        app.tags.push_str("\nalt_name:ja=氷");
        app.tag_dirty = true;
        frame(&mut app, vec![]);
        app.apply_tags();
        assert_eq!(app.history.graph.tags(k).unwrap()["alt_name:ja"], "氷");
        app.undo();
        assert_eq!(app.tags, old);
    }
}
