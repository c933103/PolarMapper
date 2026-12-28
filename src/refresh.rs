// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
use super::*;
use polar_mapper::network::{self, client};
use std::{
    io::{Read, Write},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver},
        Arc,
    },
    time::Duration,
};

const MAX_BYTES: usize = 12 * 1024 * 1024;
const PRIMARY: &str = "https://overpass-api.de/api/interpreter";
const EDITING_API_CAP_MIN_ABS_LAT: f64 = 89.98;

fn configured_cap_min_abs_lat(p: Pole) -> f64 {
    match p {
        Pole::South => 89.10,
        Pole::North => 89.98,
    }
}
fn covers_configured_cap(p: Pole, min_abs_lat: f64) -> bool {
    min_abs_lat.is_finite() && (0.0..=configured_cap_min_abs_lat(p)).contains(&min_abs_lat)
}

pub(super) struct Extract {
    pub graph: Graph,
    pub stamp: String,
    coverage_min_abs_lat: f64,
}
#[derive(Default)]
pub(super) struct Refresh {
    startup_prompt: Option<String>,
    job: Option<Receiver<R<Extract>>>,
    sector: Arc<AtomicUsize>,
    pub pending: Option<Extract>,
    message: String,
    pub standalone: bool,
}
fn query(p: Pole) -> String {
    let min_abs_lat = configured_cap_min_abs_lat(p);
    let bbox = match p {
        Pole::South => format!("-90,-180,-{min_abs_lat:.2},180"),
        Pole::North => format!("{min_abs_lat:.2},-180,90,180"),
    };
    format!("[out:xml][timeout:45];nwr({bbox});(._;<<;);(._;>>;);out meta;")
}
fn osm_base(xml: &str) -> R<String> {
    use quick_xml::events::Event;
    if xml.len() > MAX_BYTES {
        return Err("OSM response too large".into());
    }
    let mut rd = quick_xml::Reader::from_str(xml);
    let mut stamp = None;
    loop {
        match rd.read_event().map_err(|e| e.to_string())? {
            Event::Empty(e) | Event::Start(e) if e.name().as_ref() == b"remark" => {
                return Err("Incomplete Overpass response".into())
            }
            Event::Empty(e) | Event::Start(e) if e.name().as_ref() == b"meta" => {
                stamp = e
                    .try_get_attribute("osm_base")
                    .map_err(|e| e.to_string())?
                    .map(|a| String::from_utf8_lossy(&a.value).into_owned());
            }
            Event::Eof => break,
            _ => {}
        }
    }
    stamp
        .filter(|s| {
            s.len() == 20
                && s.bytes().zip(b"0000-00-00T00:00:00Z").all(|(a, b)| {
                    if *b == b'0' {
                        a.is_ascii_digit()
                    } else {
                        a == *b
                    }
                })
        })
        .ok_or_else(|| "Missing OSM base time".into())
}
// The North Pole bundle was collected in sectors and has no single database time.
fn bundled_stamp(p: Pole) -> String {
    match p {
        Pole::South => osm_base(include_str!("../assets/South-Pole.osm")).unwrap_or_default(),
        Pole::North => "2026-12-21".into(),
    }
}
fn display_time(stamp: &str) -> String {
    match stamp.split_once('T') {
        Some((day, time)) => format!("{day} {} UTC", time.trim_end_matches('Z')),
        None if !stamp.is_empty() => format!("{stamp} (time unavailable)"),
        None => "Unknown".into(),
    }
}
fn parse(xml: &str, p: Pole) -> R<Extract> {
    let stamp = osm_base(xml)?;
    let graph = osm_io::read_osm(xml)?;
    validate(&graph, p)?;
    Ok(Extract {
        graph,
        stamp,
        coverage_min_abs_lat: configured_cap_min_abs_lat(p),
    })
}
fn validate(graph: &Graph, p: Pole) -> R<()> {
    if !graph.nodes.values().any(|n| match p {
        Pole::South => n.ll[0] <= -89.10,
        Pole::North => n.ll[0] >= 89.98,
    }) || graph.nodes.values().any(|n| p.project(n.ll).is_err())
        || graph
            .keys()
            .iter()
            .any(|k| graph.entity(*k).unwrap().version().is_none())
        || graph
            .ways
            .values()
            .any(|w| w.refs.len() < 2 || w.refs.iter().any(|id| !graph.nodes.contains_key(id)))
        || graph
            .relations
            .values()
            .any(|r| r.members.iter().any(|m| graph.entity(m.key).is_none()))
    {
        return Err("Incomplete, empty or wrong-pole OSM data".into());
    }
    Ok(())
}
pub(super) fn read(resp: network::Reply, max: usize) -> R<Vec<u8>> {
    let mut bytes = vec![];
    resp.error_for_status_ref().map_err(|e| {
        e.status()
            .map_or("Request failed".into(), |s| s.to_string())
    })?;
    resp.take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > max {
        return Err("Download too large".into());
    }
    Ok(bytes)
}
// Each 12° × 0.02° sector is below the map API 0.25 square-degree limit.
// Duplicate boundary objects must agree, including version. Never install a partial batch.
fn merge_sector(graph: &mut Graph, xml: &str) -> R<()> {
    let part = osm_io::read_osm(xml)?;
    for key in part.keys() {
        let entity = part.entity(key).unwrap();
        if let Some(prev) = graph.entity(key) {
            if prev != entity {
                return Err(format!("OSM {key} changed during download"));
            }
        } else {
            graph.insert(key, entity)?;
        }
    }
    Ok(())
}
fn map_api(client: &reqwest::blocking::Client, p: Pole, sector: &Arc<AtomicUsize>) -> R<Extract> {
    let mut graph = Graph::default();
    let mut remaining = MAX_BYTES;
    let mut date = None;
    let limits = network::Limits::fetch(client, polar_mapper::online::Server::Production, false)?;
    if limits.area < 0.24 {
        return Err("Server map area limit is below the configured sector area".into());
    }
    for i in 0..30 {
        if Arc::strong_count(sector) < 2 {
            return Err("Workspace changed".into());
        }
        sector.store(i + 1, Ordering::Relaxed);
        let west = i as i32 * 12 - 180;
        let east = west + 12;
        let min_abs_lat = EDITING_API_CAP_MIN_ABS_LAT;
        let bbox = match p {
            Pole::South => format!("{west},-90,{east},-{min_abs_lat:.2}"),
            Pole::North => format!("{west},{min_abs_lat:.2},{east},90"),
        };
        let response = network::osm_read(
            client
                .get(format!(
                    "https://api.openstreetmap.org/api/0.6/map?bbox={bbox}"
                ))
                .timeout(Duration::from_secs(20)),
        )?;
        date = response
            .headers()
            .get("date")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let bytes = read(response, remaining)?;
        remaining -= bytes.len();
        merge_sector(
            &mut graph,
            std::str::from_utf8(&bytes).map_err(|e| e.to_string())?,
        )?;
    }
    validate(&graph, p)?;
    Ok(Extract {
        graph,
        coverage_min_abs_lat: EDITING_API_CAP_MIN_ABS_LAT,
        stamp: format!(
            "API • 89.98° to pole • {}",
            date.unwrap_or_else(|| "time unavailable".into())
        ),
    })
}
fn overpass(client: &reqwest::blocking::Client, p: Pole, cache: &Path) -> R<Extract> {
    let response = network::overpass_read(client.get(PRIMARY).query(&[("data", query(p))]))?;
    let xml = String::from_utf8(read(response, MAX_BYTES)?).map_err(|e| e.to_string())?;
    let data = parse(&xml, p)?;
    if data.stamp < bundled_stamp(p) || cached(cache, p).is_some_and(|old| old.stamp > data.stamp) {
        return Err("Server snapshot older than local data".into());
    }
    if let Some(dir) = cache.parent() {
        let _ = (|| -> std::io::Result<()> {
            std::fs::create_dir_all(dir)?;
            let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
            tmp.write_all(xml.as_bytes())?;
            tmp.persist(cache)?;
            Ok(())
        })();
    }
    Ok(data)
}
fn fetch(p: Pole, cache: &Path, sector: &Arc<AtomicUsize>, fallback: bool) -> R<Extract> {
    let client = client()?;
    if fallback {
        map_api(&client, p, sector)
    } else {
        overpass(&client, p, cache)
    }
}
fn cached(path: &Path, p: Pole) -> Option<Extract> {
    if path.metadata().ok()?.len() > MAX_BYTES as u64 {
        return None;
    }
    parse(&std::fs::read_to_string(path).ok()?, p).ok()
}
#[derive(Debug, PartialEq, Eq)]
enum StartupChoice {
    Refresh,
    Cancel,
}

