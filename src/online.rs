// Polar Mapper 3.6 • changed 2026-12-27 • LicenseRef-PolarMapper-Community-1.1 • see NOTICE
//! Optional OSM networking. No webview, browser profile access, password handling,
//! background map downloads or automatic retries of writes. All network actions
//! are triggered explicitly by the UI. The companion browser is launched by URL only.
pub mod phone;
use crate::{geometry::{Pole,R}, model::*, osm_io, project::{self, Project}};
use argon2::Argon2;
use base64::{engine::general_purpose::{URL_SAFE_NO_PAD},Engine};
use chacha20poly1305::{aead::{Aead,KeyInit},XChaCha20Poly1305,XNonce};
use quick_xml::{Reader,events::Event};
use reqwest::blocking::Client;
use crate::network::{self,client,Reply as Response};
use serde::{Deserialize,Serialize};
use sha2::{Sha256,Digest};
use std::{collections::{BTreeMap,BTreeSet},fs,io::{Read,Write},net::{TcpListener,TcpStream},path::{Path,PathBuf},process::Command,sync::atomic::{AtomicBool,Ordering},thread,time::{Duration,Instant}};
use url::Url;
use zeroize::{Zeroize,Zeroizing};

pub const REDIRECT: &str = "http://127.0.0.1:38765/oauth/callback";
const SCOPES: &str = "read_prefs write_api";

