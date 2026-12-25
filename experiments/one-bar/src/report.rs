//! What the trial says for itself: for a program as JSON, for a reader as a page of tables. Drawn
//! sizes and measured ones stand in columns of their own, what has no number yet in a table of its
//! own, and what a changed bit does not show is said outright.

use std::fmt::Write;

use lightdock::spec::sha256_hex;
use morph_one::spec::mm;
use serde::Serialize;
use serde_json::{Value, json};

use crate::cycle::{Cycle, Tally, tally};
use crate::review::{HALF, How, Meant, Pair, Phase, Reviewed};
use crate::spec::Bench;
use crate::step::ReadBack;
use crate::turn::Through;

pub const SCHEMA: &str = "one-bar-trial/v0";

/// What has no number yet, and what it would be needed for.
pub const UNKNOWN: [(&str, &str); 12] = [
    ("Mô-men cần để lật và để giữ", "Chọn cơ cấu dẫn động"),
    (
        "Cơ cấu dẫn động và cơ cấu hồi",
        "Lật thật; ở đây chưa chọn loại nào",
    ),
    (
        "Cữ dừng ở 0° và 180°, sai số góc của nó",
        "Biết thanh dừng đúng mặt",
    ),
    (
        "Cảm biến hoặc cách đo góc độc lập",
        "Có quan sát thực tế thay cho số mong muốn",
    ),
    (
        "Dung sai trục, lỗ và khe quay thật",
        "Biết trục có quay được không",
    ),
    (
        "Cái chặn trục dọc",
        "Thanh không trượt cho tới khi mũi chạm gối",
    ),
    ("Cách giữ nắp gối", "Trục không bật khỏi gối"),
    ("Cách gắn trục vào thanh", "Thanh quay cùng trục"),
    (
        "Vật liệu, độ cứng, độ võng của trục",
        "Khe còn lại khi có tải",
    ),
    (
        "Cách làm ra từng chi tiết và độ co",
        "Kích thước thật so với bản vẽ",
    ),
    (
        "Chỗ cho tay hoặc dụng cụ khi tháo",
        "Tháo được, không chỉ có đường nhấc",
    ),
    ("Đường dây, đèn, mặt sáng", "Mọi thứ khác nằm trong khung"),
];

/// What must be so before anyone may speak of the bar as a mechanism and not as a picture of one.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gate {
    pub id: &'static str,
    pub needs: &'static str,
    pub met: bool,
    pub why: String,
}

pub fn gates(b: &Bench, r: &Reviewed, cycle: Option<Tally>) -> Vec<Gate> {
    let gate = |id, needs, met, why: String| Gate {
        id,
        needs,
        met,
        why,
    };
    let sizes = b.sizes();
    let measured: Vec<_> = sizes
        .iter()
        .filter_map(|s| Some((s, s.measured.as_ref()?)))
        .collect();
    let off = measured
        .iter()
        .filter(|(s, m)| (s.drawn_mm - m.value_mm).abs() > m.spread_mm)
        .count();
    let wrong = r.wrong().count();
    let none = || "Chưa ai chọn hoặc đo.".to_string();
    vec![
        gate(
            "nominal",
            "Khối danh nghĩa không va nhau trong cả nửa vòng và khi tháo",
            wrong == 0,
            format!("{wrong} trong {} cặp chưa đạt.", r.pairs.len()),
        ),
        gate(
            "measured",
            "Mọi kích thước đã đo trên chi tiết thật và bản vẽ nằm trong sai số đo",
            measured.len() == sizes.len() && off == 0,
            format!(
                "{} trong {} kích thước có số đo, {off} lệch bản vẽ.",
                measured.len(),
                sizes.len()
            ),
        ),
        gate(
            "fit",
            "Khe quay, chặn dọc trục và dung sai đã thử trên chi tiết thật",
            false,
            none(),
        ),
        gate(
            "drive",
            "Đã chọn dẫn động và cơ cấu hồi, đã đo mô-men cần và mô-men có",
            false,
            none(),
        ),
        gate(
            "stops",
            "Có cữ dừng ở 0° và 180° với sai số đã đo",
            false,
            none(),
        ),
        gate(
            "observed",
            "Nguồn đo độc lập thấy thanh tới đúng góc ở mọi lần lật được yêu cầu",
            cycle.is_some_and(|t| t.wanted > 0 && t.seen_there == t.wanted),
            match cycle {
                None => "Chưa có tệp morph-cycle-lab/v1.".into(),
                Some(t) => format!(
                    "Yêu cầu {} lần lật: thấy tới nơi {}, thấy ở chỗ khác {}, đo quá thô {}, không ai quan sát {}.",
                    t.wanted, t.seen_there, t.seen_elsewhere, t.cannot_tell, t.not_observed
                ),
            },
        ),
    ]
}

