//! The printable sheet, A4 on its side, as SVG in millimetres: the plate from above and from the
//! front at one scale, its holes, rules, changes and what nobody has checked. The same sheet with
//! another heading is the fault report, which goes out without any file to make the part from.

use std::fmt::Write;

use crate::evaluate::{Evaluation, Finding, Severity};
use crate::model::{Cluster, Hole, PlateSpec, turned};
use crate::num;

const W: f64 = 297.0;
const H: f64 = 210.0;

/// What the app never looks at, for the sheet, the manifest and the screen alike.
pub const NOT_CHECKED: [&str; 6] = [
    "Đầu bulông, long đền, ren và chiều dài kẹp",
    "Khoảng thao tác và bao hình của thiết bị A, B",
    "Dung sai, độ phẳng, độ vuông góc, ba via",
    "Tải, độ bền, độ võng, vật liệu và xử lý bề mặt",
    "Khả năng gia công và đồ gá của xưởng",
    "Hướng lắp thật của thiết bị B",
];

/// `text` for XML 1.0: markup escaped, characters it does not allow left out.
pub fn xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\t' | '\n' | '\r' => out.push(' '),
            c if c < ' ' || ('\u{7f}'..='\u{9f}').contains(&c) => {}
            '\u{fffe}' | '\u{ffff}' => {}
            c => out.push(c),
        }
    }
    out
}

/// The width of a character in ems, at least that of the common sans-serif faces.
fn em(c: char) -> f64 {
    match c {
        'i' | 'l' | 'j' | 'I' | '.' | ',' | ':' | ';' | '|' | '\'' | 'ì' | 'í' | 'ỉ' | 'ĩ'
        | 'ị' => 0.34,
        ' ' => 0.33,
        'f' | 't' | 'r' | '(' | ')' | '[' | ']' | '-' | '/' => 0.43,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | '→' | '×' | '−' | '…' => 0.99,
        c if c.is_uppercase() => 0.79,
        c if c.is_ascii_digit() => 0.64,
        c if (c as u32) >= 0x2e80 => 1.05,
        _ => 0.64,
    }
}

fn width(text: &str, size: f64) -> f64 {
    text.chars().map(em).sum::<f64>() * size
}

/// `text` cut to `room` with an ellipsis where it is longer.
fn cut(text: &str, size: f64, room: f64) -> String {
    if width(text, size) <= room {
        return text.into();
    }
    let mut out = String::new();
    for c in text.chars() {
        if width(&out, size) + (em(c) + em('…')) * size > room {
            break;
        }
        out.push(c);
    }
    format!("{}…", out.trim_end())
}

/// `text` in lines of at most `room`, at most `most` of them.
fn wrap(text: &str, size: f64, room: f64, most: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut words = text.split_whitespace().peekable();
    while let Some(first) = words.next() {
        let mut line = first.to_string();
        if lines.len() + 1 == most {
            for w in words.by_ref() {
                line = format!("{line} {w}");
            }
        }
        while let Some(w) = words.peek() {
            let longer = format!("{line} {w}");
            if width(&longer, size) > room {
                break;
            }
            line = longer;
            words.next();
        }
        lines.push(cut(&line, size, room));
    }
    lines
}

/// An upright box: left, top, right, bottom.
#[derive(Clone, Copy, Debug)]
struct Area(f64, f64, f64, f64);

impl Area {
    fn overlap(&self, o: &Area) -> f64 {
        let w = self.2.min(o.2) - self.0.max(o.0);
        let h = self.3.min(o.3) - self.1.max(o.1);
        if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
    }
}

struct Sheet {
    out: String,
}

impl Sheet {
    fn text(&mut self, x: f64, y: f64, class: &str, size: f64, text: &str) {
        let _ = writeln!(
            self.out,
            r#"<text x="{x:.2}" y="{y:.2}" class="{class}" font-size="{size}">{}</text>"#,
            xml(text)
        );
    }

