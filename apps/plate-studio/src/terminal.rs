//! The acceptance scenario, a package's check and the timings, from a terminal.

use std::fs;
use std::path::Path;
use std::time::Instant;

use plate_studio::clock;
use plate_studio::evaluate::evaluate;
use plate_studio::kernel::{Springrep, build};
use plate_studio::model::PlateSpec;
use plate_studio::package::{PackageError, package, verify as verify_package};
use plate_studio::project::Project;
use plate_studio::sheet::{self, About};
use plate_studio::verdict::{Verdict, unread, verdict};
use serde_json::Value;
use springrep::ctx::Ctx;

fn put(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let path = dir.join(name);
    fs::write(&path, bytes).map_err(|e| format!("không ghi được {}: {e}", path.display()))?;
    println!("   ghi {} ({} byte)", path.display(), bytes.len());
    Ok(())
}

/// Runs the sample scenario from R1 to the reopened R2, stopping at the first thing that is not as
/// it should be.
pub fn demo(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("không tạo được {}: {e}", dir.display()))?;
    let ctx = Ctx::new();
    let mut p = Project::sample();
    let solid = |spec: &PlateSpec| build(&Springrep, &ctx, spec, "demo").map_err(|e| e.to_string());

    println!("1. R1, khối dựng bằng springrep {}", springrep::VERSION);
    let r1 = solid(&p.draft.spec)?;
    let m = &r1.step_read_back.measured;
    println!(
        "   {} khối, {} lỗ xuyên, thể tích đọc lại từ STEP {:.6} mm³",
        m.solids, m.through_holes, m.volume
    );

    println!("2. Khách đổi bước X của B từ 60 lên 66");
    p.draft.spec.b.pitch_x = 66.0;
    let base = p.as_baseline(p.draft.baseline.as_deref());
    let e = evaluate(&p.draft.spec, &p.draft.locks, base.as_ref());
    println!("   {}", e.headline.lead);
    for f in e.blocking() {
        println!("   {}. {}", f.title, f.message);
    }
    let failing = solid(&p.draft.spec)?;
    println!(
        "   Khối vẫn hợp lệ, thể tích {:.6} mm³",
        failing.solid.measured.volume
    );
    let svg = sheet::draw(&About {
        project: &p.name,
        state: "Bản nháp, sửa tiếp từ R1",
        at: &clock::now(),
        note: "",
        spec: &p.draft.spec,
        evaluation: &e,
        fault: true,
    });
    put(dir, "bao-cao-loi.svg", svg.as_bytes())?;
    let mut saved = p.clone();
    saved.save_revision("Bản lỗi")?;
    match package(&Springrep, &ctx, &saved, "R2", &clock::now()) {
        Err(PackageError::Blocked(f)) => println!("   Bộ gửi xưởng bị chặn vì {} lỗi", f.len()),
        Err(e) => return Err(format!("bị chặn sai lý do: {e}")),
        Ok(_) => return Err("bản lỗi không bị chặn".into()),
    }

    println!("3. Tìm phương án");
    let held = e.search.as_ref().ok_or("không có kết quả tìm")?;
    println!("   Khi khóa hướng: {}", held.explanation);
    p.draft.locks.b_rotation = false;
    let e = evaluate(&p.draft.spec, &p.draft.locks, base.as_ref());
    let found = e.search.as_ref().ok_or("không có kết quả tìm")?;
    println!("   Khi cho xoay B: {}", found.explanation);
    let best = found.options.first().ok_or("không có phương án")?;
    println!("   {}, dư nhỏ nhất {} mm", best.label, best.surplus);
    p.draft.spec = best.spec.clone();
    p.save_revision("Xoay B 90°, bước X 66")?;

    println!("4. Gói R2");
    let made = package(&Springrep, &ctx, &p, "R2", &clock::now()).map_err(|e| e.to_string())?;
    put(dir, &made.file_name, &made.bytes)?;
    let opened = verify_package(&made.bytes, &ctx).map_err(|w| w.join(" "))?;
    let r2 = opened.project.revision("R2").ok_or("gói thiếu R2")?;
    println!(
        "   Mở lại: {} mốc, R2 mã {}, thể tích {:.6} mm³, lệch lớn nhất {:.1e} mm",
        opened.project.revisions.len(),
        &r2.content_hash[..16],
        opened.manifest.step.volume_mm3,
        opened.manifest.step.largest_deviation_mm
    );
    Ok(())
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("không đọc được {}: {e}", path.display()))
}

