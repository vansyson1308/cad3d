//! The line to the workbench that owns the data folder. Where one is open already, in a window of
//! its own or behind another agent, this asks it; where none is, this process opens the folder
//! and serves the workbench itself, so that a browser can always look on. Either way every change
//! goes through one store and one set of rules, and none is made behind another's back.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use plate_studio::http::{Said, ask};
use plate_studio::place::{Host, Shut, owner, url};
use serde_json::{Value, json};

/// How long another program that is opening or closing the folder is waited for.
const SETTLING: Duration = Duration::from_secs(10);
/// How long an answer may take. The longest are builds of large models.
const PATIENCE: Duration = Duration::from_secs(300);

/// Why a request has no good answer.
#[derive(Debug)]
pub enum Trouble {
    /// The workbench refused it: its status, and what it said.
    Refused(u16, Value),
    /// The line broke after the request was sent: whether it was carried out is not known.
    Unsure(String),
    /// There is no workbench to ask, and none can be opened.
    Shut(String),
}

enum Side {
    /// This process serves the workbench.
    Own(Host),
    /// Another program does, at this port.
    Other(u16),
}

impl Side {
    fn port(&self) -> u16 {
        match self {
            Side::Own(h) => h.port(),
            Side::Other(p) => *p,
        }
    }
}

pub struct Link {
    dir: PathBuf,
    side: Mutex<Option<Side>>,
}

/// Where the workbench is.
pub struct Where {
    pub url: String,
    pub own: bool,
}

impl Link {
    pub fn new(dir: PathBuf) -> Link {
        Link {
            dir,
            side: Mutex::new(None),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The port to ask, opening the folder if nobody has it. `gone` is a port that did not answer.
    fn port(&self, gone: Option<u16>) -> Result<(u16, bool), Trouble> {
        let mut side = self.side.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(s) = &*side
            && Some(s.port()) != gone
        {
            return Ok((s.port(), matches!(s, Side::Own(_))));
        }
        *side = None;
        let until = Instant::now() + SETTLING;
        loop {
            let found = match Host::open(&self.dir, None, None) {
                Ok(h) => Some(Side::Own(h)),
                Err(Shut::Taken) => owner(&self.dir).map_err(Trouble::Shut)?.map(Side::Other),
                Err(Shut::Failed(why)) => return Err(Trouble::Shut(why)),
            };
            if let Some(s) = found {
                let told = (s.port(), matches!(s, Side::Own(_)));
                *side = Some(s);
                return Ok(told);
            }
            if Instant::now() > until {
                return Err(Trouble::Shut(format!(
                    "the data folder {} is in use by a program that does not answer",
                    self.dir.display()
                )));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    pub fn whereabouts(&self) -> Result<Where, Trouble> {
        let (port, own) = self.port(None)?;
        Ok(Where {
            url: url(port),
            own,
        })
    }

    /// Asks the workbench, and gives its answer if it is a good one.
    pub fn ask(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Said, Trouble> {
        let bytes = body.map(|b| b.to_string().into_bytes());
        let mut gone = None;
        loop {
            let (port, _) = self.port(gone)?;
            let said = match ask(port, method, path, bytes.as_deref(), PATIENCE) {
                Ok(said) => said,
                // Nothing was sent: whoever had the folder has closed it. Once more, afresh.
                Err(e) if e.kind() == ErrorKind::ConnectionRefused && gone.is_none() => {
                    gone = Some(port);
                    continue;
                }
                // Reading twice does no harm.
                Err(_) if method == "GET" && gone.is_none() => {
                    gone = Some(port);
                    continue;
                }
                Err(e) => return Err(Trouble::Unsure(e.to_string())),
            };
            if (200..300).contains(&said.status) {
                return Ok(said);
            }
            let told: Value = serde_json::from_slice(&said.body).unwrap_or_default();
            return Err(Trouble::Refused(said.status, told["error"].clone()));
        }
    }

    pub fn json(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, Trouble> {
        let said = self.ask(method, path, body)?;
        serde_json::from_slice(&said.body).map_err(|e| Trouble::Unsure(e.to_string()))
    }

    pub fn get(&self, path: &str) -> Result<Value, Trouble> {
        self.json("GET", path, None)
    }

    pub fn post(&self, path: &str, body: &Value) -> Result<Value, Trouble> {
        self.json("POST", path, Some(body))
    }
}

impl Trouble {
    /// The trouble as an agent is told it: a code, the workbench's own words, and what to do.
    pub fn told(&self) -> Value {
        match self {
            Trouble::Refused(status, e) => {
                let code = e["code"].as_str().unwrap_or("unknown");
                let mut out = e.as_object().cloned().unwrap_or_default();
                out.insert("status".into(), json!(status));
                if let Some(hint) = hint(code, e) {
                    out.insert("hint".into(), json!(hint));
                }
                json!({ "error": out })
            }
            Trouble::Unsure(why) => json!({ "error": {
                "code": "unsure",
                "message": why,
                "hint": "The line to the workbench broke after the request was sent, so it may or may not have been carried out. Read the project or model again and look at its version and recent changes before repeating anything.",
            } }),
            Trouble::Shut(why) => json!({ "error": {
                "code": "shut",
                "message": why,
                "hint": "The workbench could not be reached or opened. Tell the user; nothing was changed.",
            } }),
        }
    }
}

/// What an agent does about a refusal, where the words alone do not say.
fn hint(code: &str, e: &Value) -> Option<String> {
    Some(match code {
        "conflict" => {
            let last = &e["last"];
            let by = last["by"].as_str().unwrap_or("someone else");
            let what = last["what"].as_str().unwrap_or("a change");
            format!(
                "Nothing was written. It is now at version {}; the latest change was made by {by}: {what}. Read it again, check that your edit still makes sense beside that change, and only then repeat it with the current version. Do not undo the other change unless the user asks.",
                e["current"]
            )
        }
        "blocked" => "Nothing was exported: the design still breaks rules. Fix the findings, save a new revision, then export that.".into(),
        "busy" => "The kernel is busy with other work. Wait a few seconds and ask again.".into(),
        "buildFailed" => "The kernel refused this shape or its result failed a check. The design was not changed by this. Read the stage and reason, change the figures and try again.".into(),
        "noShape" => "These figures do not describe one sound solid. See the findings of the evaluation.".into(),
        "notFound" => "List what there is and use an id from that list.".into(),
        _ => return None,
    })
}
