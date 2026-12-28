// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
//! Structural checks for edited relations. Network connectivity cannot prove
//! permitted transport modes, usable turn angles or the itinerary of a service.
use crate::{geometry::R, model::*};
use std::collections::BTreeSet;

fn ends(g: &Graph, key: Key) -> R<[Id; 2]> {
    if key.kind != Kind::Way {
        return Err(format!("Expected a way, found {key}"));
    }
    let way = g
        .ways
        .get(&key.id)
        .ok_or_else(|| format!("Missing {key}"))?;
    if way.refs.len() < 2 {
        return Err(format!("{key} needs at least two nodes"));
    }
    Ok([way.refs[0], *way.refs.last().unwrap()])
}

// Validate common OSM conditions without treating unknown local predicates as false.
fn condition_check(condition: &str) -> R<()> {
    let inner = condition.trim_matches(|c: char| c.is_whitespace() || matches!(c, '(' | ')'));
    for part in inner.split(';') {
        for term in part.split(" AND ").flat_map(|x| x.split(" OR ")) {
            let t = term.trim().trim_matches(|c| matches!(c, '(' | ')')).trim();
            if t.is_empty()
                || t == "OR"
                || t.starts_with("OR ")
                || t.ends_with(" OR")
                || t == "AND"
                || t.starts_with("AND ")
                || t.ends_with(" AND")
            {
                return Err("Missing condition between separators".into());
            }
            for (i, _) in t.match_indices(':') {
                let h = t[..i].bytes().rev().take_while(u8::is_ascii_digit).count();
                let m = t[i + 1..].bytes().take_while(u8::is_ascii_digit).count();
                if h == 0 || m == 0 {
                    continue;
                }
                let hour = t[i - h..i].parse::<u8>().unwrap_or(255);
                let minute = t[i + 1..i + 1 + m].parse::<u8>().unwrap_or(255);
                if h > 2 || m != 2 || hour > 48 || minute >= 60 || (hour == 48 && minute > 0) {
                    return Err(format!("Invalid clock time in {t}"));
                }
            }
            if let Some(i) = t.find(['<', '>', '=']) {
                let lhs = t[..i].trim();
                let rhs = t[i + 1..].strip_prefix('=').unwrap_or(&t[i + 1..]).trim();
                if lhs.is_empty() || rhs.is_empty() || rhs.starts_with(['<', '>', '=']) {
                    return Err(format!("Malformed comparison in {t}"));
                }
                if matches!(
                    lhs,
                    "weight"
                        | "length"
                        | "height"
                        | "width"
                        | "axleload"
                        | "maxweight"
                        | "maxheight"
                ) {
                    let numeric = rhs.split_whitespace().next().unwrap_or("");
                    let suffix = ["lbs", "kg", "cm", "mm", "ft", "lb", "t", "m"]
                        .iter()
                        .find_map(|unit| numeric.strip_suffix(unit))
                        .unwrap_or(numeric);
                    let n = suffix.parse::<f64>();
                    if !n.is_ok_and(|n| n.is_finite() && n >= 0.) {
                        return Err(format!("Expected a non-negative measurement in {t}"));
                    }
                }
            }
        }
    }
    Ok(())
}

// Only split outside parentheses. Opening-hours expressions may themselves
// include semicolons. This checks shape and cardinality, not legal meaning.
fn rules(tags: &Tags) -> R<Vec<&str>> {
    let mut rules = vec![];
    for (key, value) in tags {
        if key != "restriction" && !key.starts_with("restriction:") {
            continue;
        }
        if key.split(':').any(str::is_empty) {
            return Err(format!("Missing mode in {key}"));
        }
        if !key.ends_with(":conditional") {
            if value.contains('@') {
                return Err(format!("Use {key}:conditional for a condition"));
            }
            rules.push(value.trim());
            continue;
        }
        let mut start = 0;
        let mut depth = 0usize;
        for (i, c) in value
            .char_indices()
            .chain(std::iter::once((value.len(), ';')))
        {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth = depth
                        .checked_sub(1)
                        .ok_or("Unbalanced conditional parentheses")?
                }
                ';' if depth == 0 => {
                    let clause = &value[start..i];
                    let (rule, condition) = clause
                        .split_once('@')
                        .ok_or_else(|| format!("Expected a rule @ condition in {key}"))?;
                    let condition = condition.trim();
                    if rule.trim().is_empty()
                        || condition.contains('@')
                        || condition
                            .trim_matches(|c: char| {
                                c.is_whitespace() || matches!(c, '(' | ')' | ';')
                            })
                            .is_empty()
                    {
                        return Err(format!("Incomplete conditional rule in {key}"));
                    }
                    condition_check(condition)?;
                    rules.push(rule.trim());
                    start = i + 1;
                }
                _ => {}
            }
        }
        if depth != 0 {
            return Err("Unbalanced conditional parentheses".into());
        }
    }
    if rules.is_empty() || rules.contains(&"") {
        return Err("Missing restriction rule".into());
    }
    Ok(rules)
}

