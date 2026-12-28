// SPDX-License-Identifier: LicenseRef-PolarMapper-Community-1.1
//! Shared transport for the editor. Each service has one synchronous lane.
//! Keep the guard through body consumption, including on rate-limited replies.
use crate::{
    geometry::R,
    model::Entity,
    online::Server,
    project::{Project, Raster},
};
use reqwest::{
    blocking::{Client, RequestBuilder},
    header::RETRY_AFTER,
};
use std::{
    io::Read,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime},
};
pub const UA: &str = concat!(
    "PolarMapper/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/c933103/PolarMapper)"
);
pub fn client() -> R<Client> {
    Client::builder()
        .user_agent(UA)
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(55))
        .build()
        .map_err(|_| "HTTPS client setup failed".into())
}

#[derive(Default)]
struct Pace {
    next: Option<Instant>,
    strikes: u32,
}
static OSM: Mutex<Pace> = Mutex::new(Pace {
    next: None,
    strikes: 0,
});
static OVERPASS: Mutex<Pace> = Mutex::new(Pace {
    next: None,
    strikes: 0,
});
pub struct Reply {
    response: reqwest::blocking::Response,
    pub(crate) cooldown: Option<String>,
    _lane: MutexGuard<'static, Pace>,
}
impl std::ops::Deref for Reply {
    type Target = reqwest::blocking::Response;
    fn deref(&self) -> &Self::Target {
        &self.response
    }
}
impl Read for Reply {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        self.response.read(b)
    }
}
fn retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    let v = value.trim();
    if let Ok(n) = v.parse::<u64>() {
        return Some(Duration::from_secs(n));
    }
    Some(
        httpdate::parse_http_date(v)
            .ok()?
            .duration_since(now)
            .unwrap_or_default(),
    )
}
impl Pace {
    fn record(
        &mut self,
        code: u16,
        hint: Option<Duration>,
        interval: Duration,
        now: Instant,
    ) -> Duration {
        let delay = if matches!(code, 429 | 502 | 503 | 504 | 509) {
            self.strikes = (self.strikes + 1).min(7);
            let base = if matches!(code, 429 | 509) { 15 } else { 2 };
            // An error must never shorten the service's normal request interval.
            Duration::from_secs(base)
                .max(interval)
                .saturating_mul(1 << (self.strikes - 1))
                .min(Duration::from_secs(300))
                .max(interval)
                .max(hint.unwrap_or_default())
        } else {
            if (200..300).contains(&code) {
                self.strikes = self.strikes.saturating_sub(1)
            }
            interval
        };
        self.next = now
            .checked_add(delay)
            .or_else(|| now.checked_add(Duration::from_secs(86400 * 365)));
        delay
    }
}
fn limited(code: u16, delay: Duration) -> String {
    format!(
        "HTTP {code} • server busy or rate limited. Wait at least {} s before another request.",
        delay.as_secs_f64().ceil()
    )
}
fn request(
    builder: RequestBuilder,
    lane: &'static Mutex<Pace>,
    interval: Duration,
    readonly: bool,
) -> R<Reply> {
    let mut gate = lane.lock().map_err(|_| "Request queue unavailable")?;
    for attempt in 0..=2 {
        if let Some(wait) = gate
            .next
            .and_then(|t| t.checked_duration_since(Instant::now()))
        {
            if wait > Duration::from_secs(30) {
                return Err(format!(
                    "Service cooling down. Try again in {} s.",
                    wait.as_secs_f64().ceil()
                ));
            }
            std::thread::sleep(wait);
        }
        let req = builder.try_clone().ok_or("Unsupported streaming request")?;
        let response = match req.send() {
            Ok(r) => r,
            Err(e) => {
                gate.record(503, None, interval, Instant::now());
                if readonly && attempt < 2 && (e.is_timeout() || e.is_connect()) {
                    continue;
                }
                return Err("HTTPS request failed".into());
            }
        };
        let code = response.status().as_u16();
        let hint = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|h| h.to_str().ok())
            .and_then(|s| retry_after(s, SystemTime::now()));
        let delay = gate.record(code, hint, interval, Instant::now());
        if matches!(code, 429 | 502 | 503 | 504 | 509) {
            if readonly && attempt < 2 && delay <= Duration::from_secs(30) {
                continue;
            }
            if readonly {
                return Err(limited(code, delay));
            }
        }
        return Ok(Reply {
            response,
            cooldown: matches!(code, 429 | 509 | 502 | 503 | 504).then(|| limited(code, delay)),
            _lane: gate,
        });
    }
    unreachable!()
}
pub fn osm_read(req: RequestBuilder) -> R<Reply> {
    request(req, &OSM, Duration::from_secs(1), true)
}
pub fn overpass_read(req: RequestBuilder) -> R<Reply> {
    request(req, &OVERPASS, Duration::from_secs(5), true)
}
pub(crate) fn once(req: RequestBuilder) -> R<Reply> {
    request(req, &OSM, Duration::from_secs(1), false)
}