const RESPONSE_LIMIT: usize = 16 * 1024 * 1024;
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum Server { Development, Production }
impl Server {
    pub fn name(self)->&'static str { match self { Self::Development=>"OSM development/test server",Self::Production=>"LIVE OpenStreetMap" } }
    pub fn site(self)->&'static str { match self { Self::Development=>"https://master.apis.dev.openstreetmap.org",Self::Production=>"https://www.openstreetmap.org" } }
    pub fn api(self)->&'static str { match self { Self::Development=>"https://master.apis.dev.openstreetmap.org/api/0.6",Self::Production=>"https://api.openstreetmap.org/api/0.6" } }
}
#[derive(Clone,Serialize,Deserialize)]
pub struct Session { pub server: Server, pub user_id:u64, pub display_name:String, pub client_id:String, token:String }
impl Drop for Session { fn drop(&mut self){ self.token.zeroize(); } }
// Do not derive Debug on types containing access tokens.
fn random<const N:usize>()->R<[u8;N]>{let mut v=[0u8;N];getrandom::getrandom(&mut v).map_err(|_|"Secure random generator failed")?;Ok(v)}
fn body(r:Response)->R<String>{let mut bytes=Vec::new();r.take((RESPONSE_LIMIT+1) as u64).read_to_end(&mut bytes).map_err(|_|"Incomplete HTTPS response")?;if bytes.len()>RESPONSE_LIMIT{return Err("Server response too large".into())}String::from_utf8(bytes).map_err(|_|"Invalid server response encoding".into())}
fn checked(r:Response,context:&str)->R<String>{if let Some(msg)=&r.cooldown{return Err(format!("{context}: {msg}"))}let status=r.status();if !status.is_success(){return Err(format!("{context}: HTTP {}",status.as_u16()))}body(r)}
fn get(c:&Client,s:&Session,path:&str)->R<String>{let r=network::osm_read(c.get(format!("{}{}",s.server.api(),path)).bearer_auth(&s.token))?;checked(r,"OSM read")}
fn identity(c:&Client,s:&mut Session)->R<()>{
    let text=get(c,s,"/user/details.json")?;
    let v:serde_json::Value=serde_json::from_str(&text).map_err(|_|"Invalid user details response")?;
    let id=v["user"]["id"].as_u64().filter(|id|*id>0).ok_or("Missing user identity")?;
    let name=v["user"]["display_name"].as_str().filter(|x|!x.is_empty()).ok_or("Missing account name")?;
    if s.user_id!=0 && s.user_id!=id{return Err("Account identity changed; sign in again".into())}
    let permissions=get(c,s,"/permissions")?;
    let mut rd=Reader::from_str(&permissions);let mut found=false;
    loop{match rd.read_event().map_err(|_|"Invalid permissions XML")?{Event::Start(e)|Event::Empty(e) if e.name().as_ref()==b"permission"=>{for a in e.attributes(){let a=a.map_err(|_|"Invalid permission")?;if a.key.as_ref()==b"name" && a.value.as_ref()==b"allow_write_api"{found=true}}},Event::DocType(_)=>return Err("Unexpected permissions DTD".into()),Event::Eof=>break,_=>{}}}
    if !found{return Err("The account did not authorize map writing".into())}
    s.user_id=id;s.display_name=name.to_owned();Ok(())
}
pub fn verify_session(mut s:Session)->R<Session>{identity(&client()?,&mut s)?;Ok(s)}
pub fn companion_path()->R<PathBuf>{let exe=std::env::current_exe().map_err(|_|"Cannot locate application")?;Ok(exe.parent().ok_or("No application directory")?.join("auth-browser").join("LibreWolf-Portable.exe"))}
fn auth_url(server:Server,id:&str,state:&str,challenge:&str)->R<Url>{
    auth_url_for(server,id,state,challenge,REDIRECT)
}
fn auth_url_for(server:Server,id:&str,state:&str,challenge:&str,redirect:&str)->R<Url>{
    if id.trim().is_empty()||id.len()>256||id.chars().any(char::is_whitespace){return Err("Enter a registered public OAuth client ID".into())}
    let mut url=Url::parse(&format!("{}/oauth2/authorize",server.site())).map_err(|_|"Invalid authorization URL")?;
    url.query_pairs_mut().append_pair("response_type","code").append_pair("client_id",id).append_pair("redirect_uri",redirect).append_pair("scope",SCOPES).append_pair("state",state).append_pair("code_challenge",challenge).append_pair("code_challenge_method","S256");Ok(url)
}
#[derive(Debug,PartialEq,Eq)]enum Callback{Code(String),Denied,Ignore}
fn callback(request:&str,state:&str)->Callback{
    let mut lines=request.split("\r\n");let Some(first)=lines.next() else{return Callback::Ignore};let mut p=first.split_ascii_whitespace();if p.next()!=Some("GET"){return Callback::Ignore}let Some(target)=p.next()else{return Callback::Ignore};if !target.starts_with("/oauth/callback?")||p.next()!=Some("HTTP/1.1")||p.next().is_some(){return Callback::Ignore}
    let hosts:Vec<_>=lines.filter_map(|l|l.split_once(':')).filter(|(k,_)|k.eq_ignore_ascii_case("host")).map(|(_,v)|v.trim()).collect();if hosts!=["127.0.0.1:38765"]{return Callback::Ignore}
    let Ok(u)=Url::parse(&format!("http://127.0.0.1:38765{target}"))else{return Callback::Ignore};if u.path()!="/oauth/callback"||u.fragment().is_some(){return Callback::Ignore}
    let mut params=BTreeMap::new();for(k,v)in u.query_pairs(){if params.insert(k.into_owned(),v.into_owned()).is_some(){return Callback::Ignore}}
    if params.get("state").map(String::as_str)!=Some(state){return Callback::Ignore}if params.contains_key("error"){return Callback::Denied}match params.remove("code"){Some(c) if !c.is_empty()&&c.len()<=2048&&!c.chars().any(char::is_control)=>Callback::Code(c),_=>Callback::Ignore}
}
fn read_callback(stream:&mut TcpStream)->R<String>{stream.set_read_timeout(Some(Duration::from_millis(500))).map_err(|_|"Callback socket error")?;let start=Instant::now();let mut data=Vec::new();let mut buf=[0u8;1024];while data.len()<8192&&start.elapsed()<Duration::from_secs(2){let n=stream.read(&mut buf).map_err(|_|"Incomplete callback")?;if n==0{break}data.extend_from_slice(&buf[..n]);if data.windows(4).any(|x|x==b"\r\n\r\n"){return String::from_utf8(data).map_err(|_|"Invalid callback encoding".into())}}Err("Incomplete or oversized callback".into())}
fn respond(stream:&mut TcpStream,ok:bool){let(status,msg)=if ok{("200 OK","Authorization response received. Return to Polar Mapper; you may close this browser window.")}else{("400 Bad Request","This is not the expected authorization response.")};let _=stream.set_write_timeout(Some(Duration::from_secs(1)));let _=write!(stream,"HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{msg}",msg.len());}
pub fn login(server:Server,id:&str,browser:&Path,cancel:&AtomicBool)->R<Session>{
    if !browser.is_file(){return Err("Portable browser missing. Prepare auth-browser using the packaging instructions; no installed browser fallback is used.".into())}
    let state=URL_SAFE_NO_PAD.encode(random::<32>()?);let verifier=Zeroizing::new(URL_SAFE_NO_PAD.encode(random::<32>()?));let challenge=URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));let url=auth_url(server,id,&state,&challenge)?;
    let listener=TcpListener::bind("127.0.0.1:38765").map_err(|_|"OAuth callback port 38765 is unavailable")?;listener.set_nonblocking(true).map_err(|_|"Cannot configure callback socket")?;
    // No automation/remote debugging, no browser profile reads, no password fields.
    let mut child=Command::new(browser).current_dir(browser.parent().ok_or("Invalid browser location")?).arg("-P").arg("PolarMapperAuth").arg(url.as_str()).spawn().map_err(|_|"Unable to start the portable authentication browser")?;
    let start=Instant::now();let code=loop{if cancel.load(Ordering::Relaxed){return Err("Sign-in cancelled; close the portable browser".into())}if start.elapsed()>Duration::from_secs(300){return Err("Sign-in timed out; close the portable browser and retry".into())}
      match listener.accept(){Ok((mut stream,_))=>{let req=read_callback(&mut stream).unwrap_or_default();match callback(&req,&state){Callback::Code(c)=>{respond(&mut stream,true);break Zeroizing::new(c)},Callback::Denied=>{respond(&mut stream,true);return Err("Authorization denied".into())},Callback::Ignore=>respond(&mut stream,false)}},Err(e)if e.kind()==std::io::ErrorKind::WouldBlock=>{if let Ok(Some(status))=child.try_wait(){if !status.success(){return Err("Portable browser exited with an error".into())}}thread::sleep(Duration::from_millis(80));},Err(_)=>return Err("OAuth callback failed".into())}};
    drop(listener);if cancel.load(Ordering::Relaxed){return Err("Sign-in cancelled".into())}
    exchange(server,id,REDIRECT,&code,&verifier)
}
fn token_request(c:&Client,server:Server,id:&str,redirect:&str,code:&str,verifier:&str)->reqwest::blocking::RequestBuilder{
    c.post(format!("{}/oauth2/token",server.site())).form(&[("grant_type","authorization_code"),("client_id",id),("redirect_uri",redirect),("code",code),("code_verifier",verifier)])
}
fn exchange(server:Server,id:&str,redirect:&str,code:&str,verifier:&str)->R<Session>{
    let c=client()?;
    let r=network::once(token_request(&c,server,id,redirect,code,verifier)).map_err(|e|format!("OAuth exchange failed ({e}). Start a fresh sign-in."))?;
    #[derive(Deserialize)]struct Token{access_token:String,token_type:String,scope:String}
    let text=Zeroizing::new(checked(r,"OAuth token exchange")?);let t:Token=serde_json::from_str(&text).map_err(|_|"Invalid OAuth response")?;
    let mut session=Session{server,user_id:0,display_name:String::new(),client_id:id.into(),token:t.access_token};if !t.token_type.eq_ignore_ascii_case("bearer")||session.token.is_empty()||!SCOPES.split_whitespace().all(|scope|t.scope.split_whitespace().any(|s|s==scope)){return Err("OAuth response is missing the required scopes".into())}identity(&c,&mut session)?;Ok(session)
}
// Optional passphrase-protected local vault. The passphrase is unrelated to OSM.
const VAULT_MAGIC:&[u8]=b"PolarMapperVault1\0";
fn atomic_write(path:&Path,data:&[u8])->R<()>{let parent=path.parent().ok_or("No output directory")?;let mut f=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;f.write_all(data).and_then(|_|f.as_file().sync_all()).map_err(|e|e.to_string())?;f.persist(path).map_err(|e|e.error.to_string())?;Ok(())}
pub fn save_vault(path:&Path,s:&Session,pass:&str)->R<()>{if pass.chars().count()<12{return Err("Use a vault passphrase of at least 12 characters".into())}let salt=random::<16>()?;let nonce=random::<24>()?;let mut key=Zeroizing::new([0u8;32]);Argon2::default().hash_password_into(pass.as_bytes(),&salt,&mut *key).map_err(|_|"Key derivation failed")?;let cipher=XChaCha20Poly1305::new_from_slice(&*key).map_err(|_|"Invalid vault key")?;let bytes=Zeroizing::new(serde_json::to_vec(s).map_err(|_|"Credential serialization failed")?);let ciphertext=cipher.encrypt(XNonce::from_slice(&nonce),bytes.as_slice()).map_err(|_|"Vault encryption failed")?;let mut out=VAULT_MAGIC.to_vec();out.extend(salt);out.extend(nonce);out.extend(ciphertext);atomic_write(path,&out)}
pub fn open_vault(path:&Path,pass:&str)->R<Session>{let file=fs::File::open(path).map_err(|_|"Cannot open credential vault")?;let mut b=Vec::new();file.take(65537).read_to_end(&mut b).map_err(|_|"Cannot read vault")?;let off=VAULT_MAGIC.len();if b.len()<off+40+16||b.len()>65536||!b.starts_with(VAULT_MAGIC){return Err("Invalid credential vault".into())}let mut key=Zeroizing::new([0u8;32]);Argon2::default().hash_password_into(pass.as_bytes(),&b[off..off+16],&mut *key).map_err(|_|"Key derivation failed")?;let cipher=XChaCha20Poly1305::new_from_slice(&*key).map_err(|_|"Invalid vault key")?;let plain=Zeroizing::new(cipher.decrypt(XNonce::from_slice(&b[off+16..off+40]),&b[off+40..]).map_err(|_|"Wrong passphrase or corrupted vault")?);let s:Session=serde_json::from_slice(&plain).map_err(|_|"Invalid vault contents")?;if s.token.is_empty()||s.user_id==0{return Err("Invalid saved account".into())}Ok(s)}

