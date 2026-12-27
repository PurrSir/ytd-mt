//! aria2c's local control interface: JSON-RPC on 127.0.0.1, while a stream is
//! being fetched over connections.
//!
//! What aria2c prints rounds everything it knows about a download. Its
//! interface tells the rest: the exact byte count, which pieces of the file
//! are in, and the speed of every connection. With the interface on, aria2c
//! also stops leaving by itself when its download has ended: it waits for
//! [`shutdown`], and leaves with the code its download earned.

use std::net::TcpListener;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// Where one aria2c listens, and the word that lets ytd in.
#[derive(Clone, Debug)]
pub struct Endpoint {
    pub port: u16,
    secret: String,
}

impl Endpoint {
    /// The interface at a known place.
    pub fn at(port: u16, secret: &str) -> Self {
        Self {
            port,
            secret: secret.to_string(),
        }
    }

    /// A port nothing listens on, and a word only ytd and aria2c will know.
    pub fn new() -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).context("no free local port")?;
        let port = listener.local_addr().context("no free local port")?.port();
        // The port is aria2c's from here; a client could still take it in the
        // gap, and aria2c would fail to start. The next run picks another.
        drop(listener);
        let seed = format!(
            "{}-{}-{port}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let digest = Sha256::digest(seed.as_bytes());
        let secret: String = digest[..16]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        Ok(Self { port, secret })
    }

    /// aria2c's options that turn the interface on, for one machine only.
    pub fn options(&self) -> String {
        format!(
            "--enable-rpc --rpc-listen-all=false --rpc-listen-port={} --rpc-secret={}",
            self.port, self.secret
        )
    }

    fn url(&self) -> String {
        format!("http://127.0.0.1:{}/jsonrpc", self.port)
    }
}

/// A client for the interface. Never through a proxy the environment names
/// (aria2c is on this machine), plain http only, and never following a
/// redirect: a call that is not answered at once says nothing useful.
pub fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(3))
        .build()
        .context("failed to build HTTP client for aria2c")
}

async fn call(
    client: &reqwest::Client,
    endpoint: &Endpoint,
    method: &str,
    params: Vec<Value>,
) -> Result<Value> {
    let mut all = vec![Value::String(format!("token:{}", endpoint.secret))];
    all.extend(params);
    let body = json!({"jsonrpc": "2.0", "id": "ytd", "method": method, "params": all});
    let response = client
        .post(endpoint.url())
        .json(&body)
        .send()
        .await
        .context("aria2c's interface is not answering")?;
    let answer: Value = response
        .json()
        .await
        .context("aria2c's interface said something else")?;
    if let Some(error) = answer.get("error").filter(|error| !error.is_null()) {
        bail!("aria2c's interface: {error}");
    }
    Ok(answer.get("result").cloned().unwrap_or(Value::Null))
}

/// The download in progress, if there is one (`aria2.tellActive`).
pub async fn active(client: &reqwest::Client, endpoint: &Endpoint) -> Result<Option<Download>> {
    const KEYS: [&str; 9] = [
        "gid",
        "status",
        "totalLength",
        "completedLength",
        "downloadSpeed",
        "connections",
        "numPieces",
        "pieceLength",
        "bitfield",
    ];
    let answer = call(client, endpoint, "aria2.tellActive", vec![json!(KEYS)]).await?;
    Ok(answer
        .as_array()
        .and_then(|list| list.first())
        .and_then(parse_download))
}

/// The speed of each connection at work (`aria2.getServers`): one entry per
/// connection, in an order that may change, and none of them named.
pub async fn connection_speeds(
    client: &reqwest::Client,
    endpoint: &Endpoint,
    gid: &str,
) -> Result<Vec<u64>> {
    let answer = call(client, endpoint, "aria2.getServers", vec![json!(gid)]).await?;
    Ok(parse_speeds(&answer))
}

