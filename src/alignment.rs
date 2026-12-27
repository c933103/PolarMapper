// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use super::*;

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Target {
    Sheet(String),
    Raster(usize),
}

pub(super) fn shift([l, b, r, t]: [f64; 4], [x, y]: P) -> [f64; 4] {
    [l + x, b + y, r + x, t + y]
}
impl App {
    pub(super) fn offset(&self, id: &str) -> P {
        self.camera.offsets.get(id).copied().unwrap_or_default()
    }
    pub(super) fn photo_offset(&self) -> P {
        self.references
            .saved_id()
            .map(|id| self.offset(&id))
            .unwrap_or_default()
    }
    pub(super) fn shift_photo(&self, b: [f64; 4]) -> [f64; 4] {
        shift(b, self.photo_offset())
    }
    fn targets(&self) -> Vec<(Target, String)> {
        let mut list = vec![];
        if self.paints_photos() {
            if self.references.visible() {
                if let Some(id) = self.references.saved_id() {
                    list.push((Target::Sheet(id), "Reference photo".into()));
                }
            }
            for (i, l) in self.layers.iter().enumerate() {
                if l.raster.visible && l.raster.opacity > 0. {
                    list.push((
                        Target::Raster(i),
                        format!("Layer {} • {}", i + 1, l.raster.source),
                    ));
                }
            }
        }
        if self.plan_alpha() > 0 {
            list.push((
                Target::Sheet(self.plan.key().into()),
                self.plan.credit().into(),
            ));
        }
        list
    }
    fn current(&self, target: &Target) -> P {
        match target {
            Target::Sheet(key) => self.offset(key),
            Target::Raster(i) => self.layers[*i].raster.offset,
        }
    }
    fn set_offset(&mut self, target: &Target, mut xy: P) {
        if !finite(xy) {
            return;
        }
        for v in &mut xy {
            *v = v.clamp(-LIMIT, LIMIT);
        }
        match target {
            Target::Sheet(key) => {
                if xy == [0., 0.] {
                    self.camera.offsets.remove(key);
                } else {
                    self.camera.offsets.insert(key.clone(), xy);
                }
            }
            Target::Raster(i) => {
                self.layers[*i].raster.offset = xy;
            }
        }
        self.invalidate();
    }
    pub(super) fn align_button(&mut self, ui: &mut egui::Ui) {
        let targets = self.targets();
        if self
            .adjust
            .as_ref()
            .is_some_and(|a| !targets.iter().any(|(t, _)| t == a))
        {
            self.adjust = None;
        }
        if targets.is_empty() {
            return;
        }
        if ui
            .selectable_label(self.adjust.is_some(), "Align imagery")
            .on_hover_text("Move just one background layer. Map objects stay fixed.")
            .clicked()
        {
            self.drag = None;
            self.adjust = if self.adjust.is_none() {
                Some(targets[0].0.clone())
            } else {
                None
            };
        }
        if self.adjust.is_none() && targets.iter().any(|(t, _)| self.current(t) != [0., 0.]) {
            ui.colored_label(ui.visuals().warn_fg_color, "Offset active");
        }
    }
    pub(super) fn alignment_ui(&mut self, ui: &mut egui::Ui) {
        let Some(mut target) = self.adjust.clone() else {
            return;
        };
        let targets = self.targets();
        let Some((_, title)) = targets.iter().find(|(t, _)| t == &target) else {
            self.adjust = None;
            return;
        };
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("align-target")
                .selected_text(title)
                .show_ui(ui, |ui| {
                    for (t, title) in &targets {
                        ui.selectable_value(&mut target, t.clone(), title);
                    }
                });
            self.adjust = Some(target.clone());
            let mut pos = self.current(&target);
            let mut commit = false;
            for (v, axis) in pos.iter_mut().zip(["X ", "Y "]) {
                let field = ui.add(
                    egui::DragValue::new(v)
                        .speed(0.1)
                        .prefix(axis)
                        .suffix(" m")
                        .max_decimals(3)
                        .range(-LIMIT..=LIMIT),
                );
                commit |= field.drag_stopped() || field.lost_focus();
            }
            ui.label("Step");
            ui.add(
                egui::DragValue::new(&mut self.nudge)
                    .speed(0.05)
                    .range(0.01..=1000.)
                    .suffix(" m"),
            );
            for (text, x, y) in [("←", -1., 0.), ("↑", 0., 1.), ("↓", 0., -1.), ("→", 1., 0.)]
            {
                if ui.button(text).clicked() {
                    pos = add(pos, rot(mul([x, y], self.nudge), -self.phi()));
                    commit = true;
                }
            }
            if ui.button("Reset offset").clicked() {
                pos = [0., 0.];
                commit = true;
            }
            if ui.button("Done").clicked() {
                self.adjust = None;
                commit = true;
            }
            if pos != self.current(&target) {
                self.set_offset(&target, pos);
            }
            if let Target::Raster(i) = target {
                ui.label("Offset evidence");
                if ui
                    .text_edit_singleline(&mut self.layers[i].raster.offset_note)
                    .lost_focus()
                {
                    commit = true;
                }
            }
            if commit {
                self.recover_save();
            }
        });
        ui.small("Left-drag the image • Space-drag to pan • X/Y in projected grid metres • Esc to finish");
    }
    pub(super) fn adjust_input(
        &mut self,
        ctx: &egui::Context,
        resp: &egui::Response,
        space: bool,
    ) -> bool {
        let Some(target) = self.adjust.clone() else {
            return false;
        };
        if space || resp.dragged_by(PointerButton::Middle) {
            return false;
        }
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::Move);
        }
        if resp.dragged_by(PointerButton::Primary) {
            self.set_offset(
                &target,
                add(self.current(&target), self.grid_delta(resp.drag_delta())),
            );
        }
        if resp.drag_stopped_by(PointerButton::Primary) {
            self.recover_save();
        }
        true
    }
    pub(super) fn paint_quad(
        &self,
        p: &egui::Painter,
        r: Rect,
        id: egui::TextureId,
        q: [P; 4],
        a: u8,
    ) {
        let pts = q.map(|pt| self.screen(r, pt));
        if a == 0 || !Rect::from_points(&pts).intersects(r) {
            return;
        }
        let mut m = egui::Mesh::with_texture(id);
        for (pos, (x, y)) in pts
            .into_iter()
            .zip([(0., 0.), (1., 0.), (1., 1.), (0., 1.)])
        {
            m.vertices.push(egui::epaint::Vertex {
                pos,
                uv: Pos2::new(x, y),
                color: Color32::from_white_alpha(a),
            });
        }
        m.indices.extend([0, 1, 2, 0, 2, 3]);
        p.add(Shape::mesh(m));
    }
    pub(super) fn paint_offset_tiles(
        &self,
        p: &egui::Painter,
        r: Rect,
        tiles: &[Tile],
        alpha: u8,
        offset: P,
    ) {
        for tile in tiles {
            let [l, b, right, t] = shift(tile.rect, offset);
            self.paint_quad(
                p,
                r,
                tile.handle.id(),
                [[l, t], [right, t], [right, b], [l, b]],
                alpha,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Event;
    #[test]
    fn right_drag_reset_and_alignment_leave_geometry_untouched() {
        let tmp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut a = App::from_context(&ctx);
        a.recovery = tmp.path().join("rotate.json");
        let original = a.history.graph.clone();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280., 820.));
        let frame = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| app.canvas(ctx),
            )
        };
        let pointer = |pos, button, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Default::default(),
        };
        let point = Pos2::new(400., 360.);
        let drag = |app: &mut App, button, delta| {
            let end = point + delta;
            frame(app, vec![Event::PointerMoved(point)]);
            frame(app, vec![pointer(point, button, true)]);
            frame(app, vec![Event::PointerMoved(end)]);
            frame(app, vec![pointer(end, button, false)]);
        };
        a.mode(Mode::Point);
        frame(&mut a, vec![]);
        let old = (a.center, a.zoom);
        drag(&mut a, PointerButton::Secondary, Vec2::new(225., 0.));
        assert!((a.camera.bearing - 90.).abs() < 0.01);
        assert_eq!((a.center, a.zoom), old);
        let sample = [150., 423.];
        assert!(dist(a.world(screen, a.screen(screen, sample)), sample) < 0.001);
        a.adjust = Some(Target::Sheet(a.references.saved_id().unwrap()));
        let delta = Vec2::new(45., 12.);
        drag(&mut a, PointerButton::Primary, delta);
        assert!(dist(a.photo_offset(), a.grid_delta(delta)) < 1e-5);
        assert_eq!(a.history.graph, original);
        assert!(a.history.imagery_used.is_empty());
        let active = a.adjust.take().unwrap();
        a.set_offset(&active, [0., 0.]);
        assert_eq!(a.photo_offset(), [0., 0.]);
        let out = frame(&mut a, vec![]);
        let dial = out
            .shapes
            .iter()
            .find_map(|s| {
                if let Shape::Circle(c) = &s.shape {
                    (c.radius == 12.).then_some(c.center)
                } else {
                    None
                }
            })
            .unwrap();
        frame(&mut a, vec![Event::PointerMoved(dial)]);
        for _ in 0..2 {
            for down in [true, false] {
                frame(&mut a, vec![pointer(dial, PointerButton::Primary, down)]);
            }
        }
        assert_eq!(a.camera.bearing, 0.);
        assert_eq!(a.history.graph, original);
        for (pole, lat) in [(Pole::South, -89.995), (Pole::North, 89.995)] {
            a.pole = pole;
            let origin = a.screen(screen, [0., 0.]);
            let meridian = a.screen(screen, pole.project([lat, 0.]).unwrap());
            assert!((meridian.x - origin.x).abs() < 0.001 && meridian.y < origin.y);
        }
    }
}
