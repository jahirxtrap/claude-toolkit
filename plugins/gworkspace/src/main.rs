use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{self, Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const STARTUP: &str = "gworkspace-startup";
const LEVEL: &str = "gworkspace-level";
const INTERNAL_ERROR: i64 = -32603;
const GRACE: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(50);
const SERVED: &[&str] = &[
    "tools/list",
    "prompts/list",
    "resources/list",
    "resources/templates/list",
];
const USAGE: &str = "usage: gworkspace --snapshot <file> -- <server command>";
const STOPPED: &str = "the server stopped before answering; the next call starts it again";

enum Upstream {
    Idle,
    Starting { stdin: ChildStdin, queue: Vec<String> },
    Ready { stdin: ChildStdin },
}

struct State {
    upstream: Upstream,
    child: Option<Child>,
    pending: HashSet<String>,
    hello: Value,
    level: Option<Value>,
}

struct Proxy {
    snapshot: Value,
    command: Vec<String>,
    state: Mutex<State>,
    out: Mutex<io::Stdout>,
}

fn write_line(stdin: &mut ChildStdin, line: &str) -> io::Result<()> {
    stdin.write_all(line.as_bytes())?;
    stdin.write_all(b"\n")?;
    stdin.flush()
}

fn fill(value: &mut Value, markers: &[(String, String)]) {
    match value {
        Value::String(text) => {
            for (marker, replacement) in markers {
                if text.contains(marker.as_str()) {
                    *text = text.replace(marker.as_str(), replacement);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| fill(item, markers)),
        Value::Object(map) => map.values_mut().for_each(|item| fill(item, markers)),
        _ => {}
    }
}

impl Proxy {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("proxy state")
    }

    fn emit(&self, line: &str) {
        let mut out = self.out.lock().expect("stdout");
        out.write_all(line.as_bytes())
            .and_then(|()| out.write_all(b"\n"))
            .and_then(|()| out.flush())
            .ok();
    }

    fn reply(&self, id: &Value, result: Value) {
        self.emit(&json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string());
    }

    fn fail(&self, id: &str, message: &str) {
        let id: Value = serde_json::from_str(id).unwrap_or(Value::Null);
        let error = json!({"code": INTERNAL_ERROR, "message": message});
        self.emit(&json!({"jsonrpc": "2.0", "id": id, "error": error}).to_string());
    }

    fn versions(&self) -> Vec<&str> {
        self.snapshot["versions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect()
    }

    fn negotiate(&self, requested: Option<&str>) -> Value {
        let versions = self.versions();
        match requested {
            Some(version) if versions.contains(&version) => json!(version),
            _ => versions.last().map_or_else(
                || self.snapshot["initialize"]["protocolVersion"].clone(),
                |latest| json!(latest),
            ),
        }
    }

    fn initialize(&self, params: &Value) -> Value {
        let mut result = self.snapshot["initialize"].clone();
        result["protocolVersion"] = self.negotiate(params["protocolVersion"].as_str());
        result
    }

    fn handle(self: &Arc<Self>, line: String) {
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            return self.forward(line, None);
        };
        let method = message.get("method").and_then(Value::as_str);
        let id = message.get("id").filter(|id| !id.is_null()).cloned();
        let (ready, started) = {
            let state = self.lock();
            (
                matches!(state.upstream, Upstream::Ready { .. }),
                !matches!(state.upstream, Upstream::Idle),
            )
        };
        match (method, id) {
            (Some("initialize"), Some(id)) => {
                self.lock().hello = message["params"].clone();
                self.reply(&id, self.initialize(&message["params"]));
            }
            (Some("ping"), Some(id)) => self.reply(&id, json!({})),
            (Some("logging/setLevel"), Some(id)) if !ready => {
                self.lock().level = Some(message["params"].clone());
                self.reply(&id, json!({}));
            }
            (Some(method), Some(id)) if !ready && SERVED.contains(&method) && self.snapshot.get(method).is_some() => {
                self.reply(&id, self.snapshot[method].clone());
            }
            (Some("notifications/initialized"), None) => {}
            (Some(_), None) if !started => {}
            (Some(_), Some(id)) => self.forward(line, Some(id)),
            _ => self.forward(line, None),
        }
    }

    fn forward(self: &Arc<Self>, line: String, request: Option<Value>) {
        let mut state = self.lock();
        if matches!(state.upstream, Upstream::Idle) {
            let Some(id) = &request else { return };
            state.pending.insert(id.to_string());
            if let Err(error) = self.spawn(&mut state) {
                let failed: Vec<String> = state.pending.drain().collect();
                drop(state);
                for id in failed {
                    self.fail(&id, &error);
                }
                return;
            }
        } else if let Some(id) = &request {
            state.pending.insert(id.to_string());
        }
        match &mut state.upstream {
            Upstream::Ready { stdin } => {
                write_line(stdin, &line).ok();
            }
            Upstream::Starting { queue, .. } => queue.push(line),
            Upstream::Idle => {}
        }
    }

    fn spawn(self: &Arc<Self>, state: &mut State) -> Result<(), String> {
        let (program, args) = self.command.split_first().ok_or(USAGE)?;
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| format!("could not start {program}: {error}"))?;
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            child.kill().ok();
            return Err(format!("{program} has no pipes"));
        };
        let hello = if state.hello.is_object() {
            state.hello.clone()
        } else {
            json!({
                "protocolVersion": self.negotiate(None),
                "capabilities": {},
                "clientInfo": {"name": "gworkspace", "version": env!("CARGO_PKG_VERSION")},
            })
        };
        let startup = json!({"jsonrpc": "2.0", "id": STARTUP, "method": "initialize", "params": hello});
        if let Err(error) = write_line(&mut stdin, &startup.to_string()) {
            child.kill().ok();
            return Err(format!("could not reach {program}: {error}"));
        }
        state.upstream = Upstream::Starting {
            stdin,
            queue: Vec::new(),
        };
        state.child = Some(child);
        let proxy = Arc::clone(self);
        thread::spawn(move || proxy.listen(stdout));
        Ok(())
    }

    fn listen(self: Arc<Self>, stdout: ChildStdout) {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            let message: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
            let answer = message.get("method").is_none();
            let id = message.get("id").cloned().unwrap_or(Value::Null);
            if answer && id == STARTUP {
                if message.get("error").is_some() {
                    break;
                }
                self.ready();
                continue;
            }
            if answer && id == LEVEL {
                continue;
            }
            if answer && !id.is_null() {
                self.lock().pending.remove(&id.to_string());
            }
            self.emit(&line);
        }
        self.stopped();
    }

    fn ready(&self) {
        let mut state = self.lock();
        let Upstream::Starting { mut stdin, queue } = std::mem::replace(&mut state.upstream, Upstream::Idle) else {
            return;
        };
        let mut lines = vec![json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string()];
        if let Some(level) = &state.level {
            lines.push(
                json!({"jsonrpc": "2.0", "id": LEVEL, "method": "logging/setLevel", "params": level}).to_string(),
            );
        }
        lines.extend(queue);
        for line in &lines {
            write_line(&mut stdin, line).ok();
        }
        state.upstream = Upstream::Ready { stdin };
    }

    fn stopped(&self) {
        let mut state = self.lock();
        state.upstream = Upstream::Idle;
        if let Some(mut child) = state.child.take() {
            child.kill().ok();
            child.wait().ok();
        }
        let failed: Vec<String> = state.pending.drain().collect();
        drop(state);
        for id in failed {
            self.fail(&id, STOPPED);
        }
    }

    fn shutdown(&self) {
        let mut state = self.lock();
        state.upstream = Upstream::Idle;
        let Some(mut child) = state.child.take() else { return };
        drop(state);
        let started = Instant::now();
        while started.elapsed() < GRACE {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(POLL);
        }
        child.kill().ok();
        child.wait().ok();
    }
}