/// How the download ended, once it did (`aria2.tellStopped`).
pub async fn ended(client: &reqwest::Client, endpoint: &Endpoint) -> Result<Option<Ended>> {
    let answer = call(
        client,
        endpoint,
        "aria2.tellStopped",
        vec![json!(0), json!(1), json!(["status", "errorMessage"])],
    )
    .await?;
    Ok(answer
        .as_array()
        .and_then(|list| list.first())
        .and_then(parse_ended))
}

/// `aria2.shutdown`: aria2c leaves, with the code its download earned (0 for
/// a complete one, 1 for a failed one), but only after a pause of its own
/// (it gives its callers three seconds to read the last status).
pub async fn shutdown(client: &reqwest::Client, endpoint: &Endpoint) -> Result<()> {
    call(client, endpoint, "aria2.shutdown", Vec::new())
        .await
        .map(|_| ())
}

/// The process listening at `endpoint`, where command lines can be read
/// (Linux's `/proc`): the aria2c started for it, found by its port (aria2c
/// masks the word in its own command line, the port it leaves). `None`
/// elsewhere, and before aria2c started or after it left.
pub fn find_pid(endpoint: &Endpoint) -> Option<u32> {
    let needle = format!("--rpc-listen-port={}", endpoint.port);
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let Ok(cmdline) = std::fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let mut arguments = cmdline.split(|byte| *byte == 0);
        // Started as aria2c, with the port as one argument of its own
        // (yt-dlp has it inside a longer one).
        let is_aria2c = arguments.next().is_some_and(|first| {
            std::path::Path::new(std::str::from_utf8(first).unwrap_or_default())
                .file_name()
                .is_some_and(|name| name == "aria2c")
        });
        if is_aria2c && arguments.any(|argument| argument == needle.as_bytes()) {
            return entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u32>().ok());
        }
    }
    None
}

/// Ends the process by SIGTERM: aria2c leaves at once, with the code its
/// download earned (0 for a complete one, 1 for a failed one). `false` when
/// the signal could not be sent.
pub async fn terminate(pid: u32) -> bool {
    #[cfg(unix)]
    {
        tokio::process::Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .status()
            .await
            .is_ok_and(|status| status.success())
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        false
    }
}

/// A download as `aria2.tellActive` reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub gid: String,
    pub completed: u64,
    pub total: u64,
    /// Bytes a second, aria2c's own measure over its last seconds.
    pub speed: u64,
    pub connections: u32,
    /// `None` until the first piece is in.
    pub pieces: Option<PieceMap>,
}

/// Which pieces of a file are in: one bit per piece, the first piece in the
/// high bit of the first byte, as aria2c's `bitfield` has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PieceMap {
    bits: Vec<u8>,
    pub pieces: u32,
    pub piece_length: u64,
}

impl PieceMap {
    pub fn new(bits: Vec<u8>, pieces: u32, piece_length: u64) -> Self {
        Self {
            bits,
            pieces,
            piece_length,
        }
    }

    pub fn is_done(&self, piece: u32) -> bool {
        self.bits
            .get(piece as usize / 8)
            .is_some_and(|byte| byte & (0x80 >> (piece % 8)) != 0)
    }

    pub fn done(&self) -> u32 {
        (0..self.pieces)
            .filter(|piece| self.is_done(*piece))
            .count() as u32
    }

    /// The share of the pieces in column `column` of a drawing `columns`
    /// wide (the first pieces on the left).
    pub fn column(&self, column: u32, columns: u32) -> f32 {
        if columns == 0 {
            return 0.0;
        }
        let pieces = u64::from(self.pieces);
        let start = pieces * u64::from(column) / u64::from(columns);
        let end = pieces * u64::from(column + 1) / u64::from(columns);
        if end <= start {
            return 0.0;
        }
        let done = (start..end)
            .filter(|piece| self.is_done(*piece as u32))
            .count();
        done as f32 / (end - start) as f32
    }
}

/// How a download ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    Complete,
    /// aria2c's own words, after its last try.
    Error(String),
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key).filter(|value| !value.is_null())
}

