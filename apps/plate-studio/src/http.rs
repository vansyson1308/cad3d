//! The part of HTTP/1.1 (RFC 9112) that a page and other programs on this machine need. A connection carries one
//! request and one answer, on a thread of its own, so nothing one page leaves open can keep
//! another waiting.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// The longest request line and headers together.
const MAX_HEAD: usize = 16 * 1024;
const MAX_HEADERS: usize = 64;
/// Connections served at once: far more than a few open pages make.
const MAX_OPEN: usize = 256;
/// How long a request may take to arrive. A browser opens lines it may never use.
const ARRIVAL: Duration = Duration::from_secs(15);
const SENDING: Duration = Duration::from_secs(60);
/// How long what a refused request still sends is read and thrown away: closing on unread bytes
/// can take the answer back from the client (RFC 9112 §9.6).
const LINGER: Duration = Duration::from_secs(2);

/// What another program on this machine answered.
pub struct Said {
    pub status: u16,
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Said {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Asks the program answering at `port` of this machine, for as long as `patience`. An error of
/// kind [`ErrorKind::ConnectionRefused`] means nobody listens there and nothing was sent; after
/// any other, a request may have been carried out.
pub fn ask(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    patience: Duration,
) -> io::Result<Said> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(5)).map_err(|e| {
        // Some systems let a dead port time out instead of refusing it.
        match e.kind() {
            ErrorKind::TimedOut | ErrorKind::WouldBlock => ErrorKind::ConnectionRefused.into(),
            _ => e,
        }
    })?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(patience))?;
    stream.set_write_timeout(Some(patience))?;
    let mut head =
        format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n");
    for (name, value) in headers {
        head += &format!("{name}: {value}\r\n");
    }
    if let Some(b) = body {
        head += &format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            b.len()
        );
    }
    head += "\r\n";
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.unwrap_or_default())?;
    let mut all = Vec::new();
    stream.read_to_end(&mut all)?;
    let broken = || io::Error::new(ErrorKind::InvalidData, "the answer is not whole HTTP");
    let mut room = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut r = httparse::Response::new(&mut room);
    let Ok(httparse::Status::Complete(end)) = r.parse(&all) else {
        return Err(broken());
    };
    let said = Said {
        status: r.code.ok_or_else(broken)?,
        headers: r
            .headers
            .iter()
            .map(|h| {
                let value = String::from_utf8_lossy(h.value).trim().to_string();
                (h.name.to_string(), value)
            })
            .collect(),
        body: all[end..].to_vec(),
    };
    // Cut off half way, it is no answer.
    let whole = said.header("Content-Length").and_then(|n| n.parse().ok());
    if whole != Some(said.body.len()) {
        return Err(broken());
    }
    Ok(said)
}

/// Where requests come in.
pub struct Door {
    listener: TcpListener,
    port: u16,
    shut: AtomicBool,
}

impl Door {
    /// Listens on this machine only; port 0 takes any that is free.
    pub fn open(port: u16) -> io::Result<Door> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        Ok(Door {
            port: listener.local_addr()?.port(),
            listener,
            shut: AtomicBool::new(false),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Ends `each` once the requests under way are answered.
    pub fn shut(&self) {
        self.shut.store(true, Ordering::SeqCst);
        // A connection of its own wakes the wait for one.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
    }

    /// Hands every connection to `serve`, each on its own thread, until shut.
    pub fn each(&self, serve: impl Fn(Line) + Sync) {
        let open = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            loop {
                let got = self.listener.accept();
                if self.shut.load(Ordering::SeqCst) {
                    return;
                }
                let Ok((stream, _)) = got else {
                    // Out of handles, for one: some come free as answers go out.
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                };
                if open.fetch_add(1, Ordering::SeqCst) >= MAX_OPEN {
                    open.fetch_sub(1, Ordering::SeqCst);
                    continue;
                }
                let (serve, open) = (&serve, &open);
                let started = std::thread::Builder::new().spawn_scoped(scope, move || {
                    serve(Line::new(stream));
                    open.fetch_sub(1, Ordering::SeqCst);
                });
                if started.is_err() {
                    open.fetch_sub(1, Ordering::SeqCst);
                }
            }
        });
    }
}

