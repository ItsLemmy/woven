use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::model::http::Fresh;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oauth {
    pub words: &'static str,
    pub issuer: &'static str,
    pub client: &'static str,
    pub scope: &'static str,
    pub port: u16,
    pub path: &'static str,
    pub extra: &'static [(&'static str, &'static str)],
}

impl Oauth {
    pub fn offered(&self) -> bool {
        !self.client.is_empty()
    }

    fn redirect(&self) -> String {
        format!("http://localhost:{}{}", self.port, self.path)
    }

    pub fn authorize(&self, challenge: &str, state: &str) -> String {
        let mut url = url::Url::parse(&format!("{}/oauth/authorize", self.issuer))
            .expect("an issuer is a URL");
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", self.client)
            .append_pair("redirect_uri", &self.redirect())
            .append_pair("scope", self.scope)
            .append_pair("code_challenge", challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", state)
            .extend_pairs(self.extra.iter().copied());
        url.into()
    }
}

#[derive(Clone, PartialEq)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub expires: u64,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tokens")
            .field("expires", &self.expires)
            .finish_non_exhaustive()
    }
}

impl Tokens {
    fn of(answer: &Value, refresh: &str, now: u64) -> Option<Self> {
        Some(Self {
            access: answer.get("access_token")?.as_str()?.to_string(),
            refresh: (answer.get("refresh_token").and_then(Value::as_str))
                .unwrap_or(refresh)
                .to_string(),
            expires: now
                + answer
                    .get("expires_in")
                    .and_then(Value::as_u64)
                    .unwrap_or(3600),
        })
    }

    fn json(&self) -> Value {
        json!({ "access": self.access, "refresh": self.refresh, "expires": self.expires })
    }

    pub fn read(path: &Path) -> Option<Self> {
        let kept: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        Some(Self {
            access: kept.get("access")?.as_str()?.to_string(),
            refresh: kept.get("refresh")?.as_str()?.to_string(),
            expires: kept.get("expires")?.as_u64()?,
        })
    }

    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let fresh = path.with_extension("new");
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&fresh)?;
        file.write_all(self.json().to_string().as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&fresh, path)
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn random(bytes: usize) -> String {
    let mut random = vec![0u8; bytes];
    getrandom::fill(&mut random).expect("the system has no random numbers");
    URL_SAFE_NO_PAD.encode(random)
}

pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(30)))
        .max_redirects(0)
        .build()
        .into()
}

