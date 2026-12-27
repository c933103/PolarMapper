// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use super::*;

// Keep one draft shared with presets, the source assistant and raw editing.
// Never rebuild through a map while the user is typing duplicate or incomplete keys.
fn rows(text: &str) -> Option<Vec<(String, String)>> {
    text.lines()
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            let (k, v) = s.split_once('=')?;
            Some((k.into(), v.into()))
        })
        .collect()
}
fn encode(rows: &[(String, String)]) -> String {
    rows.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n")
}
impl App {
    pub(super) fn tags_ui(&mut self, ui: &mut egui::Ui, k: Key) {
        let mut changed = false;
        let mut list = rows(&self.tags);
        ui.horizontal(|ui| {
            ui.strong("Tags");
            ui.add_enabled(
                list.is_some(),
                egui::Checkbox::new(&mut self.raw_tags, "Raw key=value"),
            );
        });
        if self.raw_tags || list.is_none() {
            changed = ui
                .add(
                    egui::TextEdit::multiline(&mut self.tags)
                        .id_salt(("raw-tags", k))
                        .desired_rows(5)
                        .desired_width(f32::INFINITY),
                )
                .changed();
        } else if let Some(ref mut entries) = list {
            if ui.button("+ Add tag").clicked() {
                self.focus_row = Some(entries.len());
                entries.push((String::new(), String::new()));
                changed = true;
            }
            let mut remove = None;
            let mut invalid_key = false;
            let key_width = ui.available_width() * 0.34;
            ui.horizontal(|ui| {
                ui.add_sized([key_width, 18.], egui::Label::new("Key"));
                ui.label("Value");
            });
            egui::ScrollArea::vertical()
                .id_salt(("tag-table", k))
                .max_height(240.)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (i, (key, value)) in entries.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            let old = key.clone();
                            let a = ui.add(
                                egui::TextEdit::singleline(key)
                                    .id_salt(("key", k, i))
                                    .desired_width(key_width),
                            );
                            if a.changed() && key.contains('=') {
                                *key = old;
                                invalid_key = true;
                            } else {
                                changed |= a.changed();
                            }
                            let width = (ui.available_width() - 40.).max(60.);
                            let b = ui.add(
                                egui::TextEdit::singleline(value)
                                    .id_salt(("value", k, i))
                                    .desired_width(width),
                            );
                            changed |= b.changed();
                            if self.focus_row == Some(i) {
                                let field = &a;
                                field.request_focus();
                                field.scroll_to_me(None);
                                self.focus_row = None;
                            }
                            if ui
                                .button("×")
                                .on_hover_text("Remove this tag from the draft")
                                .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                    }
                });
            if invalid_key {
                self.status = "Use the Value field after the equals sign.".into();
            }
            if let Some(i) = remove {
                entries.remove(i);
                changed = true;
            }
            if changed {
                self.tags = encode(entries);
            }
        }
        if changed {
            self.tag_dirty = true;
            self.review = false;
        }
        if self.tag_dirty {
            let error = parse_tags(&self.tags).err();
            if let Some(msg) = &error {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!(
                        "{msg} — use a unique key and a nonempty value (max 255 characters each)."
                    ),
                );
            }
            if self.member_dirty {
                ui.label("Apply members and tags together below.");
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        error.is_none() && !self.member_dirty,
                        egui::Button::new("Apply tags"),
                    )
                    .clicked()
                {
                    self.apply_tags();
                }
                if ui.button("Revert tags").clicked() {
                    self.tags = self
                        .history
                        .graph
                        .tags(k)
                        .map(tags_text)
                        .unwrap_or_default();
                    self.tag_dirty = false;
                    self.focus_row = None;
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rows_keep_partial_entries_order_and_equals_until_applied() {
        let mut entries = rows("url=https://example.org/?x=2\nname:ja=南極点\n=").unwrap();
        assert!(parse_tags(&encode(&entries)).is_err());
        entries[2] = ("name:ja".into(), "重複".into());
        assert!(parse_tags(&encode(&entries)).is_err());
        entries.remove(2);
        entries[1].0 = "alt_name:ja".into();
        let raw = encode(&entries);
        assert_eq!(rows(&raw).unwrap(), entries);
        let tags = parse_tags(&raw).unwrap();
        assert_eq!(tags["alt_name:ja"], "南極点");
        assert_eq!(tags["url"], "https://example.org/?x=2");
        assert!(rows("broken line").is_none());
    }
}
