//! Single-use out-of-band authorization. Only the public URL leaves the PC
//! before exchange. An OOB response has no callback state to compare, so
//! the local PKCE verifier is essential. Never downgrade to plain OAuth.
use super::*;

pub const OOB: &str = "urn:ietf:wg:oauth:2.0:oob";
const LIFETIME: Duration = Duration::from_secs(300);

pub struct PhoneLogin {
    server: Server,
    id: String,
    verifier: Zeroizing<String>,
    url: Url,
    started: Instant,
}

impl PhoneLogin {
    pub fn begin(server: Server, id: &str) -> R<Self> {
        if !valid_public_id(id) {
            return Err("Enter the public client ID of your registered OSM app.".into());
        }
        let verifier = Zeroizing::new(URL_SAFE_NO_PAD.encode(random::<32>()?));
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let state = URL_SAFE_NO_PAD.encode(random::<32>()?);
        let url = auth_url_for(server, id, &state, &challenge, OOB)?;
        Ok(Self {
            server,
            id: id.to_owned(),
            verifier,
            url,
            started: Instant::now(),
        })
    }
    pub fn url(&self) -> &str {
        self.url.as_str()
    }
    pub fn remaining(&self) -> Duration {
        LIFETIME.saturating_sub(self.started.elapsed())
    }
    pub fn finish(self, code: Zeroizing<String>) -> R<Session> {
        if self.remaining().is_zero() {
            return Err("QR expired. Start again.".into());
        }
        if !accepts_code(&code) {
            return Err("Invalid application code. Start again.".into());
        }
        exchange(self.server, &self.id, OOB, &code, &self.verifier)
    }
}
pub fn valid_public_id(id: &str) -> bool {
    (1..=256).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}
pub fn accepts_code(code: &str) -> bool {
    // Exclude MFA numbers, URLs, multiline messages and pasted form data.
    (16..=2048).contains(&code.len())
        && code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_~.".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn server_redirect_and_challenge_are_bound() {
        for server in [Server::Development, Server::Production] {
            let a = PhoneLogin::begin(server, "public-test-id").unwrap();
            let b = PhoneLogin::begin(server, "public-test-id").unwrap();
            assert_ne!(a.url(), b.url());
            assert!(a
                .url()
                .starts_with(&format!("{}/oauth2/authorize?", server.site())));
            assert!(!a.url().contains(a.verifier.as_str()));
            let p: BTreeMap<_, _> = a.url.query_pairs().into_owned().collect();
            assert_eq!(p.len(), 7);
            assert_eq!(p["redirect_uri"], OOB);
            assert_eq!(p["client_id"], "public-test-id");
            assert_eq!(p["scope"], "read_prefs write_api");
            assert_eq!(p["code_challenge_method"], "S256");
            assert_eq!(
                p["code_challenge"],
                URL_SAFE_NO_PAD.encode(Sha256::digest(a.verifier.as_bytes()))
            );
            assert_ne!(a.verifier.as_str(), b.verifier.as_str());
            assert!(a.remaining() <= LIFETIME && !a.remaining().is_zero());
        }
    }
    #[test]
    fn expired_or_invalid_requests_fail_before_network() {
        for id in [
            "",
            "a\nb",
            "fake&redirect_uri=https://invalid",
            "server test",
        ] {
            assert!(PhoneLogin::begin(Server::Development, id).is_err());
        }
        for c in [
            "123456",
            "https://example.org/return",
            "code=abcdefghijklmnopqrstuvwxyz",
            "1234567890123456\nabc",
        ] {
            assert!(!accepts_code(c));
        }
        let mut a = PhoneLogin::begin(Server::Development, "test").unwrap();
        a.started -= LIFETIME;
        assert!(a
            .finish(Zeroizing::new("synthetic_123456789".into()))
            .err()
            .unwrap()
            .contains("expired"));
    }
    #[test]
    fn token_exchange_uses_matching_redirect_and_verifier() {
        let a = PhoneLogin::begin(Server::Development, "test-id").unwrap();
        let req = token_request(
            &client().unwrap(),
            a.server,
            &a.id,
            OOB,
            "synthetic_123456789",
            &a.verifier,
        )
        .build()
        .unwrap();
        assert_eq!(req.method(), reqwest::Method::POST);
        assert_eq!(
            req.url().as_str(),
            "https://master.apis.dev.openstreetmap.org/oauth2/token"
        );
        let p: BTreeMap<_, _> =
            url::form_urlencoded::parse(req.body().unwrap().as_bytes().unwrap())
                .into_owned()
                .collect();
        assert_eq!(p.len(), 5);
        assert_eq!(p["redirect_uri"], OOB);
        assert_eq!(p["code_verifier"], *a.verifier);
        assert_eq!(p["code"], "synthetic_123456789");
        assert_eq!(p["client_id"], "test-id");
        assert_eq!(p["grant_type"], "authorization_code");
    }
}
