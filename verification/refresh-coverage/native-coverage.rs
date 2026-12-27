use std::collections::BTreeMap;
#[derive(Clone)] struct Node { ll:[f64;2], v:Option<u32> }
impl Node { fn version(&self)->Option<u32>{self.v} }
#[derive(Clone)] struct Graph{nodes:BTreeMap<i64, Node>}
impl Graph{fn keys(&self)->Vec<i64>{self.nodes.keys().copied().collect()} fn entity(&self,id:i64)->Option<&Node>{self.nodes.get(&id)}}
struct History{graph:Graph}
#[derive(Clone,Copy)] enum Pole{South,North}
struct Extract{inner_cap:bool,coverage_min_abs_lat:f64,graph:Graph}
fn configured_cap_min_abs_lat(p: Pole) -> f64 {
    match p {
        Pole::South => 89.10,
        Pole::North => 89.98,
    }
}
fn covers_configured_cap(p: Pole, min_abs_lat: f64) -> bool {
    min_abs_lat.is_finite() && (0.0..=configured_cap_min_abs_lat(p)).contains(&min_abs_lat)
}
struct App{history:History,pole:Pole,safe:bool}
impl App{fn safe_to_update(&self)->bool{self.safe}
    fn prior(&self, data: &Extract) -> bool {
        self.safe_to_update()
            && (!data.inner_cap
                || self
                    .history
                    .graph
                    .nodes
                    .values()
                    .all(|n| n.ll[0].abs() >= 89.98))
            && self.history.graph.keys().into_iter().all(|k| {
                match (self.history.graph.entity(k), data.graph.entity(k)) {
                    (Some(old), Some(new)) => new.version() >= old.version(),
                    _ => true,
                }
            })
    }
    fn candidate(&self, data: &Extract) -> bool {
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
}
fn graph()->Graph{Graph{nodes:BTreeMap::from([(436012592, Node{ll:[-90.0000000, 0.0000000],v:Some(46)}),
(1593125746, Node{ll:[-89.9990959, -37.7024884],v:Some(1)}),
(1593164165, Node{ll:[-89.9918427, -16.8070131],v:Some(4)}),
(5249487917, Node{ll:[-89.9900000, -63.4532867],v:Some(3)}),
(5314074411, Node{ll:[-89.9980000, -139.2728000],v:Some(15)}),
(10588530429, Node{ll:[-90.0000000, 0.0000000],v:Some(2)})])}}
fn test(name:&str,a:&App,d:&Extract,stock:bool,fix:bool){assert_eq!(a.prior(d),stock,"stock {name}");assert_eq!(a.candidate(d),fix,"candidate {name}"); println!("{name}: stock={stock}, candidate={fix}");}
fn main(){
let mut a=App{history:History{graph:graph()},pole:Pole::South,safe:true};
let mut d=Extract{graph:graph(),inner_cap:true,coverage_min_abs_lat:89.98};
test("actual bundled inner",&a,&d,true,false);
d.graph.nodes.remove(&1593164165); test("omitted aerodrome inner",&a,&d,true,false);
d.inner_cap=false;d.coverage_min_abs_lat=89.10;test("full coverage deletion",&a,&d,true,true);
d.graph.nodes.get_mut(&436012592).unwrap().v=Some(45);test("older shared version",&a,&d,false,false);
d.graph=graph();a.safe=false;test("draft protected",&a,&d,false,false);a.safe=true;
a.pole=Pole::North;d.inner_cap=true;d.coverage_min_abs_lat=89.98; for n in a.history.graph.nodes.values_mut(){n.ll[0]=n.ll[0].abs();} for n in d.graph.nodes.values_mut(){n.ll[0]=n.ll[0].abs();} test("North exact extent",&a,&d,true,true);
a.pole=Pole::South; a.history.graph=graph(); a.history.graph.nodes.insert(990000001,Node{ll:[-89.5,0.0],v:Some(1)}); test("South old outer object",&a,&d,false,false);
}
