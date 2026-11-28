//! Relapse local-channel protocol client.
//!
//! This module deliberately contains no injection, no Lua interpreter and no
//! process launching. It only opens a Unix socket, performs the `@main`
//! channel handshake, and exchanges length-prefixed JSON frames.

use std::cell::RefCell;
use std::io::{self, Read, Write};
use std::rc::Rc;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

pub const LEGACY_SOCKET_PATH: &str = "/tmp/relapse.sock";

/// Resolve the active Relapse channel socket.
///
/// The official launcher creates `/tmp/relapse-<profile>.sock`, where
/// `<profile>` is `defaultProfile` from `~/.config/relapse/config.json`.
/// `RELAPSE_SOCKET` still overrides everything for testing.
pub fn socket_path() -> String {
    if let Ok(path) = std::env::var("RELAPSE_SOCKET") {
        if !path.is_empty() {
            return path;
        }
    }

    if let Some(profile) = default_profile() {
        let candidate = format!("/tmp/relapse-{profile}.sock");
        if std::path::Path::new(&candidate).exists() {
            return candidate;
        }
    }

    if let Some(found) = discover_profile_socket() {
        return found;
    }

    LEGACY_SOCKET_PATH.to_string()
}

fn default_profile() -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    let config = PathBuf::from(home).join(".config/relapse/config.json");
    let text = std::fs::read_to_string(config).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let profile = value.get("defaultProfile")?.as_str()?.trim();
    if profile.is_empty() {
        None
    } else {
        Some(profile.to_string())
    }
}

fn discover_profile_socket() -> Option<String> {
    let mut matches: Vec<String> = Vec::new();
    for entry in std::fs::read_dir("/tmp").ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("relapse-") && name.ends_with(".sock") {
            matches.push(format!("/tmp/{name}"));
        }
    }
    matches.sort();
    matches.into_iter().next()
}

pub const CHANNEL: &str = "@main";
pub const SCRIPT_NAME: &str = "editor.luau";
pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

const HANDSHAKE_TIMEOUT_MS: u64 = 3000;
const RETRY_DELAY: Duration = Duration::from_millis(1500);
const POLL_INTERVAL: Duration = Duration::from_millis(40);
const READ_SLICE_MS: u64 = 20;

/// Events delivered to the GTK main loop.
#[derive(Debug, Clone)]
pub enum Event {
    /// The channel handshake completed successfully.
    Connected { max_message_bytes: usize },
    /// The connection is down (or was never established).
    Disconnected { detail: String },
    /// A `hello` / `status` frame arrived.
    Status { ready: bool, session: i64 },
    /// An `exec_result` frame arrived.
    Result {
        script_id: i64,
        submitted: bool,
        detail: String,
    },
    /// A `log` frame arrived.
    Log { level: String, text: String },
    /// An `error` frame arrived.
    Error { detail: String },
    /// An outbound frame was written to the socket.
    FrameOut(String),
    /// An inbound frame was read from the socket.
    FrameIn(String),
    /// An execute frame was accepted by the local transport.
    Sent { script_id: i64 },
}

/// Commands sent from the GTK thread to the socket worker.
pub enum Command {
    Execute {
        script_id: i64,
        session: i64,
        name: String,
        source: String,
    },
    Reconnect,
    Shutdown,
}

/// Handle to the background socket worker.
#[derive(Clone)]
pub struct Client {
    tx: Sender<Command>,
    events: Rc<RefCell<Receiver<Event>>>,
}

impl Client {
    /// Spawn the socket worker. It reconnects automatically until dropped.
    pub fn start() -> Self {
        let (tx, commands) = mpsc::channel();
        let (events, event_rx) = mpsc::channel();
        thread::spawn(move || worker(commands, events));
        Self {
            tx,
            events: Rc::new(RefCell::new(event_rx)),
        }
    }

    /// Non-blocking poll for events from the socket worker.
    pub fn try_recv(&self) -> Option<Event> {
        self.events.borrow_mut().try_recv().ok()
    }

    /// Queue an execute frame for the backend.
    pub fn execute(&self, script_id: i64, session: i64, name: &str, source: String) {
        let _ = self.tx.send(Command::Execute {
            script_id,
            session,
            name: name.to_string(),
            source,
        });
    }

    /// Drop the current socket and reconnect on the next worker iteration.
    pub fn reconnect(&self) {
        let _ = self.tx.send(Command::Reconnect);
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(Command::Shutdown);
    }
}