fn arguments() -> Result<(String, Vec<String>), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let split = args.iter().position(|arg| arg == "--").ok_or(USAGE)?;
    let (options, rest) = args.split_at(split);
    let command = rest[1..].to_vec();
    match options {
        [flag, path] if flag == "--snapshot" && !command.is_empty() => Ok((path.clone(), command)),
        _ => Err(USAGE.into()),
    }
}

fn load(path: &str) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let mut snapshot: Value = serde_json::from_str(&text).map_err(|error| format!("{path}: {error}"))?;
    let markers: Vec<(String, String)> = snapshot["filled"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|name| (format!("${{{name}}}"), env::var(name).unwrap_or_default()))
        .collect();
    fill(&mut snapshot, &markers);
    Ok(snapshot)
}

fn main() {
    let (path, command) = arguments().unwrap_or_else(|error| {
        eprintln!("{error}");
        process::exit(2)
    });
    let snapshot = load(&path).unwrap_or_else(|error| {
        eprintln!("{error}");
        process::exit(2)
    });
    let proxy = Arc::new(Proxy {
        snapshot,
        command,
        state: Mutex::new(State {
            upstream: Upstream::Idle,
            child: None,
            pending: HashSet::new(),
            hello: Value::Null,
            level: None,
        }),
        out: Mutex::new(io::stdout()),
    });
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if !line.trim().is_empty() {
            proxy.handle(line);
        }
    }
    proxy.shutdown();
    process::exit(0);
}