/// aria2c writes its numbers as strings.
fn number(value: &Value) -> Option<u64> {
    match value {
        Value::String(text) => text.parse().ok(),
        Value::Number(number) => number.as_u64(),
        _ => None,
    }
}

fn parse_download(value: &Value) -> Option<Download> {
    if field(value, "status")?.as_str()? != "active" {
        return None;
    }
    let pieces = u32::try_from(field(value, "numPieces").and_then(number)?).ok()?;
    let pieces = field(value, "bitfield")
        .and_then(Value::as_str)
        .and_then(|hex| parse_bitfield(hex, pieces))
        .zip(field(value, "pieceLength").and_then(number))
        .map(|(bits, piece_length)| PieceMap::new(bits, pieces, piece_length));
    Some(Download {
        gid: field(value, "gid")?.as_str()?.to_string(),
        completed: field(value, "completedLength").and_then(number)?,
        total: field(value, "totalLength")
            .and_then(number)
            .filter(|total| *total > 0)?,
        speed: field(value, "downloadSpeed").and_then(number).unwrap_or(0),
        connections: u32::try_from(field(value, "connections").and_then(number).unwrap_or(0))
            .unwrap_or(0),
        pieces,
    })
}

fn parse_ended(value: &Value) -> Option<Ended> {
    match field(value, "status")?.as_str()? {
        "complete" => Some(Ended::Complete),
        "error" => Some(Ended::Error(
            field(value, "errorMessage")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        )),
        // Removed, or still waiting: nothing to act on.
        _ => None,
    }
}

/// `aria2.getServers`: a list with one entry per file, each holding its
/// connections at work.
fn parse_speeds(value: &Value) -> Vec<u64> {
    value
        .as_array()
        .map(|files| {
            files
                .iter()
                .filter_map(|file| file.get("servers"))
                .filter_map(Value::as_array)
                .flatten()
                .filter_map(|server| number(&server["downloadSpeed"]))
                .collect()
        })
        .unwrap_or_default()
}

