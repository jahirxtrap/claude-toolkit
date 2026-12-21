use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

const EMAIL: &str = "jane@example.org";
const PYTHONS: &[&str] = if cfg!(windows) {
    &["py", "python"]
} else {
    &["python3", "python"]
};

fn python() -> &'static str {
    PYTHONS
        .iter()
        .copied()
        .find(|name| {
            Command::new(name)
                .arg("--version")
                .output()
                .is_ok_and(|done| done.status.success())
        })
        .expect("a Python interpreter on PATH")
}

struct Session {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    mark: PathBuf,
}

fn here(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(name)
}

impl Session {
    fn start(name: &str, command: &[&str]) -> Self {
        let folder = env::temp_dir().join(format!("gworkspace-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("scratch folder");
        let mark = folder.join("mark");
        fs::remove_file(&mark).ok();
        let mut child = Command::new(env!("CARGO_BIN_EXE_gworkspace"))
            .arg("--snapshot")
            .arg(here("snapshot.json"))
            .arg("--")
            .args(command)
            .env("USER_GOOGLE_EMAIL", EMAIL)
            .env("FAKE_MARK", &mark)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("proxy");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = BufReader::new(child.stdout.take().expect("stdout"));
        Self {
            child,
            stdin,
            stdout,
            mark,
        }
    }

    fn fake(name: &str) -> Self {
        let script = here("fake_server.py");
        Self::start(name, &[python(), &script.to_string_lossy()])
    }

    fn send(&mut self, message: Value) {
        writeln!(self.stdin, "{message}").expect("send");
        self.stdin.flush().expect("flush");
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let mut line = String::new();
            assert!(
                self.stdout.read_line(&mut line).expect("read") > 0,
                "the proxy closed its output"
            );
            let message: Value = serde_json::from_str(&line).expect("json line");
            if message["id"] == id {
                return message;
            }
        }
    }

    fn mark(&self) -> Option<String> {
        fs::read_to_string(&self.mark).ok()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

fn text(answer: &Value) -> &str {
    answer["result"]["content"][0]["text"].as_str().unwrap_or_default()
}

fn error(answer: &Value) -> &str {
    answer["error"]["message"].as_str().unwrap_or_default()
}

#[test]
fn answers_the_handshake_and_lists_from_the_snapshot_without_starting_the_server() {
    let mut session = Session::fake("snapshot");
    let hello = session.request(
        1,
        "initialize",
        json!({"protocolVersion": "2025-03-26", "capabilities": {}}),
    );
    assert_eq!(hello["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(
        hello["result"]["instructions"],
        format!("Connected Google account: {EMAIL}")
    );
    session.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    let tools = session.request(2, "tools/list", json!({}));
    let property = &tools["result"]["tools"][0]["inputSchema"]["properties"]["user_google_email"];
    assert_eq!(property["default"], EMAIL);
    assert_eq!(session.request(3, "ping", json!({}))["result"], json!({}));
    let newer = session.request(4, "initialize", json!({"protocolVersion": "2099-01-01"}));
    assert_eq!(newer["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(
        session.request(5, "logging/setLevel", json!({"level": "info"}))["result"],
        json!({})
    );
    assert_eq!(session.mark(), None);
}

#[test]
fn starts_the_server_on_the_first_call_and_relays_from_then_on() {
    let mut session = Session::fake("relay");
    session.request(1, "initialize", json!({"protocolVersion": "2025-06-18"}));
    session.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    let called = session.request(2, "tools/call", json!({"name": "search", "arguments": {}}));
    assert_eq!(text(&called), format!("called search as {EMAIL}"));
    assert_eq!(session.mark().as_deref(), Some("initialized"));
    let live = session.request(3, "tools/list", json!({}));
    assert_eq!(live["result"]["tools"][0]["name"], "live");
}

#[test]
fn answers_what_was_pending_when_the_server_stops_and_starts_it_again() {
    let mut session = Session::fake("crash");
    session.request(1, "initialize", json!({"protocolVersion": "2025-06-18"}));
    let crashed = session.request(2, "tools/call", json!({"name": "crash"}));
    assert!(error(&crashed).contains("stopped before answering"));
    let again = session.request(3, "tools/call", json!({"name": "search"}));
    assert_eq!(text(&again), format!("called search as {EMAIL}"));
}

#[test]
fn says_why_a_server_cannot_start() {
    let mut session = Session::start("missing", &["gworkspace-no-such-server"]);
    session.request(1, "initialize", json!({"protocolVersion": "2025-06-18"}));
    let failed = session.request(2, "tools/call", json!({"name": "search"}));
    assert!(error(&failed).contains("could not start gworkspace-no-such-server"));
}
