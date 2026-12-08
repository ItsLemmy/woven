use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use super::*;
use crate::model::tests::{Answer, stand};

fn answered(body: Value) -> Answer {
    let body = body.to_string();
    Answer::Send(format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
         connection: close\r\n\r\n{body}",
        body.len()
    ))
}

fn refused() -> Answer {
    Answer::Send("HTTP/1.1 400 Bad\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}".into())
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn oauth(issuer: &str, port: u16) -> &'static Oauth {
    Box::leak(Box::new(Oauth {
        words: "Continue with Test",
        issuer: Box::leak(issuer.to_string().into_boxed_str()),
        client: "app_test",
        scope: "openid offline_access",
        port,
        path: "/auth/callback",
        extra: &[("id_token_add_organizations", "true")],
    }))
}

fn visit(port: u16, target: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(stream, "GET {target} HTTP/1.1\r\nhost: localhost\r\n\r\n").unwrap();
    let mut page = String::new();
    _ = stream.read_to_string(&mut page);
    page
}

fn store(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oauth-{name}-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    dir.join("accounts").join("openai.json")
}

#[test]
fn the_challenge_is_the_verifiers_sha256_in_url_safe_base64() {
    assert_eq!(
        challenge("dBjftJeZ4CVP-mJ92K1JXEzMJGU6oQ6tOk7QjQhJR6c"),
        "JcfUAn2KY5gRY60T4N7109t3v1Q8XHXptPIo4W5yGU8"
    );
}

#[test]
fn the_sign_in_page_asks_for_a_code_with_a_challenge_and_the_loopback_redirect() {
    let page = oauth("https://auth.example", 1455).authorize("the-challenge", "the-state");
    let url = url::Url::parse(&page).unwrap();
    assert_eq!(url.path(), "/oauth/authorize");
    let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    let has = |key: &str, value: &str| pairs.contains(&(key.into(), value.into()));
    assert!(has("response_type", "code"));
    assert!(has("client_id", "app_test"));
    assert!(has("redirect_uri", "http://localhost:1455/auth/callback"));
    assert!(has("code_challenge", "the-challenge"));
    assert!(has("code_challenge_method", "S256"));
    assert!(has("state", "the-state"));
    assert!(has("id_token_add_organizations", "true"));
}

#[test]
fn an_unregistered_client_offers_no_sign_in() {
    assert!(oauth("https://auth.example", 1).offered());
    let none = Oauth {
        client: "",
        ..*oauth("https://auth.example", 1)
    };
    assert!(!none.offered());
}

#[test]
fn the_redirects_code_with_its_state_is_traded_for_tokens_with_the_verifier() {
    let issuer = stand(vec![answered(json!({
        "access_token": "the-access", "refresh_token": "the-refresh", "expires_in": 3600,
    }))]);
    let port = free_port();
    let oauth = oauth(&issuer.base, port);
    let started = start(oauth).unwrap();
    let state = url::Url::parse(&started.page)
        .unwrap()
        .query_pairs()
        .find(|(key, _)| key == "state")
        .map(|(_, value)| value.into_owned())
        .unwrap();
    let verifier = started.verifier.clone();
    let cancel = Cancel::default();
    let finishing = std::thread::spawn(move || started.finish(oauth, &cancel));
    assert!(visit(port, "/favicon.ico").starts_with("HTTP/1.1 404"));
    let page = visit(port, &format!("/auth/callback?code=the-code&state={state}"));
    assert!(page.contains("You're signed in."));
    let tokens = finishing.join().unwrap().unwrap();
    assert_eq!(
        (tokens.access.as_str(), tokens.refresh.as_str()),
        ("the-access", "the-refresh")
    );
    let seen = issuer.seen.lock().unwrap();
    assert!(seen[0].head.starts_with("post /oauth/token"));
    let form: Vec<(String, String)> = url::form_urlencoded::parse(seen[0].body.as_bytes())
        .into_owned()
        .collect();
    assert!(form.contains(&("code".into(), "the-code".into())));
    assert!(form.contains(&("code_verifier".into(), verifier)));
    assert!(form.contains(&("grant_type".into(), "authorization_code".into())));
}

#[test]
fn a_redirect_with_another_state_signs_nothing_in() {
    let port = free_port();
    let oauth = oauth("http://127.0.0.1:9", port);
    let started = start(oauth).unwrap();
    let cancel = Cancel::default();
    let finishing = std::thread::spawn(move || started.finish(oauth, &cancel));
    let page = visit(port, "/auth/callback?code=stolen&state=someone-elses");
    assert!(page.contains("didn't finish"));
    assert_eq!(finishing.join().unwrap(), Err(Ended::Refused));
}

#[test]
fn a_cancelled_sign_in_ends_and_frees_its_port() {
    let port = free_port();
    let oauth = oauth("http://127.0.0.1:9", port);
    let started = start(oauth).unwrap();
    let cancel = Cancel::default();
    cancel.cancel();
    assert_eq!(started.finish(oauth, &cancel), Err(Ended::Cancelled));
    assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
}

#[test]
fn an_expired_token_is_renewed_on_demand_and_kept_for_this_user_only() {
    let issuer = stand(vec![answered(json!({
        "access_token": "renewed-access", "expires_in": 3600,
    }))]);
    let path = store("renewed");
    let old = Tokens {
        access: "old-access".into(),
        refresh: "the-refresh".into(),
        expires: 0,
    };
    old.write(&path).unwrap();
    let session = Session::kept(oauth(&issuer.base, 1), path.clone()).unwrap();
    assert_eq!(session.token(false).as_deref(), Some("renewed-access"));
    assert_eq!(session.token(false).as_deref(), Some("renewed-access"));
    assert_eq!(issuer.seen.lock().unwrap().len(), 1);
    let kept = Tokens::read(&path).unwrap();
    assert_eq!(
        (kept.access.as_str(), kept.refresh.as_str()),
        ("renewed-access", "the-refresh")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn a_refused_renewal_signs_out() {
    let issuer = stand(vec![refused()]);
    let path = store("refused");
    let tokens = Tokens {
        access: "old-access".into(),
        refresh: "revoked".into(),
        expires: u64::MAX / 2,
    };
    tokens.write(&path).unwrap();
    let session = Session::kept(oauth(&issuer.base, 1), path.clone()).unwrap();
    assert_eq!(session.token(false).as_deref(), Some("old-access"));
    assert_eq!(session.token(true), None);
    assert!(!session.signed_in() && !path.exists());
}

#[test]
fn sign_out_forgets_the_tokens() {
    let path = store("out");
    let tokens = Tokens {
        access: "a".into(),
        refresh: "r".into(),
        expires: u64::MAX / 2,
    };
    tokens.write(&path).unwrap();
    let session = Session::kept(oauth("http://127.0.0.1:9", 1), path.clone()).unwrap();
    session.sign_out();
    assert_eq!(session.token(false), None);
    assert!(!path.exists());
}

#[test]
fn tokens_never_show_in_debug_output() {
    let tokens = Tokens {
        access: "secret-access".into(),
        refresh: "secret-refresh".into(),
        expires: 9,
    };
    let shown = format!("{tokens:?}");
    assert!(!shown.contains("secret"), "{shown}");
}
