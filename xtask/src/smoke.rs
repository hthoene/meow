//! Starts the bundled Meow and checks from outside that it works: the interface, pages, an
//! extension with a background worker and a content script, an extension from another program, hidden
//! tabs, and a clean end. Then checks the launcher.

mod external;
mod installed;
mod page;

use std::{
    env,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    process::{Child, Command, ExitStatus},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::{bundle, bundle::Profile, cef::Target, error::Error, files};

const TIMEOUT: Duration = Duration::from_secs(60);
const PAUSE: Duration = Duration::from_millis(100);

/// `args` go to Meow.
pub(crate) fn check(root: &Path, args: &[&str]) -> Result<(), Error> {
    let bundle = bundle::create(root, Target::host()?, Profile::Debug)?;
    let data = env::temp_dir().join(format!("meow-smoke-{}", std::process::id()));
    files::create_folder(&data)?;
    let site = listen()?;
    let address = format!("http://127.0.0.1:{}", port(&site)?);
    thread::spawn(move || serve(&site));
    // The port is free again once the listener is gone.
    let devtools = port(&listen()?)?;

    let program = bundle
        .join("meow")
        .with_extension(env::consts::EXE_EXTENSION);
    let extension = root.join("xtask/fixtures/extension");
    let _entry = external::Entry::create(root, &data)?;
    let mut meow = Command::new(&program)
        .args(args)
        .arg(format!("--remote-debugging-port={devtools}"))
        .arg(format!("--load-extension={}", extension.display()))
        .arg(format!("{address}/first"))
        .arg(format!("{address}/start"))
        .env("MEOW_DATA", &data)
        .spawn()
        .map_err(|source| Error::Start {
            program: program.display().to_string(),
            source,
        })?;
    let result = drive(&mut meow, devtools);
    if result.is_err() {
        // It already ended if this fails.
        drop(meow.kill());
        drop(meow.wait());
    }
    let result = result.and_then(|()| installed::check(root, &bundle, args, &data, devtools));
    files::remove_folder(&data)?;
    result
}

fn drive(meow: &mut Child, devtools: u16) -> Result<(), Error> {
    let expected = [
        ("the interface", "url", "meow://ui/index.html"),
        // Only one of the two is ever shown, and the tab of the extension then covers that one.
        ("the first page", "title", "content script /first hidden"),
        ("the page", "title", "content script /start hidden"),
        (
            "the tab of the extension",
            "title",
            "content script /from-extension visible",
        ),
    ];
    wait(
        "the interface, two hidden pages and the visible tab of the extension",
        || {
            let targets = targets(devtools);
            let found = |(_, key, value): &(_, &str, &str)| {
                let is_match = |target: &&Value| target[*key] == *value;
                targets.iter().filter(is_match).count() == 1
            };
            expected.iter().all(found).then_some(())
        },
    )?;
    external::check(devtools)?;
    for (name, _, title) in &expected[1..] {
        wait(name, || {
            let targets = targets(devtools);
            let target = targets.iter().find(|target| target["title"] == *title)?;
            request(devtools, &format!("/json/close/{}", target["id"].as_str()?))
        })?;
    }
    // The window closes with its last tab, and Meow ends with its last window.
    let status: ExitStatus = wait("the end of Meow", || meow.try_wait().ok().flatten())?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Smoke(format!("a clean end, but got {status}")))
    }
}

fn wait<T>(name: &str, mut attempt: impl FnMut() -> Option<T>) -> Result<T, Error> {
    let start = Instant::now();
    while start.elapsed() < TIMEOUT {
        if let Some(result) = attempt() {
            return Ok(result);
        }
        thread::sleep(PAUSE);
    }
    Err(Error::Smoke(name.to_owned()))
}

/// Everything that the developer tools of Meow can inspect.
fn targets(devtools: u16) -> Vec<Value> {
    request(devtools, "/json/list")
        .and_then(|list| serde_json::from_str(&list).ok())
        .unwrap_or_default()
}

fn request(port: u16, path: &str) -> Option<String> {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    write!(stream, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").ok()?;
    let mut stream = BufReader::new(stream);
    let mut length = 0;
    loop {
        let mut line = String::new();
        stream.read_line(&mut line).ok()?;
        match line.trim_end().split_once(':') {
            Some((name, value)) if name.eq_ignore_ascii_case("content-length") => {
                length = value.trim().parse().ok()?;
            }
            None if line.trim().is_empty() => break,
            _ => {}
        }
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).ok()?;
    String::from_utf8(body).ok()
}

fn listen() -> Result<TcpListener, Error> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(Error::Network)
}

fn port(listener: &TcpListener) -> Result<u16, Error> {
    Ok(listener.local_addr().map_err(Error::Network)?.port())
}

/// Answers every request with an empty page. Browsers open connections that they never use, so each
/// one gets its own thread.
fn serve(site: &TcpListener) {
    for stream in site.incoming().flatten() {
        thread::spawn(|| answer(stream));
    }
}

fn answer(mut stream: TcpStream) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    while !lines.next().transpose()?.unwrap_or_default().is_empty() {}
    stream.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 15\r\nConnection: close\r\n\r\n<!doctype html>",
    )
}