fn freshness_choice(ctx: &egui::Context, pole: Pole, description: &str) -> Option<StartupChoice> {
    let popup = egui::Modal::new(egui::Id::new("osm_freshness")).show(ctx, |ui| {
        ui.set_width(395.);
        ui.heading(format!("{} Pole · OpenStreetMap", pole.name()));
        ui.add_space(6.);
        ui.strong(description);
        ui.add_space(10.);
        ui.label("Refresh the map from OpenStreetMap?");
        ui.label("Choose Cancel to use the local map offline.");
        ui.add_space(10.);
        ui.horizontal(|ui| {
            if ui.button("Refresh").clicked() {
                Some(StartupChoice::Refresh)
            } else if ui.button("Cancel").clicked() {
                Some(StartupChoice::Cancel)
            } else {
                None
            }
        })
        .inner
    });
    if popup.should_close() {
        Some(StartupChoice::Cancel)
    } else {
        popup.inner
    }
}

impl App {
    fn cache_path(&self) -> PathBuf {
        self.recovery
            .with_file_name(format!("{}-current.osm", self.pole.name()))
    }
    // Called only after loading the bundled graph, both at startup and on a pole switch.
    pub(super) fn load_local_map(&mut self) -> String {
        self.refresh = Refresh {
            standalone: true,
            ..Default::default()
        };
        let bundled = bundled_stamp(self.pole);
        if let Some(data) = cached(&self.cache_path(), self.pole)
            .filter(|data| data.stamp >= bundled && self.fits_workspace(data))
        {
            let time = display_time(&data.stamp);
            self.accept_extract(data, "Cached");
            format!("Cached data · Last updated {time}")
        } else {
            format!("Bundled data · Last updated {}", display_time(&bundled))
        }
    }
    pub(super) fn prepare_startup(&mut self) {
        let description = self.load_local_map();
        if !self.online.locked() {
            self.refresh.startup_prompt = Some(description);
        }
    }
    // Block map shortcuts and pointer handling until the next frame, including on dismissal.
    pub(super) fn startup_dialog(&mut self, ctx: &egui::Context) -> bool {
        let Some(description) = &self.refresh.startup_prompt else {
            return false;
        };
        if let Some(choice) = freshness_choice(ctx, self.pole, description) {
            self.refresh.startup_prompt = None;
            if choice == StartupChoice::Refresh {
                self.start_refresh(ctx, false);
            }
            ctx.request_repaint();
        }
        true
    }
    fn start_refresh(&mut self, ctx: &egui::Context, fallback: bool) {
        if self.refresh.job.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (ctx, p, path) = (ctx.clone(), self.pole, self.cache_path());
        self.refresh.job = Some(rx);
        self.refresh.sector = Arc::new(AtomicUsize::new(usize::from(fallback)));
        let sector = self.refresh.sector.clone();
        self.refresh.message.clear();
        std::thread::spawn(move || {
            let _ = tx.send(fetch(p, &path, &sector, fallback));
            ctx.request_repaint();
        });
    }
    fn safe_to_update(&self) -> bool {
        self.refresh.standalone
            && self.project_path.is_none()
            && self.history.graph == self.history.baseline
            && !self.history.has_history()
            && !self.tag_dirty
            && !self.member_dirty
            && self.draft.is_empty()
            && self.drag.is_none()
            && self.extend_way.is_none()
            && self.source.is_empty()
            && self.comment.is_empty()
            && self.history.imagery_used.is_empty()
            && !self.online.locked()
    }
    fn fits_workspace(&self, data: &Extract) -> bool {
        self.safe_to_update()
            // Geographic query extent, rather than existing object positions,
            // establishes whether this response covers the full workspace.
            && covers_configured_cap(self.pole, data.coverage_min_abs_lat)
            && self.history.graph.keys().into_iter().all(|k| {
                match (self.history.graph.entity(k), data.graph.entity(k)) {
                    (Some(old), Some(new)) => new.version() >= old.version(),
                    _ => true,
                }
            })
    }
    fn accept_extract(&mut self, data: Extract, origin: &str) {
        self.carto = Default::default();
        let label = format!("{} • OSM {}", self.pole.name(), data.stamp);
        self.snapshot = Some(label.clone());
        self.status = format!("{origin} • {label}");
        self.history = History::new(data.graph.clone(), data.graph);
        self.selection
            .retain(|k| self.history.graph.entity(*k).is_some());
        self.sync_inspector();
        self.invalidate();
        self.auto_sources.clear();
        self.refresh.standalone = true;
        self.refresh.pending = None;
    }
    pub(super) fn refresh_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(rx) = &self.refresh.job {
            let res = match rx.try_recv() {
                Ok(res) => Some(res),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(_) => Some(Err("Download interrupted".into())),
            };
            if let Some(result) = res {
                self.refresh.job = None;
                match result {
                    Ok(data) if self.fits_workspace(&data) => self.accept_extract(data, "Updated"),
                    Ok(data) => {
                        self.carto = Default::default();
                        self.refresh.pending = Some(data)
                    }
                    Err(e) => {
                        self.refresh.message =
                            format!("Refresh failed • {e} • current workspace kept")
                    }
                }
            }
        }
        if ui
            .add_enabled(self.refresh.job.is_none(), egui::Button::new("Refresh OSM"))
            .on_hover_text(
                "Download the active polar cap via Overpass. Existing edits stay intact.",
            )
            .clicked()
        {
            self.start_refresh(ui.ctx(), false);
        }
        if self.refresh.job.is_some() {
            ui.spinner();
            let sector = self.refresh.sector.load(Ordering::Relaxed);
            if sector > 0 {
                ui.label(format!("OSM API {sector}/30"));
            } else {
                ui.label("Checking Overpass…");
            }
        }
        if !self.refresh.message.is_empty() {
            ui.colored_label(ui.visuals().warn_fg_color, &self.refresh.message);
            if self.refresh.job.is_none()
                && self.refresh.sector.load(Ordering::Relaxed) == 0
                && ui
                    .button("Request smaller OSM extract (30 sectors)")
                    .on_hover_text("Within 0.02° of the pole. South Pole comparison only.")
                    .clicked()
            {
                self.start_refresh(ui.ctx(), true);
            }
        }
        if let Some(data) = &self.refresh.pending {
            ui.label(format!("OSM {} ready", data.stamp));
            if ui.add_enabled(self.fits_workspace(data),egui::Button::new("Use update")).on_disabled_hover_text("Compare in Carto. Edits, projects, narrower coverage or older object versions prevent replacement.").clicked(){
                let data=self.refresh.pending.take().unwrap();self.accept_extract(data,"Updated");
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_uses_local_data_until_consent() {
        let tmp = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::from_context(&ctx);
        app.recovery = tmp.path().join("recovery.json");
        app.online = online_ui::OnlineState::new(tmp.path().into());
        let cache = app.cache_path();
        let xml = include_str!("../assets/South-Pole.osm");
        for stale in [
            "invalid XML".to_owned(),
            xml.replace("2026-12-21T", "2026-12-20T"),
        ] {
            std::fs::write(&cache, stale).unwrap();
            app.prepare_startup();
            assert!(app.refresh.job.is_none());
            assert_eq!(
                app.refresh.startup_prompt.as_deref(),
                Some("Bundled data · Last updated 2026-12-21 15:48:57 UTC")
            );
        }
        std::fs::write(
            &cache,
            xml.replace("2026-12-21T15:48:57Z", "2026-12-27T01:02:03Z"),
        )
        .unwrap();
        app.prepare_startup();
        assert_eq!(
            app.refresh.startup_prompt.as_deref(),
            Some("Cached data · Last updated 2026-12-27 01:02:03 UTC")
        );
        let original = app.snapshot.clone();
        assert!(original.as_ref().unwrap().contains("2026-12-27T01:02:03Z"));
        let _ = ctx.run(Default::default(), |ctx| {
            app.startup_dialog(ctx);
        });
        assert!(app.refresh.job.is_none());
        let escape = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        let _ = ctx.run(
            egui::RawInput {
                events: vec![escape],
                ..Default::default()
            },
            |ctx| {
                app.startup_dialog(ctx);
            },
        );
        assert!(app.refresh.startup_prompt.is_none() && app.refresh.job.is_none());
        assert_eq!(app.snapshot, original);
        app.switch_pole(&ctx, Pole::North);
        assert_eq!(app.pole, Pole::North);
        assert!(app.refresh.startup_prompt.is_none() && app.refresh.job.is_none());
        assert_eq!(
            display_time(&bundled_stamp(Pole::North)),
            "2026-12-21 (time unavailable)"
        );
        app.switch_pole(&ctx, Pole::South);
        assert_eq!(app.snapshot, original);
        assert!(app.refresh.startup_prompt.is_none() && app.refresh.job.is_none());
    }

    #[test]
    fn startup_buttons_require_an_explicit_choice() {
        use egui::Event;
        for (label, expected) in [
            ("Refresh", StartupChoice::Refresh),
            ("Cancel", StartupChoice::Cancel),
        ] {
            let ctx = egui::Context::default();
            let frame = |events| {
                let mut result = None;
                let output = ctx.run(
                    egui::RawInput {
                        events,
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900., 600.))),
                        ..Default::default()
                    },
                    |ctx| {
                        result = freshness_choice(
                            ctx,
                            Pole::South,
                            "Bundled data · Last updated 2026-12-21 15:48:57 UTC",
                        );
                    },
                );
                (result, output)
            };
            assert_eq!(frame(vec![]).0, None);
            let (choice, output) = frame(vec![]);
            assert_eq!(choice, None);
            let pos = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Text(t) if t.galley.text() == label => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap();
            let press = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            assert_eq!(frame(vec![Event::PointerMoved(pos), press(true)]).0, None);
            assert_eq!(frame(vec![press(false)]).0, Some(expected));
        }
    }

    #[test]
    fn protects_drafts_and_staged_downloads() {
        let ctx = egui::Context::default();
        let mut app = App::from_context(&ctx);
        let tmp = tempfile::tempdir().unwrap();
        app.online = online_ui::OnlineState::new(tmp.path().into());
        app.refresh.standalone = true;
        let mut data = parse(include_str!("../assets/South-Pole.osm"), Pole::South).unwrap();
        assert!(app.fits_workspace(&data));
        app.tag_dirty = true;
        assert!(!app.fits_workspace(&data));
        app.tag_dirty = false;
        app.draft.push(Anchor::Free([1., 2.]));
        assert!(!app.fits_workspace(&data));
        app.draft.clear();
        data.graph.nodes.get_mut(&436012592).unwrap().version = Some(1);
        assert!(!app.fits_workspace(&data));
        data.graph.nodes.get_mut(&436012592).unwrap().version = Some(47);
        let (tx, rx) = mpsc::channel();
        app.refresh.job = Some(rx);
        tx.send(Ok(data)).unwrap();
        app.project_path = Some(tmp.path().join("work.json"));
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.refresh_ui(ui));
        });
        assert_eq!(app.history.graph.nodes[&436012592].version, Some(46));
        assert_eq!(
            app.refresh.pending.unwrap().graph.nodes[&436012592].version,
            Some(47)
        );
    }
    #[test]
    fn narrower_snapshot_cannot_replace_clean_full_workspace() {
        let ctx = egui::Context::default();
        let mut app = App::from_context(&ctx);
        let tmp = tempfile::tempdir().unwrap();
        app.online = online_ui::OnlineState::new(tmp.path().into());
        app.refresh.standalone = true;
        let mut data = parse(include_str!("../assets/South-Pole.osm"), Pole::South).unwrap();
        assert!(app.fits_workspace(&data));
        assert_eq!(app.history.graph.nodes.len(), 6);
        assert!(app
            .history
            .graph
            .nodes
            .values()
            .all(|n| n.ll[0].abs() >= 89.98));
        data.coverage_min_abs_lat = EDITING_API_CAP_MIN_ABS_LAT;
        assert!(!app.fits_workspace(&data));
        data.graph.nodes.remove(&1593164165);
        assert!(!app.fits_workspace(&data));
        let (tx, rx) = mpsc::channel();
        app.refresh.job = Some(rx);
        tx.send(Ok(data)).unwrap();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.refresh_ui(ui));
        });
        assert_eq!(app.history.graph.nodes.len(), 6);
        assert!(app.history.graph.nodes.contains_key(&1593164165));
        assert_eq!(
            app.refresh.pending.unwrap().coverage_min_abs_lat,
            EDITING_API_CAP_MIN_ABS_LAT
        );
        assert!(covers_configured_cap(
            Pole::North,
            EDITING_API_CAP_MIN_ABS_LAT
        ));
        assert!(!covers_configured_cap(
            Pole::South,
            EDITING_API_CAP_MIN_ABS_LAT
        ));
        assert!(!covers_configured_cap(Pole::South, f64::NAN));
    }
    #[test]
    fn duplicate_sectors_must_agree() {
        let mut g = Graph::default();
        let s = include_str!("../assets/South-Pole.osm");
        merge_sector(&mut g, s).unwrap();
        merge_sector(&mut g, s).unwrap();
        assert_eq!(g.nodes.len(), 6);
        assert!(merge_sector(&mut g, &s.replace("version=\"46\"", "version=\"47\"")).is_err());
    }
    #[test]
    fn validates_server_xml() {
        let s = include_str!("../assets/South-Pole.osm");
        let data = parse(s, Pole::South).unwrap();
        assert_eq!(data.graph.nodes.len(), 6);
        assert!(parse(s, Pole::North).is_err());
        for bad in [
            s.replace("</osm>", "<remark>timeout</remark></osm>"),
            s.replace("</osm>", ""),
            s.replace("version=\"46\"", ""),
            s.replace("osm_base", "bad"),
            s.replace(
                "</osm>",
                "<way id=\"7\" version=\"1\"><nd ref=\"1\"/><nd ref=\"2\"/></way></osm>",
            ),
        ] {
            assert!(parse(&bad, Pole::South).is_err());
        }
        assert!(query(Pole::North).contains("89.98,-180,90,180"));
        assert!(query(Pole::South).contains("(._;<<;);(._;>>;);out meta;"));
    }
}