/// What is left along each axis between two bearings at one corner of the digit. The two stand
/// edge to edge across it, so their edges are √2 times that apart.
pub fn corner(b: &Bench) -> f64 {
    let m = &b.mount;
    b.digit.bar.gap - m.end - m.bearing - b.half_bearing()
}

/// What the cycle asks of the bar tried, over all its sessions.
pub fn asked(b: &Bench, c: &Cycle) -> Tally {
    let k = b.bar().expect("the figures were looked at first");
    c.sessions.iter().fold(Tally::default(), |t, s| {
        let n = tally(s, k);
        Tally {
            wanted: t.wanted + n.wanted,
            seen_there: t.seen_there + n.seen_there,
            seen_elsewhere: t.seen_elsewhere + n.seen_elsewhere,
            cannot_tell: t.cannot_tell + n.cannot_tell,
            not_observed: t.not_observed + n.not_observed,
        }
    })
}

/// Everything said of a trial. `step` is its file and what reading it back found.
pub fn json(b: &Bench, r: &Reviewed, step: (&str, &ReadBack), cycle: Option<Tally>) -> Value {
    let gates = gates(b, r, cycle);
    json!({
        "schema": SCHEMA,
        "production": false,
        "segment": b.segment,
        "sizes": b.sizes(),
        "minGapMm": b.digit.rules.min_gap,
        "nominallyClear": r.nominally_clear(),
        "playMm": b.play(),
        "cornerLeftMm": corner(b),
        "turn": {
            "wantedDegrees": HALF,
            "coveredOnNominalSolids": r.pairs.iter()
                .filter(|p| p.phase == Phase::Turning)
                .all(|p| p.verdict.ok()),
            "observedDegrees": null,
        },
        "cycle": cycle,
        "pairs": r.pairs,
        "step": {
            "sha256": sha256_hex(step.0.as_bytes()),
            "bytes": step.0.len(),
            "readBack": step.1,
        },
        "unknown": UNKNOWN.map(|(what, why)| json!({ "what": what, "neededFor": why })),
        "gates": gates,
        "mayBeCalledMechanism": gates.iter().all(|g| g.met),
    })
}

fn how(p: &Pair) -> String {
    match p.how {
        How::WholeRoom => "Vùng quét cả vòng, mọi góc".into(),
        How::WayUp => "Cả đường nhấc".into(),
        How::WayUpAtRest => "Cả đường nhấc, thanh lân cận đang nghỉ".into(),
        How::AsTheyStand => "Đứng yên".into(),
        How::Followed => {
            let measured: usize = p.followed.iter().map(|f| f.turned.measured).sum();
            let met = p.followed.iter().find_map(|f| match f.turned.through {
                Through::Meet {
                    free_to_degrees,
                    met_at_degrees,
                } => Some(format!(
                    ", trống tới {}°, chạm ở {}°",
                    mm(free_to_degrees),
                    mm(met_at_degrees)
                )),
                _ => None,
            });
            format!(
                "Theo liên tục 0° tới 180°, {measured} lần đo{}",
                met.unwrap_or_default()
            )
        }
    }
}