/// What a request says before its body.
#[derive(Debug)]
pub struct Head {
    pub method: String,
    pub path: String,
    headers: Vec<(String, String)>,
}

impl Head {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Why a request cannot be read.
#[derive(Debug, PartialEq)]
pub enum Fault {
    /// Nothing was asked, or the client is gone: there is nobody to answer.
    Gone,
    Malformed(&'static str),
    TooLarge,
}

fn lost(_: io::Error) -> Fault {
    Fault::Gone
}

/// One connection.
pub struct Line {
    stream: TcpStream,
    /// What came after the head and is not yet taken.
    ahead: Vec<u8>,
    /// Bytes of the body the client still means to send: no telling until its head is read.
    owed: usize,
    until: Instant,
}

impl Line {
    fn new(stream: TcpStream) -> Line {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_write_timeout(Some(SENDING));
        Line {
            stream,
            ahead: Vec::new(),
            owed: usize::MAX,
            until: Instant::now() + ARRIVAL,
        }
    }

    /// Reads some more, no later than the time this request has.
    fn more(&mut self, into: &mut [u8]) -> io::Result<usize> {
        loop {
            let left = self.until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(ErrorKind::TimedOut.into());
            }
            self.stream.set_read_timeout(Some(left))?;
            match self.stream.read(into) {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                other => return other,
            }
        }
    }

    pub fn head(&mut self) -> Result<Head, Fault> {
        let mut got = Vec::new();
        let mut part = [0; 4096];
        loop {
            let n = self.more(&mut part).map_err(lost)?;
            if n == 0 {
                return Err(Fault::Gone);
            }
            got.extend_from_slice(&part[..n]);
            if let Some((head, end)) = parse(&got)? {
                if end > MAX_HEAD {
                    return Err(Fault::TooLarge);
                }
                self.ahead = got.split_off(end);
                self.owed = length(&head)?;
                return Ok(head);
            }
            if got.len() > MAX_HEAD {
                return Err(Fault::TooLarge);
            }
        }
    }

    /// The body `head` announced, unless it is longer than `limit`.
    pub fn body(&mut self, head: &Head, limit: usize) -> Result<Vec<u8>, Fault> {
        if self.owed > limit {
            return Err(Fault::TooLarge);
        }
        if head.header("Expect").is_some() {
            self.stream
                .write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
                .map_err(lost)?;
        }
        let mut body = std::mem::take(&mut self.ahead);
        let had = body.len().min(self.owed);
        body.resize(self.owed, 0);
        let mut at = had;
        while at < body.len() {
            match self.more(&mut body[at..]).map_err(lost)? {
                0 => return Err(Fault::Gone),
                n => at += n,
            }
        }
        self.owed = 0;
        Ok(body)
    }

