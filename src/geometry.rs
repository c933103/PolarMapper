//! WGS84 ellipsoidal polar stereographic variant B. Independent of UI and OSM I/O.
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;
pub type P = [f64; 2];
pub type R<T> = Result<T, String>;
pub const LIMIT: f64 = 100_000.0;
const A: f64 = 6_378_137.0;
const E2: f64 = 0.0066943799901413165;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Pole { #[default] South, North }
impl Pole {
    pub fn crs(self) -> &'static str { if self == Self::South { "EPSG:3031" } else { "EPSG:3413" } }
    pub fn name(self) -> &'static str { if self == Self::South { "South" } else { "North" } }
    fn params(self) -> (f64, f64, f64) {
        let (sign, lon, lat): (f64, f64, f64) = if self == Self::North { (1., -45., 70.) } else { (-1., 0., 71.) };
        let p = lat.to_radians();
        (sign, lon, A * p.cos() / (1. - E2*p.sin().powi(2)).sqrt() / t(p))
    }
    pub fn project(self, ll: P) -> R<P> {
        let [lat, lon] = ll; let (sg, l0, k) = self.params();
        if !lat.is_finite() || !lon.is_finite() || lat.abs()>90. || lon.abs()>180. || sg*lat <= 0. { return Err("Coordinate outside polar hemisphere".into()); }
        let r=k*t((sg*lat).to_radians()); let l=(lon-l0).to_radians();
        Ok([r*l.sin(), -sg*r*l.cos()])
    }
    pub fn inverse(self, p: P) -> R<P> {
        let (sg,l0,k)=self.params(); if !finite(p) { return Err("Nonfinite coordinate".into()); }
        let r=norm(p); if r<1e-9 { return Ok([sg*90.,0.]); }
        let v=r/k; let e=E2.sqrt(); let mut lat=PI/2.-2.*v.atan();
        for _ in 0..12 { lat=PI/2.-2.*(v*((1.-e*lat.sin())/(1.+e*lat.sin())).powf(e/2.)).atan(); }
        let lon=(p[0].atan2(-sg*p[1]).to_degrees()+l0+180.).rem_euclid(360.)-180.;
        Ok([sg*lat.to_degrees(),lon])
    }
    pub fn local(self, ll: P) -> R<P> { let p=self.project(ll)?; local(p)?; Ok(p) }
    pub fn rounded(self, p: P) -> R<P> {
        local(p)?; let mut ll=self.inverse(p)?; for q in &mut ll { *q=(*q*1e7).round()/1e7; }
        if ll[0].abs()==90. { ll[1]=0.; } else if ll[1]==180. { ll[1]=-180.; } Ok(ll)
    }
}
fn t(p:f64)->f64 { let e=E2.sqrt(); ((PI/2.-p)/2.).tan()/((1.-e*p.sin())/(1.+e*p.sin())).powf(e/2.) }
pub fn finite(p:P)->bool { p.iter().all(|v|v.is_finite()) }
pub fn local(p:P)->R<()> { if !finite(p)||norm(p)>LIMIT { Err("Outside 100 km polar editing domain".into()) } else { Ok(()) } }
pub fn add(a:P,b:P)->P{[a[0]+b[0],a[1]+b[1]]}
pub fn sub(a:P,b:P)->P{[a[0]-b[0],a[1]-b[1]]}
pub fn mul(a:P,k:f64)->P{[a[0]*k,a[1]*k]}
pub fn dot(a:P,b:P)->f64{a[0]*b[0]+a[1]*b[1]}
pub fn norm(a:P)->f64{a[0].hypot(a[1])}
pub fn dist(a:P,b:P)->f64{norm(sub(a,b))}
pub fn cross(a:P,b:P)->f64{a[0]*b[1]-a[1]*b[0]}
pub fn rot(a:P,theta:f64)->P{let(s,c)=theta.sin_cos();[c*a[0]-s*a[1],s*a[0]+c*a[1]]}
pub fn segment(p:P,a:P,b:P)->(P,f64,f64){let d=sub(b,a);let t=(dot(sub(p,a),d)/dot(d,d).max(1e-20)).clamp(0.,1.);let q=add(a,mul(d,t));(q,t,dist(p,q))}
pub fn inside(p:P,ring:&[P])->bool { let mut yes=false; for e in ring.windows(2) { let(a,b)=(e[0],e[1]); if (a[1]>p[1])!=(b[1]>p[1]) && p[0]<(b[0]-a[0])*(p[1]-a[1])/(b[1]-a[1])+a[0]{yes=!yes;} } yes }
pub fn signed_area(r:&[P])->f64{ if r.len()<3{return 0.;} let origin=r[0];r.windows(2).map(|e|cross(sub(e[0],origin),sub(e[1],origin))).sum::<f64>()/2. }
fn orient(a:P,b:P,c:P)->f64{cross(sub(b,a),sub(c,a))}
pub fn intersects(a:P,b:P,c:P,d:P)->bool {
    let u=orient(a,b,c);let v=orient(a,b,d);let w=orient(c,d,a);let z=orient(c,d,b);
    let on=|p:P,q:P,r:P| orient(p,q,r).abs()<1e-8 && segment(r,p,q).2<1e-7;
    (u*v<0. && w*z<0.)||on(a,b,c)||on(a,b,d)||on(c,d,a)||on(c,d,b)
}
pub fn ring_valid(r:&[P])->R<()> {
    if r.len()<4 || dist(r[0],*r.last().unwrap())>1e-6 || signed_area(r).abs()<0.02 {return Err("Degenerate or unclosed area".into());}
    let n=r.len()-1; for i in 0..n { for j in i+1..n { if j==i+1 || (i==0&&j==n-1){continue;} if intersects(r[i],r[i+1],r[j],r[j+1]){return Err("Self-intersecting area".into());} } } Ok(())
}
pub fn rectangle(a:P,b:P,c:P)->R<[P;4]> { let v=sub(b,a);let l=norm(v);if l<0.05{return Err("Rectangle baseline too short".into());}let n=[-v[1]/l,v[0]/l];let h=dot(sub(c,b),n);if h.abs()<0.05{return Err("Rectangle width too small".into());}let d=mul(n,h);Ok([a,b,add(b,d),add(a,d)]) }
/// Fit a four-corner ring to a rectangle, preserving vertex correspondence.
pub fn square_four(p:[P;4])->R<[P;4]>{
    let mut mean=[0.,0.];for v in p{mean=add(mean,mul(v,0.25));}
    let mut s=0.;let mut c=0.;for i in 0..4{let v=sub(p[(i+1)%4],p[i]);if norm(v)<0.05{return Err("Short edge".into());}let a=v[1].atan2(v[0])*4.;s+=a.sin();c+=a.cos();}if s.hypot(c)<0.1{return Err("Shape is too irregular to square safely".into());}let angle=s.atan2(c)/4.;let q=p.map(|v|rot(sub(v,mean),-angle));
    let mut lo=[f64::INFINITY;2];let mut hi=[f64::NEG_INFINITY;2];for v in q{for j in 0..2{lo[j]=lo[j].min(v[j]);hi[j]=hi[j].max(v[j]);}}
    let mut used=std::collections::BTreeSet::new();let mut out=[[0.,0.];4];for i in 0..4{let x=if q[i][0]>(lo[0]+hi[0])/2.{1}else{0};let y=if q[i][1]>(lo[1]+hi[1])/2.{1}else{0};if !used.insert((x,y)){return Err("Cannot match four distinct corners".into());}out[i]=add(mean,rot([if x==1{hi[0]}else{lo[0]},if y==1{hi[1]}else{lo[1]}],angle));} Ok(out)
}
/// Ground scale relative to grid scale at latitude (ellipsoid, conformal projection).
pub fn grid_scale(pole:Pole,ll:P)->f64 { let (_,_,k)=pole.params();let phi=ll[0].abs().to_radians();if phi>PI/2.-1e-8 {return k*(1.-E2).sqrt()/ (2.*A*((1.-E2.sqrt())/(1.+E2.sqrt())).powf(E2.sqrt()/2.));}let rho=k*t(phi);rho/(A*phi.cos()/(1.-E2*phi.sin().powi(2)).sqrt()) }
