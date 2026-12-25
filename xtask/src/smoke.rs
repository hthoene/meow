//! Starts the bundled Meow and checks from outside that it works. Every part stands for itself, with its
//! own data and its own port for the developer tools. They run one after the other, because Meow closes a
//! menu once another window gets the focus.

mod above_page;
mod accounts;
mod add_on;
mod canvas;
mod downloads;
mod extensions;
mod external;
mod inspected;
mod installed;
mod page;
mod pdf;
mod private_windows;
mod profiles;
mod protected;
mod screen;
mod sleep;
mod tabs;
mod transfer;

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

use crate::{bundle, bundle::Profile, cef, cef::Target, error::Error, files, runner::report};

const TIMEOUT: Duration = Duration::from_secs(60);
const PAUSE: Duration = Duration::from_millis(100);

/// Gets the address of a server with empty pages.
type Part = fn(&Start<'_>, &str) -> Result<(), Error>;

/// New parts are added here.
const PARTS: [(&str, Part); 30] = [
    ("accounts-1", accounts::check),
    ("accounts-2", accounts::check),
    ("accounts-3", accounts::check),
    ("accounts-4", accounts::check),
    ("accounts-5", accounts::check),
    ("accounts-6", accounts::check),
    ("accounts-7", accounts::check),
    ("accounts-8", accounts::check),
    ("accounts-9", accounts::check),
    ("accounts-10", accounts::check),
    ("accounts-11", accounts::check),
    ("accounts-12", accounts::check),
    ("accounts-13", accounts::check),
    ("accounts-14", accounts::check),
    ("accounts-15", accounts::check),
    ("accounts-16", accounts::check),
    ("accounts-17", accounts::check),
    ("accounts-18", accounts::check),
    ("accounts-19", accounts::check),
    ("accounts-20", accounts::check),
    ("accounts-21", accounts::check),
    ("accounts-22", accounts::check),
    ("accounts-23", accounts::check),
    ("accounts-24", accounts::check),
    ("accounts-25", accounts::check),
    ("accounts-26", accounts::check),
    ("accounts-27", accounts::check),
    ("accounts-28", accounts::check),
    ("accounts-29", accounts::check),
    ("accounts-30", accounts::check),
];

/// `args` go to Meow.
pub(crate) fn check(root: &Path, args: &[&str]) -> Result<(), Error> {
    let target = Target::host()?;
    cef::imports::check(root, target)?;
    let bundle = bundle::create(root, target, Profile::Debug)?;
    let data = env::temp_dir().join(format!("meow-smoke-{}", std::process::id()));
    let site = listen()?;
    let address = format!("http://127.0.0.1:{}", port(&site)?);
    thread::spawn(move || serve(&site));

    let program = bundle
        .join("meow")
        .with_extension(env::consts::EXE_EXTENSION);
    let mut failed = Vec::new();
    for (name, check) in PARTS {
        let is_passed = report(name, || {
            let data = data.join(name);
            files::create_folder(&data)?;
            let start = Start {
                root,
                bundle: &bundle,
                program: &program,
                args,
                data: &data,
                // The port is free again once the listener is gone.
                devtools: port(&listen()?)?,
            };
            check(&start, &address)
        });
        if !is_passed {
            failed.push(name);
        }
    }
    // The last processes of Meow may still write something.
    wait("the end of all processes", || {
        files::remove_folder(&data).ok()
    })?;
    if failed.is_empty() {
        Ok(())
    } else {
        Err(Error::Checks(failed))
    }
}

/// How a part starts Meow.
struct Start<'a> {
    root: &'a Path,
    bundle: &'a Path,
    program: &'a Path,
    args: &'a [&'a str],
    data: &'a Path,
    devtools: u16,
}

impl Start<'_> {
    fn meow(&self, more: &[String]) -> Result<Child, Error> {
        Command::new(self.program)
            .args(self.args)
            .arg(format!("--remote-debugging-port={}", self.devtools))
            .args(more)
            .env("MEOW_DATA", self.data)
            .spawn()
            .map_err(|source| Error::Start {
                program: self.program.display().to_string(),
                source,
            })
    }
}

/// Never leaves Meow running after a failure.
fn supervise(
    mut meow: Child,
    action: impl FnOnce(&mut Child) -> Result<(), Error>,
) -> Result<(), Error> {
    let result = action(&mut meow);
    if result.is_err() {
        // It already ended if this fails.
        drop(meow.kill());
        drop(meow.wait());
    }
    result
}

/// Closes the tab with this address or title.
fn close(devtools: u16, key: &str, value: &str) -> Result<(), Error> {
    wait(value, || {
        let targets = targets(devtools);
        let target = targets.iter().find(|target| target[key] == *value)?;
        request(devtools, &format!("/json/close/{}", target["id"].as_str()?))
    })
    .map(drop)
}

/// The window closes with its last tab, and Meow ends with its last window.
fn wait_for_end(meow: &mut Child) -> Result<(), Error> {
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

/// Pages that show their cookies in their address. The first one also sets one.
const SET_COOKIE: &str = "/set-cookie";
const SHOW_COOKIE: &str = "/show-cookie";

/// Files with this in front of their name are saved instead of shown.
const DOWNLOAD: &str = "/download/";

/// Nothing is there.
const NO_RELEASES: &str = "/no-releases";

/// Answers every other request with an empty page. Browsers open connections that they never use, so each
/// one gets its own thread.
fn serve(site: &TcpListener) {
    for stream in site.incoming().flatten() {
        thread::spawn(|| answer(stream));
    }
}

fn answer(mut stream: TcpStream) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    let request = lines.next().transpose()?.unwrap_or_default();
    while !lines.next().transpose()?.unwrap_or_default().is_empty() {}
    let path = request.split(' ').nth(1).unwrap_or_default();
    let status = if path.starts_with(NO_RELEASES) {
        "404 Not Found"
    } else {
        "200 OK"
    };
    if path == add_on::HELD {
        add_on::hold();
    }
    let sets_cookie = path.starts_with(SET_COOKIE);
    let header = if sets_cookie {
        "Content-Type: text/html\r\nSet-Cookie: meow=1; Max-Age=86400\r\n"
    } else if path.starts_with(DOWNLOAD) {
        "Content-Disposition: attachment\r\nContent-Type: application/octet-stream\r\n"
    } else {
        "Content-Type: text/html\r\n"
    };
    let body = if sets_cookie || path.starts_with(SHOW_COOKIE) {
        "<!doctype html><script>location.hash = document.cookie || 'none'</script>"
    } else {
        "<!doctype html>"
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\n{header}Content-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}
