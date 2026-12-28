// Polar Mapper 3.6 • changed 2026-12-27 • LicenseRef-PolarMapper-Community-1.1 • see NOTICE
//! Fixed, offline visual references. They never become editable project rasters
//! or automatic evidence of rights. Camera coordinates alone cannot position an image.
use super::*;
use serde::Deserialize;

const FILES: &[(&str, &[&[u8]])] = include!("../assets/reference/bytes.rs");

#[derive(Deserialize)]
struct Asset {
    file: String,
    size: [u32; 2],
    sha256: String,
}
#[derive(Deserialize)]
struct Entry {
    #[serde(skip)]
    local: Option<PathBuf>,
    id: String,
    quad: Option<[P; 4]>,
    scale: Option<f64>,
    registration: Option<String>,
    sensor: String,
    date: String,
    time: Option<String>,
    bounds: Option<[f64; 4]>,
    files: Vec<Asset>,
    original: Option<String>,
    frame: Option<String>,
    median_m: Option<f64>,
    check_count: Option<usize>,
    camera: Option<Camera>,
}
#[derive(Deserialize)]
struct Camera {
    lat: f64,
    lon: f64,
    roll: f64,
    pitch: f64,
    heading: f64,
}
impl Entry {
    fn credit(&self) -> String {
        match self.sensor.as_str() {
            "DMS L1B" => format!("NASA IceBridge DMS L1B {} #{} (2016 flight grid)", self.date, self.frame.as_deref().unwrap_or("?")),
            "DMS detail" => format!("NASA DMS {} (2016 flight grid)", self.date),
            "DMS" => format!(
                "NASA DMS {} {} preview (2016 flight grid)",
                self.date,
                self.time
                    .as_deref()
                    .and_then(|t| t.get(11..19))
                    .unwrap_or("")
            ),
            _ => format!("NASA {} {}", self.sensor, self.date),
        }
    }
    fn title(&self) -> String {
        if self.sensor=="USGS scan" {return format!("USGS TIFF   {}   {}",self.date,self.files[0].file);}
        if self.sensor=="USGS TMA" {return format!("USGS   {}   {}",self.date,self.files[0].file.trim_end_matches("_preview.jpg"));}
        if let Some(frame) = &self.frame {
            return format!("L1B   {}   #{}   {:.2} m/px", self.date,frame,self.scale.unwrap_or_default());
        }
        if self.sensor == "DMS" {
            return format!("Preview   {}   {}",self.date,self.time.as_deref().and_then(|t|t.get(11..19)).unwrap_or(""));
        }
        if let Some(scale) = self.scale.filter(|_| self.sensor == "DMS detail") {
            return format!("DMS detail   {}   ~{:.2} m/px", self.date, scale);
        }
        let time = self
            .time
            .as_deref()
            .and_then(|t| t.get(11..19))
            .unwrap_or("");
        format!("{}   {} {}", self.sensor, self.date, time)
    }
    fn image(&self) -> R<image::RgbaImage> {
        use sha2::{Digest, Sha256};
        let decode = |a: &Asset| -> R<image::RgbaImage> {
            let joined;
            let bytes = if let Some(path)=&self.local {
                // Names, dimensions and hashes always come from the build.
                // No paths or map coordinates are taken from the chosen folder.
                use std::io::Read;
                let file=std::fs::File::open(path).map_err(|_|"Photo missing. Choose the pack again.")?;
                let mut data=Vec::new();
                file.take(16*1024*1024+1).read_to_end(&mut data).map_err(|_|"Cannot read photo")?;
                if data.len()>16*1024*1024{return Err("Photo exceeds pack limit".into())}
                joined=data;
                &joined[..]
            } else {
                let (_,parts)=FILES.iter().find(|(name,_)|*name==a.file).ok_or("Image missing")?;
                match *parts {
                    [one]=>*one,
                    _=>{joined=parts.concat();joined.as_slice()}
                }
            };
            if format!("{:x}", Sha256::digest(bytes)) != a.sha256 {
                return Err("Image checksum mismatch".into());
            }
            let mut im = image::load_from_memory(bytes)
                .map_err(|e| e.to_string())?
                .into_rgba8();
            if [im.width(), im.height()] != a.size {
                return Err("Invalid reference image dimensions".into());
            }
            if self.sensor=="DMS L1B" {
                for px in im.pixels_mut() {
                    if px[0]==0 && px[1]==0 && px[2]==0 { px[3]=0; }
                }
            }
            Ok(im)
        };
        match self.files.as_slice() {
            [a] => decode(a),
            [_, _, _, _] => {
                // GIBS EPSG:3031 matrix 5. Crop each 512px quadrant to
                // the inner 384px at the native spacing of 256 grid metres.
                let mut out = image::RgbaImage::new(768, 768);
                for (i, a) in self.files.iter().enumerate() {
                    if a.size != [512, 512] {
                        return Err("Unexpected GIBS tile size".into());
                    }
                    let (col, row) = (i as u32 % 2, i as u32 / 2);
                    let im = decode(a)?;
                    let crop =
                        image::imageops::crop_imm(&im, 128 * (1 - col), 128 * (1 - row), 384, 384);
                    image::imageops::replace(
                        &mut out,
                        &*crop,
                        (col * 384).into(),
                        (row * 384).into(),
                    );
                }
                Ok(out)
            }
            _ => Err("Unexpected asset count".into()),
        }
    }
    fn map_tiles(&self, ctx: &egui::Context,contrast:bool) -> R<(Vec<(TextureHandle, [P; 4])>, Coverage)> {
        let [l, b, r, t] = self.bounds.ok_or("Photo has no map placement")?;
        if self.sensor.starts_with("DMS") {
            let required = if self.sensor=="DMS L1B" {"L1B-flight-2016-v2"}else{"flight-2016-v2"};
            if self.registration.as_deref() != Some(required) {
                return Err("Missing station calibration".into());
            }
            let q = self.quad.ok_or("Missing image corners")?;
            let u = sub(q[1], q[0]);
            let v = sub(q[3], q[0]);
            if q.iter().any(|p| !finite(*p) || norm(*p) > 100_000.)
                || u[0] * v[1] - u[1] * v[0] >= -1.
                || norm(sub(add(q[0], q[2]), add(q[1], q[3]))) > 1e-5
            {
                return Err("Invalid or mirrored image transform".into());
            }
        }
        let q = self.quad.unwrap_or([[l, t], [r, t], [r, b], [l, b]]);
        let mut im = self.image()?;
        if contrast && self.sensor.starts_with("DMS"){
            // Linear stretch around the median snow brightness. Preserve the original alpha.
            let mut hist=[0usize;256];
            for px in im.pixels().step_by(32).filter(|p|p[3]!=0){hist[px[1] as usize]+=1;}
            let mid=hist.iter().sum::<usize>()/2;
            let mut acc=0;
            let median=hist.iter().position(|n|{acc+=n;acc>mid}).unwrap_or(128) as i32;
            let lut:[u8;256]=std::array::from_fn(|v|((v as i32-median)*6+150).clamp(0,255) as u8);
            for px in im.pixels_mut(){for c in &mut px.0[..3]{*c=lut[*c as usize];}}
        }
        let (w, h) = im.dimensions();
        let at = |x: u32, y: u32| {
            add(
                q[0],
                add(
                    mul(sub(q[1], q[0]), x as f64 / w as f64),
                    mul(sub(q[3], q[0]), y as f64 / h as f64),
                ),
            )
        };
        let mut tiles = vec![];
        let side=ctx.input(|i|i.max_texture_side).clamp(1,2048) as u32;
        for y in (0..h).step_by(side as usize) {
            for x in (0..w).step_by(side as usize) {
                let (dx, dy) = ((w - x).min(side), (h - y).min(side));
                let tile = image::imageops::crop_imm(&im, x, y, dx, dy).to_image();
                let tex = ctx.load_texture(
                    format!("{}-{x}-{y}", self.id),
                    ColorImage::from_rgba_unmultiplied([dx as usize, dy as usize], tile.as_raw()),
                    TextureOptions::LINEAR,
                );
                tiles.push((
                    tex,
                    [at(x, y), at(x + dx, y), at(x + dx, y + dy), at(x, y + dy)],
                ));
            }
        }
        let mask=im.pixels().map(|p|p[3]!=0).collect::<Vec<_>>();
        Ok((tiles,(w,h,mask.into())))
    }
    fn texture(&self, ctx: &egui::Context) -> R<TextureHandle> {
        let mut im = self.image()?;
        let max = ctx.input(|i| i.max_texture_side).clamp(1,if self.local.is_some(){4096}else{2048}) as u32;
        if im.width().max(im.height()) > max {
            im = image::DynamicImage::ImageRgba8(im).thumbnail(max,max).into_rgba8();
        }
        Ok(ctx.load_texture(
            self.title(),
            ColorImage::from_rgba_unmultiplied(
                [im.width() as usize, im.height() as usize],
                im.as_raw(),
            ),
            TextureOptions::LINEAR,
        ))
    }
    fn details(&self, ui: &mut egui::Ui) {
        if let Some(url) = &self.original {
            if self.local.is_some(){
                ui.small(if self.sensor=="USGS scan" {"USGS via Polar Geospatial Center • medium TIFF"} else {"NASA IceBridge via NSIDC DAAC • browse image"});
                ui.small(format!("Verified pack file • {} × {} px • no ground registration",self.files[0].size[0],self.files[0].size[1]));
            }else if self.sensor=="USGS TMA" {
                ui.small("USGS Antarctic Single Frames via PGC • unregistered preview");
            } else if self.sensor=="CAMBOT" && self.camera.is_none() {
                ui.small("IceBridge CAMBOT L0 • catalogue time • unregistered camera photo");
            }
            if let Some(cam)=&self.camera {
                ui.label(format!("Aircraft   {:.6}°, {:.6}°",cam.lat,cam.lon));
                ui.small(format!("Roll {:.2}°   Pitch {:.2}°   Heading {:.2}°",cam.roll,cam.pitch,cam.heading));
                ui.small("Camera timestamp from the accompanying flight record.");
            }
            if let Some(scale) = self.scale {
                ui.label(format!("NASA DMS • {} • ~{scale:.2} grid m/px", self.date));
                ui.label("NASA DMS #04440 • 2016 flight grid");
                ui.label("No ice movement adjustment. Registration checked near the station only.");
                if let (Some(frame),Some(error),Some(count))=(&self.frame,self.median_m,self.check_count) {
                    ui.small(format!("IceBridge L1B #{} • full frame • {}",frame,self.time.as_deref().unwrap_or("")));
                    ui.small(format!("Median difference to reference {:.1} m across {} held-out matches.",error,count));
                    ui.small("Check current positions before upload.");
                } else {
                ui.small(match self.sensor.as_str(){
                    "DMS detail" if self.date.starts_with("2016")=>"50 flight matches • geographic pole from NASA preview bounds",
                    "DMS detail" if self.date.starts_with("2010")=>"Matched to the 2016 photo • 2 photo checks, ~3–8 m",
                    "DMS detail"=>"Matched to the 2016 photo • 2 photo checks, ~6–11 m",
                    _=>"Matched by overlapping image patches. Accuracy at the outer edges is unknown.",
                });
                }
                ui.small("These checks do not certify ground accuracy. See IMAGERY.md.");
            }
            ui.small(&self.files[0].file);
            if ui
                .small_button(if self.local.is_some() {"Copy public file URL"} else if self.sensor=="USGS TMA" { "Copy USGS preview URL" } else if self.sensor == "DMS detail" {
                    "Copy NASA image URL"
                } else {
                    "Copy original URL (Earthdata login)"
                })
                .clicked()
            {
                ui.ctx().copy_text(url.clone());
            }
        } else {
            ui.small("NASA GIBS • True color • 256 grid m/px • regional context");
        }
    }
}
pub(super) type Coverage=(u32,u32,std::sync::Arc<[bool]>);
pub(super) struct References {
    pub(super) contrast:bool,
    coverage: Option<Coverage>,
    entries: Vec<Entry>,
    selected: Option<usize>,
    previous: Option<usize>,
    map: Option<Vec<(TextureHandle, [P; 4])>>,
    opacity: f32,
    gallery: bool,
    pack_status: String,
    photo_zoom:f32,
    camera: Option<usize>,
    photo: Option<TextureHandle>,
    error: String,
}
impl References {
    pub(super) fn new(ctx: &egui::Context) -> Self {
        let parsed =
            serde_json::from_str::<Vec<Entry>>(include_str!("../assets/reference/catalog.json"));
        let mut s = Self {
            entries: vec![],contrast:false,
            coverage: None,
            selected: None,
            previous: None,
            map: None,
            opacity: 0.88,
            gallery: false,
            pack_status:String::new(),
            photo_zoom:1.,
            camera: None,
            photo: None,
            error: String::new(),
        };
        match parsed {
            Ok(entries) => {
                s.entries = entries;
                s.camera = s.entries.iter().position(|e| e.bounds.is_none());
                s.reset(ctx, true);
            }
            Err(e) => s.error = e.to_string(),
        }
        if let Ok(exe)=std::env::current_exe(){
            if let Some(dir)=exe.parent(){
                let pack=dir.join("polar-photos");
                if pack.is_dir(){s.load_pack(&pack);}
            }
        }
        s
    }
    fn load_pack(&mut self,dir:&std::path::Path){
        let mut entries:Vec<Entry>=serde_json::from_str(include_str!("../assets/reference/supplement.json")).expect("checked photo manifest");
        let folder=if dir.join("polar-photos").is_dir(){dir.join("polar-photos")}else{dir.to_owned()};
        let expected=entries.len();
        entries.retain_mut(|e|{
            if e.bounds.is_some()||e.files.len()!=1{return false}
            let path=folder.join(&e.files[0].file);
            if !path.is_file(){return false}
            e.local=Some(path);
            true
        });
        if entries.is_empty(){self.pack_status="No matching photos found. Select the extracted polar-photos folder.".into();return}
        self.entries.retain(|e|e.local.is_none());
        self.camera=Some(self.entries.len());
        self.photo=None;
        self.pack_status=format!("{} of {expected} pack photos found • checked on opening",entries.len());
        self.entries.extend(entries);
    }
    pub(super) fn reset(&mut self, ctx: &egui::Context, show: bool) {
        self.gallery = false;
        self.previous = None;
        self.photo = None;
        self.opacity = 0.88;
        self.select(
            ctx,
            if show {
                self.entries.iter().position(|e|e.frame.as_deref()==Some("04440") && e.date=="2016-10-26").or_else(||self.entries.iter().position(|e|e.bounds.is_some()))
            } else {
                None
            },
        );
    }
    fn select(&mut self, ctx: &egui::Context, idx: Option<usize>) {
        self.map = None;
        self.coverage = None;
        self.selected = None;
        self.error.clear();
        if let Some(i) = idx.filter(|&i| self.entries.get(i).is_some_and(|e| e.bounds.is_some())) {
            match self.entries[i].map_tiles(ctx,self.contrast) {
                Ok((tex,coverage)) => {
                    self.coverage=Some(coverage);
                    self.selected = Some(i);
                    self.map = Some(tex);
                }
                Err(e) => self.error = e,
            }
        }
    }
    pub(super) fn skiway(&mut self,ctx:&egui::Context)->R<()>{
        let i=self.entries.iter().position(|e|e.date=="2014-10-26"&&e.frame.as_deref()==Some("04311")).ok_or("Missing skiway photo")?;
        if self.selected!=Some(i){self.previous=self.selected;}
        self.contrast=true;self.opacity=1.;
        self.select(ctx,Some(i));
        if self.map.is_none(){return Err(self.error.clone())}
        Ok(())
    }
    pub(super) fn saved_id(&self) -> Option<String> {
        self.active().map(|e| e.id.clone())
    }
    pub(super) fn opacity(&self) -> f32 {
        self.opacity
    }
    pub(super) fn restore(&mut self, ctx: &egui::Context, id: Option<&str>, opacity: Option<f32>) {
        self.reset(ctx, false);
        if let Some(id) = id {
            self.select(
                ctx,
                self.entries
                    .iter()
                    .position(|e| e.id == id && e.bounds.is_some()),
            );
            self.opacity = opacity
                .filter(|v| v.is_finite())
                .unwrap_or(0.88)
                .clamp(0., 1.);
        }
    }
    pub(super) fn credit(&self, area: [f64; 4]) -> Option<String> {
        let e = self.active()?;
        let [l, b, r, t] = e.bounds?;
        (self.visible() && area[0] < r && area[2] > l && area[1] < t && area[3] > b)
            .then(|| e.credit())
    }
    pub(super) fn evidence(&self) -> Option<provenance::Evidence> {
        let e=self.active()?;
        if !self.visible(){return None}
        let [l,b,r,t]=e.bounds?;
        Some(provenance::Evidence{label:e.credit(), date:e.date.clone(), coverage:self.coverage.clone()?, corners:e.quad.unwrap_or([[l,t],[r,t],[r,b],[l,b]])})
    }
    fn active(&self) -> Option<&Entry> {
        self.selected.and_then(|i| self.entries.get(i))
    }
    pub(super) fn visible(&self) -> bool {
        self.map.is_some() && self.opacity > 0.
    }
    pub(super) fn frame_bounds(&self)->Option<[f64;4]>{self.active()?.bounds}
    fn toolbar(&mut self, ui: &mut egui::Ui) -> Option<[f64;4]> {
        let mut picked = self.selected;
        let mut fit = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Reference");
            egui::ComboBox::from_id_salt("south-ref")
                .width(258.)
                .selected_text(
                    self.active()
                        .map(Entry::title)
                        .unwrap_or_else(|| "Off".into()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut picked, None, "Off");
                    for (original,title) in [(true,"IceBridge • complete frames"),(false,"Gallery, previews and regional context")] {
                        ui.separator();
                        ui.strong(title);
                        for (i,e) in self.entries.iter().enumerate().filter(|(_,e)|e.bounds.is_some() && e.frame.is_some()==original) {
                            ui.selectable_value(&mut picked,Some(i),e.title());
                        }
                    }
                });
            if ui
                .add_enabled(self.previous.is_some(), egui::Button::new("Swap"))
                .on_hover_text("Switch between the last two references at the same scale")
                .clicked()
            {
                picked = self.previous;
            }
            if picked != self.selected {
                self.previous = self.selected;
                self.select(ui.ctx(), picked);
            }
            if let Some(i) = self.selected {
                ui.add(egui::Slider::new(&mut self.opacity, 0.0..=1.0).text("Opacity"));
                if self.entries[i].sensor.starts_with("DMS")&&ui.checkbox(&mut self.contrast,"Snow contrast").changed(){self.select(ui.ctx(),Some(i));}
                if ui.button("Fit reference").clicked() {
                    fit = self.entries[i].bounds;
                }
                ui.menu_button("Source", |ui| {
                    let e = &self.entries[i];
                    if e.sensor == "DMS" {
                        ui.label("NASA IceBridge DMS • matched preview • UTC");
                    }
                    e.details(ui);
                });
            }
            ui.toggle_value(&mut self.gallery, "CAMBOT / USGS photos");
            if !self.error.is_empty() {
                ui.colored_label(Color32::LIGHT_RED, &self.error);
            }
        });
        fit
    }
    pub(super) fn show_gallery(&mut self, ctx: &egui::Context) {
        let mut open = self.gallery;
        if !open {
            return;
        }
        egui::Window::new("Historical photos • South Pole")
            .open(&mut open)
            .default_width(410.)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.label("NASA IceBridge and USGS • Historical photographs");
                ui.label("Orientation and scale are unverified. Do not trace.");
                if ui.button("Open photo pack folder…").clicked(){
                    if let Some(path)=rfd::FileDialog::new().pick_folder(){self.load_pack(&path)}
                }
                if !self.pack_status.is_empty(){ui.small(&self.pack_status);}
                let mut choice = self.camera;
                let photos=self.entries.iter().enumerate().filter_map(|(i,e)|e.bounds.is_none().then_some(i)).collect::<Vec<_>>();
                if let Some(pos)=photos.iter().position(|i|Some(*i)==choice){
                    ui.horizontal(|ui|{
                        if ui.add_enabled(pos>0,egui::Button::new("Previous")).clicked(){choice=Some(photos[pos-1])}
                        ui.label(format!("{} / {}",pos+1,photos.len()));
                        if ui.add_enabled(pos+1<photos.len(),egui::Button::new("Next")).clicked(){choice=Some(photos[pos+1])}
                        ui.add(egui::Slider::new(&mut self.photo_zoom,1.0..=12.0).logarithmic(true).text("Zoom"));
                    });
                }
                egui::ComboBox::from_id_salt("cam-photo")
                    .width(300.)
                    .selected_text(choice.map(|i| self.entries[i].title()).unwrap_or_default())
                    .show_ui(ui, |ui| {
                        for (i, e) in self
                            .entries
                            .iter()
                            .enumerate()
                            .filter(|(_, e)| e.bounds.is_none())
                        {
                            ui.selectable_value(&mut choice, Some(i), e.title());
                        }
                    });
                if let Some(i) = choice {
                    let e = &self.entries[i];
                    if choice != self.camera || self.photo.is_none() {
                        self.camera = choice;
                        self.photo = None;
                        match e.texture(ctx) {
                            Ok(tex) => self.photo = Some(tex),
                            Err(err) => {
                                ui.colored_label(Color32::LIGHT_RED, err);
                            }
                        }
                    }
                    e.details(ui);
                    if let Some(tex) = &self.photo {
                        let size = tex.size_vec2();
                        let scale = (ui.available_width() / size.x).min(1.);
                        egui::ScrollArea::both().id_salt("photo-pan").max_height(ui.ctx().screen_rect().height()*0.55).show(ui,|ui|{
                            ui.image((tex.id(),size*scale*self.photo_zoom));
                        });
                    }
                }
            });
        self.gallery = open;
    }
}
impl App {
    pub(super) fn reference_bar(&mut self, ui: &mut egui::Ui) {
        if self.pole != Pole::South {
            return;
        }
        let before = (self.references.selected, self.references.opacity);
        if let Some(bounds) = self.references.toolbar(ui) { self.fit_pending=Some(self.shift_photo(bounds)); }
        if before != (self.references.selected, self.references.opacity) {
            self.invalidate();
        }
    }
    pub(super) fn paint_reference(&self, painter: &egui::Painter, r: Rect) {
        if self.pole != Pole::South || !self.references.visible() {
            return;
        }
        if let Some(tiles) = &self.references.map {
            let offset=self.photo_offset();
            for (tex,quad) in tiles{
                self.paint_quad(painter,r,tex.id(),quad.map(|p|add(p,offset)),(self.references.opacity*255.)as u8);
            }
        }
    }
    pub(super) fn reference_caption(&self, painter: &egui::Painter, r: Rect) {
        if self.pole != Pole::South || !self.references.visible() {
            return;
        }
        if let Some(e) = self.references.active() {
            let kind = if e.quad.is_some() {
                "2016 flight grid • no ice correction"
            } else {
                "GIBS • regional only"
            };
            let caption = format!(
                "NASA {}  {}  •  {}  •  Verify current positions",
                e.sensor, e.date, kind
            );
            let galley = painter.layout(
                caption,
                FontId::proportional(12.),
                Color32::WHITE,
                (r.width() - 22.).max(40.),
            );
            let at = r.right_bottom() - galley.size() - Vec2::new(9., 38.);
            painter.rect_filled(
                Rect::from_min_size(at, galley.size()).expand(4.),
                3.,
                Color32::from_black_alpha(210),
            );
            painter.galley(at, galley, Color32::WHITE);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn grid(e: &Entry, x: f64, y: f64) -> P {
        let q = e.quad.unwrap();
        let [w, h] = e.files[0].size;
        add(
            q[0],
            add(
                mul(sub(q[1], q[0]), (x + 0.5) / w as f64),
                mul(sub(q[3], q[0]), (y + 0.5) / h as f64),
            ),
        )
    }
    #[test]
    fn station_consistency_and_flight_anchor() {
        let v: Vec<Entry> =
            serde_json::from_str(include_str!("../assets/reference/catalog.json")).unwrap();
        assert_eq!(
            v.iter()
                .filter(|e| e.registration.as_deref() == Some("flight-2016-v2"))
                .count(),
            12
        );
        let frames =
            [(7, 214., 249.), (3, 373., 310.), (8, 533., 376.)].map(|(i, x, y)| grid(&v[i], x, y));
        for a in frames {
            for b in frames {
                assert!(norm(sub(a, b)) < 12.);
            }
        }
        assert!(norm(grid(&v[0], 1270.517507, 2150.686302)) < 0.01);
        let feature = grid(&v[0], 1222.25, 2399.18);
        assert!(norm(sub(grid(&v[1], 515., 1106.), feature)) < 9.);
        assert!(norm(sub(grid(&v[2], 749., 793.), feature)) < 11.);
    }
    #[test]
    fn invalid_quad_is_rejected_before_decode() {
        let mut v: Vec<Entry> =
            serde_json::from_str(include_str!("../assets/reference/catalog.json")).unwrap();
        let ctx = egui::Context::default();
        v[0].quad.as_mut().unwrap().swap(1, 3);
        assert!(v[0].map_tiles(&ctx,false).is_err());
        v[3].registration = None;
        assert!(v[3].map_tiles(&ctx,false).is_err());
    }
    #[test]
    fn gallery_and_map_are_independent() {
        let ctx = egui::Context::default();
        let mut refs = References::new(&ctx);
        refs.gallery = true;
        for idx in [0, 21, 22, 4] {
            refs.select(&ctx, Some(idx));
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    refs.toolbar(ui);
                });
                refs.show_gallery(ctx);
            });
            assert_eq!(refs.selected, Some(idx));
            assert!(refs.photo.is_some() && refs.visible());
        }
        refs.reset(&ctx, false);
        assert!(refs.photo.is_none() && refs.previous.is_none());
    }
    #[test]
    fn photo_pack_is_hash_checked_and_cannot_be_used_as_map_data(){
        let dir=tempfile::tempdir().unwrap();
        let list:Vec<Entry>=serde_json::from_str(include_str!("../assets/reference/supplement.json")).unwrap();
        assert_eq!(list.len(),122);
        for e in &list{
            assert!(e.bounds.is_none() && e.quad.is_none() && e.files.len()==1);
            assert!(!e.files[0].file.contains(['/', '\\']));
            assert_eq!(e.files[0].sha256.len(),64);
        }
        let ctx=egui::Context::default();
        let mut r=References::new(&ctx);
        let active=r.saved_id();
        std::fs::write(dir.path().join(&list[0].files[0].file),b"wrong").unwrap();
        r.load_pack(dir.path());
        r.load_pack(dir.path());
        assert_eq!(r.entries.len(),74);
        let e=&r.entries[73];
        assert!(e.image().unwrap_err().contains("checksum"));
        assert!(e.map_tiles(&ctx,false).is_err());
        assert_eq!(r.saved_id(),active);
        if let Some(path)=std::env::var_os("POLAR_TEST_PHOTOS"){
            r.load_pack(std::path::Path::new(&path));
            assert_eq!(r.entries.len(),195);
            for e in &r.entries[73..]{e.image().unwrap_or_else(|err|panic!("{} {err}",e.files[0].file));}
        }
    }
    #[test]
    fn offline_sources() {
        let ctx = egui::Context::default();
        let mut refs = References::new(&ctx);
        assert!(refs.visible());
        assert_eq!(refs.entries.iter().filter(|e|e.local.is_none()).count(), 73);
        assert_eq!(refs.active().unwrap().frame.as_deref(),Some("04440"));
        assert_eq!(refs.entries.iter().filter(|e|e.frame.is_some()).count(),30);
        for (i, e) in refs.entries.iter().enumerate() {
            let im = e.image().unwrap();
            if e.frame.as_deref()==Some("04440") {
                assert_eq!(im.dimensions(),(6849,5881));
                assert!(im.pixels().any(|p|p[3]==0));
                assert!(im.pixels().any(|p|p[3]==255));
            }
            if let Some([x0, y0, x1, y1]) = e.bounds {
                assert_ne!(e.sensor, "CAMBOT");
                if e.frame.is_some(){
                    assert!(e.credit().contains(&e.date) && e.credit().contains(e.frame.as_deref().unwrap()));
                    assert!(x0<x1 && y0<y1 && e.median_m.unwrap()<6. && e.check_count.unwrap()>=6);
                    assert_eq!(e.registration.as_deref(),Some("L1B-flight-2016-v2"));
                }else{
                    assert!(x0 < 0. && y0 < 0. && x1 > 0. && y1 > 0.);
                }
                if let Some(q) = e.quad {
                    assert!(norm(sub(add(q[0], q[2]), add(q[1], q[3]))) < 1e-6);
                    assert!(
                        (norm(sub(q[1], q[0])) / im.width() as f64 - e.scale.unwrap()).abs()
                            < 0.00001
                    );
                    continue;
                }
                assert!(
                    ((x1 - x0) / (y1 - y0) * im.height() as f64 / im.width() as f64 - 1.).abs()
                        < 0.005,
                    "{i}"
                );
            } else {
                assert!(matches!(e.sensor.as_str(),"CAMBOT"|"USGS TMA"|"USGS scan"|"CAMBOT browse"|"DMS browse"));
            }
        }
        refs.select(&ctx, refs.camera);
        assert!(!refs.visible());
        refs.reset(&ctx, true);
        assert!(refs.visible());
        refs.reset(&ctx, false);
        assert!(!refs.visible() && !refs.gallery);
    }
}
