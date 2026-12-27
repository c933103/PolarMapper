// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
//! Keep logical UTF-8 for editing and export. Shape only the displayed copy.
use super::*;
use cosmic_text::{fontdb, Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache};
use std::{cell::RefCell, collections::HashMap};
pub const FONTS: [(&str, &[u8]); 4] = [
    ("Noto Sans", include_bytes!("../assets/type/NotoSans.ttf")),
    (
        "Noto Sans Arabic",
        include_bytes!("../assets/type/NotoSansArabic.ttf"),
    ),
    (
        "Noto Sans Hebrew",
        include_bytes!("../assets/type/NotoSansHebrew.ttf"),
    ),
    ("Noto Sans CJK TC", include_bytes!("../assets/type/TC.otf")),
];
struct Engine {
    fonts: FontSystem,
    cache: SwashCache,
    textures: HashMap<(String, u32), TextureHandle>,
}
impl Engine {
    fn new() -> Self {
        let mut db = fontdb::Database::new();
        for (_, bytes) in FONTS {
            db.load_font_data(bytes.to_vec())
        }
        db.load_font_data(include_bytes!("../assets/fonts/NotoSansJP-Regular.ttf").to_vec());
        db.set_sans_serif_family("Noto Sans");
        #[cfg(not(test))]
        db.load_system_fonts();
        Self {
            fonts: FontSystem::new_with_locale_and_db("en-US".into(), db),
            cache: SwashCache::new(),
            textures: Default::default(),
        }
    }
    fn shape(&mut self, text: &str, px: f32) -> Buffer {
        let mut b = Buffer::new(&mut self.fonts, Metrics::new(px, px * 1.65));
        let family = if text.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}')) {
            "Noto Sans JP"
        } else {
            "Noto Sans"
        };
        b.set_text(
            &mut self.fonts,
            text,
            &Attrs::new().family(Family::Name(family)),
            Shaping::Advanced,
        );
        b.shape_until_scroll(&mut self.fonts, false);
        b
    }
    fn render(&mut self, text: &str, px: f32) -> ColorImage {
        let b = self.shape(text, px);
        let w = (b
            .layout_runs()
            .map(|r| r.line_w)
            .fold(0f32, f32::max)
            .ceil() as usize
            + 4)
        .min(4096);
        let h = (px * 1.65).ceil() as usize + 2;
        let mut img = ColorImage::new([w, h], Color32::TRANSPARENT);
        b.draw(
            &mut self.fonts,
            &mut self.cache,
            cosmic_text::Color::rgb(255, 255, 255),
            |x, y, _, _, color| {
                let (x, y) = ((x + 2) as usize, (y + 1) as usize);
                if x < w && y < h {
                    let p = &mut img.pixels[y * w + x];
                    *p = Color32::from_white_alpha(color.a().max(p.a()));
                }
            },
        );
        img
    }
}
thread_local! {static ENGINE:RefCell<Option<Engine>>=const{RefCell::new(None)};}
fn texture(ctx: &egui::Context, text: &str, points: f32) -> TextureHandle {
    let px = (points * ctx.pixels_per_point()).round().clamp(9., 72.);
    ENGINE.with(|e| {
        let mut state = e.borrow_mut();
        let engine = state.get_or_insert_with(Engine::new);
        let key = (text.into(), px as u32);
        if let Some(t) = engine.textures.get(&key) {
            return t.clone();
        }
        if engine.textures.len() >= 256 {
            engine.textures.clear()
        }
        let t = ctx.load_texture(
            "shaped label",
            engine.render(text, px),
            TextureOptions::LINEAR,
        );
        engine.textures.insert(key, t.clone());
        t
    })
}
pub fn paint(
    p: &egui::Painter,
    at: Pos2,
    anchor: Align2,
    text: &str,
    points: f32,
    color: Color32,
) -> Rect {
    if text.is_ascii() {
        return p.text(at, anchor, text, FontId::proportional(points), color);
    }
    let t = texture(p.ctx(), text, points);
    let r = anchor.anchor_size(at, t.size_vec2() / p.ctx().pixels_per_point());
    p.image(
        t.id(),
        r,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
        color,
    );
    r
}
pub fn label(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
    if text.is_ascii() {
        return ui.selectable_label(selected, text);
    }
    let t = texture(ui.ctx(), text, 14.);
    let size = t.size_vec2() / ui.ctx().pixels_per_point();
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(size.x.min(ui.available_width()), size.y),
        Sense::click(),
    );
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
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    paint(
        &p,
        rect.left_center(),
        Align2::LEFT_CENTER,
        text,
        14.,
        ui.visuals().text_color(),
    );
    response.on_hover_ui(|ui| {
        ui.add(
            egui::Image::new((t.id(), size))
                .max_width(750.)
                .tint(ui.visuals().text_color()),
        );
    })
}
pub fn value(ui: &mut egui::Ui, v: &mut String, width: f32, k: Key, i: usize) -> egui::Response {
    let id = ui.make_persistent_id(("value", k, i));
    let shaped = !v.is_ascii();
    let editing = ui.memory(|m| m.has_focus(id));
    let mut field = egui::TextEdit::singleline(v).id(id).desired_width(width);
    if shaped && !editing {
        field = field.text_color(Color32::TRANSPARENT);
    }
    let r = ui.add(field);
    if !v.is_ascii() {
        if !editing && shaped {
            let rect = r.rect.shrink2(Vec2::new(3., 0.));
            let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
            paint(
                &p,
                rect.left_center(),
                Align2::LEFT_CENTER,
                v,
                13.,
                ui.visuals().text_color(),
            );
        }
        let preview = |ui: &mut egui::Ui| {
            label(ui, v, false);
        };
        if r.has_focus() {
            egui::Area::new(id.with("preview"))
                .order(egui::Order::Tooltip)
                .interactable(false)
                .fixed_pos(r.rect.left_bottom())
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, preview);
                });
        }
        return r.on_hover_ui(preview);
    }
    r
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_caps_render_without_system_fonts() {
        let mut engine = Engine::new();
        for pole in [Pole::South, Pole::North] {
            let g = offline::snapshot(pole).unwrap().0;
            for k in g.keys() {
                for text in g.tags(k).unwrap().values().filter(|s| !s.is_ascii()) {
                    let b = engine.shape(text, 17.);
                    assert!(
                        b.layout_runs()
                            .flat_map(|r| r.glyphs)
                            .all(|g| g.glyph_id != 0),
                        "{text}"
                    );
                    assert!(
                        engine.render(text, 17.).pixels.iter().any(|p| p.a() > 0),
                        "{text}"
                    );
                }
            }
        }
        let b = engine.shape("القطب الجنوبي", 20.);
        assert!(b.layout_runs().next().unwrap().rtl);
        let a = engine.render("Lâm-ke̍k", 20.);
        let b = engine.render("Lâm-kek", 20.);
        assert_ne!(a.pixels, b.pixels);
    }
}
