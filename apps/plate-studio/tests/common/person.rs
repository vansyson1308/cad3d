//! A person at the page of approval: what a browser sends for them when they open it, look, and
//! press the button. The programs give no other way to an approval, to a test neither.

use std::sync::OnceLock;
use std::time::Duration;

use plate_studio::http::{Said, ask};
use serde_json::{Map, Value, json};

/// Where the project `id` is asked for: a declared model has another page and another address.
fn place(id: &str) -> &'static str {
    if id.starts_with("a-") {
        "models"
    } else {
        "projects"
    }
}

/// The page, open in a browser.
pub struct Person {
    pub port: u16,
    /// The session the browser was given, with the first sheet.
    cookie: OnceLock<String>,
}

pub fn json_of(s: &Said) -> Value {
    serde_json::from_slice(&s.body).expect("JSON")
}

impl Person {
    pub fn at(port: u16) -> Person {
        let page = ask(port, "GET", "/approve.html", &[], None, PATIENCE).expect("it answers");
        assert_eq!((page.status, page.header("Set-Cookie")), (200, None));
        let cookie = OnceLock::new();
        Person { port, cookie }
    }

    /// The cookie of the session, once a sheet was asked for.
    pub fn cookie(&self) -> &str {
        self.cookie.get().expect("a session")
    }

    /// Sends what the page would, to `path` of project `id`.
    pub fn send(&self, id: &str, path: &str, body: &Value) -> Said {
        self.send_to(&format!("{}/{id}/{path}", place(id)), body)
    }

    /// Sends what the page would, to `path` of the interface.
    pub fn send_to(&self, path: &str, body: &Value) -> Said {
        let origin = format!("http://127.0.0.1:{}", self.port);
        let mut headers = vec![
            ("Origin", origin.as_str()),
            ("Sec-Fetch-Site", "same-origin"),
        ];
        headers.extend(self.cookie.get().map(|c| ("Cookie", c.as_str())));
        let path = format!("/api/{path}");
        let body = body.to_string();
        let body = Some(body.as_bytes());
        let said = ask(self.port, "POST", &path, &headers, body, PATIENCE).expect("it answers");
        if let Some(given) = said.header("Set-Cookie") {
            let cookie = given.split(';').next().expect("a cookie").to_string();
            self.cookie.set(cookie).expect("one session is enough");
        }
        said
    }

    /// What the page shows of the draft, or of the revision `of`.
    pub fn look(&self, id: &str, of: Option<&str>) -> Value {
        let said = self.send(id, "approval/sheet", &json!({ "revision": of }));
        assert_eq!(said.status, 200, "{}", json_of(&said));
        json_of(&said)
    }

    /// The button, pressed on the `sheet` as it was shown, with every box on it ticked.
    pub fn press(&self, sheet: &Value) -> Said {
        let id = sheet["project"].as_str().expect("an id");
        if place(id) == "models" {
            return self.send(id, "approval", &json!({ "ticket": sheet["ticket"] }));
        }
        let open = sheet["approval"]["toConfirm"].as_array().expect("a list");
        let ticked = open.iter().map(|p| {
            let path = p.as_str().expect("a path");
            (path.to_string(), sheet["figures"][path].clone())
        });
        let yes = json!({
            "ticket": sheet["ticket"],
            "confirmed": ticked.collect::<Map<_, _>>(),
            "manual": sheet["source"]["kind"] == "none",
        });
        self.send(id, "approval", &yes)
    }
}

const PATIENCE: Duration = Duration::from_secs(60);

/// Opens the page on the draft of `id`, or on its revision `of`, and approves what it shows: the
/// project as it is then.
pub fn approve(port: u16, id: &str, of: Option<&str>) -> Value {
    let person = Person::at(port);
    let said = person.press(&person.look(id, of));
    assert_eq!(said.status, 200, "{}", json_of(&said));
    json_of(&said)
}
