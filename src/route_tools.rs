// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
//! Draft route operations work with row numbers, never a set of member IDs.
use super::*;
use polar_mapper::relation_checks::{one_way, route_advice};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Tools {
    choices: Option<Orders>,
    count: usize,
    first: usize,
    last: usize,
    gap: usize,
    focus: bool,
    pub jump: Option<usize>,
    pub insert: Option<usize>,
}
fn path(m: &Member) -> bool {
    m.key.kind == Kind::Way && matches!(m.role.as_str(), "" | "forward" | "backward")
}
fn dirs(w: &Way, role: &str, mode: &str) -> Vec<(Id, Id)> {
    let mut result = vec![];
    if w.refs.len() < 2 {
        return result;
    }
    let (a, b) = (w.refs[0], *w.refs.last().unwrap());
    let rule = one_way(&w.tags, mode);
    if role != "backward" && rule >= 0 {
        result.push((a, b))
    }
    if role != "forward" && rule <= 0 {
        result.push((b, a))
    }
    result
}
fn gaps(g: &Graph, rows: &[Member], mode: &str) -> Vec<(usize, usize)> {
    let mut prev = None;
    let mut exits = BTreeSet::new();
    let mut gaps = vec![];
    for (i, m) in rows.iter().enumerate() {
        if !path(m) {
            if m.key.kind == Kind::Relation && !m.role.starts_with("platform") {
                prev = None;
                exits.clear();
            }
            continue;
        }
        let Some(w) = g.ways.get(&m.key.id) else {
            gaps.push((prev.unwrap_or(i), i));
            prev = None;
            exits.clear();
            continue;
        };
        let d = dirs(w, &m.role, mode);
        let mut next = BTreeSet::new();
        if closed(w) && !d.is_empty() {
            if prev.is_none() || w.refs.iter().any(|n| exits.contains(n)) {
                next.extend(w.refs.iter().copied());
            }
        } else {
            next.extend(
                d.iter()
                    .filter_map(|(a, b)| (prev.is_none() || exits.contains(a)).then_some(*b)),
            );
        }
        if next.is_empty() {
            gaps.push((prev.unwrap_or(i), i));
            if closed(w) && !d.is_empty() {
                next.extend(w.refs.iter().copied())
            } else {
                next.extend(d.iter().map(|(_, b)| *b))
            }
        }
        prev = (!next.is_empty()).then_some(i);
        exits = next;
    }
    gaps
}
// Only sort an open, unbranched chain. Work in a copy so failed attempts
// leave every role, repeated occurrence and non-path row undisturbed.
fn sorted(g: &Graph, rows: &[Member], lo: usize, hi: usize, mode: &str) -> R<Vec<Member>> {
    let mut slots = vec![];
    let mut at = BTreeMap::<Id, Vec<usize>>::new();
    let mut edges = BTreeMap::new();
    for (i, m) in rows.iter().enumerate().take(hi + 1).skip(lo) {
        if m.role.starts_with("stop") || m.role.starts_with("platform") {
            continue;
        }
        if !path(m) {
            return Err(format!(
                "Select a range of path ways only. Check row {}.",
                i + 1
            ));
        }
        let w = g.ways.get(&m.key.id).ok_or("Download missing ways first")?;
        if w.refs.len() < 2 || closed(w) || w.refs.iter().any(|id| !g.nodes.contains_key(id)) {
            return Err("Sorting requires complete open ways".into());
        }
        let d = dirs(w, &m.role, mode);
        if d.is_empty() {
            return Err(format!("Check role and one-way tags on {}", m.key));
        }
        for n in [d[0].0, d[0].1] {
            at.entry(n).or_default().push(i)
        }
        edges.insert(i, d);
        slots.push(i);
    }
    if slots.len() < 2 {
        return Err("Select at least two path ways.".into());
    }
    let ends = at
        .iter()
        .filter(|(_, v)| v.len() == 1)
        .map(|(&n, _)| n)
        .collect::<Vec<_>>();
    if ends.len() != 2 || at.values().any(|v| v.len() > 2) {
        return Err("Branch, loop or gap. Select a shorter chain.".into());
    }
    let mut options = vec![];
    for mut node in ends {
        let mut used = BTreeSet::new();
        let mut candidate = rows.to_vec();
        let mut cost = 0;
        for &slot in &slots {
            let Some(&i) = at[&node].iter().find(|&&i| !used.contains(&i)) else {
                break;
            };
            let Some(&(_, other)) = edges[&i].iter().find(|&&(a, _)| a == node) else {
                break;
            };
            used.insert(i);
            node = other;
            candidate[slot] = rows[i].clone();
            cost += slot.abs_diff(i);
        }
        if used.len() == slots.len() {
            let breaks = gaps(g, &candidate, mode).len();
            options.push(((breaks, cost), candidate));
        }
    }
    options.sort_by_key(|(score, _)| *score);
    if options.len() == 2 && options[0].0 == options[1].0 {
        return Err(
            "Both directions fit. Place the intended first way first or set a travel role.".into(),
        );
    }
    options
        .into_iter()
        .next()
        .map(|(_, v)| v)
        .ok_or_else(|| "Check one-way restrictions, roles or disconnected segments.".into())
}
// Keep ambiguous orders as explicit alternatives, never commit a guessed route.
// Each path occurrence occupies its own slot, even on a return trip.
struct Orders {
    range: (usize, usize),
    original: Vec<Member>,
    slots: Vec<usize>,
    mode: String,
    orders: Vec<Vec<usize>>,
    truncated: bool,
}
impl Orders {
    fn apply(&self, order: &[usize]) -> Vec<Member> {
        let mut rows = self.original.clone();
        for (&to, &from) in self.slots.iter().zip(order) {
            rows[to] = self.original[from].clone()
        }
        rows
    }
    fn find(g: &Graph, rows: &[Member], lo: usize, hi: usize, mode: &str) -> R<Self> {
        let mut slots = vec![];
        let mut legs = vec![];
        for (i, m) in rows.iter().enumerate().take(hi + 1).skip(lo) {
            if m.role.starts_with("stop") || m.role.starts_with("platform") {
                continue;
            }
            if !path(m) {
                return Err(format!(
                    "Choose a range of way members. Check row {}.",
                    i + 1
                ));
            }
            let w = g.ways.get(&m.key.id).ok_or("Download missing ways first")?;
            if w.refs.len() < 2 || w.refs.iter().any(|n| !g.nodes.contains_key(n)) {
                return Err("Download complete geometry first".into());
            }
            let d = dirs(w, &m.role, mode);
            if d.is_empty() {
                return Err(format!("Direction conflicts with {}", m.key));
            }
            slots.push(i);
            legs.push((w, d));
        }
        if !(2..=96).contains(&slots.len()) {
            return Err(
                "Choose 2–96 path ways per search. Sort long simple chains with Sort chain.".into(),
            );
        }
        let mut out = Self {
            range: (lo + 1, hi + 1),
            original: rows.to_vec(),
            slots,
            mode: mode.into(),
            orders: vec![],
            truncated: false,
        };
        // A state holds all endpoints reachable for that exact order. Closed
        // ways can connect through intermediate nodes, including roundabouts.
        let mut stack = vec![(Vec::<usize>::new(), BTreeSet::<Id>::new())];
        let mut budget = 200_000usize;
        'search: while let Some((order, exits)) = stack.pop() {
            if order.len() == legs.len() {
                out.orders.push(order);
                if out.orders.len() == 32 {
                    out.truncated = !stack.is_empty();
                    break;
                }
                continue;
            }
            for (idx, (w, d)) in legs.iter().enumerate().rev() {
                if budget == 0 || stack.len() >= 2048 {
                    out.truncated = true;
                    break 'search;
                }
                budget -= 1;
                let slot = out.slots[idx];
                if order.contains(&slot) {
                    continue;
                }
                // Equal unplaced occurrences are indistinguishable in the XML.
                if out.slots[..idx]
                    .iter()
                    .any(|j| rows[*j] == rows[slot] && !order.contains(j))
                {
                    continue;
                }
                let next = if closed(w) {
                    if budget < w.refs.len() {
                        out.truncated = true;
                        break 'search;
                    }
                    budget -= w.refs.len();
                    if !order.is_empty() && !w.refs.iter().any(|n| exits.contains(n)) {
                        continue;
                    }
                    w.refs.iter().copied().collect::<BTreeSet<_>>()
                } else {
                    d.iter()
                        .filter_map(|(a, b)| (order.is_empty() || exits.contains(a)).then_some(*b))
                        .collect()
                };
                if next.is_empty() {
                    continue;
                }
                let mut path = order.clone();
                path.push(slot);
                stack.push((path, next));
            }
        }
        if out.orders.is_empty() {
            return Err(if out.truncated {
                "Search limit reached. Choose a shorter range."
            } else {
                "No connected order. Check missing ways, directions or separate service branches."
            }
            .into());
        }
        // Include neighbours when ranking but never reorder them.
        let mut options = std::mem::take(&mut out.orders);
        options.sort_by_cached_key(|o| {
            (
                gaps(g, &out.apply(o), mode).len(),
                o.iter()
                    .zip(&out.slots)
                    .map(|(a, b)| a.abs_diff(*b))
                    .sum::<usize>(),
            )
        });
        out.orders = options;
        Ok(out)
    }
}

