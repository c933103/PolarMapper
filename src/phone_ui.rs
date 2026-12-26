//! Local QR rendering. No URL shortener, clipboard polling, Discord API,
//! webview, loopback listener or phone-to-PC network service.
use super::*;
use polar_mapper::online::{
    phone::{self, PhoneLogin},
    Server,
};
use qrcode::{Color, EcLevel, QrCode};
use std::time::Duration;
use zeroize::{Zeroize, Zeroizing};

fn qr_pixels(value: &str) -> R<ColorImage> {
    let qr = QrCode::with_error_correction_level(value.as_bytes(), EcLevel::M)
        .map_err(|_| "Could not encode the sign-in address")?;
    let w = qr.width();
    let side = w + 8;
    let mut image = ColorImage::new([side, side], Color32::WHITE);
    for (i, color) in qr.into_colors().into_iter().enumerate() {
        if color == Color::Dark {
            image[(4 + i % w, 4 + i / w)] = Color32::BLACK;
        }
    }
    Ok(image)
}
fn texture(ctx: &egui::Context, url: &str) -> R<TextureHandle> {
    Ok(ctx.load_texture("OSM QR", qr_pixels(url)?, TextureOptions::NEAREST))
}
fn draw(ui: &mut egui::Ui, tex: &TextureHandle, limit: f32) {
    let ppp = ui.ctx().pixels_per_point();
    let modules = tex.size()[0] as f32;
    let scale = (limit.min(ui.available_width()) * ppp / modules)
        .floor()
        .max(1.);
    let size = Vec2::splat(modules * scale / ppp);
    ui.add(
        egui::Image::new((tex.id(), size))
            .alt_text("Scan with your phone camera to open OpenStreetMap"),
    );
}

pub(super) struct Registration {
    server: Server,
    qr: TextureHandle,
}
pub(super) fn setup(ui: &mut egui::Ui, server: Server, cached: &mut Option<Registration>) {
    ui.collapsing("First use • Register a public OSM application",|ui|{
        let url=format!("{}/oauth2/applications/new",server.site());
        if cached.as_ref().is_none_or(|r|r.server!=server){
            match texture(ui.ctx(),&url){
                Ok(qr)=>*cached=Some(Registration{server,qr}),
                Err(e)=>{ui.label(e);return;}
            }
        }
        ui.label("Register once per server. Scan this setup QR or open this address on a trusted device.");
        ui.monospace(url);
        ui.horizontal_top(|ui|{
            if let Some(reg)=cached {draw(ui,&reg.qr,172.);}
            ui.vertical(|ui|{
                ui.label("Name the app Polar Mapper. Leave Confidential unchecked. Enable read_prefs and write_api.");
                ui.label("Redirect URI for phone sign-in");
                ui.monospace(phone::OOB);
                if ui.button("Copy redirect URI").clicked(){ui.ctx().copy_text(phone::OOB.into());}
                ui.label("Enter only the public client ID below. Keep the secret private.");
            });
        });
    });
}

