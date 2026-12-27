//! Clean OSM XML import; paired baseline XML / Level0L and JOSM XML export. No networking.
use crate::{geometry::*,model::*};
use quick_xml::{Reader,events::{Event,BytesStart}};
use std::collections::{BTreeMap,BTreeSet};
use std::fmt::Write;
fn attrs(e:&BytesStart<'_>,reader:&Reader<&[u8]>)->R<BTreeMap<String,String>>{let mut a=BTreeMap::new();for v in e.attributes(){let v=v.map_err(|e|e.to_string())?;let k=std::str::from_utf8(v.key.as_ref()).map_err(|e|e.to_string())?.to_owned();let val=v.decode_and_unescape_value(reader.decoder()).map_err(|e|e.to_string())?.into_owned();a.insert(k,val);}Ok(a)}
fn attr<'a>(a:&'a BTreeMap<String,String>,k:&str)->R<&'a str>{a.get(k).map(String::as_str).ok_or_else(||format!("Missing XML attribute {k}"))}
fn id(a:&BTreeMap<String,String>,k:&str)->R<Id>{let n=attr(a,k)?.parse::<Id>().map_err(|_|format!("Invalid ID in {k}"))?;if n<=0{return Err("Import a clean current extract with positive OSM IDs".into())}Ok(n)}
fn entity(a:&BTreeMap<String,String>,kind:Kind)->R<(Key,Entity)>{if a.contains_key("action")||a.get("visible").is_some_and(|v|v=="false"){return Err("Import a clean baseline, not a changes file".into())}let key=Key{kind,id:id(a,"id")?};let version=a.get("version").and_then(|x|x.parse::<u64>().ok()).filter(|n|*n>0);let tags=Tags::new();let e=match kind{Kind::Node=>{let lat=attr(a,"lat")?.parse::<f64>().map_err(|_|"Invalid latitude")?;let lon=attr(a,"lon")?.parse::<f64>().map_err(|_|"Invalid longitude")?;if !lat.is_finite()||!lon.is_finite()||lat.abs()>90.||lon.abs()>180.{return Err("Invalid WGS84 coordinates".into())}Entity::Node(Node{version,ll:[lat,lon],tags})},Kind::Way=>Entity::Way(Way{version,refs:vec![],tags}),Kind::Relation=>Entity::Relation(Relation{version,members:vec![],tags})};Ok((key,e))}
fn child(parent:&mut Entity,name:&str,a:&BTreeMap<String,String>)->R<()>{match name{"tag"=>{let k=attr(a,"k")?.to_owned();let v=attr(a,"v")?.to_owned();let tags=match parent{Entity::Node(n)=>&mut n.tags,Entity::Way(w)=>&mut w.tags,Entity::Relation(r)=>&mut r.tags};if tags.insert(k,v).is_some(){return Err("Duplicate imported tag".into())}},"nd"=>{if let Entity::Way(w)=parent{w.refs.push(id(a,"ref")?)}else{return Err("nd outside way".into())}},"member"=>{if let Entity::Relation(r)=parent{r.members.push(Member{key:Key{kind:Kind::parse(attr(a,"type")?)?,id:id(a,"ref")?},role:a.get("role").cloned().unwrap_or_default()})}else{return Err("member outside relation".into())}},_=>{}}Ok(())}
fn start(rd:&Reader<&[u8]>,e:&BytesStart<'_>,empty:bool,stack:&mut Vec<String>,current:&mut Option<(Key,Entity)>,root:&mut bool,g:&mut Graph)->R<()> {
 let name=std::str::from_utf8(e.name().as_ref()).map_err(|e|e.to_string())?.to_owned();
 let a=attrs(e,rd)?;
 if stack.is_empty(){if *root||name!="osm"{return Err("Expected one osm root element".into())}*root=true;}
 else if stack.len()==1 {if let Ok(kind)=Kind::parse(&name){let (k,o)=entity(&a,kind)?;if g.entity(k).is_some(){return Err(format!("Duplicate {k}"))}if empty{g.insert(k,o)?;}else{*current=Some((k,o));}}}
 else if stack.len()==2 {if let Some((_,o))=current.as_mut(){child(o,&name,&a)?;}}
 if !empty {stack.push(name);} Ok(())
}
pub fn read_osm(s:&str)->R<Graph>{
 let mut rd=Reader::from_str(s);rd.config_mut().trim_text(true);let mut graph=Graph::default();let mut stack:Vec<String>=vec![];let mut current:Option<(Key,Entity)>=None;let mut root=false;
 loop{match rd.read_event().map_err(|e|e.to_string())?{
 Event::Eof=>break,Event::DocType(_)=>return Err("XML DTD not accepted".into()),
 Event::Start(e)=>start(&rd,&e,false,&mut stack,&mut current,&mut root,&mut graph)?,
 Event::Empty(e)=>start(&rd,&e,true,&mut stack,&mut current,&mut root,&mut graph)?,
 Event::End(e)=>{let name=std::str::from_utf8(e.name().as_ref()).map_err(|e|e.to_string())?.to_owned();if stack.last()!=Some(&name){return Err("Unbalanced XML".into())}if stack.len()==2{if let Some((k,o))=current.take(){graph.insert(k,o)?;}}stack.pop();},_=>{}
 }}if !root||!stack.is_empty(){return Err("Incomplete OSM XML".into())}Ok(graph)
}
pub(crate) fn esc(s:&str)->String{s.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;").replace('"',"&quot;").replace('\'',"&apos;")}
fn xml_obj(out:&mut String,k:Key,e:&Entity,action:&str){ xml_obj_with_changeset(out,k,e,action,None) }
pub(crate) fn xml_obj_with_changeset(out:&mut String,k:Key,e:&Entity,action:&str,changeset:Option<u64>){let cs=changeset.map(|id|format!(" changeset=\"{id}\"")).unwrap_or_default();let typ=k.kind.xml();let version=e.version().map(|v|format!(" version=\"{v}\"")).unwrap_or_default();let a=if action.is_empty(){String::new()}else{format!(" action=\"{action}\"")};let ll=if let Entity::Node(n)=e{format!(" lat=\"{:.7}\" lon=\"{:.7}\"",n.ll[0],n.ll[1])}else{String::new()};let _=writeln!(out,"  <{typ} id=\"{}\"{version}{a}{cs}{ll}>",k.id);match e{Entity::Way(w)=>for i in &w.refs{let _=writeln!(out,"    <nd ref=\"{i}\"/>");},Entity::Relation(r)=>for m in &r.members{let _=writeln!(out,"    <member type=\"{}\" ref=\"{}\" role=\"{}\"/>",m.key.kind.xml(),m.key.id,esc(&m.role));},_=>{}}for(k,v)in e.tags(){let _=writeln!(out,"    <tag k=\"{}\" v=\"{}\"/>",esc(k),esc(v));}let _=writeln!(out,"  </{typ}>");}
fn header()->String{format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<osm version=\"0.6\" generator=\"{}\">\n",crate::changeset::EDITOR)}
fn l0_safe(s:&str)->bool{!s.contains(['\n','\r'])&&s.trim()==s}
// Shared by direct uploads and offline osmChange. Reverse for deletes.
pub(crate) fn ordered(g: &Graph, keys: &BTreeSet<Key>) -> R<Vec<Key>> {
    let mut done = BTreeSet::new();
    let mut out = vec![];
    while done.len() < keys.len() {
        let mut progress = false;
        for k in keys {
            if done.contains(k) {
                continue;
            }
            let e = g.entity(*k).ok_or_else(|| format!("Missing {k}"))?;
            if e.deps()
                .iter()
                .any(|d| keys.contains(d) && !done.contains(d))
            {
                continue;
            }
            done.insert(*k);
            out.push(*k);
            progress = true;
        }
        if !progress {
            return Err("Cyclic dependencies in create/delete operation; resolve first".into());
        }
    }
    Ok(out)
}
// Level0 v1.3 sorts creations by type and ascending numeric ID, ignoring
// the text order. Permute only temporary relation IDs in the Level0 text.
// Keep the graph, project, OSM XML and server IDs unchanged.
fn level0_ids(g: &Graph, changed: &BTreeSet<Key>) -> R<BTreeMap<Key, Key>> {
    let new: BTreeSet<_> = changed
        .iter()
        .copied()
        .filter(|k| k.kind == Kind::Relation && k.id < 0)
        .collect();
    let sorted = ordered(g, &new)?;
    Ok(sorted
        .into_iter()
        .zip(new)
        .filter(|(a, b)| a != b)
        .collect())
}

