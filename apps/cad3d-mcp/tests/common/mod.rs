//! What the tests share: the real program, started as an MCP client starts it, and the official
//! client talking to it over its standard input and output.

#![allow(dead_code)]

pub mod contract;
#[path = "../../../plate-studio/tests/common/meddler.rs"]
pub mod meddler;
#[path = "../../../plate-studio/tests/common/person.rs"]
pub mod person;

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};

use plate_studio::http::{Said, ask};
use rmcp::model::{CallToolRequestParams, CallToolResult, ClientConfig, Implementation, Tool};
use rmcp::service::RunningService;
use rmcp::transport::TokioChildProcess;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// An empty folder of the test's own.
pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new() -> Dir {
        let name = |n: u32| format!("cad3d-mcp-test-{}-{n}", std::process::id());
        (0..1000)
            .map(|n| std::env::temp_dir().join(name(n)))
            .find(|d| std::fs::create_dir(d).is_ok())
            .map(Dir)
            .expect("a temporary folder")
    }
}

impl Dir {
    /// Where the program under test keeps its projects.
    pub fn data(&self) -> PathBuf {
        self.0.join("data")
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        // On Windows a program just ended may still hold its files.
        for _ in 0..50 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// An agent: the program, and a client that started it.
pub struct Agent {
    service: RunningService<RoleClient, ClientConfig>,
    /// The tools that promise a shape of their answers, by name.
    shapes: BTreeMap<String, Value>,
}

/// What a tool answered.
#[derive(Debug)]
pub struct Got {
    pub value: Value,
    /// Its pictures, as PNG files.
    pub pictures: Vec<Vec<u8>>,
}

fn read(r: &CallToolResult) -> Got {
    let text = r.content.first().and_then(|c| c.as_text());
    let text = &text.expect("an answer starts with text").text;
    let value: Value = serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"));
    let pictures = r.content[1..].iter().map(|c| {
        let i = c.as_image().expect("pictures follow the text");
        assert_eq!(i.mime_type, "image/png");
        from_base64(&i.data)
    });
    Got {
        value,
        pictures: pictures.collect(),
    }
}

pub fn from_base64(text: &str) -> Vec<u8> {
    let digit = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        c => panic!("{c} is no base64"),
    };
    let text = text.trim_end_matches('=').as_bytes();
    let mut out = Vec::new();
    for four in text.chunks(4) {
        let n =
            four.iter().fold(0u32, |n, &c| n << 6 | u32::from(digit(c))) << (6 * (4 - four.len()));
        out.extend(&n.to_be_bytes()[1..four.len()]);
    }
    out
}

impl Agent {
    /// Starts the program on `dir` as the client `name` would.
    pub async fn start(dir: &Dir, name: &str) -> Agent {
        Agent::with(dir, name, &[]).await
    }

    /// The same with more `options`.
    pub async fn with(dir: &Dir, name: &str, options: &[&str]) -> Agent {
        let mut c = tokio::process::Command::new(env!("CARGO_BIN_EXE_cad3d-mcp"));
        c.arg("--data-dir").arg(dir.data()).args(options);
        let child = TokioChildProcess::new(c).expect("the program starts");
        let me = ClientConfig::new(Default::default(), Implementation::new(name, "1.0"));
        let service = me.serve(child).await.expect("the two agree on a protocol");
        let tools = service.list_all_tools().await.expect("a list");
        let shape = |t: &Tool| Some((t.name.to_string(), json!(t.output_schema.as_ref()?)));
        let shapes = tools.iter().filter_map(shape).collect();
        Agent { service, shapes }
    }

    pub async fn tools(&self) -> Vec<Tool> {
        self.service.list_all_tools().await.expect("a list")
    }

    pub fn about(&self) -> Value {
        serde_json::to_value(&*self.service.peer_info().expect("it said")).expect("JSON")
    }

