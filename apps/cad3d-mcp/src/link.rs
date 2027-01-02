//! The line to the workbench that owns the data folder. Where one is open already, in a window of
//! its own or behind another agent, this asks it; where none is, this process opens the folder
//! and serves the workbench itself, so that a browser can always look on, and closes it when it
//! ends. It never ends a workbench it did not open. Either way every change goes through one store
//! and one set of rules, and none is made behind another's back.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use plate_studio::http::{Said, ask, ask_if};
use plate_studio::key::Key;
use plate_studio::place::{Found, Host, Own, Shut, find, owner, url};
use plate_studio::store::place;
use serde_json::{Value, json};

/// Tells whoever looks into a fault, on standard error: standard output belongs to the protocol. It
/// may be that nobody listens. No key is ever part of it.
pub fn note(what: &str) {
    let _ = writeln!(std::io::stderr(), "cad3d-mcp: {what}");
}

/// How the server was set up, by whoever wrote the client's configuration.
#[derive(Clone, Debug)]
pub struct Setup {
    /// Where projects are kept.
    pub dir: PathBuf,
    /// Where packages are put.
    pub exports: PathBuf,
    /// The port of a workbench this process opens; without one, the usual.
    pub port: Option<u16>,
    /// Read, and change nothing.
    pub read_only: bool,
    /// How long one tool call may take.
    pub limit: Duration,
}

impl Setup {
    /// The workbench this process opens where nobody has one open: its page keeps packages where the
    /// tools do.
    fn own(&self) -> Own {
        Own {
            port: self.port,
            web: None,
            exports: Some(self.exports.clone()),
        }
    }
}

/// Why a request has no good answer.
#[derive(Debug)]
pub enum Trouble {
    /// The workbench refused it: its status, and what it said.
    Refused(u16, Value),
    /// What was given is not what the tool takes, and it was not called.
    Arguments(String),
    /// The line broke after the request was sent: whether it was carried out is not known.
    Unsure(String),
    /// There is no workbench to ask, and none can be opened.
    Shut(String),
    /// Nobody has the folder open, and a server that only reads does not open it.
    NotRunning,
    /// The call took longer than it may, and nothing of it was written.
    Late(Duration),
    /// The call took longer than it may, and what it was to write is written or may be.
    LateAndWritten(Duration),
    /// Nobody waits for the call any more, so nothing of it was kept.
    GivenUp,
    /// The package could not be put in the exports folder.
    Exports(String),
    /// The package on disk is not the one that was made.
    Altered(String),
}

/// One run of a workbench. The key it left is its own: another run has another, at the same port
/// too, which whoever opens the folder next takes where it can.
#[derive(Clone, PartialEq)]
struct Run {
    port: u16,
    key: String,
    /// Whether this process serves it.
    own: bool,
}

pub struct Link {
    setup: Setup,
    /// The workbench that was found last and, where this process serves it, what keeps it open.
    side: Mutex<Option<(Run, Option<Host>)>>,
    /// Held while a package is put in the exports folder and looked at there.
    putting: Mutex<()>,
    /// The version and the code of the content of each project, as the agent was told them last.
    told: Mutex<BTreeMap<String, (u64, String)>>,
}

/// Where the workbench is. Two of them are equal only if they are of one run of it.
#[derive(PartialEq)]
pub struct Where {
    pub url: String,
    pub own: bool,
    run: Run,
}

/// Whether what a call leaves behind stays. The call ends one way only: the first to say so, its
/// work or whoever waits for it, is the one that is right.
#[derive(Default)]
pub struct Fate {
    end: AtomicU8,
    /// Whether the workbench was asked for anything yet.
    asked: AtomicBool,
}

impl Fate {
    const KEPT: u8 = 1;
    const GIVEN_UP: u8 = 2;

    fn settle(&self, as_: u8) -> bool {
        let to = Ordering::SeqCst;
        self.end.compare_exchange(0, as_, to, to).is_ok()
    }