fn restriction(g: &Graph, r: &Relation) -> R<()> {
    let mut from = Vec::new();
    let mut to = Vec::new();
    let mut via = Vec::new();
    for m in &r.members {
        match m.role.as_str() {
            "from" => from.push(ends(g, m.key)?),
            "to" => to.push(ends(g, m.key)?),
            "via" => via.push(m.key),
            _ => {
                return Err(format!(
                    "Unsupported restriction role {:?}. Review in a specialist editor.",
                    m.role
                ))
            }
        }
    }
    let rules = rules(&r.tags)?;
    if r.tags
        .get("except")
        .is_some_and(|s| s.split(';').any(|v| v.trim().is_empty()))
    {
        return Err("Missing transport mode in except".into());
    }
    let mut seen = BTreeSet::new();
    for m in &r.members {
        if !seen.insert((&m.role, m.key)) {
            return Err(format!("Repeated {} member {}", m.role, m.key));
        }
    }
    if from.is_empty() || to.is_empty() || via.is_empty() {
        return Err("A restriction needs from, via and to members".into());
    }
    if from.len() > 1 && !rules.iter().all(|v| *v == "no_entry")
        || to.len() > 1 && !rules.iter().all(|v| *v == "no_exit")
    {
        return Err("Multiple from or to ways require no_entry or no_exit respectively".into());
    }
    // A via node must terminate every incident way. For a via-way chain,
    // carry both possible directions until only connected traversals remain.
    let mut candidates: BTreeSet<_> = from[0]
        .into_iter()
        .filter(|n| from.iter().all(|pair| pair.contains(n)))
        .collect();
    if via.len() == 1 && via[0].kind == Kind::Node {
        candidates.retain(|n| *n == via[0].id);
    } else {
        for key in via {
            if key.kind != Kind::Way {
                return Err("Use one via node or an ordered chain of via ways".into());
            }
            let [a, b] = ends(g, key)?;
            if a == b {
                return Err("Closed via ways need manual review in a specialist editor".into());
            }
            candidates = [(a, b), (b, a)]
                .into_iter()
                .filter_map(|(start, end)| candidates.contains(&start).then_some(end))
                .collect();
        }
    }
    if !candidates
        .iter()
        .any(|n| to.iter().all(|pair| pair.contains(n)))
    {
        return Err(
            "Disconnected turn restriction. Check shared endpoint IDs and via order.".into(),
        );
    }
    Ok(())
}

// Recheck when the relation or a member's way topology changes. Leave
// unrelated changes to imported data alone.
pub(crate) fn check(g: &Graph, base: &Graph, id: Id) -> R<()> {
    let r = &g.relations[&id];
    let changed = base.relations.get(&id) != Some(r)
        || r.members
            .iter()
            .any(|m| m.key.kind == Kind::Relation && g.tags(m.key) != base.tags(m.key))
        || r.members.iter().any(|m| {
            m.key.kind == Kind::Way
                && base.ways.get(&m.key.id).map(|w| &w.refs)
                    != g.ways.get(&m.key.id).map(|w| &w.refs)
        });
    if !changed {
        return Ok(());
    }
    match r.tags["type"].as_str() {
        s if s == "restriction" || s.starts_with("restriction:") => restriction(g, r),
        "route_master" => {
            if !r.tags.contains_key("route_master") {
                return Err("Missing route_master mode".into());
            }
            for m in &r.members {
                if m.key.kind != Kind::Relation
                    || !g.tags(m.key).is_some_and(|t| {
                        t.get("type").is_some_and(|v| v == "route")
                            && t.get("route") == r.tags.get("route_master")
                    })
                {
                    return Err(format!(
                        "Route master member {} must be a route of the same mode",
                        m.key
                    ));
                }
            }
            Ok(())
        }
        "route" if !r.tags.contains_key("route") => Err("A route needs route=*".into()),
        _ => Ok(()),
    }
}

