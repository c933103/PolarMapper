// Polar Mapper 3.6 • changed 2026-12-27 • LicenseRef-PolarMapper-Community-1.1 • see NOTICE
//! OSM entities are keyed by type + signed 64-bit ID. Ways and relations never own node coordinates.
//! Each edit is applied to a candidate graph, validated, then committed as a single transaction.
use crate::geometry::*;
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};
pub type Id=i64;
pub type Tags=BTreeMap<String,String>;
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord,Hash,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum Kind{Node,Way,Relation}
impl Kind { pub fn xml(self)->&'static str{match self{Self::Node=>"node",Self::Way=>"way",Self::Relation=>"relation"}} pub fn l0(self)->&'static str{match self{Self::Node=>"nd",Self::Way=>"wy",Self::Relation=>"rel"}} pub fn parse(s:&str)->R<Self>{match s{"node"=>Ok(Self::Node),"way"=>Ok(Self::Way),"relation"=>Ok(Self::Relation),_=>Err(format!("Unknown entity type {s}"))}} }
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord,Hash,Serialize,Deserialize)]
pub struct Key{pub kind:Kind,pub id:Id}
impl Key{pub fn node(id:Id)->Self{Self{kind:Kind::Node,id}} pub fn way(id:Id)->Self{Self{kind:Kind::Way,id}} pub fn rel(id:Id)->Self{Self{kind:Kind::Relation,id}}}
impl std::fmt::Display for Key{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{write!(f,"{} {}",self.kind.xml(),self.id)}}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
pub struct Node{pub version:Option<u64>,pub ll:P,pub tags:Tags}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
pub struct Way{pub version:Option<u64>,pub refs:Vec<Id>,pub tags:Tags}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
pub struct Member{pub key:Key,pub role:String}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
pub struct Relation{pub version:Option<u64>,pub members:Vec<Member>,pub tags:Tags}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(tag="kind",rename_all="lowercase")]
pub enum Entity{Node(Node),Way(Way),Relation(Relation)}
impl Entity{pub fn version(&self)->Option<u64>{match self{Self::Node(n)=>n.version,Self::Way(w)=>w.version,Self::Relation(r)=>r.version}} pub fn tags(&self)->&Tags{match self{Self::Node(n)=>&n.tags,Self::Way(w)=>&w.tags,Self::Relation(r)=>&r.tags}} pub fn deps(&self)->Vec<Key>{match self{Self::Node(_)=>vec![],Self::Way(w)=>w.refs.iter().map(|i|Key::node(*i)).collect(),Self::Relation(r)=>r.members.iter().map(|m|m.key).collect()}}}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
pub struct Graph{pub nodes:BTreeMap<Id,Node>,pub ways:BTreeMap<Id,Way>,pub relations:BTreeMap<Id,Relation>,pub next:Id}
impl Default for Graph{fn default()->Self{Self{nodes:BTreeMap::new(),ways:BTreeMap::new(),relations:BTreeMap::new(),next:-1}}}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]pub enum Change{Unchanged,Created,Modified,Deleted}
#[derive(Debug,Clone,Copy)]pub enum Anchor{Node(Id),Edge{a:Id,b:Id,p:P},Free(P)}
impl Graph{
    pub fn keys(&self)->BTreeSet<Key>{self.nodes.keys().map(|i|Key::node(*i)).chain(self.ways.keys().map(|i|Key::way(*i))).chain(self.relations.keys().map(|i|Key::rel(*i))).collect()}
    pub fn entity(&self,k:Key)->Option<Entity>{match k.kind{Kind::Node=>self.nodes.get(&k.id).cloned().map(Entity::Node),Kind::Way=>self.ways.get(&k.id).cloned().map(Entity::Way),Kind::Relation=>self.relations.get(&k.id).cloned().map(Entity::Relation)}}
    pub fn tags(&self,k:Key)->Option<&Tags>{match k.kind{Kind::Node=>self.nodes.get(&k.id).map(|n|&n.tags),Kind::Way=>self.ways.get(&k.id).map(|w|&w.tags),Kind::Relation=>self.relations.get(&k.id).map(|r|&r.tags)}}
    pub fn insert(&mut self,k:Key,e:Entity)->R<()>{match(k.kind,e){(Kind::Node,Entity::Node(n))=>{self.nodes.insert(k.id,n);},(Kind::Way,Entity::Way(w))=>{self.ways.insert(k.id,w);},(Kind::Relation,Entity::Relation(r))=>{self.relations.insert(k.id,r);},_=>return Err("Entity type mismatch".into())}Ok(())}
    pub fn erase(&mut self,k:Key){match k.kind{Kind::Node=>{self.nodes.remove(&k.id);},Kind::Way=>{self.ways.remove(&k.id);},Kind::Relation=>{self.relations.remove(&k.id);}}}
    pub fn change(&self,b:&Graph,k:Key)->Change{match(self.entity(k),b.entity(k)){(Some(a),Some(b))=>if a==b{Change::Unchanged}else{Change::Modified},(Some(_),None)=>Change::Created,(None,Some(_))=>Change::Deleted,(None,None)=>Change::Unchanged}}
    pub fn changed(&self,b:&Graph)->BTreeSet<Key>{self.keys().union(&b.keys()).copied().filter(|k|self.change(b,*k)!=Change::Unchanged).collect()}
    pub fn alloc(&mut self)->R<Id>{loop{let n=self.next;if n>=0{return Err("Invalid local ID counter".into());}self.next=n.checked_sub(1).ok_or("ID space exhausted")?;if !self.nodes.contains_key(&n)&&!self.ways.contains_key(&n)&&!self.relations.contains_key(&n){return Ok(n)}}}
    pub fn parent_ways(&self,id:Id)->Vec<Id>{self.ways.iter().filter(|(_,w)|w.refs.contains(&id)).map(|(i,_)|*i).collect()}
    pub fn parent_relations(&self,k:Key)->Vec<Id>{self.relations.iter().filter(|(_,r)|r.members.iter().any(|m|m.key==k)).map(|(i,_)|*i).collect()}
    pub fn point(&self,id:Id,pole:Pole)->R<P>{pole.local(self.nodes.get(&id).ok_or_else(||format!("Missing node {id}"))?.ll)}
    pub fn points(&self,id:Id,pole:Pole)->R<Vec<P>>{self.ways.get(&id).ok_or("Missing way")?.refs.iter().map(|i|self.point(*i,pole)).collect()}
    pub fn editable(&self,k:Key)->R<()> {let e=self.entity(k).ok_or_else(||format!("Missing {k}"))?;if k.id>0&&e.version().unwrap_or(0)==0{return Err(format!("{k}: no original version. Import metadata-bearing OSM XML."));}Ok(())}
    pub fn set_tags(&mut self,k:Key,tags:Tags)->R<()>{self.editable(k)?;validate_tags(&tags)?;match k.kind{Kind::Node=>self.nodes.get_mut(&k.id).unwrap().tags=tags,Kind::Way=>self.ways.get_mut(&k.id).unwrap().tags=tags,Kind::Relation=>self.relations.get_mut(&k.id).unwrap().tags=tags}Ok(())}
    pub fn add_node(&mut self,p:P,pole:Pole,tags:Tags)->R<Id>{let ll=pole.rounded(p)?;validate_tags(&tags)?;let id=self.alloc()?;self.nodes.insert(id,Node{version:None,ll,tags});Ok(id)}
    pub fn anchor_point(&self,a:Anchor,pole:Pole)->R<P>{match a{Anchor::Node(id)=>self.point(id,pole),Anchor::Edge{p,..}|Anchor::Free(p)=>Ok(p)}}
    /// All occurrences of a shared edge, including reversed occurrences, are updated atomically.
    pub fn resolve(&mut self,anchors:&[Anchor],pole:Pole)->R<Vec<Id>>{
        let mut out=vec![0;anchors.len()];let mut edges:BTreeMap<(Id,Id),Vec<(usize,P)>>=BTreeMap::new();
        for(i,a)in anchors.iter().enumerate(){match *a{Anchor::Node(id)=>{self.point(id,pole)?;out[i]=id},Anchor::Free(p)=>out[i]=self.add_node(p,pole,Tags::new())?,Anchor::Edge{a,b,p}=>{edges.entry((a.min(b),a.max(b))).or_default().push((i,p));}}}
        for((a,b),items)in edges{let(pa,pb)=(self.point(a,pole)?,self.point(b,pole)?);let mut inserts=vec![];let mut last:Option<(P,Id)>=None;let mut positions:Vec<_>=items.into_iter().map(|(i,p)|{let(q,t,_)=segment(p,pa,pb);(i,q,t)}).collect();positions.sort_by(|x,y|x.2.total_cmp(&y.2));
            for(i,q,t)in positions{if t<1e-6{out[i]=a;continue}if t>1.-1e-6{out[i]=b;continue}if let Some((p,id))=last{if dist(p,q)<0.005{out[i]=id;continue}}let id=self.add_node(q,pole,Tags::new())?;out[i]=id;inserts.push(id);last=Some((q,id));}
            if inserts.is_empty(){continue}let parents:Vec<_>=self.ways.iter().filter(|(_,w)|w.refs.windows(2).any(|v|v==[a,b]||v==[b,a])).map(|(id,_)|*id).collect();if parents.is_empty(){return Err("Selected edge no longer exists".into())}
            for id in parents{self.editable(Key::way(id))?;let w=self.ways.get_mut(&id).unwrap();let mut refs=vec![w.refs[0]];for e in w.refs.windows(2){if e==[a,b]{refs.extend(inserts.iter().copied())}else if e==[b,a]{refs.extend(inserts.iter().rev().copied())}refs.push(e[1]);}w.refs=refs;}
        }Ok(out)
    }
    pub fn draw(&mut self,anchors:&[Anchor],closed:bool,pole:Pole,mut tags:Tags)->R<Key>{let mut refs=self.resolve(anchors,pole)?;refs.dedup();if closed{if refs.first()==refs.last(){refs.pop();}if refs.len()<3{return Err("Area needs three distinct corners".into())}refs.push(refs[0]);if tags.is_empty(){tags.insert("area".into(),"yes".into());}}if refs.len()<2{return Err("Way needs two vertices".into())}let id=self.alloc()?;self.ways.insert(id,Way{version:None,refs,tags});Ok(Key::way(id))}
    pub fn selected_nodes(&self,sel:&BTreeSet<Key>,pole:Pole)->R<BTreeSet<Id>>{let mut ids=BTreeSet::new();let mut queue:Vec<_>=sel.iter().copied().collect();let mut seen=BTreeSet::new();while let Some(k)=queue.pop(){if !seen.insert(k){continue}match self.entity(k).ok_or_else(||format!("Missing {k}"))?{Entity::Node(_)=>{self.point(k.id,pole)?;ids.insert(k.id);},e=>queue.extend(e.deps())}}Ok(ids)}
    pub fn move_nodes(&mut self,ids:&BTreeSet<Id>,pole:Pole,f:impl Fn(P)->P)->R<()>{for i in ids{self.editable(Key::node(*i))?;let p=self.point(*i,pole)?;let q=f(p);if dist(p,q)<1e-8{continue;}let ll=pole.rounded(q)?;self.nodes.get_mut(i).unwrap().ll=ll;}Ok(())}
    pub fn transform(&mut self,sel:&BTreeSet<Key>,pole:Pole,delta:P,theta:f64,scale:f64)->R<()>{if !scale.is_finite()||scale<=0.||!theta.is_finite()||!finite(delta){return Err("Invalid transform".into());}let ids=self.selected_nodes(sel,pole)?;if ids.is_empty(){return Err("Select geometry first".into())}let mut center=[0.,0.];for i in &ids{center=add(center,mul(self.point(*i,pole)?,1./ids.len() as f64));}self.move_nodes(&ids,pole,|p|add(add(center,mul(rot(sub(p,center),theta),scale)),delta))}
    pub fn delete(&mut self,k:Key)->R<()>{self.editable(k)?;if !self.parent_relations(k).is_empty(){return Err("Remove known relation membership first".into())}if k.kind==Kind::Node&&!self.parent_ways(k.id).is_empty(){return Err("Node is referenced by ways; disconnect or remove reference first".into())}let deps=self.entity(k).unwrap().deps();self.erase(k);for d in deps{if d.kind==Kind::Node&&d.id<0&&self.tags(d).is_some_and(|t|t.is_empty())&&self.parent_ways(d.id).is_empty()&&self.parent_relations(d).is_empty(){self.erase(d);}}Ok(())}
    /// Merge with explicit conflict checks, retain an existing identity when possible.
    pub fn merge_nodes(&mut self,a:Id,b:Id)->R<Key>{if a==b{return Err("Select two distinct nodes".into())}for i in [a,b]{let mut r=self.parent_relations(Key::node(i));for w in self.parent_ways(i){r.extend(self.parent_relations(Key::way(w)));}if r.iter().any(|id|self.relations[id].tags.get("type").is_some_and(|v|v=="restriction"||v.starts_with("restriction:"))){return Err("Merge near a turn restriction requires a full editor".into());}}let(na,nb)=(self.nodes.get(&a).ok_or("Missing node")?.clone(),self.nodes.get(&b).ok_or("Missing node")?.clone());let rank=|i:Id,n:&Node|(i<0,n.tags.is_empty(),i.unsigned_abs());let(s,d,mut tags,incoming)=if rank(a,&na)<=rank(b,&nb){(a,b,na.tags,nb.tags)}else{(b,a,nb.tags,na.tags)};for(k,v)in incoming{if tags.get(&k).is_some_and(|x|x!=&v){return Err(format!("Conflicting tag {k}; resolve before merging"))}tags.insert(k,v);}self.editable(Key::node(s))?;self.editable(Key::node(d))?;
        for id in self.parent_ways(d){self.editable(Key::way(id))?;let w=self.ways.get_mut(&id).unwrap();for r in &mut w.refs{if *r==d{*r=s}}w.refs.dedup();}
        for id in self.parent_relations(Key::node(d)){self.editable(Key::rel(id))?;let r=self.relations.get_mut(&id).unwrap();if r.tags.get("type").is_some_and(|t|t=="restriction"||t.starts_with("restriction:")){return Err("Merging restriction members is not supported".into())}let roles:BTreeSet<_>=r.members.iter().filter(|m|m.key==Key::node(s)||m.key==Key::node(d)).map(|m|m.role.clone()).collect();if roles.len()>1||r.members.iter().any(|m|m.key==Key::node(s)){return Err("Potential duplicate or conflicting relation membership".into())}for m in &mut r.members{if m.key==Key::node(d){m.key=Key::node(s);}}}
        self.nodes.get_mut(&s).unwrap().tags=tags;self.nodes.remove(&d);Ok(Key::node(s))}
    pub fn disconnect(&mut self,way:Id,node:Id)->R<Key>{self.editable(Key::way(way))?;if !self.parent_relations(Key::way(way)).is_empty(){return Err("Disconnecting relation-member ways is blocked".into())}if self.parent_ways(node).len()<2{return Err("Node is not shared by different ways".into())}let n=self.nodes.get(&node).ok_or("Missing node")?;let ll=n.ll;let id=self.alloc()?;let w=self.ways.get_mut(&way).ok_or("Missing way")?;if !w.refs.contains(&node){return Err("Node is not on selected way".into())}for r in &mut w.refs{if *r==node{*r=id;}}self.nodes.insert(id,Node{version:None,ll,tags:Tags::new()});Ok(Key::node(id))}
    pub(crate) fn split_geometry(&mut self,way:Id,node:Id)->R<Key>{self.editable(Key::way(way))?;let w=self.ways.get(&way).unwrap().clone();if closed(&w){return Err("Splitting closed ways requires a polygon-specific operation".into())}if w.tags.keys().any(|k|matches!(k.as_str(),"length"|"duration"|"capacity"|"step_count"|"distance")){return Err("Split would duplicate a way-wide quantity; edit in a full editor".into())}let hits:Vec<_>=w.refs.iter().enumerate().filter(|(_,i)|**i==node).map(|(j,_)|j).collect();if hits.len()!=1||hits[0]==0||hits[0]==w.refs.len()-1{return Err("Select a unique interior vertex".into())}let i=hits[0];let id=self.alloc()?;self.ways.get_mut(&way).unwrap().refs=w.refs[..=i].to_vec();self.ways.insert(id,Way{version:None,refs:w.refs[i..].to_vec(),tags:w.tags});Ok(Key::way(id))}
    pub(crate) fn join_geometry(&mut self,a:Id,b:Id)->R<Key>{if a==b{return Err("Select two ways".into())}for i in [a,b]{self.editable(Key::way(i))?;}let(wa,wb)=(self.ways[&a].clone(),self.ways[&b].clone());if closed(&wa)||closed(&wb)||wa.tags!=wb.tags{return Err("Join requires two open ways with identical tags".into())}let mut refs=if wa.refs.last()==wb.refs.first(){let mut r=wa.refs.clone();r.extend(wb.refs.iter().skip(1).copied());r}else if wb.refs.last()==wa.refs.first(){let mut r=wb.refs.clone();r.extend(wa.refs.iter().skip(1).copied());r}else{return Err("Ways must meet end-to-start; reverse safely first if appropriate".into())};refs.dedup();let(s,d)=if a>0&&(b<0||a<b){(a,b)}else{(b,a)};self.ways.get_mut(&s).unwrap().refs=refs;self.ways.remove(&d);Ok(Key::way(s))}
    /// Extend an open way at its selected endpoint without changing the existing identity.
    pub fn extend(&mut self,id:Id,anchors:&[Anchor],pole:Pole)->R<Key>{self.editable(Key::way(id))?;let w=self.ways.get(&id).ok_or("Missing way")?.clone();if closed(&w)||anchors.len()<2{return Err("Extension requires an open way and additional vertices".into())}if !self.parent_relations(Key::way(id)).is_empty(){return Err("Extending relation-member ways is blocked".into())}let endpoint=match anchors[0]{Anchor::Node(n)=>n,_=>return Err("Extension must start on an existing endpoint".into())};let at_end=w.refs.last()==Some(&endpoint);if !at_end&&w.refs.first()!=Some(&endpoint){return Err("Select an endpoint of the way".into())}let extra=self.resolve(&anchors[1..],pole)?;let refs=&mut self.ways.get_mut(&id).unwrap().refs;if at_end{refs.extend(extra);}else{let mut r:Vec<_>=extra.into_iter().rev().collect();r.append(refs);*refs=r;}refs.dedup();Ok(Key::way(id))}
    /// Straighten the intermediate nodes of an open way, preserving their order.
    pub fn straighten(&mut self,id:Id,pole:Pole)->R<()>{let w=self.ways.get(&id).ok_or("Missing way")?.clone();if closed(&w)||w.refs.len()<3{return Err("Straighten requires an open way with intermediate vertices".into())}let a=self.point(w.refs[0],pole)?;let b=self.point(*w.refs.last().unwrap(),pole)?;if dist(a,b)<0.05{return Err("Endpoints are too close".into())}let mut previous=0.;for n in &w.refs[1..w.refs.len()-1]{let (q,t,_)=segment(self.point(*n,pole)?,a,b);if t<=previous+1e-6||t>=1.-1e-6{return Err("Projection would reorder or collapse vertices".into())}self.editable(Key::node(*n))?;self.nodes.get_mut(n).unwrap().ll=pole.rounded(q)?;previous=t;}Ok(())}
    pub(crate) fn reverse_geometry(&mut self,id:Id)->R<()>{self.editable(Key::way(id))?;let w=self.ways.get_mut(&id).unwrap();if w.tags.iter().any(|(k,v)|k.contains("forward")||k.contains("backward")||k.contains("left")||k.contains("right")||k=="oneway"||k=="incline"||k=="direction"||k=="waterway"||k=="junction"||(k=="natural"&&v=="coastline")||(k=="barrier"&&v=="retaining_wall")){return Err("Directional tags require explicit semantic review in a full editor".into())}w.refs.reverse();Ok(())}
    pub fn square(&mut self,id:Id,pole:Pole)->R<()>{let w=self.ways.get(&id).ok_or("Missing way")?.clone();if !closed(&w)||w.refs.len()!=5{return Err("Orthogonalize currently requires exactly four corners".into())}let ids=&w.refs[..4];let p:Vec<_>=ids.iter().map(|i|self.point(*i,pole)).collect::<R<_>>()?;let q=square_four([p[0],p[1],p[2],p[3]])?;for(i,n)in ids.iter().enumerate(){self.editable(Key::node(*n))?;self.nodes.get_mut(n).unwrap().ll=pole.rounded(q[i])?;}Ok(())}
    pub fn set_relation(&mut self,id:Option<Id>,members:Vec<Member>,tags:Tags)->R<Key>{let id=if let Some(id)=id{self.editable(Key::rel(id))?;id}else{self.alloc()?};if members.is_empty(){return Err("Relation needs members".into())}if members.iter().any(|m|m.key==Key::rel(id)){return Err("Self-referencing relation".into())}let version=self.relations.get(&id).and_then(|r|r.version);self.relations.insert(id,Relation{version,members,tags});Ok(Key::rel(id))}
}
pub fn closed(w:&Way)->bool{w.refs.len()>1&&w.refs.first()==w.refs.last()}
/// Conservative subset of iD area classification; unknown tags require area=yes.
pub fn area(w:&Way)->bool{if w.tags.get("area").is_some_and(|x|x=="no"){return false}if w.tags.get("area").is_some_and(|x|x=="yes"){return true}if !closed(w){return false}w.tags.iter().any(|(k,v)|v!="no"&&match k.as_str(){"building"|"building:part"|"landuse"|"leisure"|"amenity"|"shop"|"office"|"tourism"|"craft"|"historic"|"military"=>true,"natural"=>!matches!(v.as_str(),"coastline"|"cliff"|"ridge"|"arete"|"tree_row"|"tree"),"aeroway"=>matches!(v.as_str(),"aerodrome"|"apron"|"terminal"|"helipad"|"hangar"),"highway"=>matches!(v.as_str(),"pedestrian"|"services"|"rest_area"|"platform"),"man_made"=>matches!(v.as_str(),"storage_tank"|"wastewater_plant"|"water_works"|"works"|"pier"),_=>false})}
pub fn validate_tags(t:&Tags)->R<()>{for(k,v)in t{if k.trim().is_empty()||v.trim().is_empty()||k.chars().count()>255||v.chars().count()>255||k.chars().any(char::is_control)||v.chars().any(char::is_control){return Err(format!("Invalid tag {k}"))}}Ok(())}
pub fn parse_tags(s:&str)->R<Tags>{let mut t=Tags::new();for l in s.lines().filter(|l|!l.trim().is_empty()){let(k,v)=l.split_once('=').ok_or("Tags must be key=value")?;if t.insert(k.trim().into(),v.trim().into()).is_some(){return Err(format!("Duplicate tag {k}"))}}validate_tags(&t)?;Ok(t)}
pub fn tags_text(t:&Tags)->String{t.iter().map(|(k,v)|format!("{k}={v}")).collect::<Vec<_>>().join("\n")}
fn validate_way(g:&Graph,id:Id,pole:Pole)->R<()>{let w=&g.ways[&id];if w.refs.len()<2||w.refs.len()>2000{return Err(format!("Way {id}: invalid node count"))}if w.refs.windows(2).any(|e|e[0]==e[1]){return Err(format!("Way {id}: repeated consecutive node"))}let p=g.points(id,pole)?;if p.windows(2).any(|q|dist(q[0],q[1])<0.0001){return Err(format!("Way {id}: coincident consecutive positions"))}if area(w){ring_valid(&p).map_err(|s|format!("Way {id}: {s}"))?;}Ok(())}
fn check_relation_graph(g:&Graph,id:Id)->R<()> {
    let mut active=BTreeSet::new();
    let mut done=BTreeSet::new();
    let mut stack=vec![(id,false)];
    while let Some((id,leaving))=stack.pop(){
        if leaving {active.remove(&id);done.insert(id);continue}
        if done.contains(&id){continue}
        if !active.insert(id){return Err("Cyclic relation references".into())}
        let r=g.relations.get(&id).ok_or("Missing relation")?;
        stack.push((id,true));
        for m in &r.members{
            if m.key.kind==Kind::Relation{stack.push((m.key.id,false))}
        }
    }
    Ok(())
}
fn validate_rel(g:&Graph,id:Id,pole:Pole)->R<()>{let r=&g.relations[&id];if r.members.is_empty(){return Err("Empty relation".into())}if !r.tags.contains_key("type"){return Err("Relation needs type=*".into())}for m in &r.members{if m.role.chars().any(char::is_control)||m.role.chars().count()>255{return Err("Invalid relation role".into())}if g.entity(m.key).is_none(){return Err(format!("Missing member {}",m.key))}}check_relation_graph(g,id)?;
if r.tags.get("type").is_some_and(|v|v=="multipolygon"){
    crate::surfaces::surfaces(g,r,pole)?;
}
Ok(())}
/// Check changes relative to imported baseline; untouched incomplete context does not prevent unrelated edits.
pub fn validate_delta(g:&Graph,b:&Graph,pole:Pole,for_export:bool)->R<()> {let changed=g.changed(b);let mut ways=BTreeSet::new();let mut rels=BTreeSet::new();for k in &changed{let k=*k;let old=b.entity(k);let cur=g.entity(k);if k.id==0||k.id>0&&old.is_none(){return Err(format!("Unrecognized existing ID {k}"))}if let Some(o)=old.as_ref(){if k.id>0&&o.version().unwrap_or(0)==0{return Err(format!("Missing version of {k}"))}}if let Some(e)=cur.as_ref(){if k.id>0&&old.as_ref().and_then(Entity::version)!=e.version()||k.id<0&&e.version().is_some(){return Err(format!("Version changed incorrectly: {k}"))}validate_tags(e.tags())?;match e{Entity::Node(n)=>{pole.local(n.ll)?;if for_export&&k.id<0&&n.tags.keys().all(|t|t=="source"||t.starts_with("source:"))&&g.parent_ways(k.id).is_empty()&&g.parent_relations(k).is_empty(){return Err(format!("Untagged standalone {k}"))}},Entity::Way(_)=>{ways.insert(k.id);if for_export&&k.id<0&&e.tags().keys().all(|t|t=="area"||t=="source"||t.starts_with("source:"))&&g.parent_relations(k).is_empty(){return Err(format!("New {k} needs a feature tag beyond area or source metadata"))}},Entity::Relation(_)=>{rels.insert(k.id);}}}else if !g.parent_relations(k).is_empty()||k.kind==Kind::Node&&!g.parent_ways(k.id).is_empty(){return Err(format!("Deleted {k} still referenced"))}if k.kind==Kind::Node{let moved=match(&old,&cur){(Some(Entity::Node(a)),Some(Entity::Node(b)))=>a.ll!=b.ll,_=>true};if moved{ways.extend(g.parent_ways(k.id));}}rels.extend(g.parent_relations(k));}
for w in ways{validate_way(g,w,pole)?;rels.extend(g.parent_relations(Key::way(w)));}for r in rels{validate_rel(g,r,pole).and_then(|_|crate::relation_checks::check(g,b,r)).map_err(|why|format!("Relation {r}: {why}"))?;}Ok(())}
#[derive(Clone,Debug)]pub struct History{pub baseline:Graph,pub graph:Graph,pub imagery_used:String,undo:Vec<(String,Graph,String)>,redo:Vec<(String,Graph,String)>}
impl History{pub fn new(baseline:Graph,graph:Graph)->Self{Self{baseline,graph,imagery_used:String::new(),undo:vec![],redo:vec![]}}pub fn transaction<T>(&mut self,name:&str,pole:Pole,f:impl FnOnce(&mut Graph)->R<T>)->R<T>{self.transaction_with_imagery(name,pole,Vec::new(),f)}
pub fn transaction_with_imagery<T>(&mut self,name:&str,pole:Pole,shown:Vec<String>,f:impl FnOnce(&mut Graph)->R<T>)->R<T>{self.transaction_checked(name,pole,shown,|_,g|f(g))}
pub fn transaction_checked<T>(&mut self,name:&str,pole:Pole,shown:Vec<String>,f:impl FnOnce(&Graph,&mut Graph)->R<T>)->R<T>{let mut candidate=self.graph.clone();let result=f(&self.graph,&mut candidate)?;validate_delta(&candidate,&self.baseline,pole,false)?;if candidate!=self.graph{self.undo.push((name.into(),std::mem::replace(&mut self.graph,candidate),self.imagery_used.clone()));if self.undo.len()>100{self.undo.remove(0);}self.redo.clear();self.record_imagery(shown);}Ok(result)}pub fn record_imagery(&mut self,names:Vec<String>){
 if self.graph==self.baseline{self.imagery_used.clear();return}
 self.include_imagery(names);
}
pub fn include_imagery(&mut self,names:Vec<String>){
 for name in names{
  let name=name.trim();
  if !name.is_empty()&&!self.imagery_used.split(';').any(|s|s.trim()==name){
    if !self.imagery_used.is_empty(){self.imagery_used.push(';')}
    self.imagery_used.push_str(name);
  }
 }
}pub fn undo(&mut self)->bool{if let Some((name,g,imagery))=self.undo.pop(){self.redo.push((name,std::mem::replace(&mut self.graph,g),std::mem::replace(&mut self.imagery_used,imagery)));true}else{false}}pub fn redo(&mut self)->bool{if let Some((name,g,imagery))=self.redo.pop(){self.undo.push((name,std::mem::replace(&mut self.graph,g),std::mem::replace(&mut self.imagery_used,imagery)));true}else{false}}}
impl History{ pub fn has_history(&self)->bool{!self.undo.is_empty()||!self.redo.is_empty()} }

// Background reference data belongs in every undo snapshot. No edit should
// make a downloaded object disappear or turn it into a local creation.
impl History {
    pub fn extend_context(&mut self, extra:&Graph)->R<usize>{
        let keys=extra.keys();
        if keys.iter().any(|&k| k.id<=0 || self.baseline.tags(k).is_some()
             || self.graph.tags(k).is_some() || self.undo.iter().chain(&self.redo).any(|(_,g,_)|g.tags(k).is_some())){
            return Err("Downloaded context overlaps an existing object".into())
        }
        if keys.len().saturating_mul(2+self.undo.len()+self.redo.len())>500000 {
            return Err("Too many objects for this undo history. Download a smaller selection.".into())
        }
        for g in [&mut self.baseline,&mut self.graph].into_iter().chain(self.undo.iter_mut().chain(&mut self.redo).map(|(_,g,_)|g)){
            g.nodes.extend(extra.nodes.clone());
            g.ways.extend(extra.ways.clone());
            g.relations.extend(extra.relations.clone());
        }
        Ok(keys.len())
    }
}
