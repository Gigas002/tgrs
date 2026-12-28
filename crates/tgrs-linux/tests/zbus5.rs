//! zbus 5, which GPUI and Xilem bring in, keeps reading a connection after a message with a
//! header field or a flag it doesn't know (RUSTSEC-2026-0724): what `patches/zbus` is for.
#![cfg(not(windows))]

use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader, Write},
    os::unix::net::{UnixListener, UnixStream},
    sync::mpsc,
    thread,
};

use zbus5::{
    blocking::{MessageIterator, connection},
    message::Flags,
    zvariant::{Fd, LE, Value, serialized::Context, to_bytes},
};

const MEMBER: u8 = 3;

/// A signal without a body, with these header fields. Descriptors in them are left out.
fn signal(flags: u8, fields: Vec<(u8, Value<'_>)>) -> Vec<u8> {
    let header = (b'l', 4u8, flags, 1u8, 0u32, 1u32, fields);
    let mut bytes = to_bytes(Context::new_dbus(LE, 0), &header)
        .unwrap()
        .to_vec();
    bytes.resize(bytes.len().next_multiple_of(8), 0);
    bytes
}

/// A signal named `member` with a field of the unknown `code` before its name.
fn with_field(code: u8, value: Value<'_>) -> Vec<u8> {
    signal(0, vec![(code, value), (MEMBER, "Odd".into())])
}

/// The server's side of the handshake.
fn authenticate(socket: &mut UnixStream) {
    let lines = BufReader::new(socket.try_clone().unwrap()).split(b'\n');
    for line in lines {
        let line = String::from_utf8(line.unwrap()).unwrap();
        let answer = match line.trim_matches(['\0', '\r']) {
            "BEGIN" => return,
            "NEGOTIATE_UNIX_FD" => "AGREE_UNIX_FD".to_owned(),
            _ => format!("OK {}", "0".repeat(32)),
        };
        socket
            .write_all(format!("{answer}\r\n").as_bytes())
            .unwrap();
    }
}

/// What a connection reads when `message` comes before a signal `Next`: the flags and the name
/// of each message, up to the first error.
fn read(message: Vec<u8>) -> Vec<(u8, String)> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bus");
    let listener = UnixListener::bind(&path).unwrap();
    let (listening, listens) = mpsc::channel();
    let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        authenticate(&mut socket);
        listens.recv().unwrap();
        socket.write_all(&message).unwrap();
        let next = signal(0, vec![(MEMBER, "Next".into())]);
        // The connection is closed already if it failed at the message before
        let _ = socket.write_all(&next);
    });
    let address = format!("unix:path={}", path.display());
    let connection = connection::Builder::address(address.as_str())
        .unwrap()
        .p2p()
        .build()
        .unwrap();
    let messages = MessageIterator::from(&connection);
    listening.send(()).unwrap();
    let read = messages
        .map_while(Result::ok)
        .map(|message| {
            let header = message.header();
            let flags = header.primary().flags().bits();
            (flags, header.member().unwrap().to_string())
        })
        .collect();
    server.join().unwrap();
    read
}

fn odd_and_next(flags: u8) -> Vec<(u8, String)> {
    vec![(flags, "Odd".to_owned()), (0, "Next".to_owned())]
}

#[test]
fn fields_with_unknown_codes_are_ignored() {
    let file = File::open("/dev/null").unwrap();
    let fd = || Value::from(Fd::from(&file));
    for value in [
        Value::from("text"),
        Value::from(7u8),
        Value::from((vec![7i64], Vec::<i64>::new(), "text", true)),
        Value::from(HashMap::from([("answer", 42u32)])),
        Value::Value(Box::new(Value::from(7u32))),
        // Descriptors that the message came without
        fd(),
        Value::from((7u8, fd())),
        Value::Value(Box::new(fd())),
    ] {
        for code in [10, 255] {
            let message = with_field(code, value.try_clone().unwrap());
            assert_eq!(read(message), odd_and_next(0), "{code}: {value:?}");
        }
    }
}

#[test]
fn unknown_flags_are_ignored() {
    let message = signal(0x81, vec![(MEMBER, "Odd".into())]);
    let known = Flags::NoReplyExpected as u8;
    assert_eq!(read(message), odd_and_next(known));
}

#[test]
fn a_field_with_code_0_is_still_an_error() {
    assert_eq!(read(with_field(0, Value::from(7u32))), []);
}