fn l0_obj(out: &mut String, k: Key, e: &Entity, deleted: bool, ids: &BTreeMap<Key, Key>) -> R<()> {
    let k = ids.get(&k).copied().unwrap_or(k);
    let version = e.version().map(|v| format!(".{v}")).unwrap_or_default();
    if deleted {
        let _ = writeln!(out, "-{} {}{version}\n", k.kind.xml(), k.id);
        return Ok(());
    }
    let ll = if let Entity::Node(n) = e {
        format!(": {:.7}, {:.7}", n.ll[0], n.ll[1])
    } else {
        String::new()
    };
    let _ = writeln!(out, "{} {}{version}{ll}", k.kind.xml(), k.id);
    for (k, v) in e.tags() {
        if !l0_safe(k) || !l0_safe(v) || k.contains('\\') {
            return Err(format!("Tag cannot be represented safely in Level0L: {k}"));
        }
        let _ = writeln!(out, "  {} = {v}", k.replace('=', "\\="));
    }
    match e {
        Entity::Way(w) => {
            for i in &w.refs {
                let _ = writeln!(out, "  nd {i}");
            }
        }
        Entity::Relation(r) => {
            for m in &r.members {
                if !l0_safe(&m.role) || m.role.contains(['=', '#']) {
                    return Err("Relation role cannot be safely serialized as Level0L".into());
                }
                let _ = writeln!(
                    out,
                    "  {} {}{}",
                    m.key.kind.l0(),
                    ids.get(&m.key).unwrap_or(&m.key).id,
                    if m.role.is_empty() {
                        String::new()
                    } else {
                        format!(" {}", m.role)
                    }
                );
            }
        }
        _ => {}
    }
    out.push('\n');
    Ok(())
}
#[derive(Debug)]
pub struct Exports {
    pub baseline: String,
    pub edited: String,
    pub level0: String,
    pub osc: String,
    pub counts: [usize; 3],
    pub changeset: String,
}
/// Include the full dependency closure from BOTH states. Never represent a deleted object by omission.
pub fn export(g: &Graph, b: &Graph, pole: Pole, source: &str, comment: &str) -> R<Exports> {
    export_with_imagery(g, b, pole, source, comment, "")
}
pub fn export_with_imagery(
    g: &Graph,
    b: &Graph,
    pole: Pole,
    source: &str,
    comment: &str,
    imagery: &str,
) -> R<Exports> {
    validate_delta(g, b, pole, true)?;
    let metadata = crate::changeset::Changeset::new(source, comment, imagery)?;
    let changed = g.changed(b);
    if changed.is_empty() {
        return Err("No edits to export".into());
    }
    let mut keys = BTreeSet::new();
    let mut pending: Vec<_> = changed.iter().copied().collect();
    while let Some(k) = pending.pop() {
        if !keys.insert(k) {
            continue;
        }
        for graph in [g, b] {
            if let Some(e) = graph.entity(k) {
                for d in e.deps() {
                    if graph.entity(d).is_none() {
                        return Err(format!("{k} is missing dependency {d}"));
                    }
                    pending.push(d);
                }
            }
        }
        if k.id > 0 {
            let o = b.entity(k).ok_or_else(|| format!("Missing original {k}"))?;
            if o.version().unwrap_or(0) == 0 {
                return Err(format!("Missing version for {k}"));
            }
        }
    }
    let mut baseline = header();
    let mut edited = header();
    let mut level0 = metadata.level0();
    let ids = level0_ids(g, &changed)?;
    for (old, new) in &ids {
        let _ = writeln!(level0, "# Temporary ID in project {old} -> Level0 {new}");
    }
    let mut counts = [0; 3];
    for k in &keys {
        if let Some(o) = b.entity(*k) {
            xml_obj(&mut baseline, *k, &o, "")
        }
        match g.change(b, *k) {
            Change::Deleted => {
                let o = b.entity(*k).unwrap();
                xml_obj(&mut edited, *k, &o, "delete");
                l0_obj(&mut level0, *k, &o, true, &ids)?;
                counts[2] += 1;
            }
            st => {
                let o = g.entity(*k).ok_or_else(|| format!("Missing {k}"))?;
                xml_obj(
                    &mut edited,
                    *k,
                    &o,
                    if st == Change::Modified { "modify" } else { "" },
                );
                l0_obj(&mut level0, *k, &o, false, &ids)?;
                match st {
                    Change::Created => counts[0] += 1,
                    Change::Modified => counts[1] += 1,
                    _ => {}
                }
            }
        }
    }
    baseline.push_str("</osm>\n");
    edited.push_str("</osm>\n");
    let mut osc=format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<osmChange version=\"0.6\" generator=\"{}\">\n",crate::changeset::EDITOR);
    for (st, tag) in [
        (Change::Created, "create"),
        (Change::Modified, "modify"),
        (Change::Deleted, "delete"),
    ] {
        let _ = writeln!(osc, "<{tag}>");
        let selected: BTreeSet<_> = changed
            .iter()
            .copied()
            .filter(|k| g.change(b, *k) == st)
            .collect();
        let graph = if st == Change::Deleted { b } else { g };
        let mut order = if st == Change::Modified {
            selected.into_iter().collect()
        } else {
            ordered(graph, &selected)?
        };
        if st == Change::Deleted {
            order.reverse();
        }
        for k in order {
            let e = if st == Change::Deleted {
                b.entity(k)
            } else {
                g.entity(k)
            }
            .unwrap();
            xml_obj(&mut osc, k, &e, "");
        }
        let _ = writeln!(osc, "</{tag}>");
    }
    osc.push_str("</osmChange>\n");
    Ok(Exports {
        changeset: metadata.xml(),
        baseline,
        edited,
        level0,
        osc,
        counts,
    })
}

/// Full positive-ID OSM extract for the local Carto renderer. No credentials or changeset text.
pub fn render_xml(g:&Graph)->String {
    let mut out=header();
    for key in g.keys(){xml_obj(&mut out,key,&g.entity(key).unwrap(),"");}
    out.push_str("</osm>\n");
    out
}