fn token(oauth: &Oauth, form: &[(&str, &str)], refresh: &str) -> Result<Tokens, Ended> {
    let response = agent()
        .post(format!("{}/oauth/token", oauth.issuer))
        .send_form(form.iter().copied())
        .map_err(|_| Ended::Failed)?;
    let status = response.status().as_u16();
    let body = response
        .into_body()
        .read_to_string()
        .map_err(|_| Ended::Failed)?;
    if !(200..300).contains(&status) {
        return Err(match status {
            400 | 401 => Ended::Refused,
            _ => Ended::Failed,
        });
    }
    let answer: Value = serde_json::from_str(&body).map_err(|_| Ended::Failed)?;
    Tokens::of(&answer, refresh, now()).ok_or(Ended::Failed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Cancelled,
    Refused,
    Failed,
}

#[derive(Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    fn cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

const PATIENCE: Duration = Duration::from_secs(600);
const SIGNED_IN: &str = "<!doctype html><meta charset=utf-8><title>Signed in</title>\
<body style=\"font:16px system-ui;margin:4em auto;max-width:28em\">\
<p>You're signed in. You can close this tab and go back to woven.</p>";
const NOT_SIGNED_IN: &str = "<!doctype html><meta charset=utf-8><title>Not signed in</title>\
<body style=\"font:16px system-ui;margin:4em auto;max-width:28em\">\
<p>That sign-in didn't finish. Go back to woven to try again.</p>";

pub struct Started {
    pub page: String,
    listener: TcpListener,
    verifier: String,
    state: String,
}

pub fn start(oauth: &Oauth) -> std::io::Result<Started> {
    let listener = TcpListener::bind(("127.0.0.1", oauth.port))?;
    listener.set_nonblocking(true)?;
    let verifier = random(64);
    let state = random(32);
    Ok(Started {
        page: oauth.authorize(&challenge(&verifier), &state),
        listener,
        verifier,
        state,
    })
}

impl Started {
    pub fn finish(self, oauth: &Oauth, cancel: &Cancel) -> Result<Tokens, Ended> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if cancel.cancelled() {
                return Err(Ended::Cancelled);
            }
            if Instant::now() > deadline {
                return Err(Ended::Cancelled);
            }
            let stream = match self.listener.accept() {
                Ok((stream, _)) => stream,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                Err(_) => return Err(Ended::Failed),
            };
            let Some(heard) = self.heard(stream, oauth) else {
                continue;
            };
            let code = heard?;
            let redirect = oauth.redirect();
            let form = [
                ("grant_type", "authorization_code"),
                ("code", code.as_str()),
                ("redirect_uri", redirect.as_str()),
                ("client_id", oauth.client),
                ("code_verifier", self.verifier.as_str()),
            ];
            return token(oauth, &form, "");
        }
    }

    fn heard(&self, mut stream: TcpStream, oauth: &Oauth) -> Option<Result<String, Ended>> {
        _ = stream.set_nonblocking(false);
        _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).ok()?;
        let target = line.split_whitespace().nth(1)?;
        let url = url::Url::parse(&format!("http://localhost{target}")).ok()?;
        if url.path() != oauth.path {
            _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nconnection: close\r\n\r\n");
            return None;
        }
        let pair = |name: &str| {
            (url.query_pairs())
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
        };
        let code = (pair("state").as_deref() == Some(self.state.as_str()))
            .then(|| pair("code"))
            .flatten();
        let page = match code {
            Some(_) => SIGNED_IN,
            None => NOT_SIGNED_IN,
        };
        _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\n\
             cache-control: no-store\r\nconnection: close\r\n\r\n{page}",
            page.len()
        );
        Some(code.ok_or(Ended::Refused))
    }
}

pub struct Session {
    oauth: &'static Oauth,
    path: PathBuf,
    tokens: Mutex<Option<Tokens>>,
}

const EARLY: u64 = 60;

impl Session {
    pub fn new(oauth: &'static Oauth, path: PathBuf, tokens: Tokens) -> Self {
        Self {
            oauth,
            path,
            tokens: Mutex::new(Some(tokens)),
        }
    }

    pub fn kept(oauth: &'static Oauth, path: PathBuf) -> Option<Self> {
        let tokens = Tokens::read(&path)?;
        Some(Self::new(oauth, path, tokens))
    }

    pub fn signed_in(&self) -> bool {
        self.tokens.lock().unwrap().is_some()
    }

    pub fn sign_out(&self) {
        self.tokens.lock().unwrap().take();
        _ = std::fs::remove_file(&self.path);
    }

    fn renewed(&self, refresh: &str) -> Result<Tokens, Ended> {
        let form = [
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
            ("client_id", self.oauth.client),
            ("scope", "openid profile email"),
        ];
        let renewed = token(self.oauth, &form, refresh);
        match &renewed {
            Ok(tokens) => {
                if tokens.write(&self.path).is_err() {
                    log!("agents: a renewed sign-in couldn't be kept");
                }
            }
            Err(Ended::Refused) => _ = std::fs::remove_file(&self.path),
            Err(_) => {}
        }
        renewed
    }
}

impl Fresh for Session {
    fn token(&self, stale: bool) -> Option<String> {
        let mut tokens = self.tokens.lock().unwrap();
        let kept = tokens.as_ref()?;
        if !stale && kept.expires > now() + EARLY {
            return Some(kept.access.clone());
        }
        let refresh = kept.refresh.clone();
        match self.renewed(&refresh) {
            Ok(renewed) => {
                let access = renewed.access.clone();
                *tokens = Some(renewed);
                Some(access)
            }
            Err(Ended::Refused) => {
                tokens.take();
                None
            }
            Err(_) if stale => None,
            Err(_) => tokens.as_ref().map(|kept| kept.access.clone()),
        }
    }
}

#[cfg(test)]
mod tests;