    fn line(&mut self, class: &str, a: (f64, f64), b: (f64, f64)) {
        let _ = writeln!(
            self.out,
            r#"<line class="{class}" x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}"/>"#,
            a.0, a.1, b.0, b.1
        );
    }

    fn rect(&mut self, class: &str, a: Area) {
        let _ = writeln!(
            self.out,
            r#"<rect class="{class}" x="{:.3}" y="{:.3}" width="{:.3}" height="{:.3}"/>"#,
            a.0,
            a.1,
            a.2 - a.0,
            a.3 - a.1
        );
    }

    /// A filled arrowhead at `tip`, pointing along (`dx`, `dy`).
    fn arrow(&mut self, class: &str, tip: (f64, f64), (dx, dy): (f64, f64)) {
        let (l, w) = (2.0, 0.65);
        let back = (tip.0 - dx * l, tip.1 - dy * l);
        let _ = writeln!(
            self.out,
            r#"<path class="{class}" d="M{:.3} {:.3}L{:.3} {:.3}L{:.3} {:.3}Z"/>"#,
            tip.0,
            tip.1,
            back.0 - dy * w,
            back.1 + dx * w,
            back.0 + dy * w,
            back.1 - dx * w
        );
    }

    /// A heading over a rule; returns the line below it.
    fn heading(&mut self, x: f64, y: f64, to: f64, text: &str) -> f64 {
        self.text(x, y, "h", 3.0, text);
        self.line("thin", (x, y + 1.4), (to, y + 1.4));
        y + 6.0
    }
}

/// What the sheet is about.
pub struct About<'a> {
    pub project: &'a str,
    /// `R2 • Xoay B 90°`, or what the draft is called.
    pub state: &'a str,
    /// When the state was saved or the report made.
    pub at: &'a str,
    pub note: &'a str,
    pub spec: &'a PlateSpec,
    pub evaluation: &'a Evaluation,
    /// Whether it reports faults, to be made nothing from.
    pub fault: bool,
}

/// Where the plan's millimetres go on the sheet.
struct View {
    cx: f64,
    cy: f64,
    s: f64,
}

impl View {
    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        (self.cx + x * self.s, self.cy - y * self.s)
    }
}

const STYLE: &str = "\
text{font-family:Arial,'Liberation Sans',Helvetica,sans-serif;fill:#14202b}\
.b{font-weight:700}.h{font-weight:700}.m{fill:#4a5a68}.r{text-anchor:end}.c{text-anchor:middle}\
.mono{font-family:'Courier New','Liberation Mono',monospace}\
.line{stroke:#14202b;stroke-width:.35;fill:none}.thin{stroke:#8796a3;stroke-width:.18;fill:none}\
.dim{stroke:#14202b;stroke-width:.18;fill:none}.head{fill:#14202b}\
.plate{fill:#eef2f5;stroke:#14202b;stroke-width:.5}.hole{fill:#fff;stroke:#14202b;stroke-width:.35}\
.ring{fill:none;stroke:#14202b;stroke-width:.18}\
.axis{stroke:#4a5a68;stroke-width:.18;stroke-dasharray:4 1 .8 1;fill:none}\
.hid{stroke:#4a5a68;stroke-width:.18;stroke-dasharray:1.4 .8;fill:none}\
.band{fill:#e4eaef}.bad{fill:#b3261e}.badline{stroke:#b3261e;stroke-width:.6;fill:none}\
.badband{fill:#b3261e}.white{fill:#fff}";

fn cluster_line(name: &str, p: &crate::model::Pattern) -> String {
    format!(
        "{name}: bước {} × {}, Ø{}, tâm ({}; {}), hướng {}°",
        num::dim(p.pitch_x),
        num::dim(p.pitch_y),
        num::dim(p.diameter),
        num::dim(p.center_x),
        num::dim(p.center_y),
        p.rotation
    )
}

