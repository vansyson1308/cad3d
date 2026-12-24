//! A person at the page of approval: what a browser sends for them when they open it, look, and
//! press the button. The programs give no other way to an approval, to a test neither.

use std::time::Duration;

use plate_studio::http::{Said, ask};
use serde_json::{Map, Value, json};

/// The page, open in a browser.
pub struct Person {
    pub port: u16,
    /// The session the page was given.
    pub cookie: String,
}

pub fn json_of(s: &Said) -> Value {
    serde_json::from_slice(&s.body).expect("JSON")
}

impl Person {
    pub fn at(port: u16) -> Person {
        let page = ask(port, "GET", "/approve.html", &[], None, PATIENCE).expect("it answers");
        assert_eq!(page.status, 200);
        let given = page.header("Set-Cookie").expect("a session");
        let cookie = given.split(';').next().expect("a cookie").to_string();
        Person { port, cookie }
    }

    /// Sends what the page would, to `path` of project `id`.
    pub fn send(&self, id: &str, path: &str, body: &Value) -> Said {
        let origin = format!("http://127.0.0.1:{}", self.port);
        let headers = [
            ("Origin", origin.as_str()),
            ("Sec-Fetch-Site", "same-origin"),
            ("Cookie", &self.cookie),
        ];
        let path = format!("/api/projects/{id}/{path}");
        let body = body.to_string();
        let body = Some(body.as_bytes());
        ask(self.port, "POST", &path, &headers, body, PATIENCE).expect("it answers")
    }

    /// What the page shows of the draft, or of the revision `of`.
    pub fn look(&self, id: &str, of: Option<&str>) -> Value {
        let said = self.send(id, "approval/sheet", &json!({ "revision": of }));
        assert_eq!(said.status, 200, "{}", json_of(&said));
        json_of(&said)
    }

    /// The button, pressed on the `sheet` as it was shown, with every box on it ticked.
    pub fn press(&self, sheet: &Value) -> Said {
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
        self.send(sheet["project"].as_str().expect("an id"), "approval", &yes)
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