    pub async fn raw(&self, tool: &str, args: Value) -> Result<CallToolResult, String> {
        let mut p = CallToolRequestParams::new(tool.to_string());
        if let Value::Object(o) = args {
            p = p.with_arguments(o);
        }
        self.service.call_tool(p).await.map_err(|e| e.to_string())
    }

    /// Calls a tool that is to do its work.
    pub async fn call(&self, tool: &str, args: Value) -> Got {
        let stateless = args["stateOnly"] == true;
        let r = self
            .raw(tool, args)
            .await
            .unwrap_or_else(|e| panic!("{tool}: {e}"));
        let got = read(&r);
        assert_ne!(r.is_error, Some(true), "{tool}: {}", got.value);
        match self.shapes.get(tool) {
            Some(shape) => {
                assert_eq!(r.structured_content.as_ref(), Some(&got.value), "{tool}");
                fits(tool, shape, &got.value);
            }
            // Asked for the state alone, there is no picture to come after the text.
            None if stateless => assert!(got.pictures.is_empty(), "{tool}"),
            // The tools with pictures.
            None => assert!(!got.pictures.is_empty(), "{tool} promises no shape"),
        }
        got
    }

    /// Calls a tool that is to refuse: the error it gives.
    pub async fn refused(&self, tool: &str, args: Value) -> Value {
        let r = self
            .raw(tool, args)
            .await
            .unwrap_or_else(|e| panic!("{tool}: {e}"));
        let got = read(&r);
        assert_eq!(r.is_error, Some(true), "{tool}: {}", got.value);
        // Structured content that is not of the promised shape would be turned away.
        assert!(r.structured_content.is_none(), "{tool}");
        let e = got.value["error"].clone();
        for part in ["code", "message", "recovery"] {
            assert!(
                e[part].as_str().is_some_and(|t| !t.is_empty()),
                "{tool}: {e}"
            );
        }
        e
    }

    /// The port of the workbench it works with.
    pub async fn port(&self) -> u16 {
        let at = self.call("cad_capabilities", Value::Null).await.value;
        let url = at["workbench"]["url"]
            .as_str()
            .expect("an address")
            .to_string();
        url.trim_end_matches('/')
            .rsplit(':')
            .next()
            .and_then(|p| p.parse().ok())
            .expect("a port")
    }

    /// Has a person approve the draft of `id`, or its revision `of`, in the workbench: the project
    /// as the tools give it then.
    pub async fn approved(&self, id: &str, of: Option<&str>) -> Value {
        person::approve(self.port().await, id, of);
        self.call("cad_open", json!({ "project": id })).await.value
    }

    pub async fn stop(self) {
        self.service.cancel().await.expect("it ends");
    }
}

/// Holds `v` to the shape a tool promises: each field there and of its kind.
fn fits(tool: &str, shape: &Value, v: &Value) {
    let kind = |v: &Value| match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_f64() => "number",
        Value::Number(_) => "integer",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    };
    for name in shape["required"].as_array().expect("a list") {
        let name = name.as_str().expect("a name");
        assert!(v.get(name).is_some(), "{tool}: {name} is missing: {v}");
    }
    for (name, one) in v.as_object().expect("an object") {
        let want = &shape["properties"][name]["type"];
        assert!(!want.is_null(), "{tool}: {name} is not promised");
        let is = json!(kind(&v[name]));
        let good = *want == is || want.as_array().is_some_and(|w| w.contains(&is));
        assert!(good, "{tool}: {name} is {is}, not {want}: {one}");
    }
}

/// A client written here, without any SDK: one JSON message a line, sent and read as they are.
pub struct Hand {
    child: Child,
    input: Option<ChildStdin>,
    said: Receiver<Value>,
    last: u64,
}

impl Hand {
    /// Starts the program and agrees on a protocol with it: what it says of itself.
    pub fn start(dir: &Dir, options: &[&str]) -> (Hand, Value) {
        Hand::of(Path::new(env!("CARGO_BIN_EXE_cad3d-mcp")), dir, options)
    }

