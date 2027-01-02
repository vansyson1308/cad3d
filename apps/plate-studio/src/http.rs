//! The part of HTTP/1.1 (RFC 9112) that a page and other programs on this machine need. A connection carries one
//! request and one answer, on a thread of its own, so nothing one page leaves open can keep
//! another waiting.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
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
    let head = head_of(port, method, path, headers, body);
    let mut stream = line_to(port, patience)?;
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.unwrap_or_default())?;
    said(rest_of(&mut stream, Vec::new())?)
}

/// [`ask`] for a request that may be taken back until the last moment. Its head goes ahead and asks
/// for word to go on (RFC 9110, section 10.1.1). Once that comes the other side knows of the request, so
/// that from then on it can be told to drop it, and `still` is asked whether it is wanted yet. If it
/// is not, there is no answer: the body is never sent, and nothing was carried out.
///
/// Where the line ends before that word comes nothing was carried out either, and the error is of
/// kind [`ErrorKind::ConnectionRefused`] too.
pub fn ask_if(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    patience: Duration,
    still: &dyn Fn() -> bool,
) -> io::Result<Option<Said>> {
    let mut all_headers = headers.to_vec();
    all_headers.push(("Expect", "100-continue"));
    let head = head_of(port, method, path, &all_headers, Some(body));
    let mut stream = line_to(port, patience)?;
    let first = stream
        .write_all(head.as_bytes())
        .and_then(|()| first_of(&mut stream));
    let first = first.map_err(|e| match e.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::InvalidData => e,
        _ => ErrorKind::ConnectionRefused.into(),
    })?;
    // An answer before the body is the last word on it, such as that the key is not the right one.
    let Some(ahead) = first.strip_prefix(GO_ON) else {
        return said(rest_of(&mut stream, first)?).map(Some);
    };
    if !still() {
        return Ok(None);
    }
    let ahead = ahead.to_vec();
    stream.write_all(body)?;
    said(rest_of(&mut stream, ahead)?).map(Some)
}

/// The word to go on with a request.
const GO_ON: &[u8] = b"HTTP/1.1 100 Continue\r\n\r\n";

fn head_of(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> String {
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
    head + "\r\n"
}

fn line_to(port: u16, patience: Duration) -> io::Result<TcpStream> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let stream = TcpStream::connect_timeout(&address, Duration::from_secs(5)).map_err(|e| {
        // Some systems let a dead port time out instead of refusing it.
        match e.kind() {
            ErrorKind::TimedOut | ErrorKind::WouldBlock => ErrorKind::ConnectionRefused.into(),
            _ => e,
        }
    })?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(patience))?;
    stream.set_write_timeout(Some(patience))?;
    Ok(stream)
}

fn broken() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "the answer is not whole HTTP")
}