/// The page a reader gets.
pub fn page(b: &Bench, r: &Reviewed, back: &ReadBack, cycle: Option<Tally>) -> String {
    let mut o = String::new();
    let mut p = |line: &str| writeln!(o, "{line}").expect("a string takes every line");
    p(&format!("# Thử một thanh có trục: thanh {}", b.segment));
    p("");
    p(
        "Thí nghiệm trên khối danh nghĩa, ngoài ứng dụng. **Mọi kích thước là minh họa. Chưa có gì quay thật.**",
    );
    p("");
    let wrong: Vec<&Pair> = r.wrong().collect();
    if wrong.is_empty() {
        p(&format!(
            "Trên khối danh nghĩa, thanh đi hết nửa vòng và nhấc ra được mà không va gì ({} cặp đã xét). Điều đó không nói thanh thật tới được 180°.",
            r.pairs.len()
        ));
    } else {
        p(&format!(
            "**{} trong {} cặp chưa đạt:**",
            wrong.len(),
            r.pairs.len()
        ));
        p("");
        for w in &wrong {
            let shared = w.shared_mm3.map(|v| format!(", chung {} mm³", mm(v)));
            p(&format!(
                "- {} / {}: {}. {}, khe nhỏ nhất {} mm{}.",
                w.a,
                w.b,
                w.verdict.words().to_lowercase(),
                how(w),
                mm(w.gap_mm),
                shared.unwrap_or_default()
            ));
        }
    }
    p("");
    p("## Kích thước");
    p("");
    p("| Kích thước | Minh họa, mm | Đo thật, mm | Nguồn đo |");
    p("| --- | ---: | ---: | --- |");
    for s in b.sizes() {
        let (is, from) = match &s.measured {
            None => ("chưa đo".into(), "chưa có".into()),
            Some(m) => (
                format!("{} ± {}", mm(m.value_mm), mm(m.spread_mm)),
                format!("{}, {}, {}", m.with, m.part, m.on),
            ),
        };
        p(&format!(
            "| {} | {} | {is} | {from} |",
            s.name,
            mm(s.drawn_mm)
        ));
    }
    p("");
    p("## Chưa có số");
    p("");
    p("| Chưa biết | Cần để |");
    p("| --- | --- |");
    for (what, why) in UNKNOWN {
        p(&format!("| {what} | {why} |"));
    }
    p("");
    p("## Khe và tiếp xúc");
    p("");
    p("Cặp sát nhất của mỗi loại. Đủ mọi cặp nằm trong `ket-qua.json`.");
    p("");
    p("| Khi | Hai bên | Ý định | Khe, mm | Còn lại sau rơ gối, mm | Cách xét | Kết quả |");
    p("| --- | --- | --- | ---: | ---: | --- | --- |");
    for (phase, words) in [
        (Phase::Turning, "Lật"),
        (Phase::Standing, "Đứng yên"),
        (Phase::TakingOut, "Tháo"),
    ] {
        for (meant, meaning) in [
            (Meant::Apart, "Không được chạm"),
            (Meant::Bearing, "Trục trong gối"),
            (Meant::Seated, "Tựa vào nhau"),
        ] {
            let mut all: Vec<&Pair> = r
                .pairs
                .iter()
                .filter(|p| p.phase == phase && p.meant == meant)
                .collect();
            all.sort_by(|x, y| x.gap_mm.total_cmp(&y.gap_mm));
            // The one kind that is meant to be alike is told once; of the others the nearest few.
            let told = if meant == Meant::Apart { 4 } else { 1 };
            for q in all.into_iter().take(told) {
                p(&format!(
                    "| {words} | {} / {} | {meaning} | {} | {} | {} | {} |",
                    q.a,
                    q.b,
                    mm(q.gap_mm),
                    q.gap_after_play_mm.map_or("không áp dụng".into(), mm),
                    how(q),
                    q.verdict.words()
                ));
            }
        }
    }
    p("");
    p("## Góc khung");
    p("");
    let m = &b.mount;
    p(&format!(
        "Từ mũi thanh tới góc có {} mm. Khe đầu {} + gối {} + nửa bề ngang gối của thanh bên {} để lại {} mm theo mỗi trục giữa hai gối ở cùng một góc, tức hai góc khối cách nhau {} mm.",
        mm(b.digit.bar.gap),
        mm(m.end),
        mm(m.bearing),
        mm(b.half_bearing()),
        mm(corner(b)),
        mm(corner(b).max(0.0) * std::f64::consts::SQRT_2)
    ));
    p("");
    p("## STEP");
    p("");
    p(&format!(
        "`mot-thanh.step` có {} khối, đọc lại nghiêm ngặt không vá, lệch nhiều nhất {} mm so với số liệu. Trục và thanh là một khối; khung và thanh lân cận không nằm trong tệp.",
        back.solids,
        mm(back.largest_deviation_mm)
    ));
    p("");
    p("## Từ logic sang cơ khí");
    p("");
    p(
        "Một bit đổi là một yêu cầu. Nó không cho biết thanh đã quay. Chỉ gọi là cơ cấu khi mọi dòng dưới đây đạt:",
    );
    p("");
    p("| Điều kiện | Đạt | Vì sao |");
    p("| --- | --- | --- |");
    for g in gates(b, r, cycle) {
        p(&format!(
            "| {} | {} | {} |",
            g.needs,
            if g.met { "có" } else { "**chưa**" },
            g.why
        ));
    }
    p("");
    p("## Giới hạn");
    p("");
    p(
        "- Khối danh nghĩa, trục thẳng, quay quanh một trục đứng yên. Rơ gối chỉ tính khi nắp gối giữ được trục.",
    );
    p(&format!(
        "- Chưa có gì chặn thanh trượt dọc trục: trượt quá {} mm là mũi thanh chạm gối.",
        mm(m.end)
    ));
    p(
        "- Hai thanh cùng lật mà vùng quét chạm nhau thì chỉ xét bốn cách lật: cùng chiều, ngược chiều, từng thanh một.",
    );
    p("- Khi tháo, thanh nghỉ ở 0° hoặc 180°, nắp gối ra trước, tất cả nhấc thẳng lên.");
    p("- Không xét lực, độ bền, nhiệt, dây, khả năng chế tạo.");
    o
}
