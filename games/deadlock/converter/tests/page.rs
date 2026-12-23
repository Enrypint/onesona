//! The page's server answers its own page and nobody else.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::mpsc::channel;

/// Starts a server and returns its host and token.
fn start(home: &Path) -> (String, String) {
    let (sender, address) = channel();
    let home = home.to_owned();
    std::thread::spawn(move || sona_deadlock::page::serve(&home, |url| sender.send(url.to_owned()).unwrap()));
    let address = address.recv().unwrap();
    let (host, token) = address.strip_prefix("http://").and_then(|rest| rest.split_once("/#")).unwrap();
    (host.into(), token.into())
}

/// Sends one request and returns the reply from its status on.
fn ask(server: &str, line: &str, host: &str, token: &str, body: &[u8]) -> String {
    let mut stream = TcpStream::connect(server).unwrap();
    let length = body.len();
    write!(stream, "{line} HTTP/1.1\r\nHost: {host}\r\nX-Token: {token}\r\nContent-Length: {length}\r\n\r\n").unwrap();
    stream.write_all(body).unwrap();
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).unwrap();
    String::from_utf8_lossy(&reply).split_once(' ').unwrap().1.to_owned()
}

#[test]
fn answers_only_its_own_page() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("deadlock.json"), "{}").unwrap();
    let (host, token) = &start(home.path());

    assert!(ask(host, "GET /", "evil.example", "", b"").starts_with("403"));
    for change in ["/avatars", "/tools", "/build", "/install"] {
        assert!(ask(host, &format!("POST {change}"), host, "guess", b"").starts_with("403"), "{change}");
    }
    let page = ask(host, "GET /", host, "", b"");
    assert!(page.starts_with("200") && !page.contains(token));

    assert!(ask(host, "GET /heroes/../../deadlock.json", host, "", b"").starts_with("404"));
    let order = br#"{ "avatar": "../deadlock.json", "hero": "rem", "toggles": [] }"#;
    assert!(ask(host, "POST /build", host, token, order).contains("this avatar is gone"));
    assert!(ask(host, "POST /install", host, token, b"").contains("nothing new to install"));
}

#[test]
fn keeps_dropped_avatars() {
    let home = tempfile::tempdir().unwrap();
    let (host, token) = &start(home.path());

    let pip = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../avatars/pip");
    let pip = sona::Package::read_folder(pip.as_ref()).unwrap().zip().unwrap();
    // Twice, because a newer version replaces the old one.
    for _ in 0..2 {
        let added = ask(host, "POST /avatars", host, token, &pip);
        assert!(added.starts_with("200") && added.ends_with("\"dev.sona.pip.sona\""), "{added}");
    }
    assert!(ask(host, "POST /avatars", host, token, b"no avatar").starts_with("400"));
    assert_eq!(std::fs::read_dir(home.path().join("avatars")).unwrap().count(), 1);
    assert_eq!(ask(host, "GET /avatars", host, "", b"").matches("Red jacket").count(), 1);
}