/// What `stream` says up to the end of the first head, and what of the rest came with it.
fn first_of(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut got = Vec::new();
    let mut part = [0; 1024];
    while !got.windows(4).any(|w| w == b"\r\n\r\n") {
        if got.len() > MAX_HEAD {
            return Err(broken());
        }
        match stream.read(&mut part) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(n) => got.extend_from_slice(&part[..n]),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(got)
}

fn rest_of(stream: &mut TcpStream, mut all: Vec<u8>) -> io::Result<Vec<u8>> {
    stream.read_to_end(&mut all)?;
    Ok(all)
}

/// The answer that `all` is.
fn said(all: Vec<u8>) -> io::Result<Said> {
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
    gate: Arc<Gate>,
}

/// What the lines that came in by a [`Door`] know of it. They do not hold the door itself, so that
/// its address is free once [`Door::each`] has ended, whatever lines are still there.
#[derive(Default)]
struct Gate {
    within: Mutex<Within>,
    done: Condvar,
}

/// Who is within a [`Door`].
#[derive(Default)]
struct Within {
    /// Requests whose head was read and whose line is still there.
    asked: usize,
    shut: bool,
}

impl Door {
    /// Listens on this machine only; port 0 takes any that is free.
    pub fn open(port: u16) -> io::Result<Door> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        Ok(Door {
            port: listener.local_addr()?.port(),
            listener,
            gate: Arc::default(),
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Lets no request in any more, and waits for those that are in to be answered. A line on which
    /// nothing was asked yet is not waited for: a browser opens some that it may never use.
    ///
    /// Says whether [`Door::each`] ends by it. What wakes that one is a connection, and the system may
    /// have none to give; then it goes on waiting, and ends with the next that comes or with the program.
    pub fn shut(&self) -> bool {
        self.gate.within().shut = true;
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let woken = TcpStream::connect_timeout(&address, Duration::from_secs(5)).is_ok();
        self.gate.wait();
        woken
    }

    /// Hands every connection to `serve`, each on its own thread, until shut. Those threads may
    /// outlive this: [`Door::shut`] waits for the requests that are in, and a line on which nothing is
    /// asked is there until its time is up.
    pub fn each(&self, serve: impl Fn(Line) + Send + Sync + 'static) {
        let (serve, open) = (Arc::new(serve), Arc::new(AtomicUsize::new(0)));
        loop {
            let got = self.listener.accept();
            if self.gate.within().shut {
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
            let one = One(Arc::clone(&open));
            let (serve, gate) = (Arc::clone(&serve), Arc::clone(&self.gate));
            // Where no thread can be started, the line is closed and not counted any more.
            let _ = std::thread::Builder::new().spawn(move || {
                let _one = one;
                serve(Line::new(stream, gate));
            });
        }
    }
}

impl Gate {
    fn within(&self) -> MutexGuard<'_, Within> {
        self.within.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until no request is in any more.
    fn wait(&self) {
        let mut within = self.within();
        while within.asked > 0 {
            let on = self.done.wait(within);
            within = on.unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// One of the connections that are open at once.
struct One(Arc<AtomicUsize>);

impl Drop for One {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// One request that a [`Door`] has let in.
struct Asked(Arc<Gate>);

impl Asked {
    fn of(gate: &Arc<Gate>) -> Option<Asked> {
        let mut within = gate.within();
        if within.shut {
            return None;
        }
        within.asked += 1;
        Some(Asked(Arc::clone(gate)))
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        self.0.within().asked -= 1;
        self.0.done.notify_all();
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
    gate: Arc<Gate>,
    /// From when its head was read.
    asked: Option<Asked>,
}

impl Line {
    fn new(stream: TcpStream, gate: Arc<Gate>) -> Line {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_write_timeout(Some(SENDING));
        Line {
            stream,
            ahead: Vec::new(),
            owed: usize::MAX,
            until: Instant::now() + ARRIVAL,
            gate,
            asked: None,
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

    /// Nobody is there to answer once the door is shut.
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
                self.asked = Some(Asked::of(&self.gate).ok_or(Fault::Gone)?);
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
            self.stream.write_all(GO_ON).map_err(lost)?;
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
    use std::io::Write;
    use std::net::{Ipv4Addr, TcpStream};
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Weak};
    use std::time::{Duration, Instant};

    use super::{ARRIVAL, Door, Fault, ask, length, parse};

    impl Door {
        /// A second hold on this door that cannot wake it, as where the system has no port to give for
        /// the connection that does it: nobody is ever at port 0.
        pub(crate) fn deaf(&self) -> Door {
            Door {
                listener: self.listener.try_clone().expect("a second hold"),
                port: 0,
                gate: Arc::clone(&self.gate),
            }
        }
    }

    #[test]
    fn a_door_that_cannot_be_woken_is_shut_all_the_same() {
        let own = Door::open(0).expect("a free port");
        let (door, real) = (own.deaf(), own.port());
        // What is served, such as a store that only one may have open.
        let held = Arc::new(());
        let (begun, begins) = channel();
        let (go, goes) = channel::<()>();
        let goes = std::sync::Mutex::new(goes);
        let seen = Arc::downgrade(&held);
        std::thread::spawn(move || {
            own.each(move |mut line| {
                if line.head().is_err() {
                    return;
                }
                let held = Weak::upgrade(&seen).expect("a request that is in has it");
                begun.send(()).expect("somebody waits");
                let _ = goes.lock().expect("whole").recv();
                drop(held);
                line.answer(200, &[], b"{}", true);
            });
        });
        let long = Duration::from_secs(30);
        let asked = std::thread::spawn(move || ask(real, "GET", "/", &[], None, long));
        begins.recv().expect("it came in");
        // One that asks nothing, and is not waited for.
        let idle = TcpStream::connect((Ipv4Addr::LOCALHOST, real)).expect("it listens");
        let (shut, shuts) = channel();
        std::thread::spawn(move || shut.send(door.shut()));
        // The request that is in is waited for, however long it takes.
        assert!(shuts.recv_timeout(Duration::from_millis(300)).is_err());
        go.send(()).expect("it waits");
        let woken = shuts.recv_timeout(ARRIVAL / 3).expect("it is shut");
        assert!(!woken, "this door cannot be woken");
        let said = asked.join().expect("no panic").expect("an answer");
        assert_eq!((said.status, said.body.as_slice()), (200, &b"{}"[..]));
        assert_eq!(Arc::strong_count(&held), 1, "something still has it");
        // And nobody comes in after that.
        let mut late = &idle;
        late.write_all(b"GET / HTTP/1.1\r\nHost: a\r\n\r\n")
            .expect("the line is there");
        let from = Instant::now();
        assert_eq!(
            super::rest_of(&mut late.try_clone().expect("a second hold"), Vec::new())
                .unwrap_or_default(),
            b""
        );
        assert!(from.elapsed() < ARRIVAL / 3);
        assert!(begins.try_recv().is_err(), "it was let in");
    }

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