/// The same check as one line of JSON, and what the program ends with.
pub fn verify_json(path: &Path, trace: Option<&Path>) -> u8 {
    let both = read(path).and_then(|b| Ok((b, trace.map(read).transpose()?)));
    let (code, told) = match both {
        Ok((bytes, trace)) => {
            let (v, told) = verdict(&bytes, trace.as_deref(), &Ctx::new());
            (v.exit(), told)
        }
        Err(why) => (2, unread(&why)),
    };
    println!("{told}");
    code
}

/// Opens the package at `path` as its receiver would. One of a digit may be held to the `trace` it
/// says it was taken from. The code is what the program ends with: of a motion that is whole and whose
/// way is not shown it is no 0.
pub fn verify(path: &Path, trace: Option<&Path>) -> Result<u8, String> {
    let bytes = read(path)?;
    if parametric::journey::is_journey(&bytes) {
        let trace = trace.map(read).transpose()?;
        return verify_motion(&bytes, trace.as_deref());
    }
    verify_still(&bytes, trace).map(|()| 0)
}

/// Every kind but a motion: whole, or not.
fn verify_still(bytes: &[u8], trace: Option<&Path>) -> Result<(), String> {
    let is_digit = morph_one::package::is_package(bytes);
    if trace.is_some() && !is_digit {
        return Err("chỉ gói MORPH ONE soát được cùng tệp trace".into());
    }
    if lightdock::package::is_package(bytes) {
        return verify_dock(bytes);
    }
    if is_digit {
        let trace = trace.map(read).transpose()?;
        return verify_digit(bytes, trace.as_deref());
    }
    if parametric::package::is_package(bytes) {
        return verify_model(bytes);
    }
    let o = verify_package(bytes, &Ctx::new()).map_err(|w| w.join("\n     "))?;
    let r = &o.manifest.revision;
    println!(
        "Gói nguyên vẹn: {} • {} • {}",
        o.manifest.project, r.id, r.name
    );
    println!("  Mã nội dung    {}", r.content_hash);
    println!("  Mã phiên bản   {}", r.revision_hash);
    println!(
        "  Kernel         {} {} {}, theo gói",
        o.manifest.kernel.name, o.manifest.kernel.version, o.manifest.kernel.source
    );
    println!(
        "  Khối STEP      {} khối, {} lỗ xuyên, {:.6} mm³, lệch lớn nhất {:.1e} mm",
        o.manifest.step.solids,
        o.manifest.step.through_holes,
        o.manifest.step.volume_mm3,
        o.manifest.step.largest_deviation_mm
    );
    if let Some(d) = &o.manifest.drawing {
        println!(
            "  Bản vẽ {}     {}, {} 1:{}, một vòng bao kín, {} vòng tròn, khớp dự án",
            d.format, d.version, d.unit, d.scale, d.circles
        );
        println!(
            "                 DXF không mang tên lỗ, chỉ mang hình. Tên từng lỗ soát ở holes.csv, tờ soát và mặt lỗ trong STEP."
        );
    }
    for f in &o.manifest.files {
        println!("  {:<28} {:>8} byte  {}", f.path, f.bytes, &f.sha256[..16]);
    }
    println!("  {}", o.manifest.review.statement);
    match &o.manifest.approval {
        Some(a) => println!(
            "  Số liệu được đối chiếu lúc {} với {}, mã bằng chứng {}. {}",
            a.approved_at,
            a.source.words(),
            &a.evidence[..16],
            a.meaning
        ),
        None => println!("  Gói không mang bằng chứng duyệt số liệu."),
    }
    println!(
        "  Mọi tệp cùng nói một tấm. Gói không có chữ ký, nên lệnh này không biết ai làm ra nó, và không\n  \
         nhận ra một gói làm lại trọn vẹn cho tấm khác: hãy so mã phiên bản với người gửi."
    );
    if o.other_step {
        println!(
            "  Khối trong tệp STEP đúng, nhưng tệp không giống từng chữ với tệp chương trình này viết cho cùng\n  \
             số liệu: do kernel bản khác, hay do có người sửa phần không ai soát, như bản phẳng của từng cạnh."
        );
    }
    if !o.unread.is_empty() {
        println!(
            "  Manifest có mục chương trình này không biết và không soát: {}",
            o.unread.join(", ")
        );
    }
    Ok(())
}

