// Polar Mapper 3.6 • changed 2026-12-27 • LicenseRef-PolarMapper-Community-1.1 • see NOTICE
// The time belongs to the geometry source. Never infer survey, check or opening dates.
use super::*;
const SOURCE: &str = "source:geometry";
const DATE: &str = "source:geometry:date";

pub(super) struct Evidence {
    pub id: String,
    pub label: String,
    pub date: String,
    pub corners: [P;4],
    pub coverage: reference::Coverage,
}
impl Evidence {
    fn covers(&self, graph:&Graph, key:Key) -> bool {
        let inside = |id| graph.point(id,Pole::South).is_ok_and(|[x,y]| {
            let p=sub([x,y],self.corners[0]);
            let u=sub(self.corners[1],self.corners[0]);
            let v=sub(self.corners[3],self.corners[0]);
            let cross=|a:P,b:P|a[0]*b[1]-a[1]*b[0];
            let d=cross(u,v);
            let (s,t)=(cross(p,v)/d,cross(u,p)/d);
            let (w,h,mask)=&self.coverage;
            if !(0.0..1.0).contains(&s) || !(0.0..1.0).contains(&t) {return false}
            let i=(t*(*h as f64)) as usize * (*w as usize)+(s*(*w as f64)) as usize;
            mask.get(i).copied()==Some(true)
        });
        match key.kind {
            Kind::Node => inside(key.id),
            Kind::Way => graph.ways.get(&key.id).is_some_and(|w| !w.refs.is_empty() && w.refs.iter().copied().all(inside)),
            _ => false,
        }
    }
    fn conflict(&self,t:&Tags)->bool {
        t.get(SOURCE).is_some_and(|s|s!=&self.label) || t.get(DATE).is_some_and(|d|d!=&self.date)
    }
    fn fill(&self,t:&mut Tags) {
        t.insert(SOURCE.into(),self.label.clone());
        t.insert(DATE.into(),self.date.clone());
    }
    fn annotate(&self,before:&Graph,g:&mut Graph,sel:&BTreeSet<Key>,action:&str)->R<String> {
        let moved=|id:&Id| g.nodes.get(id).is_some_and(|n|before.nodes.get(id).is_some_and(|old|old.ll!=n.ll));
        let keys:Vec<_>=match action {
            "Draw way"=>g.ways.keys().filter(|i|!before.ways.contains_key(i)).map(|i|Key::way(*i)).collect(),
            "Add or reuse node"=>g.nodes.keys().filter(|i|!before.nodes.contains_key(i)&&g.parent_ways(**i).is_empty()).map(|i|Key::node(*i)).collect(),
            "Move selection"|"Transform selection"=>sel.iter().copied().filter(|k|match k.kind {
                Kind::Node=> moved(&k.id) && (!g.nodes[&k.id].tags.is_empty() || g.parent_ways(k.id).is_empty()),
                Kind::Way=>g.ways.get(&k.id).is_some_and(|w|w.refs.iter().all(moved)),
                _=>false,
            }).collect(),
            _=>vec![],
        };
        let mut skipped=0;
        for &k in &keys {
            let mut t=g.tags(k).ok_or("Missing geometry")?.clone();
            if !self.covers(g,k)||self.conflict(&t) { skipped+=1;continue }
            self.fill(&mut t);
            g.set_tags(k,t)?;
        }
        Ok(if skipped>0 {format!(" • {skipped} skipped (existing source/date or outside frame). Review Geometry source.")}
           else if !keys.is_empty() {format!(" • geometry source dated {}",self.date)}
           else {String::new()})
    }
}
impl App {
    fn evidence(&self)->Option<Evidence> {
        if self.view!=View::Photo || self.pole!=Pole::South || self.layers.iter().any(|l|l.raster.visible && l.raster.opacity>0.) {return None}
        let e=self.references.evidence()?;
        (self.visible_imagery()==[e.label.as_str()]).then_some(e)
    }
    pub(super) fn geometry_source_ui(&mut self,ui:&mut egui::Ui) {
        ui.separator();
        ui.strong("Geometry source");
        if let Some(e)=self.evidence() {
            ui.small(format!("{SOURCE}={}\n{DATE}={}",e.label,e.date));
            ui.small("Historical grid. Verify permission and position. The date describes the image only.");
            let mut armed=self.auto_geo.as_ref()==Some(&e.id);
            ui.checkbox(&mut armed,"Auto-tag new and moved features from this image")
                .on_hover_text("Only enable when tracing this frame. Existing conflicting values are preserved.");
            self.auto_geo=armed.then_some(e.id.clone());
            if self.selection.len()==1 {
                let k=*self.selection.first().unwrap();
                if e.covers(&self.history.graph,k) {
                    match parse_tags(&self.tags) {
                        Ok(mut t)=>{
                            let caption=if e.conflict(&t) {"Replace source and date in draft"} else {"Fill source and date in draft"};
                            if ui.button(caption).clicked() {
                                e.fill(&mut t);
                                self.tags=tags_text(&t);
                                self.tag_dirty=true;
                                self.invalidate();
                                self.status="Review and Apply tags to save this source date".into();
                            }
                        }
                        Err(_)=>{ui.small("Fix the tag draft first.");}
                    }
                } else {ui.small("Select a point or way inside this frame.");}
            }
        } else {
            self.auto_geo=None;
            ui.small("Show one dated DMS image alone to suggest geometry tags.");
        }
        ui.collapsing("Data rights and software licence",|ui|{
            ui.label(include_str!("../DATA-RIGHTS.txt"));
            ui.label("Polar Mapper 3.6 code • Polar Mapper Community License 1.1 • see LICENSE and NOTICE");
        });
    }
    pub(super) fn apply<T>(&mut self,name:&str,f:impl FnOnce(&mut Graph)->R<T>)->Option<T> {
        let shown=self.visible_imagery();
        let evidence=self.evidence().filter(|e| self.auto_geo.as_ref()==Some(&e.id));
        if evidence.is_none(){ self.auto_geo=None; }
        let selected=&self.selection;
        let mut note=String::new();
        let result=self.history.transaction_checked(name,self.pole,shown,|old,g|{
            let result=f(g)?;
            if let Some(e)=evidence {note=e.annotate(old,g,selected,name)?;}
            Ok(result)
        });
        match result {
            Ok(v)=>{
                if !note.is_empty() && !self.tag_dirty && !self.member_dirty { self.sync_inspector(); }
                self.status=format!("{name}{note}");
                self.invalidate();
                self.recover_save();
                Some(v)
            }
            Err(e)=>{self.status=format!("Edit rejected: {e}");None}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_source_date_is_atomic_and_survives_export() {
        let tmp=tempfile::tempdir().unwrap();
        let ctx=egui::Context::default();
        let mut app=App::from_context(&ctx);
        app.recovery=tmp.path().join("recovery.json");
        assert!(app.auto_geo.is_none());
        app.auto_geo=Some(app.evidence().unwrap().id);
        let id=app.apply("Add or reuse node",|g| g.add_node([210.,140.],Pole::South,Tags::from([
            ("name".into(),"Test station".into()),("start_date".into(),"1956".into())
        ]))).unwrap();
        let t=&app.history.graph.nodes[&id].tags;
        assert!(t[SOURCE].contains("#04440"));
        assert_eq!(t[DATE],"2016-10-26");
        assert_eq!(t["start_date"],"1956");
        assert!(!t.contains_key("survey:date")&&!t.contains_key("check_date"));
        let out=osm_io::export_with_imagery(&app.history.graph,&app.history.baseline,Pole::South,"NASA","Test feature",&app.history.imagery_used).unwrap();
        assert!(out.osc.contains(DATE) && out.edited.contains(DATE) && out.level0.contains(DATE));
        assert!(app.history.undo()&&!app.history.graph.nodes.contains_key(&id));
        assert!(app.history.redo()&&app.history.graph.nodes[&id].tags.contains_key(DATE));
        app.references.restore(&ctx,Some("DMS-gallery-2010-11-04"),Some(0.));
        assert!(app.evidence().is_none());
    }
    #[test]
    fn way_only_no_conflicts_or_incidental_edits() {
        let mut g=Graph::default();
        let e=Evidence{id:"a".into(),date:"2018-01-01".into(),label:"frame".into(),coverage:(1,1,vec![true].into()),corners:[[-100.,100.],[100.,100.],[100.,-100.],[-100.,-100.]]};
        let k=g.draw(&[Anchor::Free([10.,20.]),Anchor::Free([20.,20.])],false,Pole::South,Tags::new()).unwrap();
        let sel=BTreeSet::from([k]);
        let masked=Evidence{coverage:(1,1,vec![false].into()),label:e.label.clone(),date:e.date.clone(),id:e.id.clone(),corners:e.corners};
        assert!(!masked.covers(&g,k));
        e.annotate(&Graph::default(),&mut g,&sel,"Draw way").unwrap();
        assert_eq!(g.tags(k).unwrap()[DATE],e.date);
        assert!(g.nodes.values().all(|n|n.tags.is_empty()));
        let mut t=Tags::from([(DATE.into(),"1999".into())]);
        g.set_tags(k,t.clone()).unwrap();
        let old=g.clone();
        let ids=g.nodes.keys().copied().collect();
        g.move_nodes(&ids,Pole::South,|p|add(p,[5.,5.])).unwrap();
        assert!(e.annotate(&old,&mut g,&sel,"Move selection").unwrap().contains("skipped"));
        assert_eq!(g.tags(k).unwrap(),&t);
        t.clear();g.set_tags(k,t).unwrap();
        e.annotate(&old,&mut g,&sel,"Apply tags").unwrap();
        assert!(g.tags(k).unwrap().is_empty());
        e.annotate(&old,&mut g,&sel,"Transform selection").unwrap();
        assert_eq!(g.tags(k).unwrap()[DATE],e.date);
        g.move_nodes(&ids,Pole::South,|p|add(p,[500.,0.])).unwrap();
        assert!(!e.covers(&g,k));
    }
}