fn worker(rx: Receiver<Command>, tx: Sender<Event>) {
    let mut stream: Option<UnixStream> = None;
    let mut frames = FrameBuffer::default();
    let mut max_message_bytes = MAX_FRAME_BYTES;
    let mut was_connected = false;
    let mut ready = false;

    loop {
        if stream.is_none() {
            match connect_and_handshake() {
                Ok((socket, limit)) => {
                    stream = Some(socket);
                    frames.clear();
                    max_message_bytes = limit;
                    was_connected = true;
                    ready = false;
                    let _ = tx.send(Event::Connected {
                        max_message_bytes: limit,
                    });
                }
                Err(detail) => {
                    if was_connected {
                        was_connected = false;
                        let _ = tx.send(Event::Disconnected { detail });
                    }
                    thread::sleep(RETRY_DELAY);
                    continue;
                }
            }
        }

        // Drain all immediately available inbound frames.
        let mut failed = None;
        while let Some(socket) = stream.as_mut() {
            match frames.poll(socket, max_message_bytes) {
                Ok(Some(frame)) => {
                    let _ = tx.send(Event::FrameIn(frame.clone()));
                    match parse_frame(&frame) {
                        Some(event @ Event::Status { ready: is_ready, .. }) => {
                            ready = is_ready;
                            let _ = tx.send(event);
                        }
                        Some(event) => {
                            let _ = tx.send(event);
                        }
                        None => log_line(&tx, "warn", "unrecognised frame from backend"),
                    }
                }
                Ok(None) => break,
                Err(err) => {
                    failed = Some(err.to_string());
                    break;
                }
            }
        }

        if let Some(detail) = failed.take() {
            stream = None;
            frames.clear();
            ready = false;
            if was_connected {
                was_connected = false;
                let _ = tx.send(Event::Disconnected { detail });
            }
            thread::sleep(RETRY_DELAY);
            continue;
        }

        // Handle outbound commands on the GTK thread's behalf.
        match rx.recv_timeout(POLL_INTERVAL) {
            Ok(Command::Execute {
                script_id,
                session,
                name,
                source,
            }) => {
                if !ready {
                    log_line(&tx, "warn", "execute dropped: backend is not ready");
                } else if let Some(socket) = stream.as_mut() {
                    let frame = execute_frame(script_id, session, &name, source);
                    match write_frame(socket, &frame, max_message_bytes) {
                        Ok(()) => {
                            let _ = tx.send(Event::FrameOut(frame));
                            let _ = tx.send(Event::Sent { script_id });
                        }
                        Err(err) => {
                            stream = None;
                            frames.clear();
                            ready = false;
                            if was_connected {
                                was_connected = false;
                                let _ = tx.send(Event::Disconnected {
                                    detail: err.to_string(),
                                });
                            }
                        }
                    }
                } else {
                    log_line(&tx, "warn", "execute dropped: channel is offline");
                }
            }
            Ok(Command::Reconnect) => {
                stream = None;
                frames.clear();
                ready = false;
                was_connected = false;
                let _ = tx.send(Event::Disconnected {
                    detail: "manual reconnect requested".to_string(),
                });
            }
            Ok(Command::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

fn execute_frame(script_id: i64, session: i64, name: &str, source: String) -> String {
    json!({
        "op": "execute",
        "script_id": script_id,
        "session": session,
        "name": name,
        "source": source,
    })
    .to_string()
}

/// Preserves partially received frames across short socket read timeouts.
#[derive(Default)]
struct FrameBuffer {
    bytes: Vec<u8>,
}

impl FrameBuffer {
    fn clear(&mut self) {
        self.bytes.clear();
    }

    fn poll(
        &mut self,
        socket: &mut UnixStream,
        max_message_bytes: usize,
    ) -> io::Result<Option<String>> {
        loop {
            if self.bytes.len() < 4 {
                self.fill(socket, 4)?;
                if self.bytes.len() < 4 {
                    return Ok(None);
                }
            }

            let len = u32::from_be_bytes([
                self.bytes[0],
                self.bytes[1],
                self.bytes[2],
                self.bytes[3],
            ]) as usize;
            if len == 0 {
                self.bytes.drain(..4);
                continue;
            }
            if len > max_message_bytes.min(MAX_FRAME_BYTES) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "frame exceeds the message limit",
                ));
            }

            let total = 4 + len;
            self.fill(socket, total)?;
            if self.bytes.len() < total {
                return Ok(None);
            }

            let payload = self.bytes[4..total].to_vec();
            self.bytes.drain(..total);
            return String::from_utf8(payload)
                .map(Some)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "frame is not valid UTF-8"));
        }
    }

    fn fill(&mut self, socket: &mut UnixStream, target: usize) -> io::Result<()> {
        let mut chunk = [0u8; 4096];
        while self.bytes.len() < target {
            let want = (target - self.bytes.len()).min(chunk.len());
            match socket.read(&mut chunk[..want]) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::ConnectionReset,
                        "peer closed the connection",
                    ));
                }
                Ok(n) => self.bytes.extend_from_slice(&chunk[..n]),
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                Err(err)
                    if matches!(
                        err.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(());
                }
                Err(err) => return Err(err),
            }
        }
        Ok(())
    }
}

fn log_line(tx: &Sender<Event>, level: &str, text: &str) {
    let _ = tx.send(Event::Log {
        level: level.to_string(),
        text: text.to_string(),
    });
}