#[derive(Default)]
struct Path {
    ways: Vec<(Key, i8)>,
    stops: Vec<Id>,
    warnings: BTreeSet<String>,
    visited: usize,
}
impl Path {
    fn collect(&mut self, g: &Graph, r: &Relation, rev: bool, depth: usize) -> R<()> {
        if depth > 64 {
            return Err("Route nesting exceeds the review limit".into());
        }
        let pt2 = r
            .tags
            .get("public_transport:version")
            .is_some_and(|v| v == "2");
        let mut path_seen = false;
        for m in &r.members {
            if matches!(
                m.role.as_str(),
                "stop"
                    | "stop_entry_only"
                    | "stop_exit_only"
                    | "platform"
                    | "platform_entry_only"
                    | "platform_exit_only"
            ) {
                if pt2 && path_seen {
                    self.warnings
                        .insert("PTv2 stop or platform after the way path".into());
                }
                if m.role.starts_with("stop") && m.key.kind != Kind::Node {
                    self.warnings
                        .insert(format!("Check stop {}. Expected a node", m.key));
                }
            } else if m.key.kind == Kind::Way {
                path_seen = true;
            }
        }
        for i in 0..r.members.len() {
            self.visited += 1;
            if self.visited > 100000 {
                return Err("Expanded route exceeds the review limit".into());
            }
            let m = &r.members[if rev { r.members.len() - 1 - i } else { i }];
            if matches!(
                m.role.as_str(),
                "stop" | "stop_entry_only" | "stop_exit_only"
            ) {
                if m.key.kind == Kind::Node && pt2 {
                    self.stops.push(m.key.id)
                }
                continue;
            }
            if matches!(
                m.role.as_str(),
                "platform" | "platform_entry_only" | "platform_exit_only"
            ) {
                continue;
            }
            let dir = match m.role.as_str() {
                "" => 0,
                "forward" => 1,
                "backward" => -1,
                _ => {
                    self.warnings
                        .insert(format!("Review role '{}' on {}", m.role, m.key));
                    continue;
                }
            };
            match m.key.kind {
                Kind::Way => self.ways.push((m.key, if rev { -dir } else { dir })),
                Kind::Relation => {
                    let sub = g
                        .relations
                        .get(&m.key.id)
                        .ok_or_else(|| format!("Missing {}", m.key))?;
                    if !matches!(
                        sub.tags.get("type").map(String::as_str),
                        Some("superroute" | "route")
                    ) {
                        return Err(format!("Check non-route child {}", m.key));
                    }
                    if r.tags.contains_key("route") && sub.tags.get("route") != r.tags.get("route")
                    {
                        self.warnings
                            .insert(format!("Check child route mode on {}", m.key));
                    }
                    self.collect(g, sub, rev ^ (dir == -1), depth + 1)?;
                }
                Kind::Node => {
                    self.warnings
                        .insert(format!("Check point member {}", m.key));
                }
            }
        }
        Ok(())
    }
}