/// The size a hole's name is written in on the plan.
const NAME: f64 = 2.7;

/// A hole on the sheet: its middle and its radius there.
pub(crate) type Round = (f64, f64, f64);

/// The places tried for a name `w` wide by the hole, nearest first, sixteen at each distance: the
/// box of the name, and how far from the rim its nearest point is.
fn places((x, y, r): Round, w: f64) -> impl Iterator<Item = (Area, f64)> {
    [0.8, 3.0, 6.0, 9.5, 13.0]
        .into_iter()
        .flat_map(move |reach| {
            (0..16).map(move |step| {
                let a = f64::from(step) * std::f64::consts::PI / 8.0;
                let (dx, dy) = (a.cos(), a.sin());
                // The box's nearest point lies `reach` from the rim along the ray.
                let (px, py) = (x + dx * (r + reach), y + dy * (r + reach));
                let left = px - w * (1.0 - dx) / 2.0;
                let mid = py + dy * NAME / 2.0;
                let at = Area(left, mid - NAME * 0.62, left + w, mid + NAME * 0.5);
                (at, reach)
            })
        })
}

/// Writes the name `id` in one of its [`places`], with a line to its hole from the farther ones.
fn write_name(sheet: &mut Sheet, (x, y, r): Round, id: &str, (at, reach): (Area, f64)) {
    if reach > 2.0 {
        let (nx, ny) = (x.clamp(at.0, at.2), y.clamp(at.1, at.3));
        let d = (nx - x).hypot(ny - y).max(1e-9);
        sheet.line(
            "thin",
            (x + (nx - x) / d * r, y + (ny - y) / d * r),
            (nx, ny),
        );
    }
    let (mx, my) = ((at.0 + at.2) / 2.0, (at.1 + at.3) / 2.0);
    sheet.text(mx, my + NAME * 0.36, "c b", NAME, id);
}

/// The lines that name the hole `id`, for each of the places its name can have.
pub(crate) fn namings(hole: Round, id: &str) -> impl Iterator<Item = String> {
    places(hole, width(id, NAME)).map(move |place| {
        let mut sheet = Sheet { out: String::new() };
        write_name(&mut sheet, hole, id, place);
        sheet.out
    })
}

/// The holes' labels, each put where it covers least of what is already there.
fn labels(sheet: &mut Sheet, view: &View, holes: &[Hole], mut taken: Vec<Area>, within: Area) {
    for h in holes {
        let (x, y) = view.at(h.x, h.y);
        let r = h.r() * view.s;
        taken.push(Area(x - r, y - r, x + r, y + r));
        // The ends of its centre cross.
        let c = r + 0.9;
        taken.push(Area(x - c, y - 0.1, x + c, y + 0.1));
        taken.push(Area(x - 0.1, y - c, x + 0.1, y + c));
    }
    for h in holes {
        let (x, y) = view.at(h.x, h.y);
        let hole = (x, y, h.r() * view.s);
        let mut best: Option<(f64, (Area, f64))> = None;
        for (n, place) in places(hole, width(&h.id, NAME)).enumerate() {
            let at = place.0;
            let pad = Area(at.0 - 0.4, at.1 - 0.3, at.2 + 0.4, at.3 + 0.3);
            let covered: f64 = taken.iter().map(|t| pad.overlap(t)).sum();
            let out = (within.0 - at.0).max(0.0)
                + (within.1 - at.1).max(0.0)
                + (at.2 - within.2).max(0.0)
                + (at.3 - within.3).max(0.0);
            // Slanted places read better than those on an axis, where lines run.
            let cost = covered * 100.0
                + out * 1000.0
                + (n / 16) as f64
                + if n % 4 == 0 { 0.5 } else { 0.0 };
            if best.as_ref().is_none_or(|b| cost < b.0) {
                best = Some((cost, place));
            }
        }
        let (_, place) = best.expect("a place was tried");
        write_name(sheet, hole, &h.id, place);
        taken.push(place.0);
    }
}

