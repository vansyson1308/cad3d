//! A package somebody has changed, who worked every size and checksum out again. The tests of each
//! kind of package that is made with `lightdock::archive` take this in by its path.

use lightdock::archive::{FileEntry, MANIFEST, Packed, Unpacked, listed, zipped};
use serde_json::{Value, json};

#[derive(Clone)]
pub struct Forged {
    pub files: Vec<Packed>,
    pub manifest: Value,
}

impl Forged {
    pub fn of(bytes: &[u8]) -> Forged {
        let all = Unpacked::new(bytes).expect("a ZIP");
        let manifest: Value = all.json(MANIFEST).expect("a manifest");
        let entries: Vec<FileEntry> =
            serde_json::from_value(manifest["files"].clone()).expect("entries");
        let one = |f: FileEntry| {
            let data = all.get(&f.path).expect("it is there").to_vec();
            (f.path, f.holds, data)
        };
        Forged {
            files: entries.into_iter().map(one).collect(),
            manifest,
        }
    }

    fn at(&mut self, end: &str) -> &mut Packed {
        let found = self.files.iter_mut().find(|f| f.0.ends_with(end));
        found.unwrap_or_else(|| panic!("no {end}"))
    }

    pub fn text(&mut self, end: &str) -> String {
        String::from_utf8(self.at(end).2.clone()).expect("text")
    }

    pub fn put(&mut self, end: &str, text: String) {
        self.at(end).2 = text.into_bytes();
    }

    /// Writes `to` for the first `from` in a file, which must have one.
    pub fn edit(&mut self, end: &str, from: &str, to: &str) {
        let text = self.text(end);
        assert!(text.contains(from), "{from} in {end}");
        self.put(end, text.replacen(from, to, 1));
    }

    /// Puts more entities at the end of a STEP file.
    pub fn more(&mut self, end: &str, entities: &str) {
        let text = self.text(end);
        let (all, rest) = text.rsplit_once("ENDSEC;").expect("an end");
        self.put(end, format!("{all}{entities}\nENDSEC;{rest}"));
    }

    pub fn packed(&self) -> Vec<u8> {
        let mut m = self.manifest.clone();
        m["files"] = json!(listed(&self.files));
        zipped(&self.files, &m).expect("a ZIP")
    }
}

/// The id of the first entity whose line has `what`, its `#` before it.
pub fn id_of(step: &str, what: &str) -> String {
    let line = step.lines().find(|l| l.contains(what));
    let (id, _) = line.and_then(|l| l.split_once('=')).expect("an entity");
    id.into()
}

type Change = Box<dyn Fn(&mut Forged)>;

