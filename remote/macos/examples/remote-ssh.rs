//! One process per pane. The first bounded stdin frame carries credentials.
use remote_manager_mac::{
    host,
    sessions::{Inbox, Input, Output, Request},
    ssh_session,
};
use serde::Deserialize;
use std::{
    io::{self, BufRead, Read, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
};
use zeroize::Zeroizing;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    host: String,
    port: u16,
    user: String,
    password: String,
    fingerprint: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Keys {
    input: String,
}

fn frame(reader: &mut impl BufRead) -> Option<Zeroizing<String>> {
    let mut line = Zeroizing::new(String::new());
    reader.take(131072).read_line(&mut line).ok()?;
    line.ends_with('\n').then_some(line)
}
fn request(line: &str) -> Option<Request> {
    let login: Login = serde_json::from_str(line).ok()?;
    let password = Zeroizing::new(login.password);
    if !host(&login.host)
        || login.port == 0
        || login.user.trim().is_empty()
        || login.user.len() > 256
        || login.user.contains(char::is_control)
        || password.is_empty()
        || password.len() > 4096
    {
        return None;
    }
    Some(Request {
        host: login.host,
        port: login.port,
        user: login.user,
        password,
        pin: login.fingerprint,
    })
}
fn send(value: serde_json::Value) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{value}")?;
    stdout.flush()
}
fn session(req: Request) -> io::Result<()> {
    let (tx, rx) = mpsc::sync_channel(128);
    let cancelled = Arc::new(AtomicBool::new(false));
    let inbox = Inbox::new(rx, cancelled.clone());
    thread::spawn(move || {
        let mut stdin = io::stdin().lock();
        while let Some(line) = frame(&mut stdin) {
            let Ok(keys) = serde_json::from_str::<Keys>(&line) else {
                break;
            };
            if keys.input.len() > 65536
                || tx.try_send(Input::Text(keys.input.into_bytes())).is_err()
            {
                break;
            }
        }
        cancelled.store(true, Ordering::Release);
    });
    let (out, events) = mpsc::sync_channel(64);
    let worker = thread::spawn(move || ssh_session::run(req, inbox, out));
    let mut vt = vt100::Parser::new(24, 80, 0);
    for event in events {
        match event {
            Output::Connected => send(serde_json::json!({"status":"live"}))?,
            Output::Terminal(bytes) => {
                vt.process(&bytes);
                send(serde_json::json!({"screen":vt.screen().contents()}))?;
            }
            _ => break,
        }
    }
    let _ = worker.join();
    Ok(())
}
fn main() {
    // Drop stdin's guard before the session input thread acquires it.
    let login = frame(&mut io::stdin().lock()).and_then(|line| request(&line));
    if let Some(req) = login {
        let _ = session(req);
    }
    let _ = send(serde_json::json!({"status":"closed"}));
}
#[test]
fn rejects_invalid_frames() {
    assert!(frame(&mut &b"partial"[..]).is_none());
    assert!(frame(&mut &[b'x'; 131073][..]).is_none());
    assert!(
        request(r#"{"host":"x","port":0,"user":"user","password":"test","fingerprint":"x"}"#)
            .is_none()
    );
}