/// The same answer that another program gets, in words.
fn verify_motion(bytes: &[u8], trace: Option<&[u8]>) -> Result<u8, String> {
    let (v, told) = verdict(bytes, trace, &Ctx::new());
    let word = |v: &Value| v.as_str().unwrap_or("-").to_string();
    let problems = told["problems"].as_array().map_or(&[][..], Vec::as_slice);
    let line = |p: &Value| format!("{} ({})", word(&p["message"]), word(&p["code"]));
    let lines = |by: &str| problems.iter().map(line).collect::<Vec<_>>().join(by);
    if v == Verdict::Fail {
        return Err(lines("\n     "));
    }
    let (h, m) = (&told["holds"], &told["holds"]["motion"]);
    println!(
        "Gói hành trình nguyên vẹn: {} • {} • {}",
        word(&h["project"]),
        match h["revision"].as_str() {
            Some("") | None => "bản nháp".into(),
            Some(r) => r.to_string(),
        },
        word(&m["label"])
    );
    println!("  Mã nội dung    {}", word(&h["contentHash"]));
    let whole = match v {
        Verdict::Pass => "đạt cả hành trình",
        _ => "CHƯA CHỨNG MINH ĐƯỢC CẢ HÀNH TRÌNH, không phải hồ sơ đạt",
    };
    println!("  Kết luận       {whole}");
    for (name, l) in m["conclusion"]["layers"].as_object().into_iter().flatten() {
        let codes = l["codes"].as_array().map_or(&[][..], Vec::as_slice);
        let codes: Vec<String> = codes.iter().map(word).collect();
        let line = format!(
            "    {name:<12} {:<13} {}",
            word(&l["status"]),
            codes.join(", ")
        );
        println!("{}", line.trim_end());
    }
    if let Some(p) = m["path"].as_object() {
        println!("  Đường đi       {} so với mục tiêu", word(&p["status"]));
        println!("  Mã mục tiêu    {}", word(&p["targetSha256"]));
        println!("  Mã bằng chứng  {}", word(&p["proofSha256"]));
    }
    println!(
        "  Số góc         {}, tư thế STEP {}",
        m["angles"], m["poses"]
    );
    if !problems.is_empty() {
        println!("  {}", lines("\n  "));
    }
    println!("  Mô phỏng hình học, không đo trên vật thật. Gói không có chữ ký.");
    Ok(v.exit())
}

fn verify_dock(bytes: &[u8]) -> Result<(), String> {
    let o = lightdock::package::verify(bytes, &Ctx::new()).map_err(|w| w.join("\n     "))?;
    let m = &o.manifest;
    println!(
        "Gói LightDock nguyên vẹn: {} • {} • {}",
        m.project, m.revision, m.revision_name
    );
    println!("  Mã nội dung    {}", m.content_hash);
    println!(
        "  Kernel         springrep {} {}",
        m.kernel_version, m.kernel_source
    );
    for (holds, r) in &o.read_back {
        println!(
            "  STEP {holds:<10} {} khối, lệch lớn nhất {:.1e} mm",
            r.solids, r.largest_deviation_mm
        );
    }
    for f in &m.files {
        println!("  {:<34} {:>8} byte  {}", f.path, f.bytes, &f.sha256[..16]);
    }
    println!("  {}", m.statement);
    Ok(())
}

