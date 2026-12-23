//! What the tests share: the real program, started as an MCP client starts it, and the official
//! client talking to it over its standard input and output.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use plate_studio::http::{Said, ask};
use rmcp::model::{CallToolRequestParams, CallToolResult, ClientConfig, Implementation, Tool};
use rmcp::service::RunningService;
use rmcp::transport::TokioChildProcess;
use rmcp::{RoleClient, ServiceExt};
use serde_json::Value;
use std::time::Duration;

/// An empty folder of the test's own.
pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new() -> Dir {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let n = MADE.fetch_add(1, Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("cad3d-mcp-test-{}-{n}", std::process::id()));
        std::fs::create_dir(&d).expect("a temporary folder");
        Dir(d)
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
        let mut c = tokio::process::Command::new(env!("CARGO_BIN_EXE_cad3d-mcp"));
        c.arg("--data-dir").arg(dir.0.join("data"));
        let child = TokioChildProcess::new(c).expect("the program starts");
        let me = ClientConfig::new(Default::default(), Implementation::new(name, "1.0"));
        let service = me.serve(child).await.expect("the two agree on a protocol");
        Agent { service }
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
        let r = self
            .raw(tool, args)
            .await
            .unwrap_or_else(|e| panic!("{tool}: {e}"));
        let got = read(&r);
        assert_ne!(r.is_error, Some(true), "{tool}: {}", got.value);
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
        got.value["error"].clone()
    }

    /// The port of the workbench it works with.
    pub async fn port(&self) -> u16 {
        let at = self.call("workbench_status", Value::Null).await.value;
        let url = at["workbench"].as_str().expect("an address").to_string();
        url.trim_end_matches('/')
            .rsplit(':')
            .next()
            .and_then(|p| p.parse().ok())
            .expect("a port")
    }

    pub async fn stop(self) {
        self.service.cancel().await.expect("it ends");
    }
}

/// Asks the workbench as its page does.
pub fn page(port: u16, method: &str, path: &str, body: Value) -> Said {
    let bytes = body.to_string().into_bytes();
    let body = (method != "GET").then_some(bytes.as_slice());
    ask(port, method, path, body, Duration::from_secs(60)).expect("the workbench answers")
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