fn plan(sheet: &mut Sheet, about: &About, room: Area) {
    let spec = about.spec;
    let holes = &about.evaluation.holes;
    let (pw, ph, pt) = (spec.plate.width, spec.plate.height, spec.plate.thickness);
    // Room round the views: the height's dimension at the left, the width's above, a title and
    // the gap between the views.
    let (left, top, between, below) = (14.0, 11.0, 13.0, 3.0);
    let s = ((room.2 - room.0 - left - 12.0) / pw)
        .min((room.3 - room.1 - top - between - below) / (ph + pt));
    let used = (ph + pt) * s + top + between + below;
    let y0 = room.1 + (room.3 - room.1 - used) / 2.0 + top;
    let view = View {
        cx: room.0 + left + (room.2 - room.0 - left - 12.0) / 2.0,
        cy: y0 + ph * s / 2.0,
        s,
    };
    let (x0, _) = view.at(-pw / 2.0, 0.0);
    let (x1, y1) = view.at(pw / 2.0, -ph / 2.0);
    sheet.rect("plate", Area(x0, y0, x1, y1));

    // Overall sizes.
    let yd = y0 - 5.0;
    sheet.line("dim", (x0, y0 - 1.0), (x0, yd - 1.2));
    sheet.line("dim", (x1, y0 - 1.0), (x1, yd - 1.2));
    sheet.line("dim", (x0, yd), (x1, yd));
    sheet.arrow("head", (x0, yd), (-1.0, 0.0));
    sheet.arrow("head", (x1, yd), (1.0, 0.0));
    sheet.text((x0 + x1) / 2.0, yd - 1.2, "c", 3.2, &num::dim(pw));
    let xd = x0 - 6.0;
    sheet.line("dim", (x0 - 1.0, y0), (xd - 1.2, y0));
    sheet.line("dim", (x0 - 1.0, y1), (xd - 1.2, y1));
    sheet.line("dim", (xd, y0), (xd, y1));
    sheet.arrow("head", (xd, y0), (0.0, -1.0));
    sheet.arrow("head", (xd, y1), (0.0, 1.0));
    let (tx, ty) = (xd - 1.2, (y0 + y1) / 2.0);
    let _ = writeln!(
        sheet.out,
        r#"<text x="{tx:.2}" y="{ty:.2}" class="c" font-size="3.2" transform="rotate(-90 {tx:.2} {ty:.2})">{}</text>"#,
        num::dim(ph)
    );

    // Centre lines, the origin and the way the axes run.
    sheet.line("axis", (x0 - 2.0, view.cy), (x1 + 2.0, view.cy));
    sheet.line("axis", (view.cx, y0 - 2.0), (view.cx, y1 + 2.0));
    let arm = 9.0f64.min(pw.min(ph) * s * 0.3);
    sheet.line("line", (view.cx, view.cy), (view.cx + arm, view.cy));
    sheet.line("line", (view.cx, view.cy), (view.cx, view.cy - arm));
    sheet.arrow("head", (view.cx + arm, view.cy), (1.0, 0.0));
    sheet.arrow("head", (view.cx, view.cy - arm), (0.0, -1.0));
    let _ = writeln!(
        sheet.out,
        r#"<circle class="hole" cx="{:.3}" cy="{:.3}" r="0.8"/>"#,
        view.cx, view.cy
    );
    sheet.text(view.cx + arm + 0.9, view.cy + 3.0, "b", 2.6, "+X");
    sheet.text(view.cx + 0.9, view.cy - arm - 0.6, "b", 2.6, "+Y");
    let mut taken = vec![
        Area(x0, view.cy - 0.1, x1, view.cy + 0.1),
        Area(view.cx - 0.1, y0, view.cx + 0.1, y1),
        Area(
            view.cx - 1.0,
            view.cy - 1.0,
            view.cx + arm + 5.0,
            view.cy + 3.4,
        ),
        Area(
            view.cx - 1.0,
            view.cy - arm - 3.2,
            view.cx + 5.0,
            view.cy + 1.0,
        ),
    ];

    // B's outline and the way it faces, plain even where its holes look alike turned.
    if about.evaluation.input_ok {
        let b = &spec.b;
        let corner = |sx: f64, sy: f64| {
            let (x, y) =
                turned(sx * b.pitch_x / 2.0, sy * b.pitch_y / 2.0, b.rotation).unwrap_or_default();
            view.at(x + b.center_x, y + b.center_y)
        };
        let c = [
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
        ];
        for k in 0..4 {
            let (p, q) = (c[k], c[(k + 1) % 4]);
            sheet.line("hid", p, q);
            taken.push(Area(
                p.0.min(q.0) - 0.1,
                p.1.min(q.1) - 0.1,
                p.0.max(q.0) + 0.1,
                p.1.max(q.1) + 0.1,
            ));
        }
        let (dx, dy) = turned(1.0, 0.0, b.rotation).unwrap_or((1.0, 0.0));
        let from = corner(1.0, 0.0);
        let tip = (from.0 + dx * 6.0, from.1 - dy * 6.0);
        sheet.line("line", from, tip);
        sheet.arrow("head", tip, (dx, -dy));
        let side = (
            from.0 + dy.abs() * 1.2 + dx * 2.0,
            from.1 - dx.abs() * 1.2 - dy * 2.0,
        );
        let class = if dx < -0.5 { "b r" } else { "b" };
        sheet.text(side.0, side.1, class, 2.4, "Hướng B");
        let w = width("Hướng B", 2.4);
        let l = if dx < -0.5 { side.0 - w } else { side.0 };
        taken.push(Area(l, side.1 - 2.2, l + w, side.1 + 0.4));
        taken.push(Area(
            from.0.min(tip.0) - 0.7,
            from.1.min(tip.1) - 0.7,
            from.0.max(tip.0) + 0.7,
            from.1.max(tip.1) + 0.7,
        ));
    }

    for h in holes {
        let (x, y) = view.at(h.x, h.y);
        let r = h.r() * s;
        let _ = writeln!(
            sheet.out,
            r#"<circle class="hole" data-hole="{}" cx="{x:.4}" cy="{y:.4}" r="{r:.4}"/>"#,
            xml(&h.id)
        );
        if h.cluster == Cluster::B {
            let _ = writeln!(
                sheet.out,
                r#"<circle class="ring" cx="{x:.3}" cy="{y:.3}" r="{:.3}"/>"#,
                r * 0.72
            );
        }
        let arm = r + 0.8;
        sheet.line("thin", (x - arm, y), (x + arm, y));
        sheet.line("thin", (x, y - arm), (x, y + arm));
    }
    // Labels of holes keep clear of the marks that fault findings put on their gaps.
    let mut marks = Vec::new();
    if about.fault {
        for (k, f) in about.evaluation.blocking().take(9).enumerate() {
            let at = match (&f.segment, &f.same_center) {
                (Some([p, q]), _) => {
                    sheet.line("badline", view.at(p.x, p.y), view.at(q.x, q.y));
                    view.at((p.x + q.x) / 2.0, (p.y + q.y) / 2.0)
                }
                (None, Some(p)) => {
                    let (x, y) = view.at(p.x, p.y);
                    sheet.line("badline", (x - 2.0, y - 2.0), (x + 2.0, y + 2.0));
                    sheet.line("badline", (x - 2.0, y + 2.0), (x + 2.0, y - 2.0));
                    (x, y)
                }
                _ => continue,
            };
            // Beside the gap, on the side away from the middle, off the two holes.
            let out = if at.0 < view.cx { -1.0 } else { 1.0 };
            let up = if at.1 < view.cy { 1.0 } else { -1.0 };
            let at = (at.0 + out * 3.4, at.1 + up * 3.4);
            marks.push((at, k + 1));
            taken.push(Area(at.0 - 1.8, at.1 - 1.8, at.0 + 1.8, at.1 + 1.8));
        }
    }
    for ((x, y), n) in marks {
        let _ = writeln!(
            sheet.out,
            r#"<circle class="bad" cx="{x:.3}" cy="{y:.3}" r="1.7"/>"#
        );
        sheet.text(x, y + 0.9, "c b white", 2.4, &n.to_string());
    }
    labels(
        sheet,
        &view,
        holes,
        taken,
        Area(x0 + 0.5, y0 + 0.5, x1 - 0.5, y1 - 0.5),
    );

    // From the front: the plate's thickness, and the holes through it unseen.
    let z1 = y1 + between;
    let z0 = z1 + pt * s;
    sheet.rect("plate", Area(x0, z1, x1, z0));
    for h in holes {
        if h.x - h.r() < -pw / 2.0 || h.x + h.r() > pw / 2.0 {
            continue;
        }
        for x in [h.x - h.r(), h.x + h.r()] {
            let (x, _) = view.at(x, 0.0);
            sheet.line("hid", (x, z1), (x, z0));
        }
    }
    let xt = x1 + 5.0;
    sheet.line("dim", (x1 + 1.0, z1), (xt + 1.2, z1));
    sheet.line("dim", (x1 + 1.0, z0), (xt + 1.2, z0));
    if z0 - z1 > 6.0 {
        sheet.line("dim", (xt, z1), (xt, z0));
        sheet.arrow("head", (xt, z1), (0.0, -1.0));
        sheet.arrow("head", (xt, z0), (0.0, 1.0));
    } else {
        // Too thin to hold two arrowheads: they come from outside.
        sheet.line("dim", (xt, z1 - 4.0), (xt, z0 + 4.0));
        sheet.arrow("head", (xt, z1), (0.0, 1.0));
        sheet.arrow("head", (xt, z0), (0.0, -1.0));
    }
    sheet.text(xt + 1.6, (z0 + z1) / 2.0 + 1.1, "", 3.2, &num::dim(pt));
    sheet.text(
        x0,
        y0 - 8.4,
        "m",
        2.5,
        "Nhìn từ trên, +Z hướng về người xem",
    );
    sheet.text(x0, z1 - 1.6, "m", 2.5, "Nhìn từ phía −Y, z = 0 ở mặt dưới");
}

