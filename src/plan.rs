// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use super::*;
use sha2::{Digest, Sha256};
use std::sync::mpsc::{self, Receiver};

const URL: &str = "https://documents.ats.aq/ATCM40/att/ATCM40_att016_e.pdf";
const SHA: &str = "9ca1fd969eacf0a43c1e36a4aed7872bc60e07bb5988503587ff23d993fa3e86";
pub const CREDIT: &str = "ASMA 5 Management Plan, Measure 8 (2017), Map 4";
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
fn verify(bytes: &[u8]) -> R<()> {
    if format!("{:x}", Sha256::digest(bytes)) != SHA {
        return Err(
            "Expected the original 2017 ASMA 5 Map 4 PDF. File changed or wrong sheet.".into(),
        );
    }
    Ok(())
}
#[cfg(windows)]
fn render(bytes: &[u8]) -> R<image::RgbaImage> {
    use windows::{Data::Pdf::*, Storage::Streams::*, Win32::System::WinRT::*};
    fn raster(bytes: &[u8]) -> windows::core::Result<Vec<u8>> {
        let input = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&input.GetOutputStreamAt(0)?)?;
        writer.WriteBytes(bytes)?;
        writer.StoreAsync()?.get()?;
        writer.FlushAsync()?.get()?;
        input.Seek(0)?;
        let doc = PdfDocument::LoadFromStreamAsync(&input)?.get()?;
        let page = doc.GetPage(0)?;
        let output = InMemoryRandomAccessStream::new()?;
        let options = PdfPageRenderOptions::new()?;
        options.SetDestinationWidth(5280)?;
        options.SetDestinationHeight(4080)?;
        options.SetIsIgnoringHighContrast(true)?;
        page.RenderWithOptionsToStreamAsync(&output, &options)?
            .get()?;
        page.Close()?;
        let reader = DataReader::CreateDataReader(&output.GetInputStreamAt(0)?)?;
        let count = reader.LoadAsync(output.Size()? as u32)?.get()?;
        let mut png = vec![0; count as usize];
        reader.ReadBytes(&mut png)?;
        Ok(png)
    }
    // A dedicated worker owns this WinRT apartment and all PDF handles.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string())?;
    let result = raster(bytes);
    unsafe { RoUninitialize() };
    let png = result.map_err(|e| e.to_string())?;
    image::load_from_memory(&png)
        .map(|i| i.into_rgba8())
        .map_err(|e| e.to_string())
}
#[cfg(not(windows))]
fn render(_bytes: &[u8]) -> R<image::RgbaImage> {
    Err("PDF view requires Windows".into())
}

#[derive(Default)]
pub struct Plan {
    pub tiles: Vec<Tile>,
    job: Option<Receiver<R<image::RgbaImage>>>,
    pub error: String,
    pub blend: bool,
}
impl Plan {
    fn start(&mut self, ctx: &egui::Context, cache: PathBuf, file: Option<PathBuf>) {
        if self.job.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.error.clear();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let work = || -> R<_> {
                let read_pdf = |path: &Path| -> R<Vec<u8>> {
                    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() != 521453 {
                        return Err("Unexpected PDF size".into());
                    }
                    let b = std::fs::read(path).map_err(|e| e.to_string())?;
                    verify(&b)?;
                    Ok(b)
                };
                let bytes = if let Some(f) = file {
                    read_pdf(&f)?
                } else if let Ok(b) = read_pdf(&cache) {
                    b
                } else {
                    refresh::read(
                        refresh::client()?
                            .get(URL)
                            .send()
                            .map_err(|e| e.to_string())?,
                        600000,
                    )?
                };
                verify(&bytes)?;
                if let Some(dir) = cache.parent() {
                    let _ = std::fs::create_dir_all(dir);
                    let _ = std::fs::write(cache, &bytes);
                }
                render(&bytes)
            };
            let _ = tx.send(work());
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.job {
            let result = match rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("PDF renderer stopped".into()),
            };
            self.job = None;
            match result {
                Ok(im) => self.tiles = tiles(ctx, &im, bounds()),
                Err(e) => self.error = e,
            }
        }
    }
}
pub fn tiles(ctx: &egui::Context, im: &image::RgbaImage, [l, b, r, t]: [f64; 4]) -> Vec<Tile> {
    let (w, h) = im.dimensions();
    let mut tiles = vec![];
    let x = |u: u32| l + (r - l) * u as f64 / w as f64;
    let y = |v: u32| t + (b - t) * v as f64 / h as f64;
    for v in (0..h).step_by(2048) {
        for u in (0..w).step_by(2048) {
            let (a, d) = ((w - u).min(2048), (h - v).min(2048));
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
    pub(super) fn view_bar(&mut self, ui: &mut egui::Ui) {
        let was = self.view;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.view, View::Photo, "Imagery");
            if self.pole == Pole::South {
                ui.selectable_value(&mut self.view, View::Plan, "2017 plan")
                    .on_hover_text("ASMA 5, Map 4 • first use downloads the official PDF");
            }
            ui.selectable_value(&mut self.view, View::Carto, "OSM Carto");
            ui.separator();
            self.refresh_ui(ui);
            if was != self.view {
                self.auto_geo = None;
                self.invalidate();
                self.drag = None;
            }
            if self.view == View::Plan {
                let cache = self.recovery.with_file_name("ASMA5-map4-2017.pdf");
                if was != View::Plan && self.plan.tiles.is_empty() {
                    self.plan.start(ui.ctx(), cache.clone(), None);
                }
                self.plan.poll(ui.ctx());
                if self.plan.job.is_some() {
                    ui.spinner();
                    ui.label("Loading Map 4…");
                } else if !self.plan.error.is_empty() {
                    ui.colored_label(ui.visuals().warn_fg_color, &self.plan.error);
                    if ui.button("Retry").clicked() {
                        self.plan.start(ui.ctx(), cache.clone(), None);
                    }
                    if ui.button("Open PDF").clicked() {
                        if let Some(f) = pick("ASMA 5 Map 4", &["pdf"]) {
                            self.plan.start(ui.ctx(), cache, Some(f));
                        }
                    }
                } else {
                    if ui.button("Fit plan").clicked() {
                        self.fit_pending = Some(bounds());
                    }
                    ui.checkbox(&mut self.plan.blend, "Blend imagery");
                }
                ui.hyperlink_to("ASMA 5 • Map 4", URL);
                ui.label("2017 grid • check rights and ice movement");
            }
            if self.view == View::Carto {
                self.carto_ui(ui);
            }
        });
        if self.view == View::Photo {
            self.reference_bar(ui);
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
        assert!(verify(b"wrong sheet").is_err());
    }
}
