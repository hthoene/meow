//! Calls programs over D-Bus. Small enough to do without a library: the ones in Rust consist of dozens
//! of crates, and the one in C has to be installed for every build.

#[path = "bus/message.rs"]
mod message;

use std::{
    env,
    ffi::OsString,
    io::{self, Read, Write},
    os::{
        linux::net::SocketAddrExt,
        unix::{
            ffi::OsStringExt,
            net::{SocketAddr, UnixStream},
        },
    },
    time::{Duration, Instant},
};

use zeroize::Zeroizing;

pub(super) use self::message::{Call, Reader, Writer};
use self::message::{Header, Received};
use crate::folder;

/// Far more than any answer that Meow waits for.
const MAX_BYTES: usize = 1 << 20;
const MAX_LINE_BYTES: usize = 1 << 10;

/// The connection to the programs of the user. Gives up at its deadline.
pub(super) struct Bus {
    stream: UnixStream,
    deadline: Instant,
    last_call: u32,
}

impl Bus {
    pub(super) fn connect(deadline: Instant) -> io::Result<Self> {
        let named = env::var_os("DBUS_SESSION_BUS_ADDRESS").map(OsString::into_vec);
        let addresses = match named.filter(|named| !named.is_empty()) {
            Some(named) => addresses(&named),
            None => Vec::from_iter(usual_address()),
        };
        let mut result = Err(io::Error::from(io::ErrorKind::NotFound));
        for address in addresses {
            result = UnixStream::connect_addr(&address);
            if result.is_ok() {
                break;
            }
        }
        Self::greet(result?, deadline)
    }

    fn greet(stream: UnixStream, deadline: Instant) -> io::Result<Self> {
        let mut bus = Self {
            stream,
            deadline,
            last_call: 0,
        };
        // The system tells the bus who the user is.
        bus.send(b"\0AUTH EXTERNAL\r\n")?;
        bus.expect_line("DATA")?;
        bus.send(b"DATA\r\n")?;
        bus.expect_line("OK")?;
        bus.send(b"BEGIN\r\n")?;
        let hello = Call {
            service: "org.freedesktop.DBus",
            path: "/org/freedesktop/DBus",
            interface: "org.freedesktop.DBus",
            method: "Hello",
            takes: "",
            returns: "s",
        };
        bus.call(&hello, &Writer::default(), Reader::string)?;
        Ok(bus)
    }

    /// Waits for the answer and lets `read` take what it needs from it.
    pub(super) fn call<Value>(
        &mut self,
        call: &Call<'_>,
        body: &Writer,
        read: impl FnOnce(&mut Reader) -> Option<Value>,
    ) -> io::Result<Value> {
        self.last_call += 1;
        let message = call.message(self.last_call, body).ok_or_else(broken)?;
        self.send(&message)?;
        loop {
            let (header, body) = self.receive()?;
            if header.answers != Some(self.last_call) {
                continue;
            }
            return match header.kind {
                Received::Answer if header.signature == call.returns => {
                    read(&mut Reader::new(body)).ok_or_else(broken)
                }
                Received::Error => Err(io::Error::other(header.error)),
                _ => Err(broken()),
            };
        }
    }

    fn receive(&mut self) -> io::Result<(Header, Zeroizing<Vec<u8>>)> {
        let mut start = [0; Header::START_BYTES];
        self.fill(&mut start)?;
        let sizes = Header::sizes(&start).ok_or_else(broken)?;
        if sizes.header.saturating_add(sizes.body) > MAX_BYTES {
            return Err(broken());
        }
        let mut header = start.to_vec();
        header.resize(sizes.header, 0);
        self.fill(header.get_mut(start.len()..).ok_or_else(broken)?)?;
        let mut body = Zeroizing::new(vec![0; sizes.body]);
        self.fill(&mut body)?;
        Ok((Header::parse(header).ok_or_else(broken)?, body))
    }

    fn expect_line(&mut self, start: &str) -> io::Result<()> {
        let mut line = Vec::new();
        while !line.ends_with(b"\r\n") {
            // One by one, because a message may follow.
            let mut byte = [0];
            self.fill(&mut byte)?;
            line.extend(byte);
            if line.len() > MAX_LINE_BYTES {
                return Err(broken());
            }
        }
        let expected = line.starts_with(start.as_bytes());
        expected.then_some(()).ok_or_else(broken)
    }

    /// Like `read_exact`, which would start to wait anew with every part.
    fn fill(&mut self, mut bytes: &mut [u8]) -> io::Result<()> {
        while !bytes.is_empty() {
            self.stream.set_read_timeout(Some(self.time_left()?))?;
            match self.stream.read(bytes) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(count) => bytes = bytes.get_mut(count..).unwrap_or_default(),
                Err(error) if may_go_on(&error) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    fn send(&mut self, mut bytes: &[u8]) -> io::Result<()> {
        while !bytes.is_empty() {
            self.stream.set_write_timeout(Some(self.time_left()?))?;
            match self.stream.write(bytes) {
                Ok(count) => bytes = bytes.get(count..).unwrap_or_default(),
                Err(error) if may_go_on(&error) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    fn time_left(&self) -> io::Result<Duration> {
        let left = self.deadline.checked_duration_since(Instant::now());
        let left = left.filter(|left| !left.is_zero());
        left.ok_or_else(|| io::ErrorKind::TimedOut.into())
    }
}

/// The time left is checked again before the next try.
fn may_go_on(error: &io::Error) -> bool {
    use io::ErrorKind::{Interrupted, WouldBlock};
    matches!(error.kind(), Interrupted | WouldBlock)
}

fn broken() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "unexpected answer on the bus")
}

fn usual_address() -> Option<SocketAddr> {
    SocketAddr::from_pathname(folder("XDG_RUNTIME_DIR")?.join("bus")).ok()
}

/// The sockets among addresses like `unix:path=/run/user/1000/bus,guid=0123;tcp:host=localhost`.
fn addresses(text: &[u8]) -> Vec<SocketAddr> {
    let each = text.split(|byte| *byte == b';');
    let each = each.filter_map(|address| address.strip_prefix(b"unix:"));
    let parts = each.flat_map(|address| address.split(|byte| *byte == b','));
    parts.filter_map(address).collect()
}

fn address(part: &[u8]) -> Option<SocketAddr> {
    if let Some(path) = part.strip_prefix(b"path=") {
        return SocketAddr::from_pathname(OsString::from_vec(unescape(path)?)).ok();
    }
    SocketAddr::from_abstract_name(unescape(part.strip_prefix(b"abstract=")?)?).ok()
}

/// Addresses contain unusual bytes as `%20`.
fn unescape(text: &[u8]) -> Option<Vec<u8>> {
    let mut parts = text.split(|byte| *byte == b'%');
    let mut bytes = parts.next()?.to_vec();
    for part in parts {
        let (code, rest) = part.split_at_checked(2)?;
        bytes.push(u8::from_str_radix(str::from_utf8(code).ok()?, 16).ok()?);
        bytes.extend(rest);
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn addresses_lead_to_sockets() {
        let found = addresses(b"tcp:host=a;unix:path=/a%20b,guid=0;unix:abstract=c;unix:path=%2");
        let [path, name] = &*found else {
            panic!("{found:?}")
        };
        assert_eq!(path.as_pathname(), Some(Path::new("/a b")));
        assert_eq!(name.as_abstract_name(), Some(&b"c"[..]));
    }

    #[test]
    fn a_bus_without_answers_ends_at_the_deadline() {
        let (stream, _silent) = UnixStream::pair().unwrap();
        let error = Bus::greet(stream, Instant::now()).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    }
}