fn hole_table(sheet: &mut Sheet, x: f64, y: f64, to: f64, holes: &[Hole]) -> f64 {
    let y = sheet.heading(x, y, to, "Tọa độ tâm lỗ, gốc ở tâm tấm (mm)");
    let cols = [x, x + 36.0, x + 60.0, x + 79.0];
    sheet.text(cols[0], y, "m", 2.6, "Lỗ");
    sheet.text(cols[1], y, "m r", 2.6, "X");
    sheet.text(cols[2], y, "m r", 2.6, "Y");
    sheet.text(cols[3], y, "m r", 2.6, "Ø");
    sheet.text(to, y, "m r", 2.6, "Kiểu");
    let mut y = y + 4.4;
    for h in holes {
        sheet.text(cols[0], y, "b", 2.9, &h.id);
        let room = 22.0;
        sheet.text(cols[1], y, "r", 2.9, &cut(&num::dim(h.x), 2.9, room));
        sheet.text(cols[2], y, "r", 2.9, &cut(&num::dim(h.y), 2.9, room));
        sheet.text(cols[3], y, "r", 2.9, &cut(&num::dim(h.d), 2.9, 17.0));
        sheet.text(to, y, "r", 2.9, "xuyên");
        y += 4.2;
    }
    y
}

fn fault_lines(findings: &[&Finding]) -> Vec<String> {
    let mut out: Vec<String> = findings
        .iter()
        .take(9)
        .enumerate()
        .map(|(k, f)| match f.severity {
            Severity::Rule => format!(
                "{}. {} (cần {}, thiếu {})",
                k + 1,
                f.title,
                f.shown.limit,
                f.shown.short
            ),
            _ => format!("{}. {}", k + 1, f.title),
        })
        .collect();
    if findings.len() > 9 {
        out.push(format!("và {} chỗ khác", findings.len() - 9));
    }
    out
}