fn verify_model(bytes: &[u8]) -> Result<(), String> {
    use parametric::package::Refused;
    let o = parametric::package::verify(bytes, &Ctx::new()).map_err(|why| match why {
        Refused::Canceled => "đã dừng".to_string(),
        Refused::Faults(all) => {
            let line = |f: &parametric::package::Fault| match &f.file {
                Some(file) => format!("{} ({}, {file})", f.message, f.code),
                None => format!("{} ({})", f.message, f.code),
            };
            all.iter().map(line).collect::<Vec<_>>().join("\n     ")
        }
    })?;
    let (m, e) = (&o.manifest, &o.examined);
    println!(
        "Gói thiết kế tự do nguyên vẹn: {} • {} • {}",
        m.project, m.revision, m.revision_name
    );
    println!("  Mã nội dung    {}", m.content_hash);
    println!(
        "  Kernel         springrep {} {}, theo gói",
        m.kernel_version, m.kernel_source
    );
    println!(
        "  Cụm tĩnh       {} chi tiết gốc, {} khối đặt trong không gian. Chưa kiểm chuyển động.",
        e.parts.len(),
        e.placed().len()
    );
    for p in &e.parts {
        let volume = p.measures.as_ref().map_or(0.0, |m| m.volume_mm3);
        println!(
            "  {:<24} × {:<4} {volume:.6} mm³  {}",
            p.id, p.quantity, p.title
        );
    }
    for (holds, r) in &o.read_back {
        println!(
            "  STEP {holds:<20} {} khối, lệch lớn nhất {:.1e} mm",
            r.solids, r.largest_deviation_mm
        );
    }
    for f in &m.files {
        println!("  {:<34} {:>8} byte  {}", f.path, f.bytes, &f.sha256[..16]);
    }
    println!("  {}", m.statement);
    println!(
        "  Người dùng duyệt nội dung lúc {}. {}",
        m.approval.approved_at, m.approval.meaning
    );
    println!("  Gói không có chữ ký, nên lệnh này không biết ai làm ra nó.");
    Ok(())
}

fn verify_digit(bytes: &[u8], trace: Option<&[u8]>) -> Result<(), String> {
    let o = morph_one::package::verify(bytes, &Ctx::new()).map_err(|w| w.join("\n     "))?;
    let (m, s) = (&o.manifest, &o.manifest.stand);
    if let Some(trace) = trace {
        let held = s.taken_from(trace);
        held.map_err(|why| format!("manifest.json không khớp tệp trace: {why}."))?;
    }
    println!(
        "Gói MORPH ONE nguyên vẹn: {} • {} • {}",
        m.project, m.revision, m.revision_name
    );
    println!("  Mã nội dung    {}", m.content_hash);
    println!(
        "  Kernel         springrep {} {}, theo gói",
        m.kernel_version, m.kernel_source
    );
    let of = s.of.as_ref().map_or(String::new(), |of| {
        format!(
            ", theo gói là mẫu {} của {}: đã gửi số {}, trace {}",
            of.sample,
            of.source.label(),
            of.digit,
            &of.sha256[..16]
        )
    });
    println!("  Tư thế         mặt nạ {}{of}", s.mask);
    match (&s.of, trace) {
        (Some(_), Some(_)) => println!("                 Khớp tệp trace đi kèm."),
        (Some(_), None) => println!(
            "                 (gói không chứa trace, nên chữ số, số mẫu và nguồn chưa soát được: thêm\n                 \
             tệp trace vào cuối lệnh để soát)"
        ),
        (None, _) => {}
    }
    for (k, angle) in s.angles().iter().enumerate() {
        let on = if s.on(k) { "bật" } else { "tắt" };
        println!(
            "  Thanh {:<8} {angle:>6}°  {on}",
            morph_one::spec::SEGMENTS[k]
        );
    }
    for c in m.checks.as_array().into_iter().flatten() {
        let word = |k: &str| c[k].as_str().unwrap_or_default().to_string();
        println!("  {}: {}", word("title"), word("covers"));
    }
    for (holds, r) in &o.read_back {
        println!(
            "  STEP {holds:<10} {} khối, lệch lớn nhất {:.1e} mm",
            r.solids, r.largest_deviation_mm
        );
    }
    for f in &m.files {
        println!("  {:<34} {:>8} byte  {}", f.path, f.bytes, &f.sha256[..16]);
    }
    println!("  {}", m.statement);
    Ok(())
}