    /// The work is whole and will be answered for, unless it was given up before.
    pub fn keep(&self) -> bool {
        self.settle(Fate::KEPT)
    }

    /// Nobody waits any more, unless the work was whole before.
    pub fn give_up(&self) -> bool {
        self.settle(Fate::GIVEN_UP)
    }

    pub fn given_up(&self) -> bool {
        self.end.load(Ordering::SeqCst) == Fate::GIVEN_UP
    }

    /// Whether there is anything at the workbench to stop. Asked by whoever gave the call up: its
    /// work says that it asks before it looks whether it is still wanted, so that one of the two
    /// always sees the other.
    pub fn asked(&self) -> bool {
        self.asked.load(Ordering::SeqCst)
    }
}

/// How far a call was when the workbench was told to stop it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Nothing of it is or will be written.
    Stopped,
    /// It was written, or was being.
    Written,
    /// The workbench does not know of it, any more or at all, or did not say.
    Unknown,
}

impl Standing {
    fn of(said: &Value) -> Standing {
        match said["state"].as_str() {
            Some("stopped") => Standing::Stopped,
            Some("committed") => Standing::Written,
            _ => Standing::Unknown,
        }
    }
}

/// One tool call on the line: who makes it, and what it calls its work.
pub struct Caller {
    pub link: Arc<Link>,
    pub name: String,
    pub job: String,
    pub fate: Arc<Fate>,
}

impl Link {
    pub fn new(setup: Setup) -> Link {
        Link {
            setup,
            side: Mutex::new(None),
            putting: Mutex::new(()),
            told: Mutex::new(BTreeMap::new()),
        }
    }

    /// Keeps what the agent is told of the project `id`.
    pub fn tell(&self, id: &str, version: &Value, content: &Value) {
        if let (Some(v), Some(c)) = (version.as_u64(), content.as_str()) {
            let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
            told.insert(id.into(), (v, c.into()));
        }
    }

    /// Whether the agent was told of another content of `id` at this very version. A file that was
    /// put back while nobody had the folder open can say the version of the one before.
    pub fn told_other(&self, id: &str, version: &Value, content: &Value) -> bool {
        let told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        told.get(id)
            .is_some_and(|(v, c)| *version == *v && *content != c.as_str())
    }

    /// One package at a time: a call that is given up takes its file back, and must not take the
    /// same one from under another.
    pub fn putting(&self) -> MutexGuard<'_, ()> {
        self.putting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    /// The workbench to ask, opening the folder if nobody has it. `gone` is one that did not
    /// answer.
    fn run(&self, gone: Option<&Run>) -> Result<Run, Trouble> {
        self.look(gone).inspect_err(|e| {
            if let Trouble::Shut(why) = e {
                note(why);
            }
        })
    }

    fn look(&self, gone: Option<&Run>) -> Result<Run, Trouble> {
        let mut side = self.side.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = &self.setup.dir;
        let left = || Key::left(dir).unwrap_or_default();
        if let Some((run, _)) = &*side
            && Some(run) != gone
            && (run.own || run.key == left())
        {
            return Ok(run.clone());
        }
        *side = None;
        let (port, host) = if self.setup.read_only {
            let port = owner(dir).map_err(Trouble::Shut)?;
            let port = port.ok_or(Trouble::NotRunning)?;
            (port, None)
        } else {
            match find(dir, &self.setup.own()) {
                Ok(Found::Here(h)) => (h.port(), Some(h)),
                Ok(Found::There(p)) => (p, None),
                Err(Shut::Failed(why)) => return Err(Trouble::Shut(why)),
                Err(Shut::Taken) => {
                    return Err(Trouble::Shut(format!(
                        "the data folder {} is in use by a program that does not answer",
                        dir.display()
                    )));
                }
            }
        };
        let run = Run {
            port,
            key: left(),
            own: host.is_some(),
        };
        note(&format!(
            "{} at {}, store {}",
            if run.own {
                "opened the workbench"
            } else {
                "joined the workbench another program has open"
            },
            url(port),
            place(dir)
        ));
        *side = Some((run.clone(), host));
        Ok(run)
    }

