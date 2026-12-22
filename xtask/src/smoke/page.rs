//! Runs scripts in the pages of Meow, through the WebSocket of the developer tools.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpStream},
    time::Duration,
};

use serde_json::{Value, json};

/// Any key is valid. It only proves to the client that the server understands the protocol.
const KEY: &str = "AAAAAAAAAAAAAAAAAAAAAA==";
const REQUEST_ID: u32 = 1;

/// Returns the value of the expression, or none if the page did not answer or the expression failed.
/// A page that is still loading has nothing from Meow yet, so asking it again helps.
pub(super) fn evaluate(devtools: u16, target: &Value, expression: &str) -> Option<Value> {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, devtools)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    write!(
        stream,
        "GET /devtools/page/{} HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\n\
         Connection: Upgrade\r\nSec-WebSocket-Key: {KEY}\r\nSec-WebSocket-Version: 13\r\n\r\n",
        target.get("id")?.as_str()?
    )
    .ok()?;
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(read::<1>(&mut stream)?[0]);
    }
    let message = json!({
        "id": REQUEST_ID,
        "method": "Runtime.evaluate",
        "params": {
            "expression": expression,
            "returnByValue": true,
            "awaitPromise": true,
            // Some functions only work after a click.
            "userGesture": true,
        },
    });
    send(&mut stream, message.to_string().as_bytes())?;
    loop {
        let answer: Value = serde_json::from_slice(&receive(&mut stream)?).ok()?;
        if answer.get("id") == Some(&REQUEST_ID.into()) {
            if answer.pointer("/result/exceptionDetails").is_some() {
                return None;
            }
            // Expressions without a value have none in the answer either.
            let value = answer.pointer("/result/result/value");
            return Some(value.cloned().unwrap_or_default());
        }
    }
}

/// Clients have to mask what they send. A mask of zeros leaves the text as it is.
fn send(stream: &mut TcpStream, text: &[u8]) -> Option<()> {
    const COMPLETE_TEXT: u8 = 0x81;
    const MASKED_LONG: u8 = 0xfe;
    let length = u16::try_from(text.len()).ok()?.to_be_bytes();
    let head = [COMPLETE_TEXT, MASKED_LONG, length[0], length[1], 0, 0, 0, 0];
    stream.write_all(&head).ok()?;
    stream.write_all(text).ok()
}

fn receive(stream: &mut TcpStream) -> Option<Vec<u8>> {
    let [_, length] = read::<2>(stream)?;
    let length = match length {
        126 => u16::from_be_bytes(read(stream)?).into(),
        127 => usize::try_from(u64::from_be_bytes(read(stream)?)).ok()?,
        length => length.into(),
    };
    let mut text = vec![0; length];
    stream.read_exact(&mut text).ok()?;
    Some(text)
}

fn read<const LENGTH: usize>(stream: &mut TcpStream) -> Option<[u8; LENGTH]> {
    let mut bytes = [0; LENGTH];
    stream.read_exact(&mut bytes).ok()?;
    Some(bytes)
}