/// The value at `q` of `v`, sorted: the nearest rank.
fn rank(v: &mut [f64], q: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v[((q * v.len() as f64).ceil() as usize).clamp(1, v.len()) - 1]
}

fn processor() -> String {
    let info = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    info.lines()
        .find(|l| l.starts_with("model name"))
        .and_then(|l| l.split(':').nth(1))
        .map_or_else(|| "không rõ bộ xử lý".into(), |s| s.trim().to_string())
}

/// Times the review, the build and the package over `n` plates that differ, so that nothing kept
/// from one helps the next.
pub fn bench(n: usize) -> Result<(), String> {
    if n == 0 {
        return Err("cần ít nhất một mẫu".into());
    }
    let ctx = Ctx::new();
    let (mut review, mut solid, mut whole, mut pack) = (vec![], vec![], vec![], vec![]);
    for k in 0..n {
        let mut p = Project::sample();
        let s = &mut p.draft.spec;
        s.plate.width += (k % 40) as f64 * 0.5;
        s.b.pitch_x = 50.0 + (k % 17) as f64 * 0.25;
        s.b.center_y = (k % 5) as f64 * 0.1;
        let base = p.as_baseline(Some("R1"));
        let t = Instant::now();
        let e = evaluate(&p.draft.spec, &p.draft.locks, base.as_ref());
        review.push(t.elapsed().as_secs_f64() * 1e3);
        if !e.passes() {
            return Err(format!("mẫu {k} không đạt: {}", e.headline.lead));
        }
        let t = Instant::now();
        let b = build(&Springrep, &ctx, &p.draft.spec, "bench").map_err(|e| e.to_string())?;
        whole.push(t.elapsed().as_secs_f64() * 1e3);
        solid.push(b.timings.solid_ms + b.timings.verify_ms);
        p.save_revision("mẫu")?;
        let t = Instant::now();
        package(&Springrep, &ctx, &p, "R2", "bench").map_err(|e| e.to_string())?;
        pack.push(t.elapsed().as_secs_f64() * 1e3);
    }
    println!(
        "{n} mẫu • {} • {} luồng • {} {} • bản {}",
        processor(),
        std::thread::available_parallelism().map_or(1, |n| n.get()),
        std::env::consts::OS,
        std::env::consts::ARCH,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
    println!("{:<44} {:>9} {:>9} {:>9}", "", "p50 ms", "p95 ms", "max ms");
    for (what, v) in [
        ("Soát bằng công thức", &mut review),
        ("Dựng và kiểm khối", &mut solid),
        ("Dựng, STEP, đọc lại, lưới hiển thị", &mut whole),
        ("Đóng gói ZIP, gồm dựng và mở kiểm lại", &mut pack),
    ] {
        println!(
            "{what:<44} {:>9.3} {:>9.3} {:>9.3}",
            rank(v, 0.5),
            rank(v, 0.95),
            rank(v, 1.0)
        );
    }
    Ok(())
}
