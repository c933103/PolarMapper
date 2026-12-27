//! Native project persistence, imagery metadata, and v2 HTML project migration.
use crate::{geometry::*,model::*};
use serde::{Deserialize,Serialize};
use serde_json::Value;
use std::path::Path;
use base64::Engine;
#[derive(Debug,Clone,Serialize,Deserialize)]pub struct Raster{pub crs:String,pub bounds:[f64;4],pub date:String,pub source:String,pub license:String,pub data:String,#[serde(default)]pub files:Vec<Value>,#[serde(default)]pub test:bool,#[serde(default)]pub offset:P,#[serde(default)]pub offset_note:String,#[serde(default="one")]pub opacity:f32,#[serde(default="yes")]pub visible:bool}
fn one()->f32{1.}fn yes()->bool{true}
impl Raster {pub fn decode(&self,pole:Pole)->R<image::RgbaImage>{if self.crs!=pole.crs()||!self.bounds.iter().all(|v|v.is_finite()&&v.abs()<=LIMIT)||self.bounds[0]>=self.bounds[2]||self.bounds[1]>=self.bounds[3]||self.date.trim().is_empty()||self.source.trim().is_empty()||(!self.test&&self.license.trim().is_empty())||!finite(self.offset)||!self.opacity.is_finite(){return Err("Invalid or unlicensed raster metadata, or wrong CRS".into())}let b64=self.data.strip_prefix("data:image/png;base64,").or_else(||self.data.strip_prefix("data:image/jpeg;base64,")).ok_or("Expected PNG/JPEG data URI")?;if b64.len()>300_000_000{return Err("Raster package too large".into())}let bytes=base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e|e.to_string())?;let reader=image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format().map_err(|e|e.to_string())?;let(w,h)=reader.into_dimensions().map_err(|e|e.to_string())?;if w==0||h==0||u64::from(w)*u64::from(h)>60_000_000||w.max(h)>12000{return Err("Raster exceeds 60 megapixel / 12000px limits".into())}let im=image::load_from_memory(&bytes).map_err(|e|e.to_string())?.to_rgba8();let aspect=(w as f64/h as f64)/((self.bounds[2]-self.bounds[0])/(self.bounds[3]-self.bounds[1]));if (aspect-1.).abs()>0.015{return Err("Raster aspect ratio disagrees with projected bounds".into())}Ok(im)}}
#[derive(Debug,Clone,Serialize,Deserialize,Default)]
#[serde(default)]
pub struct Camera {
    // Clockwise angle of the zero meridian from screen up, in degrees.
    pub bearing:f64,
    pub offsets:std::collections::BTreeMap<String,P>,
    pub layers:Option<[bool;3]>,
    pub overlay:bool,
    pub operations:bool,
    pub plan_opacity:Option<f32>,
    pub carto_opacity:Option<f32>,
    pub contrast:bool,
}
impl Camera {
    pub fn valid(&self)->bool {
        self.bearing.is_finite() && self.offsets.len()<=256
        && self.offsets.values().all(|v|finite(*v)&&v.iter().all(|x|x.abs()<=LIMIT))
        && [self.plan_opacity,self.carto_opacity].into_iter().flatten().all(|a|(0.0..=1.0).contains(&a))
    }
}
#[derive(Debug,Clone,Serialize,Deserialize)]pub struct Project{#[serde(default)]pub camera:Camera,pub version:u32,#[serde(default)]pub imagery_used:String,#[serde(default)]pub snapshot:Option<String>,#[serde(default)]pub reference_id:Option<String>,#[serde(default)]pub image_registration:Option<String>,#[serde(default)]pub reference_opacity:Option<f32>,pub pole:Pole,pub graph:Graph,pub baseline:Graph,#[serde(default)]pub rasters:Vec<Raster>,#[serde(default)]pub source:String,#[serde(default)]pub comment:String,#[serde(default)]pub center:P,#[serde(default="default_zoom")]pub zoom:f64}
fn default_zoom()->f64{0.18}
impl Default for Project{fn default()->Self{Self{camera:Camera::default(),version:3,imagery_used:String::new(),snapshot:None,reference_id:None,image_registration:None,reference_opacity:None,pole:Pole::South,graph:Graph::default(),baseline:Graph::default(),rasters:vec![],source:String::new(),comment:String::new(),center:[0.,0.],zoom:default_zoom()}}}
fn read_id(s:&str)->R<Id>{let id=s.parse::<Id>().map_err(|_|"Invalid v2 ID")?;if id==0||id==i64::MIN{return Err("Invalid v2 ID".into())}Ok(id)}
fn v2_graph(v:&Value,pole:Pole)->R<Graph>{let mut g=Graph::default();for (typ,kind) in [("nodes",Kind::Node),("ways",Kind::Way),("relations",Kind::Relation)]{for(s,o)in v.get(typ).and_then(Value::as_object).ok_or("Invalid v2 graph")?{if o.get("deleted").and_then(Value::as_bool)==Some(true){continue}let k=Key{kind,id:read_id(s)?};let version=o.get("version").and_then(Value::as_u64);let tags=serde_json::from_value::<Tags>(o.get("tags").cloned().unwrap_or_else(||serde_json::json!({}))).map_err(|e|e.to_string())?;let e=match kind{Kind::Node=>{let p:P=serde_json::from_value(o["p"].clone()).map_err(|e|e.to_string())?;let original:Option<P>=serde_json::from_value(o.get("ll").cloned().unwrap_or(Value::Null)).map_err(|e|e.to_string())?;let ll=if let Some(ll)=original{if dist(pole.project(ll)?,p)<1e-7{ll}else{pole.rounded(p)?}}else{pole.rounded(p)?};Entity::Node(Node{version,ll,tags})},Kind::Way=>{let refs=o["refs"].as_array().ok_or("Missing refs")?.iter().map(|x|read_id(x.as_str().ok_or("Invalid reference")?)).collect::<R<_>>()?;Entity::Way(Way{version,refs,tags})},Kind::Relation=>{let members=o["members"].as_array().ok_or("Missing members")?.iter().map(|m|Ok(Member{key:Key{kind:Kind::parse(m["type"].as_str().ok_or("Invalid member type")?)?,id:read_id(m["ref"].as_str().ok_or("Invalid member ID")?)?},role:m["role"].as_str().unwrap_or("").into()})).collect::<R<_>>()?;Entity::Relation(Relation{version,members,tags})}};g.insert(k,e)?;}}g.next=v["next"].as_i64().unwrap_or(-1).min(-1);Ok(g)}
pub fn parse_project(s:&str)->R<Project>{let v:Value=serde_json::from_str(s).map_err(|e|e.to_string())?;let p=match v["version"].as_u64(){Some(3)=>serde_json::from_value::<Project>(v).map_err(|e|e.to_string())?,Some(2)=>{let pole:Pole=serde_json::from_value(v["pole"].clone()).map_err(|e|e.to_string())?;let mut p=Project{pole,graph:v2_graph(&v["graph"],pole)?,baseline:v2_graph(&v["baseline"],pole)?,source:v["source"].as_str().unwrap_or("").into(),comment:v["comment"].as_str().unwrap_or("").into(),..Default::default()};if !v["imagery"].is_null(){let mut r:Raster=serde_json::from_value(v["imagery"].clone()).map_err(|e|e.to_string())?;r.offset=serde_json::from_value(v["offset"].clone()).unwrap_or([0.,0.]);r.offset_note=v["offsetNote"].as_str().unwrap_or("").into();p.rasters.push(r);}if let(Some(x),Some(y),Some(z))=(v["view"]["x"].as_f64(),v["view"]["y"].as_f64(),v["view"]["s"].as_f64()){p.center=[x,y];p.zoom=z;}p},_=>return Err("Open a v2 or v3 project; migrate v1 in the reference HTML first".into())};if !p.camera.valid()||!finite(p.center)||!p.zoom.is_finite()||p.zoom<=0.||p.zoom>1000.{return Err("Invalid saved viewport".into())}if p.baseline.keys().iter().any(|k|k.id<=0){return Err("Baseline contains local IDs".into())}validate_delta(&p.graph,&p.baseline,p.pole,false)?;for r in &p.rasters{r.decode(p.pole)?;}Ok(p)}
pub fn read(path:&Path)->R<Project>{parse_project(&std::fs::read_to_string(path).map_err(|e|e.to_string())?)}
/// Atomic on the same volume, with a retained previous copy and no overwriting of unrelated files.
pub fn save(path:&Path,p:&Project)->R<()>{let tmp=path.with_extension("tmp-polar");let bak=path.with_extension("bak-polar");let bytes=serde_json::to_vec(p).map_err(|e|e.to_string())?;use std::io::Write;let mut file=std::fs::File::create(&tmp).map_err(|e|e.to_string())?;file.write_all(&bytes).and_then(|_|file.sync_all()).map_err(|e|e.to_string())?;drop(file);if path.exists(){if bak.exists(){std::fs::remove_file(&bak).map_err(|e|e.to_string())?;}std::fs::rename(path,&bak).map_err(|e|e.to_string())?;}if let Err(e)=std::fs::rename(&tmp,path){if bak.exists()&&!path.exists(){let _=std::fs::rename(&bak,path);}return Err(e.to_string())}Ok(())}