pub struct Limits {
    pub area: f64,
    changes: usize,
    nodes: usize,
    members: usize,
    denied: regex::RegexSet,
}
impl Limits {
    fn parse(bytes: &[u8], write: bool) -> R<Self> {
        let v: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|_| "Invalid OSM capabilities")?;
        let api = &v["api"];
        let version = |field: &str| {
            api["version"][field]
                .as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|x| x.is_finite())
                .ok_or("Invalid API version")
        };
        if version("minimum")? > 0.6 || version("maximum")? < 0.6 {
            return Err("OSM server does not support API 0.6".into());
        }
        for name in ["api", "database"] {
            match api["status"][name].as_str() {
                Some("online") => (),
                Some("readonly") if !write => (),
                _ => return Err(format!("OSM {name} unavailable for this operation")),
            }
        }
        let max = |key: &str, field: &str| {
            api[key][field]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .filter(|&n| n > 0)
                .ok_or_else(|| format!("Invalid {key} limit"))
        };
        let patterns = v
            .pointer("/policy/imagery/blacklist")
            .and_then(|x| x.as_array())
            .ok_or("Missing server imagery policy")?
            .iter()
            .map(|x| x["regex"].as_str().ok_or("Invalid imagery policy"))
            .collect::<Result<Vec<_>, _>>()?;
        let denied = regex::RegexSetBuilder::new(patterns)
            .case_insensitive(true)
            .size_limit(2_000_000)
            .build()
            .map_err(|_| "Unsupported imagery policy expression")?;
        Ok(Self {
            area: api["area"]["maximum"]
                .as_f64()
                .filter(|a| *a > 0.)
                .ok_or("Missing map area limit")?,
            changes: max("changesets", "maximum_elements")?,
            nodes: max("waynodes", "maximum")?,
            members: max("relationmembers", "maximum")?,
            denied,
        })
    }
    pub fn fetch(c: &Client, server: Server, write: bool) -> R<Self> {
        let r = osm_read(c.get(format!("{}/capabilities.json", server.api())))?;
        if !r.status().is_success() {
            return Err(format!("OSM capabilities: HTTP {}", r.status()));
        }
        let mut bytes = Vec::new();
        r.take(262145)
            .read_to_end(&mut bytes)
            .map_err(|_| "Incomplete capabilities response")?;
        if bytes.len() > 262144 {
            return Err("Capabilities response too large".into());
        }
        Self::parse(&bytes, write)
    }
    fn source(&self, s: &str) -> R<()> {
        if self.denied.is_match(s) {
            return Err("Imagery URL prohibited by OSM policy. Remove that source and review affected edits.".into());
        }
        Ok(())
    }
    fn raster(&self, r: &Raster) -> R<()> {
        self.source(&r.source)?;
        self.source(&r.license)?;
        for f in &r.files {
            self.source(&f.to_string())?
        }
        Ok(())
    }
    pub fn validate(&self, p: &Project) -> R<()> {
        let keys = p.graph.changed(&p.baseline);
        if keys.len() > self.changes {
            return Err(format!(
                "Server allows {} changes per changeset",
                self.changes
            ));
        }
        self.source(&p.source)?;
        self.source(&p.imagery_used)?;
        for r in &p.rasters {
            self.raster(r)?
        }
        for k in keys {
            match p.graph.entity(k) {
                Some(Entity::Way(w)) if w.refs.len() > self.nodes => {
                    return Err(format!("{k} exceeds server way node limit {}", self.nodes))
                }
                Some(Entity::Relation(r)) if r.members.len() > self.members => {
                    return Err(format!(
                        "{k} exceeds server relation member limit {}",
                        self.members
                    ))
                }
                _ => (),
            }
            if let Some(t) = p.graph.tags(k) {
                for (key, value) in t {
                    if key == "source" || key.starts_with("source:") || key == "imagery_used" {
                        self.source(value)?
                    }
                }
            }
        }
        Ok(())
    }
}
pub fn offline_policy() -> R<Limits> {
    Limits::parse(
        include_bytes!("../tests/fixtures/osm-capabilities.json"),
        false,
    )
}
pub fn check_raster(r: &Raster) -> R<()> {
    offline_policy()?.raster(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pacing_obeys_seconds_dates_long_delays_and_recovery() {
        let now = SystemTime::UNIX_EPOCH;
        assert_eq!(
            retry_after("Thu, 01 Jan 1970 00:00:20 GMT", now),
            Some(Duration::from_secs(20))
        );
        assert_eq!(retry_after(" 320 ", now), Some(Duration::from_secs(320)));
        assert_eq!(retry_after("bad", now), None);
        let mut p = Pace::default();
        let t = Instant::now();
        let mut run = |status, hint| p.record(status, hint, Duration::from_secs(1), t).as_secs();
        assert_eq!(run(429, None), 15);
        assert_eq!(run(429, None), 30);
        assert_eq!(run(429, retry_after("7200", now)), 7200);
        assert_eq!(run(200, None), 1);
        assert_eq!(run(503, None), 8);
    }
    #[test]
    fn overpass_failures_preserve_the_interval_and_increase_backoff() {
        let mut pace = Pace::default();
        let now = Instant::now();
        let interval = Duration::from_secs(5);
        for (status, retry_after, expected) in [
            (503, 1, 5),
            (502, 0, 10),
            (504, 0, 20),
            (429, 180, 180),
            (200, 0, 5),
        ] {
            let wait = pace.record(
                status,
                Some(Duration::from_secs(retry_after)),
                interval,
                now,
            );
            assert_eq!(wait, Duration::from_secs(expected));
            assert_eq!(pace.next, Some(now + wait));
        }
    }
    #[test]
    fn production_fixture_enforces_status_versions_limits_and_sources() {
        let mut v: serde_json::Value =
            serde_json::from_slice(include_bytes!("../tests/fixtures/osm-capabilities.json"))
                .unwrap();
        let parse = |v: &serde_json::Value, w| Limits::parse(v.to_string().as_bytes(), w);
        let l = parse(&v, true).unwrap();
        assert_eq!((l.changes, l.nodes, l.members), (10000, 2000, 32000));
        assert!(l.source("https://maps.google.com/foo").is_err());
        assert!(l.source("https://data.pgc.umn.edu/aerial").is_ok());
        v["api"]["status"]["api"] = "readonly".into();
        assert!(parse(&v, true).is_err() && parse(&v, false).is_ok());
        v["api"]["version"]["minimum"] = "0.7".into();
        assert!(parse(&v, false).is_err());
        assert!(UA.contains(env!("CARGO_PKG_VERSION")));
    }
}

#[cfg(test)]
mod wire_tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    fn serve(responses: &'static [&'static str]) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let socket = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/test", socket.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let mut requests = vec![];
            for status in responses {
                let (mut stream, _) = socket.accept().unwrap();
                let mut reader = BufReader::new(&stream);
                let mut headers = String::new();
                while reader.read_line(&mut headers).unwrap() > 0 && !headers.ends_with("\r\n\r\n")
                {
                }
                requests.push(headers);
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .unwrap();
            }
            requests
        });
        (url, thread)
    }
    fn local() -> Client {
        Client::builder()
            .no_proxy()
            .user_agent(UA)
            .retry(reqwest::retry::never())
            .build()
            .unwrap()
    }
    #[test]
    fn read_recovers_and_mutation_never_replays() {
        let lane = Box::leak(Box::new(Mutex::new(Pace::default())));
        let (url, worker) = serve(&[
            "429 Too Many Requests\r\nRetry-After: 1",
            "503 Busy\r\nRetry-After: 1",
            "200 OK",
            "429 Too Many Requests\r\nRetry-After: 120",
        ]);
        let c = local();
        let start = Instant::now();
        assert_eq!(
            request(c.get(&url), lane, Duration::ZERO, true)
                .unwrap()
                .status(),
            200
        );
        assert!(start.elapsed() >= Duration::from_secs(19));
        let err = request(c.post(&url), lane, Duration::ZERO, false)
            .unwrap()
            .cooldown
            .unwrap();
        assert!(err.contains("429") && err.contains("120"));
        assert!(request(c.get(&url), lane, Duration::ZERO, true)
            .err()
            .unwrap()
            .contains("cooling down"));
        let calls = worker.join().unwrap();
        assert!(calls.iter().all(|s| s.contains(UA)));
        assert_eq!(calls.iter().filter(|s| s.starts_with("POST ")).count(), 1);
    }
}
