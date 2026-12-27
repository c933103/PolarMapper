// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
//! Keep logical UTF-8 for editing and export. Shape only the displayed copy.
use super::*;
use cosmic_text::{fontdb, Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache};
use std::{cell::RefCell, collections::HashMap};
pub const FONTS: [(&str, &[u8]); 8] = [
    (
        "Noto Sans JP",
        include_bytes!("../assets/fonts/NotoSansJP-Regular.ttf"),
    ),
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
    (
        "Noto Sans Egyptian Hieroglyphs",
        include_bytes!("../assets/type/NotoSansEgyptianHieroglyphs.ttf"),
    ),
    ("Unifont", include_bytes!("../assets/type/unifont.otf")),
    (
        "Unifont Upper",
        include_bytes!("../assets/type/unifont_upper.otf"),
    ),
];

fn face(db: &fontdb::Database, name: &str) -> Option<fontdb::ID> {
    db.query(&fontdb::Query {
        families: &[fontdb::Family::Name(name)],
        ..Default::default()
    })
}

// egui requires a fixed list of font files. Reuse the system database, including
// per-user installations and collection indices, without copying every face.
pub fn install_editor_fonts(defs: &mut egui::FontDefinitions) {
    ENGINE.with(|state| {
        let mut state = state.borrow_mut();
        let engine = state.get_or_insert_with(Engine::new);
        let db = engine.fonts.db();
        let mut fallback = Vec::new();
        for name in [
            "Segoe UI",
            "Consolas",
            "Segoe UI Symbol",
            "Segoe UI Historic",
            "Ebrima",
            "Gadugi",
            "Nirmala UI",
            "Leelawadee UI",
            "Microsoft Himalaya",
            "Myanmar Text",
            "Mongolian Baiti",
            "Javanese Text",
            "MV Boli",
            "Microsoft Yi Baiti",
            "Yu Gothic UI",
            "Malgun Gothic",
            "Microsoft JhengHei UI",
            "Microsoft YaHei UI",
            "MingLiU_HKSCS-ExtB",
        ] {
            let Some(id) = face(db, name) else { continue };
            let Some(Some(data)) = db.with_face_data(id, |bytes, index| {
                // An unreadable optional face must not panic during egui's initialization.
                ab_glyph::FontRef::try_from_slice_and_index(bytes, index).ok()?;
                let mut data = egui::FontData::from_owned(bytes.to_vec());
                data.index = index;
                Some(data)
            }) else {
                continue;
            };
            defs.font_data.insert(name.into(), data.into());
            if !matches!(name, "Consolas" | "Segoe UI") {
                fallback.push(name.to_owned());
            }
        }
        for (family, primary) in [
            (egui::FontFamily::Proportional, "Segoe UI"),
            (egui::FontFamily::Monospace, "Consolas"),
        ] {
            let names = defs.families.entry(family).or_default();
            if defs.font_data.contains_key(primary) {
                names.insert(0, primary.into());
            }
            names.extend(fallback.iter().cloned());
        }
    });
}

struct Engine {
    primary: &'static str,
    japanese: &'static str,
    fonts: FontSystem,
    cache: SwashCache,
    textures: HashMap<(String, u32), TextureHandle>,
}
impl Engine {
    fn new() -> Self {
        let (locale, db) = FontSystem::new().into_locale_and_db();
        Self::from_db(locale, db)
    }
    fn from_db(locale: String, mut db: fontdb::Database) -> Self {
        let preferred = |names: &[&'static str], fallback| {
            names
                .iter()
                .copied()
                .find(|name| face(&db, name).is_some())
                .unwrap_or(fallback)
        };
        let primary = preferred(&["Segoe UI"], "Noto Sans");
        let japanese = preferred(&["Yu Gothic UI", "Yu Gothic", "Meiryo"], "Noto Sans JP");
        // Preserve system search order among equal-weight fonts. Unifont goes last.
        for (_, bytes) in FONTS {
            db.load_font_data(bytes.to_vec());
        }
        db.set_sans_serif_family(primary);
        Self {
            primary,
            japanese,
            fonts: FontSystem::new_with_locale_and_db(locale, db),
            cache: SwashCache::new(),
            textures: Default::default(),
        }
    }
    fn shape(&mut self, text: &str, px: f32) -> Buffer {
        let mut b = Buffer::new(&mut self.fonts, Metrics::new(px, px * 1.65));
        let family = if text.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}')) {
            self.japanese
        } else {
            self.primary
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
    fn fallback_covers_imported_scripts_and_preserves_specialized_fonts() {
        let mut engine = Engine::from_db("en-US".into(), fontdb::Database::new());
        for (text, unifont) in [
            ("Ꭰ", true),
            ("ཀ", true),
            ("ก", true),
            ("अ", true),
            ("𐐀", true),
            ("𓀀", false),
            ("𰀀", true),
            ("한국어", false),
            ("العربية", false),
            ("Lâm-ke̍k", false),
        ] {
            let b = engine.shape(text, 21.);
            let glyphs: Vec<_> = b.layout_runs().flat_map(|r| r.glyphs).collect();
            assert!(!glyphs.is_empty());
            for g in glyphs {
                assert_ne!(g.glyph_id, 0, "{text}");
                let family = &engine.fonts.db().face(g.font_id).unwrap().families[0].0;
                assert_eq!(
                    family.starts_with("Unifont"),
                    unifont,
                    "{text} uses {family}"
                );
            }
            assert!(
                engine.render(text, 21.).pixels.iter().any(|p| p.a() > 0),
                "{text}"
            );
        }
    }
    #[cfg(windows)]
    #[test]
    fn windows_ui_uses_installed_font() {
        let mut engine = Engine::new();
        let id = face(engine.fonts.db(), "Segoe UI").expect("Windows UI font");
        let b = engine.shape("Café", 17.);
        assert!(b
            .layout_runs()
            .flat_map(|r| r.glyphs)
            .all(|g| g.font_id == id));
        let mut defs = egui::FontDefinitions::default();
        install_editor_fonts(&mut defs);
        assert_eq!(
            defs.families[&egui::FontFamily::Proportional][0],
            "Segoe UI"
        );
    }
    #[test]
    fn both_caps_render_without_system_fonts() {
        let mut engine = Engine::from_db("en-US".into(), fontdb::Database::new());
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