fn connect_and_handshake() -> Result<(UnixStream, usize), String> {
    let path = socket_path();
    let mut socket =
        UnixStream::connect(&path).map_err(|err| format!("{}: {}", path, err))?;

    socket
        .set_read_timeout(Some(Duration::from_millis(HANDSHAKE_TIMEOUT_MS)))
        .map_err(|err| err.to_string())?;
    socket
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|err| err.to_string())?;

    let hello = json!({ "version": 1, "channel": CHANNEL }).to_string();
    write_frame(&mut socket, &hello, MAX_FRAME_BYTES)
        .map_err(|err| format!("channel handshake write failed: {err}"))?;

    let response = read_frame(&mut socket, MAX_FRAME_BYTES)
        .map_err(|err| err.to_string())?
        .ok_or_else(|| "channel handshake timed out".to_string())?;

    let value: Value = serde_json::from_str(&response)
        .map_err(|_| "expected a JSON channel response".to_string())?;
    let object = value
        .as_object()
        .ok_or_else(|| "expected a channel response object".to_string())?;

    if !object.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        let detail = object
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("channel rejected");
        return Err(detail.to_string());
    }
    if object.get("version").and_then(Value::as_i64) != Some(1) {
        return Err("invalid channel version".to_string());
    }

    let limit = object
        .get("max_message_bytes")
        .and_then(Value::as_i64)
        .unwrap_or(MAX_FRAME_BYTES as i64);
    if !(1..=u32::MAX as i64).contains(&limit) {
        return Err("invalid channel message limit".to_string());
    }

    socket
        .set_read_timeout(Some(Duration::from_millis(READ_SLICE_MS)))
        .map_err(|err| err.to_string())?;

    Ok((socket, (limit as usize).min(MAX_FRAME_BYTES)))
}

fn write_frame(
    socket: &mut UnixStream,
    payload: &str,
    max_message_bytes: usize,
) -> io::Result<()> {
    let len = payload.len();
    if len == 0 || len > max_message_bytes || len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "frame exceeds the message limit",
        ));
    }
    let mut frame = Vec::with_capacity(len + 4);
    frame.extend_from_slice(&(len as u32).to_be_bytes());
    frame.extend_from_slice(payload.as_bytes());
    socket.write_all(&frame)
}

fn read_frame(socket: &mut UnixStream, max_message_bytes: usize) -> io::Result<Option<String>> {
    let mut header = [0u8; 4];
    match socket.read_exact(&mut header) {
        Ok(()) => {}
        Err(err)
            if matches!(
                err.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ) =>
        {
            return Ok(None)
        }
        Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionReset,
                "peer closed the connection",
            ));
        }
        Err(err) => return Err(err),
    }

    let len = u32::from_be_bytes(header) as usize;
    if len == 0 {
        return Ok(None);
    }
    if len > max_message_bytes.min(MAX_FRAME_BYTES) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame exceeds the message limit",
        ));
    }

    let mut body = vec![0u8; len];
    socket.read_exact(&mut body)?;
    String::from_utf8(body)
        .map(Some)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "frame is not valid UTF-8"))
}

fn parse_frame(frame: &str) -> Option<Event> {
    let value: Value = serde_json::from_str(frame).ok()?;
    let kind = value.get("type")?.as_str()?;

    match kind {
        "hello" | "status" => Some(Event::Status {
            ready: value.get("ready")?.as_bool().unwrap_or(false),
            session: value.get("session")?.as_i64().unwrap_or(0),
        }),
        "exec_result" => Some(Event::Result {
            script_id: value.get("script_id")?.as_i64().unwrap_or(0),
            submitted: value.get("phase")?.as_str()? == "submitted",
            detail: value
                .get("detail")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        }),
        "log" => Some(Event::Log {
            level: value
                .get("level")
                .and_then(Value::as_str)
                .unwrap_or("info")
                .to_string(),
            text: value
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        }),
        "error" => Some(Event::Error {
            detail: value
                .get("detail")
                .and_then(Value::as_str)
                .unwrap_or("backend error")
                .to_string(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn execute_frame_has_the_relapse_shape() {
        let frame = execute_frame(7, 42, SCRIPT_NAME, "print(1)".to_string());
        let value: Value = serde_json::from_str(&frame).unwrap();
        assert_eq!(value["op"], "execute");
        assert_eq!(value["script_id"], 7);
        assert_eq!(value["session"], 42);
        assert_eq!(value["name"], SCRIPT_NAME);
        assert_eq!(value["source"], "print(1)");
        assert_eq!(value.as_object().unwrap().len(), 5);
    }

    #[test]
    fn parses_typed_backend_messages() {
        assert!(matches!(
            parse_frame(r#"{"type":"hello","ready":true,"session":9}"#),
            Some(Event::Status {
                ready: true,
                session: 9
            })
        ));
        assert!(matches!(
            parse_frame(r#"{"type":"exec_result","phase":"error","detail":"bad","script_id":3}"#),
            Some(Event::Result {
                submitted: false,
                ..
            })
        ));
        assert!(matches!(
            parse_frame(r#"{"type":"error","detail":"nope"}"#),
            Some(Event::Error { detail }) if detail == "nope"
        ));
    }
}
