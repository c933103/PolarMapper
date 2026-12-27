// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
//! One ring assembly for validation, drawing and picking. Never change member order.
use crate::{geometry::*, model::*};

#[derive(Debug)]
pub struct Surface {
    pub shell: Vec<P>,
    pub holes: Vec<Vec<P>>,
}
impl Surface {
    pub fn contains(&self, q: P) -> bool {
        inside(q, &self.shell) && !self.holes.iter().any(|h| inside(q, h))
    }
    pub fn triangles(&self) -> R<(Vec<P>, Vec<u32>)> {
        let mut pts = self.shell[..self.shell.len() - 1].to_vec();
        let mut cuts = vec![];
        for h in &self.holes {
            cuts.push(pts.len());
            pts.extend_from_slice(&h[..h.len() - 1]);
        }
        let xy = pts.iter().flatten().copied().collect::<Vec<_>>();
        let indices = earcutr::earcut(&xy, &cuts, 2).map_err(|_| "Cannot triangulate area")?;
        Ok((pts, indices.into_iter().map(|i| i as u32).collect()))
    }
}

pub fn surfaces(g: &Graph, r: &Relation, pole: Pole) -> R<Vec<Surface>> {
    let boundary = match r.tags.get("type").map(String::as_str) {
        Some("boundary") => true,
        Some("multipolygon") => false,
        _ => return Err("No polygon geometry".into()),
    };
    let mut parts = vec![];
    for m in &r.members {
        let role = match m.role.as_str() {
            "outer" => Some(false),
            "inner" => Some(true),
            "" => None,
            _ if boundary => continue,
            _ => return Err("Expected outer, inner or an empty ring role".into()),
        };
        if m.key.kind != Kind::Way {
            return Err("Ring member must be a way".into());
        }
        let w = g.ways.get(&m.key.id).ok_or("Missing ring way")?;
        if w.refs.len() < 2 {
            return Err("Empty ring way".into());
        }
        parts.push((w.refs.clone(), role));
    }
    if parts.is_empty() {
        return Err("No ring ways".into());
    }
    let mut rings = vec![];
    while let Some((mut ring, mut role)) = parts.pop() {
        while ring.first() != ring.last() {
            let end = ring.last().unwrap();
            let mut hits = parts
                .iter()
                .enumerate()
                .filter(|(_, (p, _))| p.first() == Some(end) || p.last() == Some(end));
            let i = hits.next().ok_or("Unclosed ring")?.0;
            if hits.next().is_some() {
                return Err("Ambiguous ring junction".into());
            }
            let (mut p, next) = parts.swap_remove(i);
            if role.is_some() && next.is_some() && role != next {
                return Err("Mixed roles within a ring".into());
            }
            role = role.or(next);
            if p.first() != Some(end) {
                p.reverse()
            }
            ring.extend(p.into_iter().skip(1));
        }
        let points = ring
            .into_iter()
            .map(|id| g.point(id, pole))
            .collect::<R<Vec<_>>>()?;
        ring_valid(&points)?;
        rings.push((points, role));
    }
    rings.sort_by(|a, b| signed_area(&b.0).abs().total_cmp(&signed_area(&a.0).abs()));
    // Only the nearest container owns a hole. A shell within a hole is an island.
    let mut owners: Vec<(bool, usize)> = vec![];
    let mut out: Vec<Surface> = vec![];
    for (i, (ps, role)) in rings.iter().enumerate() {
        let mut parent = None;
        for (j, (other, _)) in rings[..i].iter().enumerate() {
            if ps
                .windows(2)
                .any(|a| other.windows(2).any(|b| intersects(a[0], a[1], b[0], b[1])))
            {
                return Err("Intersecting or touching rings need manual review".into());
            }
            if inside(ps[0], other) {
                parent = Some(owners[j]);
            }
        }
        let inner = parent.is_some_and(|(hole, _)| !hole);
        if role.is_some_and(|v| v != inner) {
            return Err("Inner must be directly inside outer, and an island inside a hole".into());
        }
        if let Some((false, idx)) = parent {
            out[idx].holes.push(ps.clone());
            owners.push((true, idx));
        } else {
            owners.push((false, out.len()));
            out.push(Surface {
                shell: ps.clone(),
                holes: vec![],
            });
        }
    }
    Ok(out)
}
