// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
//! Rewrite every occurrence or leave the original graph untouched.
use crate::{geometry::R, model::*};
use std::collections::BTreeSet;

fn kind(r: &Relation) -> &str {
    r.tags.get("type").map(String::as_str).unwrap_or("")
}
fn is_turn(r: &Relation) -> bool {
    kind(r) == "restriction" || kind(r).starts_with("restriction:")
}
fn path(m: &Member) -> bool {
    m.key.kind == Kind::Way && matches!(m.role.as_str(), "" | "forward" | "backward")
}
fn area_member(r: &Relation, m: &Member) -> bool {
    matches!(kind(r), "boundary" | "multipolygon")
        && matches!(m.role.as_str(), "" | "inner" | "outer")
}
fn endpoints(g: &Graph, k: Key) -> R<[Id; 2]> {
    let w = g
        .ways
        .get(&k.id)
        .filter(|w| k.kind == Kind::Way && w.refs.len() >= 2)
        .ok_or_else(|| format!("Incomplete {k}"))?;
    Ok([w.refs[0], *w.refs.last().unwrap()])
}
fn touch(g: &Graph, other: &Member, ends: [Id; 2]) -> R<Option<bool>> {
    let ids = match other.key.kind {
        Kind::Node => [other.key.id; 2],
        Kind::Way => endpoints(g, other.key)?,
        Kind::Relation => return Err("Cannot infer a junction from a nested relation".into()),
    };
    Ok(match (ids.contains(&ends[0]), ids.contains(&ends[1])) {
        (true, false) => Some(false),
        (false, true) => Some(true),
        _ => None,
    })
}
fn split_order(g: &Graph, r: &Relation, i: usize) -> R<bool> {
    let m = &r.members[i];
    let ends = endpoints(g, m.key)?;
    if kind(r) == "route" {
        if !path(m) {
            return Err(format!("Unsupported route role '{}'", m.role));
        }
        if !m.role.is_empty() {
            return Ok(m.role == "backward");
        }
        let prev = r.members[..i].iter().rev().find(|v| path(v));
        let next = r.members[i + 1..].iter().find(|v| path(v));
        let a = prev.map(|k| touch(g, k, ends)).transpose()?.flatten();
        let b = next
            .map(|k| touch(g, k, ends))
            .transpose()?
            .flatten()
            .map(|v| !v);
        if a.is_some() && b.is_some() && a != b {
            return Err("Ambiguous route traversal at split".into());
        }
        if let Some(order) = a.or(b) {
            return Ok(order);
        }
        if prev.is_none()
            && next.is_none()
            && !r.members.iter().any(|v| v.key.kind == Kind::Relation)
        {
            return Ok(false);
        }
        return Err("Cannot infer route direction for this occurrence".into());
    }
    if is_turn(r) && m.role == "via" {
        let before = r.members[..i]
            .iter()
            .rev()
            .find(|m| m.role == "via")
            .or_else(|| r.members.iter().find(|m| m.role == "from"))
            .ok_or("Missing from way")?;
        return touch(g, before, ends)?.ok_or_else(|| "Ambiguous via-way order".into());
    }
    if area_member(r, m) || kind(r) == "site" {
        return Ok(false);
    }
    Err(format!(
        "No safe split rule for type={} role={}",
        kind(r),
        m.role
    ))
}
fn split_members(g: &Graph, r: &Relation, old: Key, new: Key) -> R<Vec<Member>> {
    let mut out = vec![];
    for (i, m) in r.members.iter().enumerate() {
        if m.key != old {
            out.push(m.clone());
            continue;
        }
        let second = Member {
            key: new,
            role: m.role.clone(),
        };
        if is_turn(r) && matches!(m.role.as_str(), "from" | "to") {
            let mut via = r.members.iter().filter(|v| v.role == "via");
            let side = if m.role == "from" {
                via.next()
            } else {
                via.next_back()
            }
            .ok_or("Missing via")?;
            match touch(g, side, endpoints(g, old)?)? {
                Some(true) => out.push(second),
                Some(false) => out.push(m.clone()),
                None => return Err("Ambiguous restriction junction".into()),
            }
        } else if split_order(g, r, i)? {
            out.extend([second, m.clone()]);
        } else {
            out.extend([m.clone(), second]);
        }
    }
    Ok(out)
}
fn joined(r: &Relation, first: Key, second: Key, keep: Key) -> R<Vec<Member>> {
    let pair = |k: Key| k == first || k == second;
    let mut out = vec![];
    let mut skip = BTreeSet::new();
    for (i, m) in r.members.iter().enumerate() {
        if skip.contains(&i) {
            continue;
        }
        if !pair(m.key) {
            out.push(m.clone());
            continue;
        }
        let ok = |v: &Member| pair(v.key) && v.key != m.key && v.role == m.role;
        let other = if area_member(r, m) || kind(r) == "site" {
            r.members
                .iter()
                .enumerate()
                .skip(i + 1)
                .find(|(n, v)| !skip.contains(n) && ok(v))
                .map(|(n, _)| n)
        } else if (kind(r) == "route" && path(m)) || (is_turn(r) && m.role == "via") {
            if (m.role == "forward" && m.key != first) || (m.role == "backward" && m.key != second)
            {
                return Err("Inconsistent route direction at join".into());
            }
            r.members.get(i + 1).filter(|v| ok(v)).map(|_| i + 1)
        } else {
            return Err("Unsupported role or relation type at join".into());
        };
        skip.insert(other.ok_or("Both ways must have matching, paired occurrences")?);
        out.push(Member {
            key: keep,
            role: m.role.clone(),
        });
    }
    Ok(out)
}
impl Graph {
    pub fn split(&mut self, way: Id, node: Id) -> R<Key> {
        let old = Key::way(way);
        let mut after = self.clone();
        let new = after.split_geometry(way, node)?;
        for id in self.parent_relations(old) {
            self.editable(Key::rel(id))?;
            let r = &self.relations[&id];
            let updated =
                split_members(self, r, old, new).map_err(|why| format!("Relation {id}: {why}"))?;
            after.relations.get_mut(&id).unwrap().members = updated;
        }
        *self = after;
        Ok(new)
    }
    pub fn join(&mut self, a: Id, b: Id) -> R<Key> {
        let mut after = self.clone();
        let keep = after.join_geometry(a, b)?;
        let parents: BTreeSet<_> = [a, b]
            .into_iter()
            .flat_map(|id| self.parent_relations(Key::way(id)))
            .collect();
        let (first, second) = if self.ways[&a].refs.last() == self.ways[&b].refs.first() {
            (a, b)
        } else {
            (b, a)
        };
        for id in parents {
            self.editable(Key::rel(id))?;
            let members = joined(
                &self.relations[&id],
                Key::way(first),
                Key::way(second),
                keep,
            )
            .map_err(|why| format!("Relation {id}: {why}"))?;
            after.relations.get_mut(&id).unwrap().members = members;
        }
        *self = after;
        Ok(keep)
    }
    pub fn reverse(&mut self, id: Id) -> R<()> {
        let key = Key::way(id);
        let mut after = self.clone();
        after.reverse_geometry(id)?;
        for parent in self.parent_relations(key) {
            let r = &self.relations[&parent];
            for (idx, m) in r.members.iter().enumerate().filter(|(_, m)| m.key == key) {
                if kind(r) == "route" && path(m) {
                    if m.role.is_empty() {
                        continue;
                    }
                    self.editable(Key::rel(parent))?;
                    after.relations.get_mut(&parent).unwrap().members[idx].role =
                        if m.role == "forward" {
                            "backward"
                        } else {
                            "forward"
                        }
                        .into();
                } else if !(area_member(r, m) || is_turn(r) || kind(r) == "site") {
                    return Err(format!("Relation {parent} has no safe reversal rule."));
                }
            }
        }
        *self = after;
        Ok(())
    }
}
