//! `one-bar`: tries one bar on a shaft and writes what was found. Touches no project and no store.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use morph_one::trace;
use one_bar::cycle::{self, Cycle, Direction};
use one_bar::{picture, report, review, spec::Bench, step};
use springrep::ctx::Ctx;

const HELP: &str = "\
one-bar: thí nghiệm một thanh MORPH ONE có trục, trên khối danh nghĩa. Ngoài ứng dụng, ngoài kho dự án.

  one-bar start
      In số liệu minh họa ban đầu dưới dạng JSON.
  one-bar try THƯ_MỤC_MỚI [SỐ_LIỆU.json] [CYCLE.json]
      Dựng, xét va chạm cả nửa vòng và đường tháo, rồi ghi báo cáo, ảnh cắt và STEP vào thư mục mới.
      Mã thoát 0: khối danh nghĩa không va nhau. 1: có cặp chưa đạt. 2: không xét được.
      Mã 0 không nói thanh thật đã quay hay quay được.
  one-bar wanted TRACE.json SỐ_BƯỚC
      In morph-cycle-lab/v1 từ một segment-trace: chỉ có góc mong muốn, chưa có quan sát nào.
  one-bar read CYCLE.json
      Đọc một tệp morph-cycle-lab/v1, đếm lần lật được yêu cầu và được quan sát của từng thanh.
";

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("không đọc được {}: {e}", path.display()))
}

fn cycle_at(path: &Path) -> Result<Cycle, String> {
    cycle::read(&read(path)?).map_err(|r| format!("{}: {}", r.code, r.message))
}

fn try_it(out: &Path, bench: Option<&Path>, cycle: Option<&Path>) -> Result<bool, String> {
    let b = match bench {
        None => Bench::start(),
        Some(p) => serde_json::from_slice(&read(p)?).map_err(|e| format!("sai số liệu: {e}"))?,
    };
    let wrong = b.wrong();
    if !wrong.is_empty() {
        return Err(wrong.join("\n     "));
    }
    let cycle = cycle.map(cycle_at).transpose()?;
    let asked = cycle.map(|c| report::asked(&b, &c));
    let ctx = Ctx::new();
    let said = |e| format!("{e}");
    let r = review::review(&ctx, &b).map_err(said)?;
    let file = step::write(&ctx, &b, &r.made.unit).map_err(said)?;
    let back = step::verify(&ctx, file.as_bytes(), &b, &r.made.unit).map_err(said)?;
    let pictures = picture::pictures(&ctx, &b, &r).map_err(said)?;

    // A folder that is there may hold something of someone's: only a new one is written to.
    fs::create_dir(out).map_err(|e| format!("cần một thư mục mới, {}: {e}", out.display()))?;
    let json = report::json(&b, &r, (&file, &back), asked);
    let pretty = |v: &serde_json::Value| format!("{v:#}\n").into_bytes();
    let bench = serde_json::to_value(&b).expect("a trial is JSON");
    let mut files = vec![
        ("so-lieu.json", pretty(&bench)),
        ("ket-qua.json", pretty(&json)),
        (
            "bao-cao.md",
            report::page(&b, &r, &back, asked).into_bytes(),
        ),
        ("mot-thanh.step", file.into_bytes()),
    ];
    files.extend(pictures);
    for (name, bytes) in files {
        let at = out.join(name);
        fs::write(&at, bytes).map_err(|e| format!("không ghi được {}: {e}", at.display()))?;
    }
    let wrong = r.wrong().count();
    println!(
        "Thanh {}: {} cặp, {wrong} chưa đạt, {:.0} ms. Kích thước minh họa, chưa có gì quay thật. {}",
        b.segment,
        r.pairs.len(),
        r.milliseconds,
        out.join("bao-cao.md").display()
    );
    Ok(wrong == 0)
}

fn run(args: &[PathBuf]) -> Result<bool, String> {
    let word = |k: usize| args.get(k).and_then(|a| a.to_str());
    match (word(0), args.len()) {
        (Some("start"), 1) => {
            let b = serde_json::to_value(Bench::start()).expect("a trial is JSON");
            println!("{b:#}");
            Ok(true)
        }
        (Some("try"), 2..=4) => {
            let at = |k: usize| args.get(k).map(PathBuf::as_path);
            try_it(&args[1], at(2), at(3))
        }
        (Some("wanted"), 3) => {
            let bytes = read(&args[1])?;
            let t = trace::read(&bytes).map_err(|r| format!("{}: {}", r.code, r.message))?;
            let steps = word(2).and_then(|s| s.parse().ok());
            let steps = steps.filter(|s| (1..=cycle::MAX_STEPS).contains(s));
            let steps = steps.ok_or(format!("số bước từ 1 tới {}", cycle::MAX_STEPS))?;
            let sha256 = lightdock::spec::sha256_hex(&bytes);
            let c = Cycle {
                schema: cycle::SCHEMA.into(),
                production: false,
                note:
                    "Dữ liệu thử ngoài production. Góc mong muốn suy từ mặt nạ, chưa ai quan sát."
                        .into(),
                sessions: vec![cycle::wanted(&t, &sha256, Direction::ThereAndBack, steps)],
            };
            println!("{}", serde_json::to_string(&c).expect("a cycle is JSON"));
            Ok(true)
        }
        (Some("read"), 2) => {
            let c = cycle_at(&args[1])?;
            for s in &c.sessions {
                for (k, id) in morph_one::spec::SEGMENTS.iter().enumerate() {
                    let t = cycle::tally(s, k);
                    println!(
                        "Phiên {}, thanh {id}: yêu cầu {} lần lật, thấy tới nơi {}, thấy ở chỗ khác {}, đo quá thô {}, không ai quan sát {}",
                        s.id,
                        t.wanted,
                        t.seen_there,
                        t.seen_elsewhere,
                        t.cannot_tell,
                        t.not_observed
                    );
                }
            }
            Ok(true)
        }
        _ => Err(format!("không rõ lệnh\n\n{HELP}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    match run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(m) => {
            eprintln!("Lỗi: {m}");
            ExitCode::from(2)
        }
    }
}