/// Changes that anybody can make to the STEP file whose name ends so, whatever solids it holds: what
/// each is, and how it is done.
pub fn in_step(end: &'static str) -> Vec<(String, Change)> {
    const MM: &str = "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.))";
    const LISTS: &str = "=ADVANCED_BREP_SHAPE_REPRESENTATION(";
    /// One more thing in the list that has the first solid.
    fn beside(p: &mut Forged, end: &str, id: &str) {
        let text = p.text(end);
        let line = text.lines().find(|l| l.contains(LISTS)).expect("a shape");
        let (list, context) = line.rsplit_once("),").expect("a list");
        p.edit(end, line, &format!("{list},{id}),{context}"));
    }
    let all: Vec<(&str, Change)> = vec![
        (
            "a surface beside the solid",
            Box::new(move |p| {
                let face = id_of(&p.text(end), "=ADVANCED_FACE(");
                p.more(end, &format!("#90001=OPEN_SHELL('',({face}));\n#90002=SHELL_BASED_SURFACE_MODEL('',(#90001));"));
                beside(p, end, "#90002");
            }),
        ),
        (
            "a face beside the solid",
            Box::new(move |p| {
                let face = id_of(&p.text(end), "=ADVANCED_FACE(");
                beside(p, end, &face);
            }),
        ),
        (
            "a face that nothing lists",
            Box::new(move |p| {
                let text = p.text(end);
                let line = text.lines().find(|l| l.contains("=ADVANCED_FACE("));
                let (_, face) = line.and_then(|l| l.split_once('=')).expect("a face");
                p.more(end, &format!("#90001={face}"));
            }),
        ),
        (
            "another solid",
            Box::new(move |p| {
                let shell = id_of(&p.text(end), "=CLOSED_SHELL(");
                p.more(end, &format!("#90001=MANIFOLD_SOLID_BREP('',{shell});"));
                beside(p, end, "#90001");
            }),
        ),
        (
            "another solid that nothing lists",
            Box::new(move |p| {
                let shell = id_of(&p.text(end), "=CLOSED_SHELL(");
                p.more(end, &format!("#90001=MANIFOLD_SOLID_BREP('',{shell});"));
            }),
        ),
        (
            "the solid moved by the placement listed before it",
            Box::new(move |p| {
                let text = p.text(end);
                let line = text.lines().find(|l| l.contains(LISTS)).expect("a shape");
                let (_, list) = line.split_once(",(").expect("a list");
                let place = list.split(',').next().expect("a placement");
                let line = text.lines().find(|l| l.starts_with(&format!("{place}=")));
                let line = line.expect("a placement");
                let (point, _) = line
                    .split_once("'',")
                    .expect("a name")
                    .1
                    .split_once(',')
                    .expect("a point");
                p.edit(end, line, &line.replacen(point, "#90001", 1));
                p.more(end, "#90001=CARTESIAN_POINT('',(10.0,0.0,0.0));");
            }),
        ),
        (
            "centimetres",
            Box::new(move |p| p.edit(end, MM, &MM.replace(".MILLI.", ".CENTI."))),
        ),
        (
            "metres",
            Box::new(move |p| p.edit(end, MM, &MM.replace(".MILLI.", "$"))),
        ),
        (
            "no unit of length",
            Box::new(move |p| {
                let unit = id_of(&p.text(end), "=(LENGTH_UNIT");
                let to = "GLOBAL_UNIT_ASSIGNED_CONTEXT((";
                p.edit(end, &format!("{to}{unit},"), to);
            }),
        ),
        (
            "another product name",
            Box::new(move |p| {
                let text = p.text(end);
                let line = text.lines().find(|l| l.contains("=PRODUCT(")).expect("one");
                let (id, rest) = line.split_once("=PRODUCT(").expect("one");
                let (name, _) = rest.split_once(',').expect("a name");
                p.edit(
                    end,
                    line,
                    &format!("{id}=PRODUCT({}", rest.replacen(name, "'M8'", 2)),
                );
            }),
        ),
        (
            "a remark",
            Box::new(move |p| p.edit(end, "DATA;\n", "DATA;\n/* M8 */\n")),
        ),
        (
            "a second part with data",
            Box::new(move |p| {
                let text = p.text(end);
                p.put(end, text.replacen("END-ISO", "DATA;\nENDSEC;\nEND-ISO", 1));
            }),
        ),
    ];
    let named = |(what, change): (&str, Change)| (format!("{end}: {what}"), change);
    all.into_iter().map(named).collect()
}

/// `packed` with one more entry called `name`, which it has already, saying something else.
pub fn twice(packed: &Forged, name: &str) -> Vec<u8> {
    let mut p = packed.clone();
    // The writer takes no name twice, so it is given another as long, put right in the bytes.
    let other = "!".repeat(name.len());
    p.files.insert(0, (other.clone(), None, b"{}".to_vec()));
    let m = packed.manifest.clone();
    let mut bytes = zipped(&p.files, &m).expect("a ZIP");
    for k in 0..bytes.len() - name.len() {
        if bytes[k..].starts_with(other.as_bytes()) {
            bytes[k..k + name.len()].copy_from_slice(name.as_bytes());
        }
    }
    bytes
}
