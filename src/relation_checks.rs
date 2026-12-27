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
    let rules: Vec<_> = r
        .tags
        .iter()
        .filter(|(k, _)| k.as_str() == "restriction" || k.starts_with("restriction:"))
        .map(|(_, v)| v.split('@').next().unwrap().trim())
        .collect();
    if rules.is_empty() || rules.contains(&"") {
        return Err("Missing restriction rule".into());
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

fn route_advice(g: &Graph, r: &Relation) -> String {
    let mut possible = BTreeSet::new();
    for (idx, m) in r.members.iter().enumerate() {
        if matches!(
            m.role.as_str(),
            "stop"
                | "stop_entry_only"
                | "stop_exit_only"
                | "platform"
                | "platform_entry_only"
                | "platform_exit_only"
        ) {
            continue;
        }
        if m.key.kind != Kind::Way || !matches!(m.role.as_str(), "" | "forward" | "backward") {
            return format!(
                "Check member {} manually. Only simple way chains can be checked.",
                idx + 1
            );
        }
        let Ok([a, b]) = ends(g, m.key) else {
            return format!("Missing or incomplete {}", m.key);
        };
        if a == b {
            return format!("Review traversal of closed {} manually", m.key);
        }
        let mut next = BTreeSet::new();
        if m.role != "backward" && (possible.is_empty() || possible.contains(&a)) {
            next.insert(b);
        }
        if m.role != "forward" && (possible.is_empty() || possible.contains(&b)) {
            next.insert(a);
        }
        if next.is_empty() {
            return format!(
                "Possible route gap or reversed direction at member {} ({})",
                idx + 1,
                m.key
            );
        }
        possible = next;
    }
    if possible.is_empty() {
        "No way path found. Check route geometry manually.".into()
    } else {
        "Way endpoints connect. Verify stop order, mode and travel direction manually.".into()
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
            "route"=>route_advice(g,r),
            "route_master"|"superroute"=>"Review child routes, service variants and order manually.".into(),
            s if s=="restriction" || s.starts_with("restriction:")=>"Check actual permitted turns, direction, transport modes and conditions manually.".into(),
            _=>return None
        };
        Some(format!("Relation {id} • {message}"))
    }).collect()
}