fn bridges(g: &Graph, rows: &[Member], (left, right): (usize, usize), mode: &str) -> Vec<Id> {
    let mut out = vec![];
    if left == right {
        return out;
    }
    let (Some(a), Some(b)) = (
        g.ways.get(&rows[left].key.id),
        g.ways.get(&rows[right].key.id),
    ) else {
        return out;
    };
    let ends = dirs(a, &rows[left].role, mode);
    let starts = dirs(b, &rows[right].role, mode);
    let before = gaps(g, rows, mode).len();
    for (&id, w) in &g.ways {
        if closed(w) || w.refs.iter().any(|n| !g.nodes.contains_key(n)) {
            continue;
        }
        if !dirs(w, "", mode)
            .iter()
            .any(|(s, e)| ends.iter().any(|(_, n)| n == s) && starts.iter().any(|(n, _)| n == e))
        {
            continue;
        }
        let mut candidate = rows.to_vec();
        candidate.insert(
            right,
            Member {
                key: Key::way(id),
                role: String::new(),
            },
        );
        if gaps(g, &candidate, mode).len() < before {
            out.push(id);
        }
        if out.len() == 30 {
            break;
        }
    }
    out
}
fn preview(
    ui: &mut egui::Ui,
    g: &Graph,
    pole: Pole,
    rows: &[Member],
    focus: Option<(usize, usize)>,
) {
    let mut lines = vec![];
    let mut bounds = Rect::NOTHING;
    for (i, m) in rows.iter().enumerate() {
        let active = focus.is_some_and(|(a, b)| i == a || i == b);
        let keys = if m.key.kind == Kind::Relation {
            super::relation_ui::highlighted(g, &BTreeSet::from([m.key]))
        } else {
            BTreeSet::from([m.key])
        };
        for k in keys {
            let points = match k.kind {
                Kind::Node => g.point(k.id, pole).map(|q| vec![q]),
                Kind::Way => g.points(k.id, pole),
                _ => continue,
            };
            let Ok(ps) = points else { continue };
            let mut pts = vec![];
            for [x, y] in ps {
                let pt = Pos2::new(x as f32, -y as f32);
                pts.push(pt);
                if focus.is_none() || active {
                    bounds.extend_with(pt);
                }
            }
            lines.push((active, i, pts));
        }
    }
    if !bounds.is_finite() {
        ui.small("No loaded geometry in this view.");
        return;
    }
    let (response, p) =
        ui.allocate_painter(Vec2::new(ui.available_width(), 150.), egui::Sense::hover());
    let rect = response.rect;
    p.rect_filled(rect, 4., Color32::from_rgb(27, 39, 52));
    let scale = ((rect.width() - 42.) / bounds.width().max(1.))
        .min((rect.height() - 36.) / bounds.height().max(1.))
        .max(0.001);
    lines.sort_by_key(|(active, _, _)| *active);
    for (active, i, pts) in lines {
        let pts = pts
            .into_iter()
            .map(|pt| rect.center() + (pt - bounds.center()) * scale)
            .collect::<Vec<_>>();
        if pts.is_empty() {
            continue;
        }
        let color = if active {
            if Some(i) == focus.map(|v| v.0) {
                Color32::GOLD
            } else {
                Color32::LIGHT_RED
            }
        } else if pts.len() == 1 {
            Color32::LIGHT_GREEN
        } else {
            Color32::from_rgb(98, 184, 231)
        };
        if pts.len() == 1 {
            p.circle_filled(pts[0], 3.5, color);
        } else {
            p.add(Shape::line(
                pts.clone(),
                Stroke::new(if active { 3.5_f32 } else { 1.8_f32 }, color),
            ));
        }
        if active || focus.is_none() && rows.len() <= 18 {
            p.text(
                pts[pts.len() / 2],
                Align2::CENTER_BOTTOM,
                (i + 1).to_string(),
                FontId::monospace(12.),
                Color32::WHITE,
            );
        }
    }
}
impl Tools {
    pub fn range<'a>(&self, rows: &'a [Member]) -> &'a [Member] {
        let a = self.first.saturating_sub(1).min(rows.len());
        let b = self.last.clamp(a, rows.len());
        &rows[a..b]
    }
    pub fn zoom(&mut self, i: usize) {
        self.first = i + 1;
        self.last = i + 1;
        self.focus = false;
        self.jump = Some(i);
    }
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        g: &Graph,
        pole: Pole,
        rows: &mut Vec<Member>,
        tags: &Tags,
        error: &mut String,
    ) -> BTreeSet<usize> {
        let n = rows.len();
        if n == 0 {
            return BTreeSet::new();
        }
        let route = matches!(
            tags.get("type").map(String::as_str),
            Some("route" | "superroute")
        );
        let mode = tags.get("route").map(String::as_str).unwrap_or("");
        self.first = self.first.clamp(1, n);
        if self.last == 0 || (self.first == 1 && self.count == self.last) {
            self.last = n
        }
        self.count = n;
        self.last = self.last.clamp(self.first, n);
        ui.horizontal_wrapped(|ui|{
            ui.label("Rows");
            ui.add(egui::DragValue::new(&mut self.first).range(1..=n));
            ui.label("to");
            self.last=self.last.max(self.first);
            ui.add(egui::DragValue::new(&mut self.last).range(self.first..=n));
            ui.menu_button("By role",|ui|{
                let mut groups=BTreeMap::<&str,Vec<usize>>::new();
                for (i,m) in rows.iter().enumerate(){groups.entry(&m.role).or_default().push(i);}
                egui::ScrollArea::vertical().max_height(255.).show(ui,|ui|{
                    for (role,list) in groups{
                        ui.collapsing(format!("{} ({})",if role.is_empty(){"No role"}else{role},list.len()),|ui|{
                            for i in list{
                                if ui.button(format!("Row {} • {}",i+1,rows[i].key)).clicked(){self.zoom(i);ui.close_menu();}
                            }
                        });
                    }
                });
            });
            if ui.button("All").clicked(){self.first=1;self.last=n;}
            let (lo,hi)=(self.first-1,self.last-1);
            if route && ui.button("Sort chain").on_hover_text("Order connected open ways in this range. Stops and platforms stay in place.").clicked(){
                match sorted(g,rows,lo,hi,mode){
                    Ok(v)=>{*rows=v;error.clear();self.focus=false;self.jump=Some(lo);}
                    Err(e)=>*error=e,
                }
            }
            if route && ui.button("Find orders").on_hover_text("Compare loops, branches, roundabouts and repeated ways without changing the draft.").clicked(){
                match Orders::find(g,rows,lo,hi,mode){
                    Ok(c)=>{self.choices=Some(c);error.clear();}
                    Err(e)=>{self.choices=None;*error=e;}
                }
            }
            if ui.button("Reverse rows").on_hover_text("Reverse only the selected rows. Roles stay attached to their members.").clicked(){rows[lo..=hi].reverse();self.focus=false;}
            if ui.button("Insert before").clicked(){self.insert=Some(lo)}
            if ui.button("Insert after").clicked(){self.insert=Some(hi+1)}
            if ui.button("Zoom to row").clicked(){self.focus=false;self.jump=Some(lo);self.last=self.first;}
        });
        if self.choices.as_ref().is_some_and(|c| {
            !route || c.mode != mode || c.original != *rows || c.range != (self.first, self.last)
        }) {
            self.choices = None;
        }
        if let Some(c) = &self.choices {
            let mut done = false;
            ui.horizontal_wrapped(|ui| {
                ui.label("Connected orders • original row numbers");
                if c.truncated {
                    ui.label("Partial results. Narrow the range for more.");
                }
                if ui.button("Dismiss").clicked() {
                    done = true;
                }
            });
            egui::ScrollArea::vertical()
                .id_salt("route alternatives")
                .max_height(150.)
                .show(ui, |ui| {
                    for (i, order) in c.orders.iter().enumerate() {
                        let label = order
                            .iter()
                            .map(|n| (n + 1).to_string())
                            .collect::<Vec<_>>()
                            .join(" → ");
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(format!("Use {}", i + 1)).clicked() {
                                *rows = c.apply(order);
                                self.jump = Some(c.slots[0]);
                                self.focus = false;
                                done = true;
                            }
                            ui.label(label).on_hover_text(
                                order
                                    .iter()
                                    .map(|&j| {
                                        format!(
                                            "{} • {} {}",
                                            j + 1,
                                            c.original[j].key,
                                            c.original[j].role
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            );
                        });
                    }
                });
            if done {
                self.choices = None;
            }
        }
        let issues = if route { gaps(g, rows, mode) } else { vec![] };
        self.gap = self.gap.min(issues.len().saturating_sub(1));
        if issues.is_empty() {
            self.focus = false;
        }
        if route {
            let rel = Relation {
                version: None,
                tags: tags.clone(),
                members: rows.clone(),
            };
            ui.small(route_advice(g, &rel));
            if !issues.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Previous gap").clicked() {
                        self.gap = if self.focus {
                            (self.gap + issues.len() - 1) % issues.len()
                        } else {
                            issues.len() - 1
                        };
                        self.focus = true;
                        self.jump = Some(issues[self.gap].1)
                    }
                    if ui.button("Next gap").clicked() {
                        if self.focus {
                            self.gap = (self.gap + 1) % issues.len()
                        }
                        self.focus = true;
                        self.jump = Some(issues[self.gap].1)
                    }
                    let (a, b) = issues[self.gap];
                    ui.label(format!(
                        "Gap {} of {} • rows {} and {}",
                        self.gap + 1,
                        issues.len(),
                        a + 1,
                        b + 1
                    ));
                    if ui.button("Zoom to gap").clicked() {
                        self.focus = true;
                        self.jump = Some(b)
                    }
                    ui.menu_button("Connecting ways", |ui| {
                        ui.small("Check travel direction, access and service before adding.");
                        let candidates = bridges(g, rows, (a, b), mode);
                        if candidates.is_empty() {
                            ui.label("No single connecting way found.");
                        }
                        for id in candidates {
                            let tags = &g.ways[&id].tags;
                            let name = tags
                                .get("name")
                                .or_else(|| tags.get("ref"))
                                .map(String::as_str)
                                .unwrap_or("");
                            if ui.button(format!("Insert way {id} {name}")).clicked() {
                                rows.insert(
                                    b,
                                    Member {
                                        key: Key::way(id),
                                        role: String::new(),
                                    },
                                );
                                self.jump = Some(b);
                                self.focus = false;
                                ui.close_menu();
                            }
                        }
                    });
                });
            }
        }
        let focus = if self.focus {
            issues.get(self.gap).copied()
        } else if self.first == self.last {
            Some((self.first - 1, self.first - 1))
        } else {
            None
        };
        if route || focus.is_some() {
            if focus.is_some() && ui.button("Show whole relation").clicked() {
                self.focus = false;
                self.first = 1;
                self.last = rows.len();
            }
            preview(ui, g, pole, rows, focus);
        }
        issues.iter().map(|&(_, b)| b).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chain() -> Graph {
        osm_io::read_osm(
            r#"<osm version="0.6">
            <node id="1" lat="-89.999" lon="0" version="1"/>
            <node id="2" lat="-89.999" lon="10" version="1"/>
            <node id="3" lat="-89.999" lon="20" version="1"/>
            <node id="4" lat="-89.999" lon="30" version="1"/>
            <node id="5" lat="-89.999" lon="40" version="1"/>
            <way id="1" version="1"><nd ref="1"/><nd ref="2"/></way>
            <way id="2" version="1"><nd ref="2"/><nd ref="3"/></way>
            <way id="3" version="1"><nd ref="4"/><nd ref="3"/></way>
            <way id="4" version="1"><nd ref="4"/><nd ref="5"/></way>
        </osm>"#,
        )
        .unwrap()
    }
    #[test]
    fn sort_range_and_check_directed_gap_candidates() {
        let mut g = chain();
        let mut rows = parse_members("node 1 stop\nway 1 forward\nway 3 backward\nway 4").unwrap();
        assert_eq!(gaps(&g, &rows, "bus"), [(1, 2)]);
        assert_eq!(bridges(&g, &rows, (1, 2), "bus"), [2]);
        g.ways
            .get_mut(&2)
            .unwrap()
            .tags
            .insert("oneway".into(), "-1".into());
        assert!(bridges(&g, &rows, (1, 2), "bus").is_empty());
        g.ways.get_mut(&2).unwrap().tags.clear();
        rows.push(Member {
            key: Key::way(2),
            role: String::new(),
        });
        let fixed = sorted(&g, &rows, 2, 4, "bus").unwrap();
        assert_eq!(
            fixed,
            parse_members("node 1 stop\nway 1 forward\nway 2\nway 3 backward\nway 4").unwrap()
        );
        assert!(gaps(&g, &fixed, "bus").is_empty());
    }
    #[test]
    fn incomplete_closed_branched_or_ambiguous_sorts_do_not_guess() {
        let mut g = chain();
        for spec in [
            "way 1\nway 3",
            "way 1\nway 2\nway 2\nway 3",
            "way 1\nway 2\nway 2\nway 1",
            "way 1\nway 999",
        ] {
            let rows = parse_members(spec).unwrap();
            assert!(sorted(&g, &rows, 0, rows.len() - 1, "hiking").is_err());
        }
        g.nodes.remove(&2);
        let rows = parse_members("way 1\nway 2").unwrap();
        assert!(sorted(&g, &rows, 0, 1, "bus").is_err());
    }
    #[test]
    fn alternatives_preserve_stops_repeated_trips_loops_and_branches() {
        let mut g = chain();
        g.ways.insert(
            5,
            Way {
                version: Some(1),
                refs: vec![3, 1],
                tags: Tags::new(),
            },
        );
        g.ways.insert(
            6,
            Way {
                version: Some(1),
                refs: vec![2, 4, 3, 2],
                tags: Tags::new(),
            },
        );
        for s in [
            "way 1\nnode 1 stop\nway 5\nway 2",
            "way 2\nway 1\nway 1\nway 2",
            "way 1\nway 3\nway 2\nway 3\nway 5",
            "way 4\nway 1\nway 6",
        ] {
            let rows = parse_members(s).unwrap();
            let c = Orders::find(&g, &rows, 0, rows.len() - 1, "bus").unwrap();
            for order in &c.orders {
                let a = c.apply(order);
                assert!(gaps(&g, &a, "bus").is_empty());
                assert_eq!(
                    order.iter().copied().collect::<BTreeSet<_>>(),
                    c.slots.iter().copied().collect()
                );
                for (i, m) in rows.iter().enumerate() {
                    if !path(m) {
                        assert_eq!(m, &a[i])
                    }
                }
            }
        }
        let rows = parse_members("way 1 forward\nway 2 backward").unwrap();
        assert!(Orders::find(&g, &rows, 0, 1, "bus").is_err());
    }
    #[test]
    fn route_editor_preview_displays_complete_and_partial_paths() {
        let g = chain();
        let ctx = egui::Context::default();
        let mut tools = Tools::default();
        let mut rows = parse_members("way 1\nway 3\nway 4\nway 99").unwrap();
        let tags = parse_tags("type=route\nroute=bus").unwrap();
        let mut error = String::new();
        for focus in [false, true] {
            tools.focus = focus;
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let marks = tools.show(ui, &g, Pole::South, &mut rows, &tags, &mut error);
                    assert_eq!(marks, BTreeSet::from([1, 3]));
                });
            });
        }
        assert!(error.is_empty());
    }
}