    /// The same with another copy of the program, started in the folder that holds that of `dir`.
    pub fn of(program: &Path, dir: &Dir, options: &[&str]) -> (Hand, Value) {
        let mut start = Command::new(program);
        start
            .current_dir(&dir.0)
            .arg("--data-dir")
            .arg(dir.data())
            .args(options)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // A copy just written cannot be started while a program that another test starts at that
        // moment still holds the file as it was being written, which is until it is under way.
        let mut tries = 0;
        let mut child = loop {
            match start.spawn() {
                Err(e) if e.kind() == ErrorKind::ExecutableFileBusy && tries < 100 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(50));
                }
                started => break started.expect("it starts"),
            }
        };
        let out = BufReader::new(child.stdout.take().expect("piped"));
        let (tell, said) = channel();
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                let m = serde_json::from_str(&line)
                    .unwrap_or_else(|e| panic!("not the protocol: {e}: {line}"));
                if tell.send(m).is_err() {
                    break;
                }
            }
        });
        let input = child.stdin.take();
        let mut h = Hand {
            child,
            input,
            said,
            last: 0,
        };
        let me = json!({ "name": "by hand", "version": "0" });
        let about = h.ask(
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": me }),
        );
        h.say(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        (h, about["result"].clone())
    }

    pub fn say(&mut self, m: Value) {
        writeln!(self.input.as_mut().expect("open"), "{m}").expect("it reads");
    }

    /// Sends a request, without waiting for the answer: its id.
    pub fn send(&mut self, method: &str, params: Value) -> u64 {
        self.last += 1;
        let id = self.last;
        self.say(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        id
    }

    /// The next message, if one comes within `patience`.
    pub fn hear(&self, patience: Duration) -> Option<Value> {
        self.said.recv_timeout(patience).ok()
    }

    pub fn ask(&mut self, method: &str, params: Value) -> Value {
        let id = self.send(method, params);
        let m = self.hear(Duration::from_secs(60)).expect("an answer");
        assert_eq!((&m["jsonrpc"], &m["id"]), (&json!("2.0"), &json!(id)));
        m
    }

    pub fn tool(&mut self, name: &str, args: Value) -> Value {
        self.ask("tools/call", json!({ "name": name, "arguments": args }))["result"].clone()
    }

    /// Kills the program where it stands, with SIGKILL on Unix.
    pub fn kill(mut self) {
        self.child.kill().expect("it is killed");
        self.child.wait().expect("it ended");
    }

    /// Closes its input, as a client that ends does: whether it ended well, and what it said on
    /// standard error.
    pub fn end(mut self) -> (bool, String) {
        drop(self.input.take());
        let well = self.child.wait().expect("it ends").success();
        assert!(self.hear(Duration::from_secs(5)).is_none(), "it said more");
        let mut err = String::new();
        let from = self.child.stderr.as_mut().expect("piped");
        std::io::Read::read_to_string(from, &mut err).expect("text");
        (well, err)
    }
}

/// Asks the workbench as its page does.
pub fn page(port: u16, method: &str, path: &str, body: Value) -> Said {
    let bytes = body.to_string().into_bytes();
    let body = (method != "GET").then_some(bytes.as_slice());
    ask(port, method, path, &[], body, Duration::from_secs(60)).expect("the workbench answers")
}

pub fn json_of(s: &Said) -> Value {
    serde_json::from_slice(&s.body).expect("JSON")
}

/// A picture's size and the share of it that is not white.
pub fn seen(png: &[u8]) -> (u32, u32, f64) {
    let mut r = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .expect("a PNG");
    let mut data = vec![0; r.output_buffer_size().expect("a size")];
    let i = r.next_frame(&mut data).expect("a frame");
    let drawn = data.chunks(3).filter(|p| *p != [255, 255, 255]).count();
    (
        i.width,
        i.height,
        drawn as f64 / f64::from(i.width * i.height),
    )
}
