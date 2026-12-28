// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
//! Fill holes in an imported extract without replacing locally edited objects.
use super::*;
use std::sync::mpsc::{self, Receiver};

pub(super) fn missing(g: &Graph, members: &[Member]) -> BTreeSet<Key> {
    let mut pending = members.iter().map(|m| m.key).collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    let mut absent = BTreeSet::new();
    while let Some(k) = pending.pop() {
        if !seen.insert(k) {
            continue;
        }
        if let Some(e) = g.entity(k) {
            pending.extend(e.deps())
        } else {
            absent.insert(k);
        }
    }
    absent
}
fn query(keys: &BTreeSet<Key>) -> R<String> {
    if keys.is_empty() || keys.len() > 1000 || keys.iter().any(|k| k.id <= 0) {
        return Err("Choose 1 to 1,000 missing OSM objects with positive IDs".into());
    }
    let mut s = String::from("[out:xml][timeout:45];(");
    for kind in [Kind::Node, Kind::Way, Kind::Relation] {
        let ids = keys
            .iter()
            .filter(|k| k.kind == kind)
            .map(|k| k.id.to_string())
            .collect::<Vec<_>>();
        if !ids.is_empty() {
            s.push_str(&format!("{}(id:{});", kind.xml(), ids.join(",")))
        }
    }
    s.push_str(");(._;>>;);out meta;");
    Ok(s)
}
fn fetch(keys: &BTreeSet<Key>) -> R<Graph> {
    let data = query(keys)?;
    let response = polar_mapper::network::overpass_read(
        polar_mapper::network::client()?
            .post("https://overpass-api.de/api/interpreter")
            .form(&[("data", data)]),
    )?;
    let xml =
        String::from_utf8(refresh::read(response, 12 * 1024 * 1024)?).map_err(|e| e.to_string())?;
    if xml.contains("<remark") {
        return Err("Overpass reported incomplete results".into());
    }
    osm_io::read_osm(&xml)
}
fn install(h: &mut History, p: Pole, keys: &BTreeSet<Key>, part: Graph) -> R<usize> {
    let mut pending = keys.iter().copied().collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    let mut extra = Graph::default();
    while let Some(k) = pending.pop() {
        if !seen.insert(k) {
            continue;
        }
        let e = part
            .entity(k)
            .ok_or_else(|| format!("Server omitted {k}. No data added."))?;
        if k.id <= 0 || e.version().unwrap_or_default() == 0 {
            return Err(format!("Invalid ID or version of {k}"));
        }
        if let Entity::Node(n) = &e {
            p.project(n.ll)?;
        }
        if let Entity::Way(w) = &e {
            if w.refs.len() < 2 {
                return Err(format!("Incomplete {k}"));
            }
        }
        pending.extend(e.deps());
        if let Some(base) = h.baseline.entity(k) {
            if h.graph.tags(k).is_none() {
                return Err(format!("{k} was deleted locally. Restore it first."));
            }
            if base != e {
                return Err(format!(
                    "{k} differs from your baseline. Refresh in a clean workspace."
                ));
            }
        } else {
            extra.insert(k, e)?;
        }
    }
    h.extend_context(&extra)
}

pub(super) struct Download {
    keys: BTreeSet<Key>,
    rx: Receiver<R<Graph>>,
}
impl Download {
    pub(super) fn start(keys: BTreeSet<Key>, ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let request = keys.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fetch(&request));
            ctx.request_repaint();
        });
        Self { keys, rx }
    }
    pub(super) fn poll(&self, app: &mut App) -> Option<R<usize>> {
        match self.rx.try_recv() {
            Ok(result) => {
                Some(result.and_then(|g| install(&mut app.history, app.pole, &self.keys, g)))
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(Err("Member download interrupted".into())),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Graph {
        osm_io::read_osm(r#"<osm version="0.6"><node id="1" version="1" lat="-89.999" lon="1"/><node id="2" version="3" lat="-89.999" lon="2"/><way id="4" version="2"><nd ref="1"/><nd ref="2"/></way><relation id="4" version="1"><member type="way" ref="4" role=""/><tag k="type" v="site"/></relation></osm>"#).unwrap()
    }
    #[test]
    fn missing_descendants_merge_across_undo_and_redo_without_touching_local_edits() {
        let mut b = fixture();
        b.erase(Key::way(4));
        b.erase(Key::node(2));
        let keys = missing(&b, &b.relations[&4].members);
        assert_eq!(keys, BTreeSet::from([Key::way(4)]));
        assert!(query(&keys).unwrap().contains("way(id:4);"));
        assert!(query(&BTreeSet::from([Key::node(-1)])).is_err());
        let mut h = History::new(b.clone(), b);
        for name in ["first", "second"] {
            h.transaction("name", Pole::South, |g| {
                g.set_tags(Key::node(1), Tags::from([("name".into(), name.into())]))
            })
            .unwrap();
        }
        h.undo();
        assert_eq!(install(&mut h, Pole::South, &keys, fixture()).unwrap(), 2);
        assert_eq!(h.graph.nodes[&1].tags["name"], "first");
        assert_eq!(h.graph.changed(&h.baseline), BTreeSet::from([Key::node(1)]));
        h.redo();
        assert_eq!(h.graph.nodes[&1].tags["name"], "second");
        assert_eq!(h.graph.ways[&4].refs, [1, 2]);
        h.undo();
        h.undo();
        assert_eq!(h.graph, h.baseline);
        assert!(missing(&h.graph, &h.graph.relations[&4].members).is_empty());
    }
    #[test]
    fn stale_or_incomplete_download_cannot_partially_change_project() {
        let mut before = fixture();
        before.erase(Key::way(4));
        before.erase(Key::node(2));
        let mut h = History::new(before.clone(), before.clone());
        {
            let mut part = fixture();
            part.nodes.get_mut(&1).unwrap().version = Some(11);
            let keys = BTreeSet::from([Key::way(4)]);
            assert!(install(&mut h, Pole::South, &keys, part.clone()).is_err());
            part.nodes.get_mut(&1).unwrap().version = Some(1);
            part.erase(Key::node(2));
            assert!(install(&mut h, Pole::South, &keys, part).is_err());
            assert_eq!(h.baseline, before);
            assert_eq!(h.graph, before);
        }
    }
}