// Direct API upload is separate from the Level0 serialization path.
fn closure(g:&Graph,b:&Graph)->R<BTreeSet<Key>>{let mut all=BTreeSet::new();let mut q:Vec<_>=g.changed(b).into_iter().collect();while let Some(k)=q.pop(){if !all.insert(k){continue}for graph in [g,b]{if let Some(e)=graph.entity(k){for d in e.deps(){if graph.entity(d).is_none(){return Err(format!("Missing dependency {d} of {k}"))}q.push(d)}}}if k.id>0&&b.entity(k).and_then(|e|e.version()).unwrap_or(0)==0{return Err(format!("Missing original version of {k}"))}}Ok(all)}
pub fn upload_xml(g:&Graph,b:&Graph,pole:Pole,changeset:u64)->R<String>{
    if changeset==0{return Err("Invalid changeset ID".into())}validate_delta(g,b,pole,true)?;closure(g,b)?;let keys=g.changed(b);if keys.is_empty()||keys.len()>10000{return Err("Upload must contain 1–10000 changed objects".into())}let mut out=format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<osmChange version=\"0.6\" generator=\"{}\">\n",crate::changeset::EDITOR);
    for(st,tag)in [(Change::Created,"create"),(Change::Modified,"modify"),(Change::Deleted,"delete")]{let selected:BTreeSet<_>=keys.iter().copied().filter(|k|g.change(b,*k)==st).collect();if selected.is_empty(){continue}out.push_str(&format!("<{tag}>\n"));let graph=if st==Change::Deleted{b}else{g};let mut order=if st==Change::Modified{selected.iter().copied().collect()}else{osm_io::ordered(graph,&selected)?};if st==Change::Deleted{order.reverse()};for k in order{osm_io::xml_obj_with_changeset(&mut out,k,&graph.entity(k).unwrap(),"",Some(changeset))}out.push_str(&format!("</{tag}>\n"));}out.push_str("</osmChange>\n");if out.len()>50*1024*1024{return Err("Upload exceeds 50 MiB".into())}Ok(out)
}
#[derive(Debug,Clone,PartialEq,Eq)]pub struct Mapping{pub old:Key,pub new:Option<(Key,u64)>}
fn parse_diff(text:&str)->R<Vec<Mapping>>{let mut rd=Reader::from_str(text);rd.config_mut().trim_text(true);let mut root=false;let mut closed=false;let mut out=vec![];let mut seen=BTreeSet::new();loop{match rd.read_event().map_err(|_|"Invalid diffResult XML")?{
    Event::Start(e) if !root&&!closed&&e.name().as_ref()==b"diffResult"=>root=true,
    Event::Empty(e) if root&&!closed=>{let name=e.name();let kind=Kind::parse(std::str::from_utf8(name.as_ref()).map_err(|_|"Invalid result type")?)?;let mut a=BTreeMap::new();for attr in e.attributes(){let attr=attr.map_err(|_|"Invalid diffResult attribute")?;let key=std::str::from_utf8(attr.key.as_ref()).map_err(|_|"Invalid result attribute")?.to_owned();let val=attr.decode_and_unescape_value(rd.decoder()).map_err(|_|"Invalid result value")?.into_owned();if a.insert(key,val).is_some(){return Err("Duplicate diffResult attribute".into())}}let old=Key{kind,id:a.get("old_id").ok_or("Missing old_id")?.parse().map_err(|_|"Invalid old_id")?};let new=match(a.get("new_id"),a.get("new_version")){(Some(n),Some(v))=>{let id=n.parse::<Id>().map_err(|_|"Invalid new ID")?;let version=v.parse::<u64>().map_err(|_|"Invalid new version")?;if id<=0||version==0{return Err("Invalid assigned identity".into())}Some((Key{kind,id},version))},(None,None)=>None,_=>return Err("Incomplete assigned identity".into())};if old.id==0||!seen.insert(old){return Err("Duplicate/invalid result object".into())}out.push(Mapping{old,new});},
    Event::End(e)if root&&!closed&&e.name().as_ref()==b"diffResult"=>closed=true,Event::Decl(_)if !root=>{},Event::Text(t)if t.as_ref().is_empty()=>{},Event::Eof=>break,_=>return Err("Unexpected diffResult XML element".into())}}
    if !root||!closed{return Err("Missing diffResult root/end".into())}Ok(out)
}
pub fn reconcile(g:&Graph,b:&Graph,text:&str)->R<Graph>{let rows=parse_diff(text)?;let expected=g.changed(b);if rows.iter().map(|m|m.old).collect::<BTreeSet<_>>()!=expected{return Err("diffResult does not match the exact submitted change set".into())}let mut identities=BTreeMap::new();let mut final_keys=BTreeSet::new();for m in &rows{let st=g.change(b,m.old);match (st,m.new){(Change::Deleted,None)=>{},(Change::Created,Some((k,v)))if m.old.id<0&&v==1=>{if g.entity(k).is_some()||b.entity(k).is_some()||!final_keys.insert(k){return Err("Assigned ID collides with local data".into())}identities.insert(m.old,(k,v));},(Change::Modified,Some((k,v)))if k==m.old&&b.entity(k).and_then(|e|e.version()).and_then(|v|v.checked_add(1))==Some(v)=>{if !final_keys.insert(k){return Err("Duplicate assigned ID".into())}identities.insert(m.old,(k,v));},_=>return Err(format!("Unexpected result for {}",m.old))}}
    let remap=|k:Key|identities.get(&k).map(|(key,_)|*key).unwrap_or(k);let mut result=Graph::default();for old in g.keys(){let mut e=g.entity(old).unwrap();let key=remap(old);let version=identities.get(&old).map(|(_,v)|*v);match &mut e{Entity::Node(n)=>{if let Some(v)=version{n.version=Some(v);}},Entity::Way(w)=>{if let Some(v)=version{w.version=Some(v);}for id in &mut w.refs{*id=remap(Key::node(*id)).id;}},Entity::Relation(r)=>{if let Some(v)=version{r.version=Some(v);}for m in &mut r.members{m.key=remap(m.key);}}}if key.id<=0||e.deps().iter().any(|k|k.id<=0)||result.entity(key).is_some(){return Err("Incomplete ID reconciliation".into())}result.insert(key,e)?;}Ok(result)
}
#[derive(Serialize,Deserialize,Clone)]pub struct Journal{pub server:Server,pub account_id:u64,pub account_name:String,pub project_path:PathBuf,pub changeset:Option<u64>}
fn json_save<T:Serialize>(p:&Path,v:&T)->R<()>{atomic_write(p,&serde_json::to_vec_pretty(v).map_err(|e|e.to_string())?)}
pub fn read_journal(dir:&Path)->R<Journal>{serde_json::from_str(&fs::read_to_string(dir.join("journal.json")).map_err(|e|e.to_string())?).map_err(|e|e.to_string())}
fn before(dir:&Path)->R<Project>{project::read(&dir.join("project-before.json"))}
fn marker(dir:&Path,name:&str)->R<()>{atomic_write(&dir.join(name),b"1\n")}
pub fn pending(dir:&Path)->bool{dir.exists()}
// A preflight checks all positive changed objects and their dependency versions AND content.
// This does not prove that the downloaded baseline contains every remote referrer or every nearby feature.
fn preflight(c:&Client,s:&Session,p:&Project)->R<()>{
    let keys=closure(&p.graph,&p.baseline)?;if keys.len()>1000{return Err("Direct polar upload limited to 1000 objects including dependencies; use Level0 for larger extracts".into())}
    // API 0.6 multi-fetch by type. Keep URLs short, even with 64-bit IDs.
    for kind in [Kind::Node,Kind::Way,Kind::Relation] {
        let keys: Vec<_> = keys.iter().filter(|k| k.id>0 && k.kind==kind).copied().collect();
        let name=kind.xml();
        for batch in keys.chunks(100) {
            let ids=batch.iter().map(|k|k.id.to_string()).collect::<Vec<_>>().join(",");
            let remote=osm_io::read_osm(&get(c,s,&format!("/{name}s?{name}s={ids}"))?)?;
            for &k in batch{
                let local=p.baseline.entity(k).ok_or_else(||format!("Missing baseline {k}"))?;
                let current=remote.entity(k).ok_or_else(||format!("Remote {k} missing"))?;
                if local!=current{return Err(format!("Conflict: {k} differs from current OSM. Refresh baseline and reapply edits. No upload attempted."))}
            }
        }
    }
    // The map extract may omit referrers. Check actual remote parent ways and
    // relations for changed existing objects, including moved/deleted nodes.
    for k in p.graph.changed(&p.baseline).into_iter().filter(|k|k.id>0){
      let endpoints=if k.kind==Kind::Node{vec!["ways","relations"]}else{vec!["relations"]};
      for suffix in endpoints{let xml=get(c,s,&format!("/{}/{}/{suffix}",k.kind.xml(),k.id)).map_err(|e|format!("Parent check {k}: {e}"))?;let parents=osm_io::read_osm(&xml)?;for parent in parents.keys(){let e=parents.entity(parent).unwrap();if !e.deps().contains(&k){continue}if p.baseline.entity(parent).as_ref()!=Some(&e){return Err(format!("Parent context missing or stale: {parent} refers to {k}. Refresh complete extract before uploading."))}}}
    }Ok(())
}
fn send_xml(c:&Client,s:&Session,method:reqwest::Method,path:&str,xml:String)->R<Response>{network::once(c.request(method,format!("{}{}",s.server.api(),path)).bearer_auth(&s.token).header(reqwest::header::CONTENT_TYPE,"text/xml; charset=utf-8").body(xml))}
fn close(c:&Client,s:&Session,id:u64)->R<()>{let r=send_xml(c,s,reqwest::Method::PUT,&format!("/changeset/{id}/close"),String::new()).map_err(|e|format!("Unable to close changeset: {e}"))?;if let Some(msg)=&r.cooldown{return Err(format!("Close pending. {msg}"))}if r.status().is_success(){return Ok(())}let status=r.status();
    drop(r);
    // Re-check after a lost close response or an already-closed changeset.
    let text=get(c,s,&format!("/changeset/{id}"))?;let mut rd=Reader::from_str(&text);loop{match rd.read_event().map_err(|_|"Invalid changeset status")?{Event::Start(e)|Event::Empty(e) if e.name().as_ref()==b"changeset"=>{let mut same=false;let mut closed=false;for a in e.attributes(){let a=a.map_err(|_|"Invalid changeset attribute")?;if a.key.as_ref()==b"id"{same=a.value.as_ref()==id.to_string().as_bytes();}if a.key.as_ref()==b"open"{closed=a.value.as_ref()==b"false";}}if same&&closed{return Ok(())}},Event::Eof=>break,Event::DocType(_)=>return Err("Unexpected status DTD".into()),_=>{}}}Err(format!("Close returned HTTP {} and closure is unconfirmed",status.as_u16()))
}
pub fn retry_close(dir:&Path,s:&Session)->R<()>{let j=read_journal(dir)?;if j.server!=s.server||j.account_id!=s.user_id{return Err("Sign in to the same OSM account/server first".into())}let id=j.changeset.ok_or("No known changeset ID")?;close(&client()?,s,id)?;marker(dir,"closed")}
/// Only invoked after a user approves the exact immutable snapshot. Never auto-retry POST.
pub fn upload(dir:&Path,s:&Session,p:&Project,project_path:&Path)->R<String>{
    let meta=crate::changeset::Changeset::from_project(p)?.xml();if p.snapshot.is_some() && s.server!=Server::Production{return Err("Bundled OSM snapshots belong to production. Use a separate test extract for the development server.".into())}upload_xml(&p.graph,&p.baseline,p.pole,1)?;let c=client()?;network::Limits::fetch(&c,s.server,true)?.validate(p)?;let mut verified=s.clone();identity(&c,&mut verified)?;preflight(&c,&verified,p)?;
    fs::create_dir(dir).map_err(|_|"A pending upload exists or its journal directory is not writable")?;let mut j=Journal{server:s.server,account_id:s.user_id,account_name:s.display_name.clone(),project_path:project_path.into(),changeset:None};json_save(&dir.join("journal.json"),&j)?;json_save(&dir.join("project-before.json"),p)?;
    atomic_write(&dir.join("changeset.xml"),meta.as_bytes())?;
    atomic_write(&dir.join("DATA-RIGHTS.txt"),include_bytes!("../DATA-RIGHTS.txt"))?;
    marker(dir,"create-attempted")?;let r=send_xml(&c,s,reqwest::Method::PUT,"/changeset/create",meta).map_err(|e|format!("Changeset creation failed ({e}). No map data sent."))?;let id=checked(r,"Changeset creation")?.trim().parse::<u64>().ok().filter(|id|*id>0).ok_or("Invalid changeset ID; no map data was sent")?;j.changeset=Some(id);json_save(&dir.join("journal.json"),&j)?;
    let xml=upload_xml(&p.graph,&p.baseline,p.pole,id)?;atomic_write(&dir.join("request.osc"),xml.as_bytes())?;marker(dir,"post-attempted")?;
    let r=send_xml(&c,s,reqwest::Method::POST,&format!("/changeset/{id}/upload"),xml).map_err(|e|format!("Upload outcome UNKNOWN (changeset {id}, {e}). Do not retry; inspect the saved journal and server."))?;let status=r.status();
    if let Some(msg)=&r.cooldown {
        atomic_write(&dir.join("rejection.txt"),msg.as_bytes())?;
        if status.as_u16()==429 {
            marker(dir,"rejected")?;
            return Err(format!("Upload rejected. {msg} Close changeset {id} after the cooldown and review the journal before submitting again."));
        }
        return Err(format!("Upload outcome UNKNOWN (changeset {id}). {msg} Inspect the journal and server before any retry."));
    }
    if !status.is_success(){let details=body(r).unwrap_or_default();atomic_write(&dir.join("rejection.txt"),format!("HTTP {}\n{}",status.as_u16(),details).as_bytes())?;if matches!(status.as_u16(),400|401|403|404|409|410|412|413|422){marker(dir,"rejected")?;if close(&c,s,id).is_ok(){marker(dir,"closed")?;}return Err(format!("OSM rejected upload (HTTP {}, changeset {id}); no batch committed. Review conflict/error in journal.",status.as_u16()))}return Err(format!("Upload outcome UNKNOWN (HTTP {}, changeset {id}); do not retry.",status.as_u16()))}
    let text=body(r).map_err(|_|format!("OSM accepted HTTP request but result was incomplete; inspect changeset {id}. Do not retry."))?;atomic_write(&dir.join("diffResult.xml"),text.as_bytes())?;let new=reconcile(&p.graph,&p.baseline,&text)?;let mut after=p.clone();after.imagery_used.clear();after.comment.clear();after.source.clear();after.graph=new.clone();after.baseline=new;json_save(&dir.join("project-after.json"),&after)?;
    if close(&c,s,id).is_ok(){marker(dir,"closed")?;Ok(format!("Changeset {id} uploaded and closed. Apply confirmed result to saved project."))}else{Ok(format!("Changeset {id} uploaded. Closing failed; retry close only, never retry upload."))}
}
// Recovery is explicit and checks the saved project before replacing it. A durable
// receipt survives if the program exits between the POST and local project update.
pub fn recover_confirmed(dir:&Path,recovery_path:&Path)->R<(Project,PathBuf)>{let j=read_journal(dir)?;let p=before(dir)?;let response=fs::read_to_string(dir.join("diffResult.xml")).map_err(|_|"No confirmed diffResult; inspect server before proceeding")?;let graph=reconcile(&p.graph,&p.baseline,&response)?;let mut after=p.clone();after.imagery_used.clear();after.comment.clear();after.source.clear();after.graph=graph.clone();after.baseline=graph;let current=project::read(&j.project_path)?;if current.pole!=p.pole||!((current.graph==p.graph&&current.baseline==p.baseline)||(current.graph==after.graph&&current.baseline==after.baseline)){return Err("Saved project has changed since upload. Recover manually using journal; refusing overwrite.".into())}project::save(&j.project_path,&after)?;project::save(recovery_path,&after)?;marker(dir,"applied")?;Ok((after,j.project_path))}
/// Manual recovery for a committed but unreconcilable/lost response. Requires
/// independent review of the changeset and a fresh current extract; never guesses IDs.
pub fn recover_external(dir:&Path,recovery_path:&Path,fresh:Graph)->R<(Project,PathBuf)>{
    let j=read_journal(dir)?;let p=before(dir)?;if fresh.keys().is_empty()||fresh.keys().iter().any(|k|k.id<=0||fresh.entity(*k).and_then(|e|e.version()).unwrap_or(0)==0){return Err("Provide a nonempty current metadata-bearing OSM extract".into())}
    if fresh.nodes.values().all(|n|p.pole.local(n.ll).is_err()){return Err("Extract contains no nodes inside this project's polar editing region".into())}
    let current=project::read(&j.project_path)?;if current.pole!=p.pole||!((current.graph==p.graph&&current.baseline==p.baseline)||(current.graph==fresh&&current.baseline==fresh)){return Err("Saved project has changed since upload; refusing overwrite".into())}
    let mut after=p.clone();after.imagery_used.clear();after.comment.clear();after.source.clear();after.snapshot=None;after.graph=fresh.clone();after.baseline=fresh;json_save(&dir.join("project-external-recovery.json"),&after)?;project::save(&j.project_path,&after)?;project::save(recovery_path,&after)?;marker(dir,"applied")?;Ok((after,j.project_path))
}
pub fn archive(dir:&Path,confirmed_no_commit:bool)->R<PathBuf>{
    if dir.join("post-attempted").exists()&&!dir.join("rejected").exists()&&!dir.join("applied").exists()&&!confirmed_no_commit{return Err("Possible committed upload; do not discard without verifying server outcome".into())}
    if dir.join("diffResult.xml").exists()&&!dir.join("applied").exists(){return Err("Confirmed response must be reconciled before archiving".into())}
    let parent=dir.parent().ok_or("Missing journal parent")?;let suffix=URL_SAFE_NO_PAD.encode(random::<12>()?);let path=parent.join(format!("upload-receipt-{suffix}"));fs::rename(dir,&path).map_err(|e|e.to_string())?;Ok(path)
}
#[cfg(test)]mod tests{use super::*;#[test]fn callback_checks_state_host_and_duplicates(){let make=|path:&str,host:&str|format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n");let host="127.0.0.1:38765";assert_eq!(callback(&make("/oauth/callback?code=abc%2Bdef&state=x",host),"x"),Callback::Code("abc+def".into()));for path in ["/oauth/callback?code=c&state=y","/oauth/callback?code=c&state=x&state=x","/bad?code=c&state=x"]{assert_eq!(callback(&make(path,host),"x"),Callback::Ignore)}assert_eq!(callback(&make("/oauth/callback?code=c&state=x","evil.test"),"x"),Callback::Ignore);assert_eq!(callback(&make("/oauth/callback?error=access_denied&state=x",host),"x"),Callback::Denied);}#[test]fn authorization_url_has_pkce_and_scope(){let u=auth_url(Server::Development,"id","state","challenge").unwrap();let p:BTreeMap<_,_>=u.query_pairs().into_owned().collect();assert_eq!(p["code_challenge_method"],"S256");assert_eq!(p["redirect_uri"],REDIRECT);assert_eq!(p["scope"],SCOPES);assert_eq!(u.host_str(),Some("master.apis.dev.openstreetmap.org"));}#[test]fn vault_roundtrip_and_wrong_passphrase(){let dir=tempfile::tempdir().unwrap();let p=dir.path().join("vault");let s=Session{server:Server::Development,user_id:1,display_name:"Test".into(),client_id:"client".into(),token:"secret-test-token".into()};save_vault(&p,&s,"long test passphrase").unwrap();assert!(!fs::read(&p).unwrap().windows(s.token.len()).any(|x|x==s.token.as_bytes()));assert!(open_vault(&p,"wrong passphrase").is_err());let t=open_vault(&p,"long test passphrase").unwrap();assert_eq!(t.token,s.token);assert_eq!(t.user_id,1);}}
