// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
//! Fast native subset of OpenStreetMap Carto and a local full Mapnik rendering path.
//! All distances use the same polar grid as the editor. No XYZ tiles.
use super::*;
use std::{
    io::Write,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver},
};

fn tiles(ctx: &egui::Context, im: &image::RgbaImage, [l, b, r, t]: [f64; 4]) -> Vec<Tile> {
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

type ImageResult = R<image::RgbaImage>;
#[derive(Clone, PartialEq)]
struct Frame {
    center: P,
    zoom: f64,
    w: u32,
    h: u32,
    pole: Pole,
}
impl Frame {
    fn bounds(&self) -> [f64; 4] {
        let [x, y] = self.center;
        let dx = self.w as f64 / (2. * self.zoom);
        let dy = self.h as f64 / (2. * self.zoom);
        [x - dx, y - dy, x + dx, y + dy]
    }
}
#[derive(Default)]
pub struct Carto {
    job: Option<(Frame, Receiver<ImageResult>)>,
    image: Option<(Frame, Vec<Tile>)>,
    error: String,
}
fn mapnik(f: &Frame, xml: String) -> ImageResult {
    let mut cmd = Command::new("docker");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .args([
            "run",
            "--rm",
            "--pull=never",
            "-i",
            "--network=none",
            "polar-carto:104dc51",
            if f.pole == Pole::South {
                "3031"
            } else {
                "3413"
            },
        ])
        .arg(f.w.to_string())
        .arg(f.h.to_string())
        .args(f.bounds().map(|n| n.to_string()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "Mapnik requires local Docker. See carto/README.md.".to_string())?;
    let mut stdin = child.stdin.take().unwrap();
    let sent = std::thread::spawn(move || stdin.write_all(xml.as_bytes()));
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let ok = sent.join().is_ok_and(|r| r.is_ok());
    if !out.status.success() || !ok {
        return Err(format!(
            "Mapnik unavailable • see carto/README.md • {}",
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .last()
                .unwrap_or("")
                .chars()
                .take(130)
                .collect::<String>()
        ));
    }
    let img = image::load_from_memory_with_format(&out.stdout, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    if (img.width(), img.height()) != (f.w, f.h) {
        return Err("Wrong Mapnik viewport".into());
    }
    Ok(img.into_rgba8())
}
fn zoom(scale: f64) -> i32 {
    (156543.033928 * scale).log2().round().clamp(0., 22.) as i32
}
fn fill(p: &egui::Painter, pts: &[Pos2], color: Color32) {
    let mut mesh = egui::Mesh::default();
    let mut xy = Vec::new();
    for &pt in pts {
        mesh.colored_vertex(pt, color);
        xy.extend([pt.x as f64, pt.y as f64]);
    }
    if let Ok(indices) = earcutr::earcut(&xy, &[], 2) {
        mesh.indices = indices.into_iter().map(|i| i as u32).collect();
        p.add(Shape::mesh(mesh));
    }
}
fn tag<'a>(t: &'a Tags, key: &str) -> &'a str {
    t.get(key).map(String::as_str).unwrap_or("")
}
const ICE: Color32 = Color32::from_rgb(221, 236, 236);
const WATER: Color32 = Color32::from_rgb(170, 211, 223);
const AIR: Color32 = Color32::from_rgb(187, 187, 204);
const INK: Color32 = Color32::from_gray(34);
fn area_color(t: &Tags, z: i32) -> Option<Color32> {
    let air = tag(t, "aeroway");
    if t.contains_key("building") && tag(t, "building") != "no" && z >= 14 {
        Some(Color32::from_rgb(217, 208, 201))
    } else if tag(t, "natural") == "water" {
        Some(WATER)
    } else if !air.is_empty() && z >= 11 {
        Some(AIR)
    } else if tag(t, "landuse") == "industrial" {
        Some(Color32::from_rgb(235, 219, 232))
    } else {
        None
    }
}
fn style(t: &Tags, z: i32) -> Option<(f32, Color32)> {
    match (tag(t, "place"), tag(t, "aeroway")) {
        ("village", _) if (12..17).contains(&z) => Some((
            [10., 11., 13., 14., 15.][(z - 12) as usize],
            if z >= 14 {
                Color32::from_gray(119)
            } else {
                INK
            },
        )),
        ("locality", _) if z >= 16 => Some(if z >= 17 {
            (12., Color32::from_gray(119))
        } else {
            (10., INK)
        }),
        (_, "aerodrome") if (13..18).contains(&z) => Some((11., Color32::from_rgb(92, 61, 156))),
        _ if tag(t, "tourism") == "attraction" && z >= 17 => Some((11., INK)),
        _ if z >= 17
            && [
                "building", "amenity", "shop", "office", "man_made", "historic",
            ]
            .iter()
            .any(|k| t.contains_key(*k)) =>
        {
            Some((11., INK))
        }
        _ if z >= 15 && t.contains_key("highway") => Some((10., INK)),
        _ => None,
    }
}
impl App {
    pub(super) fn carto_graph(&self) -> &Graph {
        self.refresh
            .pending
            .as_ref()
            .map(|d| &d.graph)
            .unwrap_or(&self.history.baseline)
    }
    fn frame(&self) -> Frame {
        let [w,h]=map_controls::extent([self.viewport.x as f64,self.viewport.y as f64],self.phi());
        Frame {
            center: self.center,
            zoom: self.zoom,
            w: w.ceil().clamp(1., 8192.) as u32,
            h: h.ceil().clamp(1., 8192.) as u32,
            pole: self.pole,
        }
    }
    pub(super) fn carto_ui(&mut self, ui: &mut egui::Ui) {
        let f = self.frame();
        let label = self
            .refresh
            .pending
            .as_ref()
            .map(|d| format!("Server {}", d.stamp))
            .unwrap_or_else(|| {
                self.snapshot
                    .clone()
                    .unwrap_or_else(|| "Project baseline".into())
            });
        ui.label(label);
        ui.label(format!("z{} • read-only", zoom(self.zoom)));
        if let Some((frame, rx)) = &self.carto.job {
            let res = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Disconnected) => Some(Err("Mapnik stopped".into())),
                _ => None,
            };
            if let Some(result) = res {
                match result {
                    Ok(img) => {
                        self.carto.image =
                            Some((frame.clone(), tiles(ui.ctx(), &img, frame.bounds())))
                    }
                    Err(e) => self.carto.error = e,
                }
                self.carto.job = None;
            }
        }
        if self.carto.image.as_ref().is_some_and(|(old, _)| old == &f) {
            ui.label("Mapnik • Carto 104dc51");
            if ui.button("Native preview").clicked() {
                self.carto.image = None;
            }
        } else {
            ui.label("Native preview");
            if self.carto.job.is_some(){ui.add_enabled(false,egui::Button::new("Rendering Mapnik…"));}else if ui.button("Render with Mapnik").on_hover_text("Full Carto stylesheet for this viewport using the local polar-carto Docker image").clicked(){
            let xml=osm_io::render_xml(self.carto_graph());
            let (tx,rx)=mpsc::channel();
            self.carto.error.clear();
            self.carto.job=Some((f.clone(),rx));
            let ctx=ui.ctx().clone();
            std::thread::spawn(move||{let _=tx.send(mapnik(&f,xml));ctx.request_repaint();});
        }
            if !self.carto.error.is_empty() {
                ui.colored_label(ui.visuals().warn_fg_color, &self.carto.error);
            }
        }
    }
    pub(super) fn paint_relation_areas(&self, p: &egui::Painter, r: Rect, g: &Graph, carto: bool) {
        for (&id, rel) in &g.relations {
            if !matches!(tag(&rel.tags, "type"), "multipolygon" | "boundary") {
                continue;
            }
            let selected = self.selection.contains(&Key::rel(id));
            let color = if carto {
                let Some(c) = area_color(&rel.tags, zoom(self.zoom)) else {
                    continue;
                };
                c
            } else if selected {
                Color32::from_rgba_unmultiplied(255, 173, 66, 95)
            } else {
                Color32::from_rgba_unmultiplied(155, 142, 255, 48)
            };
            let Ok(areas) = polar_mapper::surfaces::surfaces(g, rel, self.pole) else {
                continue;
            };
            for area in areas {
                let shell = area
                    .shell
                    .iter()
                    .map(|&q| self.screen(r, q))
                    .collect::<Vec<_>>();
                let extent = Rect::from_points(&shell);
                if !extent.intersects(r) {
                    continue;
                }
                let Ok((pts, indices)) = area.triangles() else {
                    continue;
                };
                let mut mesh = egui::Mesh::default();
                for q in pts {
                    mesh.colored_vertex(self.screen(r, q), color)
                }
                mesh.indices = indices;
                p.add(Shape::mesh(mesh));
                if carto {
                    for ring in std::iter::once(&area.shell).chain(&area.holes) {
                        p.add(Shape::line(
                            ring.iter().map(|&q| self.screen(r, q)).collect(),
                            Stroke::new(0.75_f32, Color32::from_gray(164)),
                        ));
                    }
                } else if let Some(name) = self.names.display(&rel.tags) {
                    script::paint(
                        p,
                        shell[0] + Vec2::new(6., -6.),
                        Align2::LEFT_BOTTOM,
                        &name,
                        12.,
                        if selected {
                            Color32::from_rgb(255, 173, 66)
                        } else {
                            Color32::from_rgb(170, 156, 241)
                        },
                    );
                }
            }
        }
    }
    pub(super) fn paint_carto(&self, p: &egui::Painter, r: Rect, overlay:bool) {
        let f = self.frame();
        if let Some((old, tiles)) = &self.carto.image {
            if *old == f {
                self.paint_offset_tiles(p, r, tiles, 255, [0., 0.]);
                return;
            }
        }
        let g = self.carto_graph();
        let z = zoom(self.zoom);
        if !overlay {p.rect_filled(r, 0., if self.pole == Pole::South { ICE } else { WATER });}
        self.paint_relation_areas(p, r, g, true);
        let mut labels = Vec::new();
        for (id, w) in &g.ways {
            let Ok(world) = g.points(*id, self.pole) else {
                continue;
            };
            let pts: Vec<_> = world.into_iter().map(|q| self.screen(r, q)).collect();
            if pts.len() < 2 {
                continue;
            }
            let extent = Rect::from_points(&pts);
            if !extent.intersects(r) {
                continue;
            }
            let t = &w.tags;
            let road = tag(t, "highway");
            let air = tag(t, "aeroway");
            if closed(w) && pts.len() >= 4 {
                let color = area_color(t, z);
                if let Some(c) = color {
                    fill(p, &pts[..pts.len() - 1], c);
                    p.add(Shape::line(
                        pts.clone(),
                        Stroke::new(0.75_f32, Color32::from_gray(164)),
                    ));
                }
            }
            if !road.is_empty() && z >= 12 {
                let width: f32 = if road == "service" { 3. } else { 5. };
                p.add(Shape::line(
                    pts.clone(),
                    Stroke::new(width + 1.5, Color32::from_gray(185)),
                ));
                p.add(Shape::line(pts.clone(), Stroke::new(width, Color32::WHITE)));
            } else if !closed(w) && matches!(air, "runway" | "taxiway") && z >= 11 {
                let width = if air == "runway" { 40. } else { 15. };
                p.add(Shape::line(
                    pts,
                    Stroke::new((width * self.zoom as f32).max(2.), AIR),
                ));
            } else if t.contains_key("waterway") {
                p.add(Shape::line(pts, Stroke::new(2_f32, WATER)));
            }
            labels.push((extent.center(), t));
        }
        for (id, node) in &g.nodes {
            if node.tags.is_empty() {
                continue;
            }
            let Ok(q) = g.point(*id, self.pole) else {
                continue;
            };
            let mut pt = self.screen(r, q);
            if !r.expand(24.).contains(pt) {
                continue;
            }
            if tag(&node.tags, "aeroway") == "aerodrome" && (12..18).contains(&z) {
                let wing = [
                    (6, 0),
                    (5, 2),
                    (5, 4),
                    (0, 7),
                    (0, 9),
                    (5, 7),
                    (5, 10),
                    (3, 11),
                    (3, 12),
                    (6, 11),
                    (9, 12),
                    (9, 11),
                    (7, 10),
                    (7, 7),
                    (12, 9),
                    (12, 7),
                    (7, 4),
                    (7, 2),
                ];
                fill(
                    p,
                    &wing.map(|(x, y)| pt + Vec2::new(x as f32 - 6., y as f32 - 6.)),
                    Color32::from_rgb(132, 97, 196),
                );
                pt.y += 14.;
            }
            labels.push((pt, &node.tags));
        }
        let mut used: Vec<Rect> = vec![];
        labels.sort_by_key(|(_, t)| !t.contains_key("place"));
        for (pos, t) in labels {
            let Some((size, color)) = style(t, z) else {
                continue;
            };
            let Some(name) = self.names.display(t) else {
                continue;
            };
            let box_ = Align2::CENTER_CENTER.anchor_size(
                pos,
                Vec2::new(name.chars().count() as f32 * size * 0.6, size * 1.5),
            );
            if !r.intersects(box_) || used.iter().any(|a| a.intersects(box_)) {
                continue;
            }
            used.push(box_.expand(3.));
            for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                script::paint(
                    p,
                    pos + d,
                    Align2::CENTER_CENTER,
                    &name,
                    size,
                    Color32::WHITE,
                );
            }
            script::paint(p, pos, Align2::CENTER_CENTER, &name, size, color);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn polar_zoom_and_data() {
        assert_eq!(zoom(1. / 3.72), 15);
        for pole in [Pole::South, Pole::North] {
            let g = offline::snapshot(pole).unwrap().0;
            assert_eq!(osm_io::read_osm(&osm_io::render_xml(&g)).unwrap(), g);
            let f = Frame {
                pole,
                center: [0., 0.],
                w: 800,
                h: 600,
                zoom: 0.5,
            };
            assert_eq!(f.bounds(), [-800., -600., 800., 600.]);
        }
    }
}