pub fn one_way(t: &Tags, mode: &str) -> i8 {
    let specific = t.get(&format!("oneway:{mode}")).or_else(|| match mode {
        "bus" | "trolleybus" => t.get("oneway:psv"),
        "hiking" | "walking" => t.get("oneway:foot"),
        _ => None,
    });
    let road = matches!(
        mode,
        "bus" | "trolleybus" | "bicycle" | "road" | "motorcar" | "motorcycle" | "mtb"
    );
    let rule = specific.or_else(|| if road { t.get("oneway") } else { None });
    match rule.map(String::as_str) {
        Some("yes" | "true" | "1") => 1,
        Some("-1" | "reverse") => -1,
        None if road && t.get("junction").is_some_and(|v| v == "roundabout") => 1,
        _ => 0,
    }
}
pub fn route_advice(g: &Graph, r: &Relation) -> String {
    let mut path = Path::default();
    if let Err(e) = path.collect(g, r, false, 0) {
        return e;
    }
    let mode = r.tags.get("route").map(String::as_str).unwrap_or("");
    if mode.is_empty() && r.tags.get("type").is_some_and(|v| v == "superroute") {
        path.warnings
            .insert("Check the superroute mode. Missing route=*.".into());
    }
    // For each possible endpoint keep the longest stop prefix visited. Test
    // both orientations before deciding on the first way's travel direction.
    let mut possible = std::collections::BTreeMap::<Id, usize>::new();

    for (idx, &(key, role)) in path.ways.iter().enumerate() {
        let Ok([a, b]) = ends(g, key) else {
            return format!("Incomplete {key}");
        };
        let w = &g.ways[&key.id];
        let allowed = one_way(&w.tags, mode);
        let mut next = std::collections::BTreeMap::<Id, usize>::new();
        if a == b {
            // Follow each permitted arc from the previous exit. A stop on
            // the entry node was already counted on the preceding leg.
            let ring = &w.refs[..w.refs.len() - 1];
            let mut work = 0usize;
            for (i, &entry) in ring.iter().enumerate() {
                let Some(&prefix) = possible.get(&entry).or_else(|| (idx == 0).then_some(&0))
                else {
                    continue;
                };
                for dir in [1i8, -1] {
                    if role != 0 && role != dir || allowed != 0 && allowed != dir {
                        continue;
                    }
                    let mut count = prefix;
                    let mut j = i;
                    for step in 0..=ring.len() {
                        work += 1;
                        if work > 200_000 {
                            return format!("Check traversal manually at {key} (too many closed-way alternatives)");
                        }
                        let n = ring[j];
                        if (idx == 0 || step > 0) && path.stops.get(count) == Some(&n) {
                            count += 1
                        }
                        next.entry(n)
                            .and_modify(|old| *old = (*old).max(count))
                            .or_insert(count);
                        if path.stops.is_empty() && step + 1 == ring.len() {
                            break;
                        }
                        j = if dir == 1 {
                            (j + 1) % ring.len()
                        } else {
                            (j + ring.len() - 1) % ring.len()
                        };
                    }
                    if path.stops.is_empty() {
                        break;
                    }
                }
                if !next.is_empty() && path.stops.is_empty() {
                    break;
                }
            }
        } else {
            for (start, end, dir) in [(a, b, 1), (b, a, -1)] {
                if role != 0 && role != dir || allowed != 0 && allowed != dir {
                    continue;
                }
                let mut count = if idx == 0 {
                    0
                } else if let Some(&n) = possible.get(&start) {
                    n
                } else {
                    continue;
                };
                for j in usize::from(idx > 0)..w.refs.len() {
                    let node = w.refs[if dir == 1 { j } else { w.refs.len() - 1 - j }];
                    if path.stops.get(count) == Some(&node) {
                        count += 1
                    }
                }
                next.entry(end)
                    .and_modify(|n| *n = (*n).max(count))
                    .or_insert(count);
            }
        }
        if next.is_empty() {
            path.warnings.insert(format!(
                "Possible route gap or direction conflict at path way {} ({key})",
                idx + 1
            ));
            break;
        }
        possible = next;
    }
    if path.ways.is_empty() {
        path.warnings.insert("No way path found".into());
    }
    if let Some(stop) = path
        .stops
        .get(possible.values().copied().max().unwrap_or(0))
    {
        path.warnings.insert(format!(
            "Check PTv2 stop order or off-path stop node {stop}"
        ));
    }
    if path.warnings.is_empty() {
        "Path endpoints connect. Check service, access and platform pairing manually.".into()
    } else {
        path.warnings
            .into_iter()
            .take(8)
            .collect::<Vec<_>>()
            .join(" • ")
    }
}

pub fn review(g: &Graph, base: &Graph) -> Vec<String> {
    let mut affected = BTreeSet::new();
    let mut pending: Vec<_> = g.changed(base).into_iter().collect();
    let mut seen = BTreeSet::new();
    while let Some(k) = pending.pop() {
        if !seen.insert(k) {
            continue;
        }
        if k.kind == Kind::Relation {
            affected.insert(k.id);
        }
        if k.kind == Kind::Node {
            pending.extend(g.parent_ways(k.id).into_iter().map(Key::way));
        }
        pending.extend(g.parent_relations(k).into_iter().map(Key::rel));
    }
    affected.into_iter().filter_map(|id|{
        let r=g.relations.get(&id)?;
        let message=match r.tags.get("type")?.as_str(){
            "route"|"superroute"=>route_advice(g,r),
            "public_transport" if r.tags.get("public_transport").is_some_and(|v|v=="stop_area")=>{
                if r.members.iter().any(|m|m.role=="stop"&&m.key.kind!=Kind::Node){
                    "Check stop position roles. Expected a node for stop.".into()
                }else if !r.members.iter().any(|m|matches!(m.role.as_str(),"stop"|"platform")){
                    "Check stop area. No stop or platform roles found.".into()
                }else{"Review stop and platform grouping manually.".into()}
            },
            "boundary"=>"Check boundary coverage, admin centres, labels and subareas.".into(),
            "route_master"=>"Review child routes, service variants and order manually.".into(),
            s if s=="restriction" || s.starts_with("restriction:")=>"Check actual permitted turns, direction, transport modes and conditions manually.".into(),
            _=>return None
        };
        Some(format!("Relation {id} • {message}"))
    }).collect()
}