pub(super) struct PhoneView {
    login: PhoneLogin,
    server: Server,
    qr: TextureHandle,
    code: Zeroizing<String>,
    error: bool,
}
pub(super) enum Decision {
    Wait,
    Cancel,
    Expired,
    Submit,
}
impl PhoneView {
    pub(super) fn new(ctx: &egui::Context, server: Server, id: &str) -> R<Self> {
        let login = PhoneLogin::begin(server, id)?;
        let qr = texture(ctx, login.url())?;
        Ok(Self {
            login,
            server,
            qr,
            code: Zeroizing::new(String::new()),
            error: false,
        })
    }
    pub(super) fn finish(self) -> R<polar_mapper::online::Session> {
        self.login.finish(self.code)
    }
    fn paste(&mut self, text: &str) {
        self.code.zeroize();
        let clean = text.trim();
        self.error = !phone::accepts_code(clean);
        if !self.error {
            self.code.push_str(clean);
        }
    }
    pub(super) fn show(&mut self, ctx: &egui::Context) -> Decision {
        let remaining = self.login.remaining();
        if remaining.is_zero() {
            return Decision::Expired;
        }
        ctx.request_repaint_after(Duration::from_secs(1));
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return Decision::Cancel;
        }
        // A dedicated screen handles only explicit paste actions. No TextEdit
        // means no edit history containing the pasted code or selectable text.
        ctx.input_mut(|input| {
            input.events.retain_mut(|event| {
                if let egui::Event::Paste(s) = event {
                    self.paste(s);
                    s.zeroize();
                    false
                } else {
                    true
                }
            });
        });
        let mut decision = Decision::Wait;
        egui::CentralPanel::default().show(ctx,|ui|{
            egui::ScrollArea::vertical().show(ui,|ui|{
                ui.add_space(12.);
                ui.horizontal(|ui|{
                    ui.heading("Sign in with your phone");
                    ui.separator();
                    ui.strong(self.server.name());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                        if ui.button("Cancel (Esc)").clicked(){decision=Decision::Cancel;}
                    });
                });
                ui.separator();
                ui.add_space(12.);
                let width=ui.available_width().min(990.);
                ui.horizontal_top(|ui|{
                    ui.add_space((ui.available_width()-width).max(0.)*0.5);
                    let left=(width*0.43).min(398.);
                    ui.allocate_ui_with_layout(Vec2::new(left,0.),egui::Layout::top_down(egui::Align::Center),|ui|{
                        draw(ui,&self.qr,left-8.);
                        let t=remaining.as_secs()+1;
                        ui.monospace(format!("Local session   {}:{:02}",t/60,t%60));
                        ui.small("Only scan a QR you generated here.");
                    });
                    ui.add_space(15.);
                    ui.vertical(|ui|{
                        ui.set_width((width-left-40.).max(200.));
                        ui.heading("1   Approve on your phone");
                        ui.label("Scan the QR with your phone camera. Check the address before you sign in.");
                        ui.monospace(self.server.site());
                        ui.label("Approve Polar Mapper for account details and map editing. Copy the one-time application code OSM displays.");
                        ui.add_space(10.);
                        ui.heading("2   Transfer via private Discord");
                        ui.label("On your phone, send only that code to a private server where you are the only member. Use a channel with no bots, apps or logging integrations.");
                        ui.label("On this PC, copy the message text. Return here and press Ctrl+V or click Paste code.");
                        ui.add_space(8.);
                        ui.horizontal_wrapped(|ui|{
                            if ui.button("Paste code").clicked(){ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);}
                            if self.code.is_empty(){ui.label("Waiting for the application code");}
                            else{
                                ui.strong("Code received");
                                if ui.small_button("Clear").clicked(){self.code.zeroize();}
                            }
                        });
                        if self.error {ui.colored_label(Color32::LIGHT_RED,"Paste only the OSM application code. Check for extra text or formatting.");}
                        ui.add_space(8.);
                        ui.heading("3   Delete the Discord message immediately");
                        ui.label("After pasting, delete the message in Discord, then return here and finish. Clear the code from clipboard history on both devices.");
                        ui.add_space(6.);
                        ui.strong("Never send a password, MFA code, client secret, access token or QR screenshot.");
                        ui.small("Discord may retain copies after deletion. You can also paste via a trusted local transfer. Polar Mapper has no Discord access.");
                        ui.add_space(10.);
                        if ui.add_enabled(!self.code.is_empty(),egui::Button::new("Finish sign-in").min_size(Vec2::new(170.,34.))).clicked(){decision=Decision::Submit;}
                        ui.small("OSM can expire the code earlier. If it expires, start a fresh sign-in.");
                    });
                });
            });
        });
        decision
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paste_does_not_submit_or_retain_invalid_input() {
        let ctx = egui::Context::default();
        let mut p = PhoneView::new(&ctx, Server::Development, "fixture").unwrap();
        let mut input = egui::RawInput::default();
        input
            .events
            .push(egui::Event::Paste("  Example_Code_only_1234567\n".into()));
        let _ = ctx.run(input, |ctx| assert!(matches!(p.show(ctx), Decision::Wait)));
        assert_eq!(p.code.as_str(), "Example_Code_only_1234567");
        p.paste("wrong message");
        assert!(p.code.is_empty() && p.error);
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        });
        let _ = ctx.run(input, |ctx| {
            assert!(matches!(p.show(ctx), Decision::Cancel))
        });
    }
    #[test]
    fn offline_qr_fixture() {
        let login = PhoneLogin::begin(Server::Development, &"A".repeat(64)).unwrap();
        let image = qr_pixels(login.url()).unwrap();
        let w = image.size[0];
        assert_eq!(w, image.size[1]);
        assert!(w < 120);
        for y in 0..w {
            for x in 0..w {
                if x < 4 || y < 4 || x >= w - 4 || y >= w - 4 {
                    assert_eq!(image[(x, y)], Color32::WHITE);
                }
            }
        }
        // Test client only. This optional fixture contains a public URL and no verifier.
        if let Ok(dir) = std::env::var("POLAR_QR_TEST_DIR") {
            let data: Vec<u8> = image.pixels.iter().map(|p| p.r()).collect();
            let dir = PathBuf::from(dir);
            image::save_buffer(
                dir.join("qr.png"),
                &data,
                w as u32,
                w as u32,
                image::ColorType::L8,
            )
            .unwrap();
            std::fs::write(dir.join("expected.txt"), login.url()).unwrap();
        }
    }
}
