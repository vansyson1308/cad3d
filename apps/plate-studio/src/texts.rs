//! The two files of a package that people read, the table of holes and the printable sheet, held to
//! the same written anew from the project. Both give each hole and each mark a line of its own, so
//! they are held line by line, and what is told is the first lines that differ.

use crate::project::one_line;
use crate::sheet::{Round, namings};

/// The most lines told of one file, and the most characters of each.
const TOLD: (usize, usize) = (4, 80);
/// How far apart two systems may write the place of one name, in mm of the sheet: it is worked out
/// with each one's own sines, and written to two decimals.
const LAST_DIGIT: f64 = 0.011;
/// How the line of a hole starts on the sheet.
const HOLE: &str = "<circle class=\"hole\" data-hole=\"";

/// What a line says to its reader.
fn reads(line: &str) -> String {
    let part = |from: &str, to: &str| Some(line.split_once(from)?.1.split_once(to)?.0);
    let quoted = |s: &str| {
        let s: String = one_line(s).chars().take(TOLD.1).collect();
        format!("“{s}”")
    };
    match line.strip_prefix('<') {
        None => quoted(line),
        Some(_) if line.starts_with(HOLE) => {
            format!("lỗ {}", one_line(part(HOLE, "\"").unwrap_or_default()))
        }
        Some(mark) if mark.starts_with("text ") => quoted(part(">", "</text>").unwrap_or_default()),
        Some(mark) => {
            let kind = one_line(mark.split([' ', '>']).next().unwrap_or_default());
            format!("<{}>", kind.chars().take(TOLD.1).collect::<String>())
        }
    }
}

/// Where the lines `said` of a file part from `want`, the first of them being line `first`.
fn apart(file: &str, first: usize, said: &[&str], want: &[&str]) -> Vec<String> {
    let mut wrong: Vec<String> = (0..said.len().max(want.len()))
        .filter(|&k| said.get(k) != want.get(k))
        .map(|k| {
            let [is, due] =
                [said, want].map(|all| all.get(k).map_or("hết tệp".into(), |l| reads(l)));
            let n = first + k;
            if is == due {
                format!("{file} dòng {n}: {is} sai chỗ hoặc sai cỡ.")
            } else {
                format!("{file} dòng {n}: {is}, cần {due}.")
            }
        })
        .collect();
    let more = wrong.len().saturating_sub(TOLD.0);
    if more > 0 {
        wrong.truncate(TOLD.0);
        wrong.push(format!("{file} còn {more} dòng khác nữa."));
    }
    wrong
}

/// What of the table of holes is other than `want`, the same table written anew.
pub fn table(file: &str, said: &str, want: &str) -> Vec<String> {
    let [said, want] = [said, want].map(|s| s.split("\r\n").collect::<Vec<_>>());
    apart(file, 1, &said, &want)
}

/// Whether two lines of the sheet are one but for the last digit of a place.
fn alike(a: &str, b: &str) -> bool {
    let [a, b] = [a, b].map(|s| s.split('"').collect::<Vec<_>>());
    let near = |a: &str, b: &str| {
        let far = a.parse::<f64>().ok().zip(b.parse::<f64>().ok());
        far.is_some_and(|(a, b)| (a - b).abs() <= LAST_DIGIT)
    };
    let one = |(k, (a, b)): (usize, (&&str, &&str))| a == b || (k % 2 == 1 && near(a, b));
    a.len() == b.len() && a.iter().zip(&b).enumerate().all(one)
}

/// The name of the hole a line of the sheet draws, and where it draws it.
fn hole(line: &str) -> Option<(&str, Round)> {
    let parts: Vec<&str> = line.strip_prefix(HOLE)?.split('"').collect();
    let figure = |k: usize| parts.get(k)?.parse().ok();
    Some((parts[0], (figure(2)?, figure(4)?, figure(6)?)))
}

/// What of the sheet is other than `drawn`, the same sheet drawn anew. Every line is the same or
/// it is not, but for the names of the holes on the plan: which of two places as good a name gets
/// hangs on the last bit of a sine, and each system has its own. So a name may stand in any of the
/// places it could have been put, all of them by its hole.
pub fn sheet(file: &str, said: &str, drawn: &str) -> Vec<String> {
    let [said, want] = [said, drawn].map(|s| s.lines().collect::<Vec<_>>());
    let holes: Vec<(usize, (&str, Round))> = (want.iter().enumerate())
        .filter_map(|(k, l)| Some((k, hole(l)?)))
        .collect();
    // The names come after the ring and the cross of the last hole, which is one of B's, and before
    // the plate from the front.
    let names = holes.last().map_or(0, |(k, _)| k + 4);
    let after = |l: &&str| l.starts_with("<rect");
    let front = names + want[names..].iter().position(after).unwrap_or_default();

    let (head, mut rest) = said.split_at(names.min(said.len()));
    let mut wrong = apart(file, 1, head, &want[..names]);
    for (_, (id, at)) in holes {
        let line = 1 + said.len() - rest.len();
        // The name alone, or a line to it first.
        let alone = rest.first().is_some_and(|l| l.starts_with("<text"));
        let n = if alone { 1 } else { 2 };
        let is = rest.get(..n).unwrap_or_default().join("\n") + "\n";
        if !namings(at, id).any(|name| alike(&is, &name)) {
            wrong.push(format!(
                "{file} dòng {line}: tên lỗ {id} không ở cạnh lỗ đó."
            ));
            return wrong;
        }
        rest = &rest[n..];
    }
    wrong.extend(apart(
        file,
        1 + said.len() - rest.len(),
        rest,
        &want[front..],
    ));
    wrong
}