/// aria2c's `bitfield`: hex, one bit per piece. `None` unless it is whole
/// bytes holding exactly `pieces` bits.
pub fn parse_bitfield(hex: &str, pieces: u32) -> Option<Vec<u8>> {
    let bytes = usize::try_from(pieces).ok()?.div_ceil(8);
    if hex.len() != bytes * 2 || !hex.is_ascii() {
        return None;
    }
    (0..bytes)
        .map(|byte| u8::from_str_radix(&hex[byte * 2..byte * 2 + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn endpoint(port: u16) -> Endpoint {
        Endpoint {
            port,
            secret: "secret".into(),
        }
    }

    /// Answers JSON-RPC calls with a body per method, and notes the word.
    async fn serve(
        bodies: Vec<(&'static str, &'static str)>,
    ) -> (Endpoint, Arc<std::sync::Mutex<Vec<String>>>) {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let bodies: std::collections::HashMap<String, String> = bodies
            .into_iter()
            .map(|(method, body)| (method.to_string(), body.to_string()))
            .collect();
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let asked_task = Arc::clone(&asked);
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    return;
                };
                let mut buf = vec![0_u8; 8192];
                let mut read = 0;
                while !buf[..read].windows(4).any(|w| w == b"\r\n\r\n") {
                    match socket.read(&mut buf[read..]).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => read += n,
                    }
                }
                let request = String::from_utf8_lossy(&buf[..read]).to_string();
                let (_, body) = request.split_once("\r\n\r\n").unwrap_or(("", ""));
                let call: Value = serde_json::from_str(body).unwrap_or(Value::Null);
                let method = call["method"].as_str().unwrap_or_default().to_string();
                let token = call["params"][0].as_str().unwrap_or_default().to_string();
                asked_task.lock().unwrap().push(format!("{method} {token}"));
                let answer = match bodies.get(&method) {
                    Some(result) if token == "token:secret" => {
                        format!(r#"{{"id":"ytd","jsonrpc":"2.0","result":{result}}}"#)
                    }
                    _ => r#"{"id":"ytd","jsonrpc":"2.0","error":{"code":1,"message":"Unauthorized"}}"#
                        .to_string(),
                };
                let _ = socket
                    .write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                            answer.len()
                        )
                        .as_bytes(),
                    )
                    .await;
            }
        });
        (endpoint(port), asked)
    }

    const ACTIVE: &str = r#"[{"gid":"72f0c2c0abe07941","status":"active","totalLength":"50331648","completedLength":"3670016","downloadSpeed":"3452507","connections":"4","numPieces":"48","pieceLength":"1048576","bitfield":"800800800800"}]"#;
    const SERVERS: &str = r#"[{"index":"1","servers":[{"currentUri":"http://h/v","downloadSpeed":"842605","uri":"http://h/v"},{"currentUri":"http://h/v","downloadSpeed":"839806","uri":"http://h/v"},{"currentUri":"http://h/v","downloadSpeed":"0","uri":"http://h/v"}]}]"#;

    #[tokio::test]
    async fn the_download_as_aria2c_tells_it() {
        let (endpoint, asked) = serve(vec![
            ("aria2.tellActive", ACTIVE),
            ("aria2.getServers", SERVERS),
            (
                "aria2.tellStopped",
                r#"[{"status":"error","errorMessage":"Got EOF from the server."}]"#,
            ),
            ("aria2.shutdown", r#""OK""#),
        ])
        .await;
        let client = client().unwrap();
        let active = active(&client, &endpoint).await.unwrap().unwrap();
        assert_eq!(active.gid, "72f0c2c0abe07941");
        assert_eq!(active.completed, 3_670_016);
        assert_eq!(active.total, 50_331_648);
        assert_eq!(active.speed, 3_452_507);
        assert_eq!(active.connections, 4);
        let map = active.pieces.clone().unwrap();
        assert_eq!(map.pieces, 48);
        assert_eq!(map.piece_length, 1_048_576);
        // Four connections, each at its own twelfth of the file.
        assert_eq!(
            (0..48).filter(|p| map.is_done(*p)).collect::<Vec<_>>(),
            [0, 12, 24, 36]
        );
        assert_eq!(map.done(), 4);
        assert_eq!(map.column(0, 4), 1.0 / 12.0);
        assert_eq!(map.column(1, 4), 1.0 / 12.0);
        assert!((map.column(1, 2) - 1.0 / 12.0).abs() < 1e-6);

        assert_eq!(
            connection_speeds(&client, &endpoint, &active.gid)
                .await
                .unwrap(),
            [842_605, 839_806, 0]
        );
        assert_eq!(
            ended(&client, &endpoint).await.unwrap(),
            Some(Ended::Error("Got EOF from the server.".into()))
        );
        shutdown(&client, &endpoint).await.unwrap();
        assert_eq!(
            asked.lock().unwrap().as_slice(),
            [
                "aria2.tellActive token:secret",
                "aria2.getServers token:secret",
                "aria2.tellStopped token:secret",
                "aria2.shutdown token:secret"
            ]
        );
    }

    #[tokio::test]
    async fn nothing_to_do_is_nothing() {
        let (endpoint, _) = serve(vec![
            ("aria2.tellActive", r#"[]"#),
            ("aria2.tellStopped", r#"[{"status":"waiting"}]"#),
        ])
        .await;
        let client = client().unwrap();
        assert_eq!(active(&client, &endpoint).await.unwrap(), None);
        assert_eq!(ended(&client, &endpoint).await.unwrap(), None);
        assert_eq!(parse_speeds(&json!(null)), Vec::<u64>::new());
    }

    #[tokio::test]
    async fn a_wrong_word_is_an_error() {
        let (endpoint, _) = serve(vec![("aria2.tellActive", ACTIVE)]).await;
        let client = client().unwrap();
        let mut elsewhere = endpoint.clone();
        elsewhere.secret = "guessed".into();
        assert!(active(&client, &elsewhere).await.is_err());
        // Gone already: yt-dlp starts aria2c a moment after it starts itself.
        elsewhere.port = 1;
        assert!(active(&client, &elsewhere).await.is_err());
    }

    #[test]
    fn the_bitfield_is_whole_bytes_or_nothing() {
        assert_eq!(parse_bitfield("8008", 16), Some(vec![0x80, 0x08]));
        // The last byte has room for eight bits and holds four.
        assert_eq!(parse_bitfield("ff00", 12), Some(vec![0xff, 0x00]));
        assert_eq!(parse_bitfield("ff", 16), None, "too short");
        assert_eq!(parse_bitfield("ff000", 12), None, "an odd number of digits");
        assert_eq!(parse_bitfield("ffö0", 12), None);
        // The padding bits of the last byte belong to no piece.
        let map = PieceMap {
            bits: vec![0xff, 0xf0],
            pieces: 12,
            piece_length: 1,
        };
        assert_eq!(map.done(), 12);
        assert!(!map.is_done(12));
    }

    #[test]
    fn a_process_is_found_by_the_port_it_listens_on() {
        if !cfg!(target_os = "linux") {
            // No /proc to read command lines from.
            assert_eq!(find_pid(&Endpoint::at(6801, "word")), None);
            return;
        }
        // A stand-in for aria2c, started as aria2c is: under that name, with
        // the port as one argument of its own.
        let dir = tempfile::tempdir().unwrap();
        let stand_in_path = dir.path().join("aria2c");
        std::os::unix::fs::symlink("/bin/sh", &stand_in_path).unwrap();
        let port = 6801_u16;
        let mut stand_in = std::process::Command::new(&stand_in_path)
            .args([
                "-c",
                "sleep 30",
                &format!("--rpc-secret={}", "x".repeat(32)),
                &format!("--rpc-listen-port={port}"),
            ])
            .spawn()
            .unwrap();
        let found = (0..50).find_map(|_| {
            let found = find_pid(&Endpoint::at(port, "word"));
            if found.is_none() {
                std::thread::sleep(Duration::from_millis(100));
            }
            found
        });
        let _ = stand_in.kill();
        let _ = stand_in.wait();
        assert_eq!(found, Some(stand_in.id()));
        // Another port: nothing.
        assert_eq!(find_pid(&Endpoint::at(6802, "word")), None);
    }

    #[test]
    fn an_endpoint_takes_a_free_port_and_its_own_word() {
        let first = Endpoint::new().unwrap();
        let second = Endpoint::new().unwrap();
        assert_ne!(first.secret, second.secret);
        assert_eq!(first.secret.len(), 32);
        assert!(first.secret.bytes().all(|byte| byte.is_ascii_hexdigit()));
        let options = first.options();
        assert!(options.starts_with("--enable-rpc --rpc-listen-all=false --rpc-listen-port="));
        assert!(options.ends_with(&format!("--rpc-secret={}", first.secret)));
        // Free when asked, so aria2c can bind: checked with a plain socket.
        assert!(TcpListener::bind(("127.0.0.1", first.port)).is_ok());
    }

    #[test]
    fn a_column_of_a_drawing_covers_a_share_of_the_pieces() {
        let map = PieceMap {
            bits: vec![0b1111_0000],
            pieces: 8,
            piece_length: 1,
        };
        assert_eq!(map.column(0, 2), 1.0);
        assert_eq!(map.column(1, 2), 0.0);
        // Five pieces in two columns (two, then three): the first is half in,
        // the second two thirds.
        let map = PieceMap::new(vec![0b1010_1000], 5, 1);
        assert_eq!(map.column(0, 2), 0.5);
        assert!((map.column(1, 2) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(map.column(0, 0), 0.0, "no columns, nothing drawn");
    }
}