/// The sheet as a whole SVG document, each mark on a line of its own. A package's sheet is held to
/// what is drawn here, whenever it was made: to draw it otherwise is to keep the old way too, see
/// `sheets_of` in the package's module.
pub fn draw(about: &About) -> String {
    let e = about.evaluation;
    let spec = about.spec;
    let mut s = Sheet { out: String::new() };
    let title = if about.fault {
        "Báo cáo lỗi"
    } else {
        "Bản rà soát"
    };
    let _ = writeln!(
        s.out,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{W}mm" height="{H}mm" viewBox="0 0 {W} {H}" lang="vi">
<title>{} – {} – {}</title>
<style>{STYLE}</style>
<rect width="{W}" height="{H}" class="white"/>
<rect class="line" x="7" y="7" width="{}" height="{}"/>"#,
        title,
        xml(about.project),
        xml(about.state),
        W - 14.0,
        H - 14.0
    );

    // Who, which and when.
    s.text(11.0, 15.0, "b", 5.0, &cut(about.project, 5.0, 170.0));
    s.text(11.0, 21.5, "", 3.6, &cut(about.state, 3.6, 170.0));
    s.text(286.0, 13.4, "r", 3.0, "Đơn vị: mm");
    let code = format!("Mã nội dung {}", &e.content_hash[..16]);
    s.text(286.0, 17.8, "r", 3.0, &code);
    s.text(286.0, 22.2, "r m", 3.0, about.at);
    let band = Area(7.0, 25.0, W - 7.0, 32.0);
    if about.fault {
        s.rect("badband", band);
        s.text(
            11.0,
            29.8,
            "b white",
            3.6,
            "BÁO CÁO LỖI • không dùng để chế tạo • không đo theo tỷ lệ in",
        );
    } else {
        s.rect("band", band);
        s.text(
            11.0,
            29.8,
            "b",
            3.6,
            "Bản rà soát để hỏi giá • không đo theo tỷ lệ in",
        );
        s.text(286.0, 29.7, "r", 3.0, "Chưa phải bản duyệt để sản xuất");
    }

    plan(&mut s, about, Area(9.0, 34.0, 184.0, 158.0));

    // The right column.
    let (x, to) = (190.0, 286.0);
    let mut y = hole_table(&mut s, x, 38.0, to, &e.holes);
    y = s.heading(x, y + 3.4, to, "Quy tắc do người dùng nhập");
    let r = &spec.rules;
    s.text(
        x,
        y,
        "",
        2.9,
        &format!(
            "Giữa hai lỗ ≥ {} mm. Lỗ tới mép ≥ {} mm.",
            num::dim(r.min_hole_gap),
            num::dim(r.min_edge_gap)
        ),
    );
    y += 4.2;
    let source = if r.source.trim().is_empty() {
        "chưa ghi"
    } else {
        &r.source
    };
    for line in wrap(&format!("Nguồn: {source}"), 2.7, to - x, 3) {
        s.text(x, y, "m", 2.7, &line);
        y += 3.8;
    }
    y = s.heading(x, y + 3.4, to, "Kết quả soát hình học danh nghĩa");
    if about.fault {
        for line in fault_lines(&e.blocking().collect::<Vec<_>>()) {
            s.text(x, y, "", 2.7, &cut(&line, 2.7, to - x));
            y += 3.9;
        }
    } else {
        for (what, t) in [
            ("giữa hai lỗ", &e.tightest_hole),
            ("lỗ tới mép", &e.tightest_edge),
        ] {
            if let Some(t) = t {
                let line = format!("Nhỏ nhất {what}: {} mm ({})", t.shown, t.holes.join(" và "));
                s.text(x, y, "", 2.9, &cut(&line, 2.9, to - x));
                y += 4.2;
            }
        }
        s.text(x, y, "", 2.9, "Đạt hai ngưỡng ghi ở trên.");
    }

    // The foot: patterns and changes, what nobody checked, notes.
    let foot = 165.0;
    s.line("thin", (7.0, foot - 5.0), (W - 7.0, foot - 5.0));
    let base = e.diff.as_ref();
    let heading = match base {
        Some(d) => format!("Bố trí và thay đổi so với {}", d.base),
        None => "Bố trí".to_string(),
    };
    let mut y = s.heading(11.0, foot, 104.0, &heading);
    let mut say = |s: &mut Sheet, class: &str, line: &str| {
        // The last line the frame has room for.
        if y < 201.0 {
            s.text(11.0, y, class, 2.7, &cut(line, 2.7, 93.0));
            y += 3.8;
        }
    };
    say(&mut s, "", &cluster_line("Cụm A", &spec.a));
    say(&mut s, "", &cluster_line("Cụm B", &spec.b));
    if let Some(d) = base {
        let same = d.params.is_empty();
        if same {
            say(&mut s, "", "Không có thay đổi.");
        }
        let most = if d.params.len() > 4 { 3 } else { 4 };
        for p in d.params.iter().take(most) {
            say(&mut s, "b", &format!("{}: {} → {}", p.label, p.from, p.to));
        }
        if d.params.len() > most {
            let more = format!(
                "và {} thay đổi khác, xem project.json",
                d.params.len() - most
            );
            say(&mut s, "", &more);
        }
        if !same {
            let g: Vec<&str> = d.groups.iter().map(|g| g.text.as_str()).collect();
            say(&mut s, "", &format!("{}.", g.join(". ")));
        }
    }
    let mut y = s.heading(
        110.0,
        foot,
        194.0,
        "Chưa kiểm tra, xưởng và khách cần xác nhận",
    );
    for line in NOT_CHECKED {
        s.text(110.0, y, "", 2.7, &format!("• {line}"));
        y += 3.8;
    }
    let y = s.heading(200.0, foot, 286.0, "Ghi chú");
    let turned = e.findings.iter().find(|f| f.code == "W_DEVICE_TURNED");
    let mut note = String::new();
    if let Some(f) = turned {
        let _ = write!(note, "{}. Cần khách xác nhận. ", f.title);
    }
    if r.sample {
        note.push_str("Quy tắc đang là số mẫu để thử. ");
    }
    note.push_str(about.note);
    if note.trim().is_empty() {
        note = "Không có.".into();
    }
    for (k, line) in wrap(&note, 2.7, 86.0, 8).iter().enumerate() {
        s.text(200.0, y + 3.8 * k as f64, "", 2.7, line);
    }
    s.out.push_str("</svg>\n");
    s.out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_escaped_and_control_characters_dropped() {
        assert_eq!(
            xml("<a href=\"x\">&'\u{1}\u{8}\n"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39; "
        );
    }

    #[test]
    fn long_text_is_wrapped_within_its_room_and_cut_at_the_last_line() {
        let text = "một hai ba bốn năm sáu bảy tám chín mười ".repeat(10);
        let lines = wrap(&text, 3.0, 40.0, 3);
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|l| width(l, 3.0) <= 40.0), "{lines:?}");
        assert!(lines[2].ends_with('…'));
        assert_eq!(wrap("", 3.0, 40.0, 3), Vec::<String>::new());
        assert!(width(&wrap(&"x".repeat(99), 3.0, 40.0, 2)[0], 3.0) <= 40.0);
    }
}
