// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use super::*;

const SKIWAY: [f64; 4] = [-2450., -3800., 150., 550.];
const DEFAULT_CARTO_OPACITY: f32 = 0.75;

#[derive(Default, Copy, Clone, PartialEq, Eq, Debug)]
pub(super) enum View {
    #[default]
    Photo,
    Carto,
    Both,
}

impl View {
    fn from_camera(camera: &project::Camera) -> Self {
        // Version 3 stores imagery and Carto in the first and last slots.
        let [photo, _, carto] = camera.layers.unwrap_or_default();
        match (photo, carto) {
            (true, true) if camera.overlay => Self::Both,
            (false, true) => Self::Carto,
            _ => Self::Photo,
        }
    }

    fn select(self, layer: Self, overlay: bool) -> Self {
        if !overlay || self == layer {
            return layer;
        }
        match (self, layer) {
            (Self::Both, Self::Photo) => Self::Carto,
            (Self::Both, Self::Carto) => Self::Photo,
            _ => Self::Both,
        }
    }
}

impl App {
    pub(super) fn saved_camera(&self) -> project::Camera {
        let mut c = self.camera.clone();
        c.layers = Some([self.paints_photos(), false, self.view != View::Photo]);
        c.contrast = self.references.contrast;
        c
    }

    pub(super) fn restore_camera(&mut self, mut camera: project::Camera) {
        self.adjust = None;
        self.view = View::from_camera(&camera);
        camera.carto_opacity = camera.carto_opacity.map(|opacity| opacity.min(0.95));
        self.camera = camera;
    }

    pub(super) fn skiway(&mut self, ctx: &egui::Context) -> Option<[f64; 4]> {
        if let Err(e) = self.references.skiway(ctx) {
            self.status = e;
            return None;
        }
        self.view = if self.camera.overlay && self.view != View::Photo {
            View::Both
        } else {
            View::Photo
        };
        self.adjust = None;
        self.drag = None;
        self.invalidate();
        self.status =
            "Full skiway • NASA DMS #04311 • 26 Oct 2014 • verify present position".into();
        Some(self.shift_photo(SKIWAY))
    }

    pub(super) fn paints_photos(&self) -> bool {
        self.view != View::Carto
    }

    pub(super) fn paint_views(&self, p: &egui::Painter, r: Rect) {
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
        if self.view != View::Photo {
            let mut layer = p.clone();
            let stacked = self.view == View::Both;
            if stacked {
                layer.multiply_opacity(self.camera.carto_opacity.unwrap_or(DEFAULT_CARTO_OPACITY));
            }
            self.paint_carto(&layer, r, stacked);
        }
    }

    pub(super) fn view_bar(&mut self, ui: &mut egui::Ui) {
        let before = (self.view, self.camera.overlay, self.camera.carto_opacity);
        ui.horizontal_wrapped(|ui| {
            if ui
                .checkbox(&mut self.camera.overlay, "Overlay")
                .on_hover_text("Combine imagery with OSM Carto.")
                .changed()
                && self.view == View::Both
            {
                self.view = View::Photo;
            }
            for (layer, title) in [(View::Photo, "Imagery"), (View::Carto, "OSM Carto")] {
                let visible = self.view == layer || self.view == View::Both;
                if ui.selectable_label(visible, title).clicked() {
                    self.view = self.view.select(layer, self.camera.overlay);
                }
            }
            ui.separator();
            self.refresh_ui(ui);
        });
        if self.view != View::Photo {
            ui.horizontal_wrapped(|ui| {
                if self.view == View::Both {
                    let opacity = self
                        .camera
                        .carto_opacity
                        .get_or_insert(DEFAULT_CARTO_OPACITY);
                    ui.add(egui::Slider::new(opacity, 0.0..=0.95).text("Carto opacity"));
                }
                self.carto_ui(ui);
            });
        }
        if self.paints_photos() {
            self.reference_bar(ui);
        }
        if self.view == View::Both {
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
                ui.small("Carto • OSM preview only");
            });
        }
        if before != (self.view, self.camera.overlay, self.camera.carto_opacity) {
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
    fn layer_toggles_keep_one_visible() {
        use View::*;
        assert_eq!(Photo.select(Carto, false), Carto);
        assert_eq!(Carto.select(Photo, false), Photo);
        assert_eq!(Photo.select(Carto, true), Both);
        assert_eq!(Carto.select(Photo, true), Both);
        assert_eq!(Both.select(Carto, true), Photo);
        assert_eq!(Both.select(Photo, true), Carto);
        for layer in [Photo, Carto] {
            assert_eq!(layer.select(layer, true), layer);
        }
    }

    #[test]
    fn legacy_camera_keeps_supported_layers_and_falls_back_to_imagery() {
        let mut camera: project::Camera =
            serde_json::from_str(r#"{"layers":[false,true,false],"overlay":true,"bearing":32}"#)
                .unwrap();
        assert_eq!(View::from_camera(&camera), View::Photo);
        camera.layers = Some([false, true, true]);
        assert_eq!(View::from_camera(&camera), View::Carto);
        camera.layers = Some([true, true, true]);
        assert_eq!(View::from_camera(&camera), View::Both);
        camera.overlay = false;
        assert_eq!(View::from_camera(&camera), View::Photo);
    }

    #[test]
    fn skiway_credit_and_saved_photo_offsets() {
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
        }
        let id = a.references.saved_id().unwrap();
        a.camera.offsets.insert(id.clone(), [12., -50.]);
        let shifted = a.evidence();
        assert_eq!(sub(shifted[0].corners[0], views[0].corners[0]), [12., -50.]);
        a.camera.overlay = true;
        a.camera.carto_opacity = Some(0.4);
        a.view = View::Both;
        a.recover_save();
        a.view = View::Carto;
        let p = project::read(&a.recovery).unwrap();
        a.install(&ctx, p).unwrap();
        assert_eq!(a.view, View::Both);
        assert_eq!(a.camera.carto_opacity, Some(0.4));
        assert_eq!(a.camera.bearing, 32.);
        assert_eq!(a.photo_offset(), [12., -50.]);
        assert_eq!(a.visible_imagery().len(), 1);
        a.camera.offsets.insert(id, [50000., 0.]);
        assert!(a.visible_imagery().is_empty());
    }
}