    pub fn whereabouts(&self) -> Result<Where, Trouble> {
        let run = self.run(None)?;
        Ok(Where {
            url: url(run.port),
            own: run.own,
            run,
        })
    }
}

/// Where the program with the workbench is to be: beside this one, as they were built.
fn beside() -> Option<PathBuf> {
    let name = format!("plate-studio{}", std::env::consts::EXE_SUFFIX);
    Some(std::env::current_exe().ok()?.with_file_name(name))
}

/// The program with the workbench, if it is there.
pub fn app() -> Option<PathBuf> {
    beside().filter(|p| p.is_file())
}

/// The command that opens the workbench on `dir`: the program beside this one, if it is there.
pub fn start_command(dir: &Path) -> String {
    let name = format!("plate-studio{}", std::env::consts::EXE_SUFFIX);
    let program = app().map_or(name, |p| format!("\"{}\"", p.display()));
    format!("{program} --data-dir \"{}\"", dir.display())
}

/// Which folder a server works with that was set up on `dir`: its code, once the folder is there,
/// and its path.
fn workspace(dir: &Path) -> Value {
    json!({ "id": dir.is_dir().then(|| place(dir)), "folder": dir.display().to_string() })
}

impl Caller {
    /// Asks the workbench, and gives its answer if it is a good one. Nothing is asked once the call
    /// was given up. Where that happens in the very moment, the workbench knows of the request by
    /// then and drops it when it is told to, see [`ask_if`].
    pub fn ask(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Said, Trouble> {
        let bytes = body.map(|b| b.to_string().into_bytes());
        let path = format!("/api/client/{path}");
        // The answer to a call that ran out of time is waited for a little, to be thrown away.
        let patience = self.link.setup.limit + Duration::from_secs(30);
        let mut again = true;
        let mut gone = None;
        loop {
            self.fate.asked.store(true, Ordering::SeqCst);
            if self.fate.given_up() {
                return Err(Trouble::GivenUp);
            }
            let run = self.link.run(gone.as_ref())?;
            let headers = [
                ("Authorization", format!("Bearer {}", run.key)),
                ("X-Client", self.name.clone()),
                ("X-Job", self.job.clone()),
            ];
            let headers = headers.each_ref().map(|(n, v)| (*n, v.as_str()));
            let still = || !self.fate.given_up();
            let said = match &bytes {
                Some(b) => ask_if(run.port, method, &path, &headers, b, patience, &still),
                None => ask(run.port, method, &path, &headers, None, patience).map(Some),
            };
            let said = match said {
                Ok(Some(said)) => said,
                Ok(None) => return Err(Trouble::GivenUp),
                // Nothing was carried out, or reading twice does no harm. Once more, and afresh where
                // it was another's: whoever had the folder has closed it.
                Err(e)
                    if again && (e.kind() == ErrorKind::ConnectionRefused || method == "GET") =>
                {
                    again = false;
                    // The one this process serves is there as long as the process is. That no line
                    // to it could be made, as where the system has no port left to give, is no
                    // reason to close it under those who look on.
                    gone = (!run.own).then_some(run);
                    continue;
                }
                Err(e) => return Err(Trouble::Unsure(e.to_string())),
            };
            if (200..300).contains(&said.status) {
                return Ok(said);
            }
            // Another program opened the folder between reading the key and showing it.
            if said.status == 401 && again {
                (again, gone) = (false, Some(run));
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            let told: Value = serde_json::from_slice(&said.body).unwrap_or_default();
            let mut error = told["error"].clone();
            whole_page(&mut error, &url(run.port));
            return Err(Trouble::Refused(said.status, error));
        }
    }

    pub fn get(&self, path: &str) -> Result<Value, Trouble> {
        read(&self.ask("GET", path, None)?)
    }

    pub fn post(&self, path: &str, body: &Value) -> Result<Value, Trouble> {
        read(&self.ask("POST", path, Some(body))?)
    }

    /// Stops the call `job` of the same client, and tells how far it was.
    pub fn stop(&self, job: &str) -> Standing {
        // If the workbench is gone, so is the work, and nobody can tell how far it was.
        self.post("cancel", &json!({ "job": job }))
            .map_or(Standing::Unknown, |said| Standing::of(&said))
    }
}

/// Gives the page a user approves on, if `v` names one, with the workbench's address before it.
pub fn whole_page(v: &mut Value, workbench: &str) {
    if let Some(page) = v.get("page").and_then(Value::as_str)
        && !page.contains("://")
    {
        v["page"] = json!(format!("{workbench}{page}"));
    }
}

fn read(said: &Said) -> Result<Value, Trouble> {
    serde_json::from_slice(&said.body).map_err(|e| Trouble::Unsure(e.to_string()))
}

impl Trouble {
    /// The trouble as an agent is told it: a code, words, and how to go on from there. What may come
    /// of a server that is set up on another folder than `dir` was meant to be names the folder.
    pub fn told(&self, dir: &Path) -> Value {
        let mut e = self.words(dir);
        let code = e["error"]["code"].as_str().unwrap_or_default();
        if ["shut", "notRunning", "notFound"].contains(&code) {
            e["error"]["workspace"] = workspace(dir);
        }
        e
    }

    fn words(&self, dir: &Path) -> Value {
        let own = |code: &str, message: String, recovery: &str| json!({ "error": { "code": code, "message": message, "recovery": recovery } });
        match self {
            Trouble::Refused(status, e) => {
                let code = e["code"].as_str().unwrap_or("unknown");
                let mut out = e.as_object().cloned().unwrap_or_default();
                out.insert("code".into(), json!(code));
                out.insert("status".into(), json!(status));
                out.insert("recovery".into(), json!(recovery(code, e)));
                json!({ "error": out })
            }
            Trouble::Arguments(why) => own(
                "badArguments",
                format!("The arguments do not fit this tool: {why}"),
                "Nothing was done. Call again with the names and types of the tool's input schema, and no others: figures go into `set` by path, as numbers of millimetres. cad_open gives a project's version and each revision's contentHash.",
            ),
            Trouble::Unsure(why) => own(
                "unsure",
                format!("The line to the workbench broke after the request was sent: {why}"),
                "It may or may not have been carried out. Repeating the very same call is safe: a project, a proposal's change, a revision and a package are each made once. For cad_undo, call cad_open first and look at the version and recentChanges.",
            ),
            Trouble::Shut(why) => own(
                "shut",
                why.clone(),
                "The workbench could not be reached or opened, and nothing was changed. Tell the user what the message says and which folder it is, `workspace.folder`. If that is not the folder the app shows, they put the app's after --data-dir in this client's settings of cad3d-mcp. If another program holds it, they close the app and every client that uses it, and open them again. If a version differs, they have the app and this client start the programs of one and the same build. Then they start this client anew.",
            ),
            Trouble::NotRunning => {
                let missing = beside().filter(|p| !p.is_file()).map(|p| {
                    format!("Tell the user that {} is missing. `cargo build --release --locked -p cad3d-mcp -p plate-studio` makes both programs, and they belong in one folder. Once it is there they start it with startCommand; then call again.", p.display())
                });
                let mut e = own(
                    "notRunning",
                    "No workbench is open on the data folder, and this server only reads.".into(),
                    missing.as_deref().unwrap_or(
                        "Ask the user to start the workbench with startCommand, then call again.",
                    ),
                );
                e["error"]["startCommand"] = json!(start_command(dir));
                e
            }
            Trouble::Late(limit) => own(
                "timeout",
                format!(
                    "It took longer than the {} s a call may take, and was stopped.",
                    limit.as_secs()
                ),
                "Repeating the very same call is safe. If it runs out of time again, ask for less at once, such as fewer or smaller pictures, or have the user raise --time-limit.",
            ),
            Trouble::LateAndWritten(limit) => own(
                "unsure",
                format!(
                    "It took longer than the {} s a call may take. By then it was being written, and what was written stays.",
                    limit.as_secs()
                ),
                "Look before you call again: cad_list_projects shows a new project, and cad_open the version and recentChanges of one there was. Repeating the very same call is safe but for cad_undo: a project, a proposal's change, a revision and a package are each made once.",
            ),
            Trouble::GivenUp => own(
                "canceled",
                "The call was given up, and nothing of it was kept.".into(),
                "Repeating the very same call is safe.",
            ),
            Trouble::Exports(why) => own(
                "exportsFolder",
                format!("The package was made but not written to the exports folder. {why}"),
                "Tell the user to check the folder given by --exports-dir and the room on its disk, then call again with the same arguments.",
            ),
            Trouble::Altered(why) => own(
                "altered",
                format!("The package on disk fails its own check: {why}"),
                "Do not hand this file on. Export again; if it fails again, tell the user.",
            ),
        }
    }
}

/// Whether what is held is named by places of a model.
fn of_a_model(e: &Value) -> bool {
    let all = e["locked"].as_array().into_iter().flatten();
    let mut all = all.filter_map(Value::as_str);
    all.any(|l| l.contains('.') || ["parameters", "parts", "occurrences"].contains(&l))
}

/// How to go on after a refusal of the workbench.
fn recovery(code: &str, e: &Value) -> String {
    match code {
        "conflict" => {
            let last = &e["last"];
            let by = last["by"].as_str().unwrap_or("someone else");
            let what = last["what"].as_str().unwrap_or("a change");
            return format!(
                "Nothing was written. The project is now at version {}; the latest change was made by {by}: {what}. Call cad_open, check that what you meant still makes sense beside that change, and put it forward afresh with cad_propose. Do not take the other change back unless the user asks.",
                e["current"]
            );
        }
        "changed_outside" if e["aside"].is_string() => "Another program wrote to this file in the very moment it was replaced, and what it wrote could not be put back. It is kept beside the project's own file, under the name in `aside`. Call cad_open first: version and recentChanges say whether your change was stored. Tell the user the name of that file and that another program writes to the data folder. Do not open, move or delete the file yourself.",
        "changed_outside" => "Nothing was written. Another program, such as one that synchronises folders or puts a copy back, changed or took away this file while the call was under way, and what it did is left as it is. Nothing is tried again by itself. Call cad_open and read what the project is now. Only if your change is still wanted beside that, make it from the version cad_open gives: with cad_undo again for a step, afresh with cad_propose for figures. Tell the user that another program writes to the data folder. If cad_open says notFound, the file was taken away: do not make the project anew, ask the user.",
        "approval_required" | "stale_approval"
            if e["project"].as_str().is_some_and(|p| p.starts_with("a-")) =>
        {
            "Nothing was written: no revision, no file. A person has to look at the model and approve it, and only in the workbench. Give the user the address in `page`, with the parts, their sizes and how many of each, and what to look at. Then wait. When the user says it is done, call cad_open: once approval.state is approved, repeat the call with the version it gives. Do not approve for the user, do not open or drive that page yourself, and do not look for a way round it. A change needs a new approval, also one that is taken back."
        }
        "locked" if of_a_model(e) => "Nothing was written. Ask the user whether this may change. Only if they say so, or have already asked for exactly this change, repeat the call with the places in `locked` added to `unlockPaths`.",
        "stepLocked" if of_a_model(e) => "Nothing was written. This step changes a place in `locked`, which is the user's, so it cannot be taken here. Have them take it in the workbench. Or, only if they allow that very change, put it forward with cad_propose, name the place in `unlockPaths`, and apply it.",
        "invalid_model" => "Nothing was written. Every entry of `problems` names its code, the path in the model, the thing it is of and a remedy. Put all of them right in the model you send, then call again. Do not change a figure the user gave to get past it: tell them what does not fit.",
        "invalid_sources" => "Nothing was written. Every entry of `problems` names its code, the path in `sources` and a remedy. Say who gave a value only of a parameter the model has, as {by: user or agent, evidence: where it was given, in words}. Leave out what you cannot show: unknown bars nothing. Do not make evidence up to get past it.",
        "invalid_target" => "Nothing was tried and nothing was written. Every entry of `problems` names its code, the path in `target` and a remedy. Put right what you wrote wrongly. Where the user's own way does not close, turns back in angle or asks for a segment that is not what it is called, tell them and ask; do not make a point or an angle up.",
        "invalid_limits" => "Nothing was tried and nothing was written. Every entry of `problems` names the limit and the range it may be told in. Do not change a limit the user gave to get past it: tell them.",
        "path_infeasible" => "Nothing was written. It is proved that no mechanism of this kind keeps to these limits. Every entry of `problems` names the segment, the angle, the figure that is needed and the limit it breaks. Tell the user, with what would let it through: more degrees for that segment, or another limit. Which of them, only the user can say. Do not change the target or a limit by yourself.",
        "search_exhausted" => "Nothing was written. Every candidate within the budget was tried and none fits: that proves nothing. `search.over` counts which limit stopped them and `nearest` is the one that came closest. Try once more with a larger budget.candidates where `search.space` is larger than `search.tried`; otherwise tell the user which limit is in the way.",
        "would_lose_work" if e["lostInAll"] == 0 => "Nothing was written. The mechanism that is there was made to the limits in `limits`, as far as its sizes show, and this call names none of them, so the usual ones would take their place. Call again with each of them in `limits`: `was` to keep it, as [was, was] of rollerRadiusMm and baseRadiusMm, or another figure if the user wants that. A radius may also have come of another limit, such as curvatureMm: where you know which, name that one instead. `outgrown` has the figures in which the new one goes past the old one in what no model keeps a limit of.",
        "would_lose_work" => "Nothing was written. A new mechanism takes the place of the whole model, and `lost` names each place that somebody added, changed or removed by hand and that the new one has not; `limits` names those the old one was made to and this call does not. Tell the user what would be lost, by name. Then ask which they want: to leave the project as it is, or to have the new mechanism as a project of its own, with branchName and the same project and version, where those parts are not until they are put in again with cad_propose. Only the user can say. Do not remove the parts first to get past this.",
        "no_target" => "This model has no target to be held to. If the user has said which way the tool is to go, put a `target` block forward with cad_propose, or have cad_path_synthesize make a mechanism for it.",
        "too_costly" => "Nothing was written. The kernel was stopped. Give fewer copies or simpler profiles, or make several projects of it, then call again. The very same call will take as long again.",
        "no_motion" => "This model declares no joints. Nothing about its motion can be said. If the user wants it to move, put forward a `motion` block with cad_propose: cad_capabilities gives its grammar under projectKinds, kind parametric, motionGrammar.",
        "stale_content" => "Nothing was worked out. The project's content is not the one you named: call cad_open, see what changed, and ask again with the contentHash it gives. Do not use figures you got from the older content for the present one.",
        "angle_out_of_range" => "Nothing was worked out. Ask for angles within the driver's range, which `problems` gives, or change motion.driver.from and motion.driver.to with cad_propose if the user wants the shaft to go further.",
        "limit_exceeded" => "Nothing was worked out. The message says how much one call takes: ask for fewer angles, a larger step, or go on in parts.",
        "block_dropped" => "Nothing was written. The project has the blocks in `missing` and the model sent has not. Read the present model with cad_open, or change single places with `set`. Send null for a block only if the user wants it gone.",
        "no_such_placed" => "The message lists the names there are: a part placed once has its occurrence's name, a copy of a pattern has the number after a dot, such as sleeve.3.",
        "blocked" if !e["problems"].is_null() => "Nothing was saved and nothing was exported. Look at each entry of `problems`: a feature that could not be made, or placed parts that share room, with how much and where. Change the model with cad_propose, apply it, have the user approve it, and go on.",
        "approval_required" | "stale_approval" => "Nothing was written: no revision, no file. A person has to hold the figures against their source and approve them, and only in the workbench. Give the user the address in `page`, with a table of the thirteen figures and where each comes from, naming those in `toConfirm`, which nobody gave. Then wait. When the user says it is done, call cad_open: once approval.state is approved, repeat the call with the version it gives. Do not approve for the user, do not open or drive that page yourself, and do not look for a way round it. If a figure is wrong, change it with cad_propose first: a change needs a new approval.",
        "locked" => "Nothing was written. Ask the user whether this part may change. Only if they say so, or have already asked for exactly this change, repeat the call with the names in `locked` added to `unlock`.",
        "stepLocked" => "Nothing was written. This step changes the part in `locked`, which is the user's, so it cannot be taken here, not even back from a change they allowed. Have them take it in the workbench. Or, only if they allow that very change, put the figure forward with cad_propose, name the part in `unlock`, and apply it.",
        "locksAreTheUsers" => "Leave the locks alone. If the user allows this one change, name the part in `unlock` of cad_propose; to unlock it for good, the user does so in the workbench.",
        "measuredIsTheUsers" => "Nothing was written. Only the user can say that a part was measured, in the workbench. Ask them for the measured sizes and change the figures; leave the mark to them.",
        "ambiguous" => "Pass the id of the one that is meant instead of the name.",
        "docksOnly" => "Start a LightDock with cad_create_lightdock, or pick one that cad_list_projects gives.",
        "digitsOnly" => "Start a digit with cad_create_digit, or pick one that cad_list_projects gives.",
        "platesOnly" => "For another kind of project read the findings of cad_evaluate, decide which figure to change, and put it forward with cad_propose.",
        "traceTooLarge" | "traceMalformed" | "traceSchema" | "traceVersion" | "traceValue" | "traceHash" | "traceLength" => "Nothing was stored. The file does not keep the contract the tool reads, version 1 of hsa.light-trace for a LightDock or of hsa.segment-trace for a digit. Do not repair it: have whoever exported it export it again, and pass its text character for character.",
        "traceAltered" => "Nothing was stored. Read the file again and pass its text character for character, with nothing added, left out or reformatted.",
        "traceNotFound" => "Bring the file in with cad_import_light_trace for a LightDock or cad_import_segment_trace for a digit, or take an id from the traces that cad_open lists.",
        "noSample" => "Samples are numbered from 1. The message says how many the trace has.",
        "differentSamples" => "Nothing is compared. Two traces can only be compared when they were made from the same readings: export both from the same run of samples.",
        "proposalGone" => "It was never made, belongs to another project, or is no longer kept: the workbench keeps the latest 200 proposals, over a restart too unless its disk took nothing. Call cad_open, then cad_propose again.",
        "wrongProject" => "Apply it to the project it was made for, given in `project`, or make a new one here with cad_propose.",
        "wrongVersion" => "Pass the proposal's own baseVersion. If the project has moved on from it, call cad_open and make a new proposal.",
        "noChange" => "The draft already is as asked. Go on with cad_evaluate or cad_save_revision.",
        "badFigures" => "Nothing was written. Correct the figures the message names; cad_capabilities gives the ranges.",
        "refused" => "Nothing was written. The message says what cannot be taken and, for a figure that does not exist, every name there is. Put that right and call again.",
        "damaged" => "Nothing was changed and the file is left as it is. Do not edit or replace it. Tell the user its name and the message: it may be damaged, or written by a newer version of the program, which then opens it. The other projects are not touched by this.",
        "nameTaken" => "Open that project with cad_open and work on it, or create this one under another name.",
        "blocked" => "Nothing was exported: the revision still breaks rules. Fix its findings with cad_propose and cad_apply, save a new revision, and export that one.",
        "standMeets" => "Nothing was exported: parts share room as the bars stand there, see `findings`. Look at it with cad_digit_frame, then choose another sample or turn, or change the figures and save a new revision.",
        "altered" => "Nothing was exported: what is stored does not agree with its own code. Tell the user; do not edit the file.",
        "notSaved" => "Save the draft with cad_save_revision, then export that revision.",
        "wrongContent" => "Read the revision's contentHash from cad_open, make sure it is the one that was reviewed, and pass that.",
        "busy" => "The kernel has other work waiting. Wait a few seconds and call again.",
        "superseded" if e["written"] == true => "The change was made and stays; only the look at what came of it was stopped. Read it with cad_open.",
        "superseded" => "The work was stopped before it was done, and nothing was changed. Call again if it is still wanted.",
        "buildFailed" => "The kernel refused this shape, or its result failed a check. Nothing was changed. Read the stage and the reason, change the figures and try again. There is no picture or figure to go by meanwhile.",
        "noShape" => "These figures make no sound solid. Call cad_evaluate, fix the findings whose severity is geometry, then ask again.",
        "notFound" => "Call cad_list_projects or cad_open and use an id from there. If the user sees it in the app and it is not listed, this server works in another store than the app. Compare `workspace.folder` with the folder the app shows: where they differ, the user puts the app's folder after --data-dir in this client's settings of cad3d-mcp and starts this client anew. The same folder and the same `workspace.id` (mã kho) do not prove that it is one store: both are made from the path, and two programs can find different folders under one path. So compare `workbench.run` of cad_capabilities with the code of the run (mã phiên) on the app's page while both are open. Where those differ, tell the user, and change nothing until they are the same. Do not make the project a second time.",
        "unauthorized" => "The key in the data folder is not the workbench's. Tell the user to close Plate Studio and every client that uses this folder, and to start again.",
        "diskFull" | "disk" => "Nothing was changed. Tell the user that the disk of the data folder cannot be written, and call again with the same arguments once it can.",
        _ => "Nothing was written. Put right what the message says, then call again.",
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As where the system has no port left for the line: the workbench is at work and cannot be asked.
    #[test]
    fn a_workbench_of_its_own_that_cannot_be_asked_for_a_while_stays_open() {
        let dir = std::env::temp_dir().join(format!("cad3d-mcp-own-{}", std::process::id()));
        let link = Arc::new(Link::new(Setup {
            exports: dir.join("exports"),
            dir: dir.clone(),
            port: Some(0),
            read_only: false,
            limit: Duration::from_secs(60),
        }));
        let caller = || Caller {
            link: Arc::clone(&link),
            name: "a test".into(),
            job: "1".into(),
            fate: Arc::default(),
        };
        let run = link.run(None).expect("it opens");
        let sent_to = |port| {
            link.side
                .lock()
                .expect("whole")
                .as_mut()
                .expect("open")
                .0
                .port = port
        };
        // Nobody is ever there.
        sent_to(0);
        assert!(matches!(caller().get("projects"), Err(Trouble::Unsure(_))));
        sent_to(run.port);
        assert!(caller().get("projects").is_ok());
        assert!(link.run(None).expect("open") == run, "it was opened anew");
        drop(link);
        std::fs::remove_dir_all(&dir).expect("removed");
    }

    #[test]
    fn a_call_that_missed_the_last_workbench_does_not_close_the_next_at_its_port() {
        let dir = std::env::temp_dir().join(format!("cad3d-mcp-link-{}", std::process::id()));
        let link = Link::new(Setup {
            exports: dir.join("exports"),
            dir: dir.clone(),
            port: Some(0),
            read_only: false,
            limit: Duration::from_secs(60),
        });
        let now = link.run(None).expect("it opens");
        let last = Run {
            key: "of the last".into(),
            own: false,
            ..now.clone()
        };
        let then = link.run(Some(&last)).expect("still open");
        assert!(then == now, "it was opened anew");
        drop(link);
        std::fs::remove_dir_all(&dir).expect("removed");
    }
}