    /// Answers, and ends the connection. A `HEAD` request is told of the body and not sent it.
    pub fn answer(mut self, status: u16, headers: &[(&str, &str)], body: &[u8], send: bool) {
        let mut out = format!(
            "HTTP/1.1 {status} \r\nConnection: close\r\nContent-Length: {}\r\n",
            body.len()
        );
        for (name, value) in headers {
            // A line end in a value would start a header of its own.
            if !value.contains(['\r', '\n']) {
                out += &format!("{name}: {value}\r\n");
            }
        }
        out += "\r\n";
        // The page may be gone by now; there is nobody to tell.
        let _ = self.stream.write_all(out.as_bytes()).and_then(|()| {
            if send {
                self.stream.write_all(body)
            } else {
                Ok(())
            }
        });
        let _ = self.stream.shutdown(Shutdown::Write);
        if self.owed > self.ahead.len() {
            self.until = Instant::now() + LINGER;
            let mut waste = [0; 16 * 1024];
            while matches!(self.more(&mut waste), Ok(n) if n > 0) {}
        }
    }
}

/// The head in `got` and where it ends, or nothing while it is not all there.
fn parse(got: &[u8]) -> Result<Option<(Head, usize)>, Fault> {
    let mut room = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut r = httparse::Request::new(&mut room);
    let end = match r.parse(got) {
        Ok(httparse::Status::Complete(n)) => n,
        Ok(httparse::Status::Partial) => return Ok(None),
        Err(httparse::Error::TooManyHeaders) => return Err(Fault::TooLarge),
        Err(_) => return Err(Fault::Malformed("yêu cầu sai dạng HTTP")),
    };
    let mut headers: Vec<(String, String)> = Vec::new();
    for h in r.headers.iter() {
        let value = String::from_utf8_lossy(h.value).trim().to_string();
        // Two of these could be read two ways (RFC 9112 §3.2 and §6.3).
        let once = [
            "Host",
            "Origin",
            "Content-Length",
            "Content-Type",
            "Authorization",
        ];
        if once.iter().any(|o| h.name.eq_ignore_ascii_case(o))
            && headers.iter().any(|(n, _)| n.eq_ignore_ascii_case(h.name))
        {
            return Err(Fault::Malformed("tiêu đề HTTP bị lặp"));
        }
        headers.push((h.name.to_string(), value));
    }
    let target = r.path.unwrap_or("/");
    let head = Head {
        method: r.method.unwrap_or_default().to_string(),
        path: target.split('?').next().unwrap_or("/").to_string(),
        headers,
    };
    Ok(Some((head, end)))
}

/// How many bytes of body follow `head`.
fn length(head: &Head) -> Result<usize, Fault> {
    if head.header("Transfer-Encoding").is_some() {
        return Err(Fault::Malformed("cần Content-Length"));
    }
    match head.header("Content-Length") {
        None => Ok(0),
        Some(n) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
            n.parse().map_err(|_| Fault::TooLarge)
        }
        Some(_) => Err(Fault::Malformed("Content-Length không phải số")),
    }
}

#[cfg(test)]
mod tests {
    use super::{Fault, length, parse};

    fn of(text: &str) -> Result<usize, Fault> {
        length(&parse(text.as_bytes())?.expect("a whole head").0)
    }

    #[test]
    fn a_head_is_read_once_it_is_whole() {
        let text = "POST /a?b=1 HTTP/1.1\r\nHost: x\r\ncontent-length: 5\r\n\r\nhello";
        for end in 0..text.len() - 5 {
            assert!(
                parse(&text.as_bytes()[..end])
                    .expect("so far so good")
                    .is_none()
            );
        }
        let (head, end) = parse(text.as_bytes()).expect("sound").expect("whole");
        assert_eq!((head.method.as_str(), head.path.as_str()), ("POST", "/a"));
        assert_eq!((head.header("HOST"), &text[end..]), (Some("x"), "hello"));
        assert_eq!(length(&head), Ok(5));
    }

    #[test]
    fn a_head_of_two_readings_is_refused() {
        let with = |h: &str| of(&format!("POST / HTTP/1.1\r\n{h}\r\n\r\n"));
        assert_eq!(with("Host: a"), Ok(0));
        for bad in [
            "Host: a\r\nHost: b",
            "Content-Length: 5\r\nContent-Length: 6",
            "Content-Length: +5",
            "Content-Length: 5, 5",
            "Content-Length:",
            "Transfer-Encoding: chunked\r\nContent-Length: 5",
            "Host : a",
        ] {
            assert!(matches!(with(bad), Err(Fault::Malformed(_))), "{bad}");
        }
        assert_eq!(
            with("Content-Length: 99999999999999999999999"),
            Err(Fault::TooLarge)
        );
        assert_eq!(with("X: 1\r\n".repeat(80).trim_end()), Err(Fault::TooLarge));
    }
}
