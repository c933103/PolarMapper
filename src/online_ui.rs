//! The optional network panel is separate from the offline editor. While a request
//! or unresolved upload exists, the editor is locked against further mutations.
use super::*;
use polar_mapper::online::{self, Server, Session};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};
use zeroize::Zeroize;

pub struct OnlineState {
    pub show: bool,
    phone: Option<phone_ui::PhoneView>,
    registration: Option<phone_ui::Registration>,
    server: Server,
    client_id: String,
    session: Option<Session>,
    worker: Option<mpsc::Receiver<Outcome>>,
    cancel: Arc<AtomicBool>,
    login_running: bool,
    passphrase: String,
    dir: PathBuf,
    message: String,
}
enum Outcome {
    Login(R<Session>),
    Upload(R<String>),
    Close(R<()>),
}
#[derive(Clone, Copy)]
enum Action {
    Phone,
    Register,
    Login,
    Cancel,
    Logout,
    SaveVault,
    OpenVault,
    ForgetVault,
    Upload,
    Recover,
    ExternalRecover,
    Close,
    Archive,
    ArchiveVerified,
}
fn default_id(server: Server) -> String {
    match server {
        Server::Development => option_env!("POLAR_OSM_DEV_CLIENT_ID"),
        Server::Production => option_env!("POLAR_OSM_CLIENT_ID"),
    }
    .unwrap_or("")
    .into()
}
impl OnlineState {
    pub fn new(base: PathBuf) -> Self {
        Self {
            show: false,
            phone: None,
            registration: None,
            server: Server::Development,
            client_id: default_id(Server::Development),
            session: None,
            worker: None,
            cancel: Arc::new(AtomicBool::new(false)),
            login_running: false,
            passphrase: String::new(),
            dir: base.join("pending-upload"),
            message: "Offline. No account or network access until explicitly requested.".into(),
        }
    }
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
    pub fn locked(&self) -> bool {
        self.busy() || online::pending(&self.dir)
    }
    pub fn phone_panel(&mut self, ctx: &egui::Context) -> bool {
        let Some(view) = self.phone.as_mut() else {
            return false;
        };
        match view.show(ctx) {
            phone_ui::Decision::Wait => return true,
            phone_ui::Decision::Cancel | phone_ui::Decision::Expired => {
                self.phone = None;
                self.message="Phone sign-in closed or timed out. Delete any Discord message immediately. Start again for a new QR.".into();
            }
            phone_ui::Decision::Submit => {
                if let Some(attempt) = self.phone.take() {
                    self.message="Checking the OSM account and permissions. Delete the Discord message if you have not already done so.".into();
                    self.start(ctx, move || {
                        Outcome::Login(attempt.finish().map_err(|e| {
                            format!("{e} Start a new QR sign-in. Delete the old Discord message.")
                        }))
                    });
                }
            }
        }
        ctx.request_repaint();
        true
    }
    fn vault(&self) -> PathBuf {
        self.dir
            .parent()
            .unwrap()
            .join(if self.server == Server::Development {
                "credentials-dev.vault"
            } else {
                "credentials-live.vault"
            })
    }
    fn start(&mut self, ctx: &egui::Context, task: impl FnOnce() -> Outcome + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = task();
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
}
impl Drop for OnlineState {
    fn drop(&mut self) {
        self.passphrase.zeroize();
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl App {
    pub fn poll_online(&mut self, ctx: &egui::Context) {
        let result = self.online.worker.as_ref().map(|r| r.try_recv());
        match result {
            Some(Ok(result)) => {
                self.online.worker = None;
                self.online.login_running = false;
                match result {
                    Outcome::Login(Ok(session)) => {
                        self.online.message = format!(
                            "Signed in as {} on {}",
                            session.display_name,
                            session.server.name()
                        );
                        self.online.client_id = session.client_id.clone();
                        self.online.session = Some(session);
                    }
                    Outcome::Login(Err(e)) => self.online.message = e,
                    Outcome::Upload(Ok(message)) => {
                        self.online.message = message;
                        self.apply_confirmed_upload(ctx);
                    }
                    Outcome::Upload(Err(e)) => self.online.message = e,
                    Outcome::Close(Ok(())) => {
                        self.online.message =
                            "Changeset closed. Archive receipt when the local result is resolved."
                                .into()
                    }
                    Outcome::Close(Err(e)) => self.online.message = e,
                }
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.online.worker = None;
                self.online.login_running = false;
                self.online.message =
                    "Network worker stopped. Check journal before retrying anything.".into();
            }
            Some(Err(mpsc::TryRecvError::Empty)) => {
                ctx.request_repaint_after(Duration::from_millis(100))
            }
            None => {}
        }
    }
    fn apply_confirmed_upload(&mut self, ctx: &egui::Context) {
        let result =
            online::recover_confirmed(&self.online.dir, &self.recovery).and_then(|(p, path)| {
                self.install(ctx, p)?;
                self.project_path = Some(path);
                Ok(())
            });
        match result {
            Ok(()) => {
                self.online.message.push_str(" Local project rebased, assigned IDs and versions saved, old undo history cleared.");
                self.status = "Upload reconciled".into();
                if self.online.dir.join("closed").exists() {
                    match online::archive(&self.online.dir, false) {
                        Ok(p) => self
                            .online
                            .message
                            .push_str(&format!(" Receipt: {}", p.display())),
                        Err(e) => self
                            .online
                            .message
                            .push_str(&format!(" Archive failed: {e}")),
                    }
                }
            }
            Err(e) => self
                .online
                .message
                .push_str(&format!(" Local recovery required: {e}")),
        }
    }
    fn start_direct_upload(&mut self, ctx: &egui::Context) {
        if self.online.locked() {
            return;
        }
        let Some(session) = self.online.session.clone() else {
            self.online.message = "Sign in first".into();
            return;
        };
        if self.tag_dirty
            || self.member_dirty
            || !self.review
            || !self.draft.is_empty()
            || self.drag.is_some()
        {
            self.online.message="Finish all drawings, apply inspector changes and confirm the review checkbox first.".into();
            return;
        }
        if self.layers.iter().any(|l| {
            l.raster.test || norm(l.raster.offset) > 0. && l.raster.offset_note.trim().is_empty()
        }) {
            self.online.message =
                "Test imagery or undocumented image displacement blocks upload.".into();
            return;
        }
        let p = self.project();
        if let Err(e) = online::upload_xml(&p.graph, &p.baseline, p.pole, 1) {
            self.online.message = e;
            return;
        }
        if let Err(e)=polar_mapper::changeset::Changeset::from_project(&p){
            self.online.message=e;return;
        }
        if p.snapshot.is_some() && session.server!=Server::Production {
            self.online.message="Bundled OSM objects belong to the live map. Load separate development data for testing.".into();return;
        }
        let changes = p.graph.changed(&p.baseline);
        let counts = [Change::Created, Change::Modified, Change::Deleted].map(|st| {
            changes
                .iter()
                .filter(|k| p.graph.change(&p.baseline, **k) == st)
                .count()
        });
        if p.baseline.keys().is_empty()&&!ask("No OSM baseline","No existing OSM features loaded. Confirm that you checked for duplicates and existing features independently."){return}
        let warnings = diagnostics(&p.graph, &p.baseline, p.pole);
        let summary=format!("SERVER: {}\nAccount: {} (UID {})\nCreate: {}  Modify: {}  Delete: {}\nEditor: {}\nSource: {}\nImagery used: {}\nComment: {}\nAdvisory warnings: {}\n\nThis will write to the selected OSM server after checking existing object versions and content. {}\nProceed?",session.server.name(),session.display_name,session.user_id,counts[0],counts[1],counts[2],polar_mapper::changeset::EDITOR,p.source,if p.imagery_used.is_empty(){"(none)"}else{&p.imagery_used},p.comment,warnings.len(),if session.server==Server::Production{"THIS IS A LIVE MAP EDIT, NOT A TEST."}else{"This is the development server, not the live map."});
        if !ask("Confirm direct OSM upload", &summary) {
            return;
        }
        // Persist an exact snapshot before sending any network write. The journal
        // keeps this path and the pre-upload graph for safe crash recovery.
        let path = match self.project_path.clone() {
            Some(path) => Some(path),
            None => rfd::FileDialog::new()
                .set_title("Save project before upload")
                .add_filter("Project", &["json"])
                .set_file_name("polar-project.json")
                .save_file(),
        };
        let Some(path) = path else { return };
        if path == self.recovery || path.starts_with(&self.online.dir) {
            self.online.message =
                "Save to a separate project file, not the recovery journal.".into();
            return;
        }
        if let Err(e) = project::save(&path, &p) {
            self.online.message = format!("Save failed: {e}; nothing uploaded");
            return;
        }
        let path = match std::fs::canonicalize(&path) {
            Ok(p) => p,
            Err(e) => {
                self.online.message = format!("Saved path unavailable: {e}");
                return;
            }
        };
        self.project_path = Some(path.clone());
        let dir = self.online.dir.clone();
        if let Err(e) = std::fs::create_dir_all(dir.parent().unwrap()) {
            self.online.message = e.to_string();
            return;
        }
        self.online.message="Checking current OSM objects, then creating and uploading one changeset. Do not close the application.".into();
        self.online.start(ctx, move || {
            Outcome::Upload(online::upload(&dir, &session, &p, &path))
        });
    }
    pub fn online_panel(&mut self, ctx: &egui::Context) {
        if !self.online.show && !self.online.locked() {
            return;
        }
        let mut open = true;
        let mut action = None;
        let busy = self.online.busy();
        let pending = online::pending(&self.online.dir);
        let mut server = self.online.server;
        egui::Window::new("OpenStreetMap account and upload").open(&mut open).default_width(610.).resizable(true).vscroll(true).show(ctx,|ui|{
            ui.label("Scan a QR to sign in with your phone. No PC browser is required. Editing and Level0 export work offline.");
            ui.separator();ui.add_enabled_ui(!busy&&self.online.session.is_none(),|ui|{egui::ComboBox::from_id_salt("osm-server").selected_text(server.name()).show_ui(ui,|ui|{ui.selectable_value(&mut server,Server::Development,Server::Development.name());ui.selectable_value(&mut server,Server::Production,Server::Production.name());});});
            if server!=self.online.server{self.online.server=server;self.online.client_id=default_id(server);self.online.passphrase.zeroize();self.online.passphrase.clear();}
            if let Some(s)=&self.online.session{ui.strong(format!("{} • UID {} • {}",s.display_name,s.user_id,s.server.name()));if ui.add_enabled(!busy,egui::Button::new("Log out locally")).clicked(){action=Some(Action::Logout)}} else if !busy {
                phone_ui::setup(ui,server,&mut self.online.registration);
                ui.label("Public OAuth client ID for the selected server");
                let id_input=ui.add(egui::TextEdit::singleline(&mut self.online.client_id).desired_width(f32::INFINITY).char_limit(256).hint_text("Public client ID only"));
                let ready=online::phone::valid_public_id(self.online.client_id.trim());
                ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(ready,egui::Button::new("Sign in by QR").min_size(Vec2::new(152.,32.))).clicked(){
                        id_input.surrender_focus();
                        action=Some(Action::Phone);
                    }
                    ui.small("Requires the phone redirect URI in your app registration.");
                });
                ui.monospace(online::phone::OOB);
                if online::companion_path().is_ok_and(|p|p.is_file()){
                    ui.collapsing("Optional portable browser",|ui|{
                        ui.monospace(online::REDIRECT);
                        ui.horizontal_wrapped(|ui|{
                            if ui.button("Open registration in portable browser").clicked(){action=Some(Action::Register)}
                            if ui.add_enabled(ready,egui::Button::new("Sign in via LibreWolf")).clicked(){action=Some(Action::Login)}
                        });
                    });
                }
            }
            if self.online.login_running&&ui.button("Cancel sign-in").clicked(){action=Some(Action::Cancel)}
            ui.separator();ui.label("Optional encrypted credential vault (local passphrase, NOT your OSM password)");ui.add_enabled(!busy,egui::TextEdit::singleline(&mut self.online.passphrase).password(true).desired_width(f32::INFINITY));ui.horizontal_wrapped(|ui|{if ui.add_enabled(!busy&&self.online.session.is_some(),egui::Button::new("Save encrypted session")).clicked(){action=Some(Action::SaveVault)}if ui.add_enabled(!busy&&self.online.session.is_none()&&self.online.vault().is_file(),egui::Button::new("Unlock saved session")).clicked(){action=Some(Action::OpenVault)}if ui.add_enabled(!busy&&self.online.vault().is_file(),egui::Button::new("Forget saved session")).clicked(){action=Some(Action::ForgetVault)}});ui.small("Logging out clears the in-memory token; forgetting the vault removes its local copy. Revoke server authorization in OSM settings if required.");
            ui.separator();if pending{ui.colored_label(Color32::YELLOW,"An unresolved upload journal exists. Editing and all exports are locked until it is resolved.");ui.monospace(self.online.dir.display().to_string());if let Ok(j)=online::read_journal(&self.online.dir){ui.label(format!("{} • {} • changeset {}",j.server.name(),j.account_name,j.changeset.map(|v|v.to_string()).unwrap_or_else(||"unknown".into())));if let Some(id)=j.changeset{ui.label(format!("{}/changeset/{id}",j.server.site()));}}
                let confirmed=self.online.dir.join("diffResult.xml").is_file();let applied=self.online.dir.join("applied").is_file();let rejected=self.online.dir.join("rejected").is_file();let attempted=self.online.dir.join("post-attempted").is_file();let closed=self.online.dir.join("closed").is_file();
                if ui.add_enabled(!busy&&confirmed&&!applied,egui::Button::new("Apply confirmed result to saved project")).clicked(){action=Some(Action::Recover)}if ui.add_enabled(!busy&&!closed&&self.online.session.is_some(),egui::Button::new("Retry closing changeset ONLY")).clicked(){action=Some(Action::Close)}
                if ui.add_enabled(!busy&&(applied||rejected||!attempted)&&(!confirmed||applied),egui::Button::new("Archive resolved journal")).clicked(){action=Some(Action::Archive)}
                if attempted&&!rejected&&!applied{if ui.add_enabled(!busy,egui::Button::new("Recover using independently verified current extract")).clicked(){action=Some(Action::ExternalRecover)}}
                if attempted&&!confirmed&&!rejected&&!applied{ui.colored_label(Color32::LIGHT_RED,"Unknown commit outcome. Never resubmit until you have independently verified that the server did not commit the batch.");if ui.add_enabled(!busy,egui::Button::new("Archive only after verifying NO COMMIT")).clicked(){action=Some(Action::ArchiveVerified)}}
            }else if ui.add_enabled(!busy&&self.online.session.is_some(),egui::Button::new("Review and upload changes")).clicked(){action=Some(Action::Upload)}
            ui.separator();if busy{ui.spinner();}ui.label(&self.online.message);
        });
        self.online.show = open || self.online.locked();
        match action{
            Some(Action::Phone) if open&&!busy&&self.online.session.is_none()=>{
                match phone_ui::PhoneView::new(ctx,server,self.online.client_id.trim()){
                    Ok(view)=>{self.online.phone=Some(view);self.online.passphrase.zeroize();ctx.request_repaint();}
                    Err(e)=>self.online.message=e,
                }
            }
            Some(Action::Phone)=>{}
            Some(Action::Register)=>{let result=online::companion_path().and_then(|p|{if !p.is_file(){return Err("Prepare portable browser first".into())}std::process::Command::new(&p).current_dir(p.parent().unwrap()).arg("-P").arg("PolarMapperAuth").arg(format!("{}/oauth2/applications/new",self.online.server.site())).spawn().map(|_|()).map_err(|_|"Unable to open portable browser".into())});self.online.message=match result{Ok(())=>"Register the application, copy its public ID, then close the companion window before signing in.".into(),Err(e)=>e};},
            Some(Action::Login)=>{match online::companion_path(){Ok(browser)=>{let server=self.online.server;let id=self.online.client_id.trim().to_owned();let cancel=Arc::new(AtomicBool::new(false));self.online.cancel=cancel.clone();self.online.login_running=true;self.online.message="Authorize in the portable browser. Close other windows of that portable instance first.".into();self.online.start(ctx,move||Outcome::Login(online::login(server,&id,&browser,&cancel)));},Err(e)=>self.online.message=e}},
            Some(Action::Cancel)=>{self.online.cancel.store(true,Ordering::Relaxed);self.online.message="Cancelling sign-in…".into();},
            Some(Action::Logout)=>{self.online.session=None;self.online.message="Logged out locally. Saved vault, if any, is retained.".into();},
            Some(Action::SaveVault)=>{let path=self.online.vault();let result=std::fs::create_dir_all(path.parent().unwrap()).map_err(|e|e.to_string()).and_then(|_|{if path.exists()&&!ask("Replace encrypted vault?","Replace the saved encrypted session for this server?"){return Err("Cancelled".into())}online::save_vault(&path,self.online.session.as_ref().unwrap(),&self.online.passphrase)});self.online.passphrase.zeroize();self.online.passphrase.clear();self.online.message=match result{Ok(())=>"Encrypted session saved.".into(),Err(e)=>e};},
            Some(Action::OpenVault)=>{let path=self.online.vault();let result=online::open_vault(&path,&self.online.passphrase);self.online.passphrase.zeroize();self.online.passphrase.clear();match result{Ok(session)if session.server==self.online.server=>{self.online.message="Verifying saved account and permissions…".into();self.online.start(ctx,move||Outcome::Login(online::verify_session(session)));},Ok(_)=>self.online.message="Vault is for a different OSM server".into(),Err(e)=>self.online.message=e}},
            Some(Action::ForgetVault)=>{if ask("Forget encrypted session?","Remove the local encrypted access token? This does not revoke the OSM authorization."){self.online.session=None;self.online.message=match std::fs::remove_file(self.online.vault()){Ok(())=>"Vault removed".into(),Err(e)=>e.to_string()};}},
            Some(Action::Upload)=>self.start_direct_upload(ctx),
            Some(Action::Recover)=>{self.online.message="Recovering confirmed upload…".into();self.apply_confirmed_upload(ctx);},
            Some(Action::ExternalRecover)=>{if ask("Replace stale upload project?","Only proceed after independently reviewing the changeset and obtaining a fresh extract covering the entire edited area and all affected dependencies. This replaces the saved project's graph with that current extract, retaining the pre-upload snapshot in the journal. It does not repeat the upload."){if let Some(path)=pick("Current OSM XML",&["osm","xml"]){let result=load_text(&path).and_then(|s|osm_io::read_osm(&s)).and_then(|g|online::recover_external(&self.online.dir,&self.recovery,g)).and_then(|(p,path)|{self.install(ctx,p)?;self.project_path=Some(path);Ok(())});self.online.message=match result{Ok(())=>"Current baseline restored. Close changeset if necessary, then archive journal.".into(),Err(e)=>e};}}},
            Some(Action::Close)=>{let session=self.online.session.clone().unwrap();let dir=self.online.dir.clone();if ask("Close changeset only?","This sends only a changeset close request. It does not repeat map changes."){self.online.start(ctx,move||Outcome::Close(online::retry_close(&dir,&session)));}},
            Some(Action::Archive)|Some(Action::ArchiveVerified)=>{let verified=matches!(action,Some(Action::ArchiveVerified));let message=if verified{"Have you independently confirmed that the changeset did not commit ANY of the submitted edits? If it did commit or you are unsure, cancel. The journal will be archived, not deleted."}else{"Archive the resolved journal? Its snapshot and receipt will remain on disk."};if ask("Archive upload journal",message){if self.online.dir.join("applied").is_file(){let loaded=online::read_journal(&self.online.dir).and_then(|j|project::read(&j.project_path).map(|p|(p,j.project_path))).and_then(|(p,path)|{self.install(ctx,p)?;self.project_path=Some(path);Ok(())});if let Err(e)=loaded{self.online.message=format!("Cannot reload reconciled project: {e}");return;}}self.online.message=match online::archive(&self.online.dir,verified){Ok(p)=>format!("Journal archived at {}. Refresh stale OSM baseline before retrying rejected edits.",p.display()),Err(e)=>e};}},
            None=>{}
        }
    }
}
