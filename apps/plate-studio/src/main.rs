//! The program: the workbench in a browser, and the same work from a terminal.

#![forbid(unsafe_code)]

mod terminal;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use plate_studio::desk;
use plate_studio::place::{Found, Own, Shut, default_dir, find, url};

const HELP: &str = "\
Plate Studio: soát hình học danh nghĩa của tấm chuyển gá, chạy trên máy này.

  plate-studio [--port N] [--data-dir THƯ_MỤC] [--exports-dir THƯ_MỤC] [--no-open] [--web THƯ_MỤC]
      Mở bàn làm việc trong trình duyệt. Dự án nằm trong --data-dir, hồ sơ đã xuất nằm trong
      --exports-dir, không ghi thì là `exports` trong thư mục dữ liệu, như của cad3d-mcp.
      --web đọc giao diện từ đĩa khi đang sửa nó.
  plate-studio demo [THƯ_MỤC]
      Chạy kịch bản mẫu bằng kernel thật, ghi gói R2 và báo cáo lỗi vào thư mục.
  plate-studio verify GÓI.zip [TRACE.json] [--json]
      Mở một gói đã gửi: đối chiếu checksum, mã phiên bản, khối STEP, bản vẽ DXF, bảng lỗ, tờ
      soát và manifest với cùng một bộ số liệu. Gói MORPH ONE xuất từ một mẫu của trace chỉ soát
      được chữ số, số mẫu và nguồn khi có tệp trace đi kèm. Gói hành trình nguyên vẹn mà chưa
      chứng minh được cả hành trình thì mã thoát là 3.
      --json in một đối tượng cad3d.verify/v1 cho chương trình khác đọc, với mã thoát 0 là đạt, 1 là
      không đạt, 2 là không đọc được tệp, 3 là chưa đủ: gói nêu một trace mà không ai đưa.
  plate-studio bench [SỐ_MẪU]
      Đo thời gian soát, dựng và đóng gói trên máy này.
";

struct Options {
    port: Option<u16>,
    dir: PathBuf,
    exports: Option<PathBuf>,
    open: bool,
    web: Option<PathBuf>,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut dir = None;
    let mut o = Options {
        port: None,
        dir: PathBuf::new(),
        exports: None,
        open: true,
        web: None,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{a} thiếu giá trị"));
        match a.as_str() {
            "--port" => {
                let v = value()?;
                o.port = Some(v.parse().map_err(|_| format!("cổng “{v}” không hợp lệ"))?);
            }
            "--data-dir" => dir = Some(PathBuf::from(value()?)),
            "--exports-dir" => o.exports = Some(PathBuf::from(value()?)),
            "--web" => o.web = Some(PathBuf::from(value()?)),
            "--no-open" => o.open = false,
            _ => return Err(format!("không hiểu “{a}”")),
        }
    }
    // The page names these folders to a user who does not know where the program was started.
    let whole = |p: &Path| std::path::absolute(p).map_err(|e| format!("{}: {e}", p.display()));
    let usual = || {
        default_dir().map_err(|n| {
            format!("chưa biết để dự án ở đâu: biến {n} không có. Hãy thêm --data-dir THƯ_MỤC")
        })
    };
    o.dir = whole(&dir.map_or_else(usual, Ok)?)?;
    o.exports = o.exports.as_deref().map(whole).transpose()?;
    Ok(o)
}

fn workbench(o: &Options) -> Result<(), String> {
    let here = |port: u16| {
        let url = url(port);
        if o.open {
            desk::browser(&url);
        }
        url
    };
    let own = Own {
        port: o.port,
        web: o.web.clone(),
        exports: o.exports.clone(),
    };
    match find(&o.dir, &own) {
        Ok(Found::Here(host)) => {
            println!("Plate Studio đang chạy tại {}", here(host.port()));
            println!(
                "Dữ liệu ở {} (mã kho {}). Nhấn Ctrl+C để dừng.",
                o.dir.display(),
                host.place()
            );
            host.wait();
            Ok(())
        }
        // It is already running here: show that one.
        Ok(Found::There(port)) => {
            println!("Plate Studio đã chạy sẵn tại {}", here(port));
            Ok(())
        }
        Err(Shut::Taken) => Err(format!(
            "thư mục {} đang được một chương trình khác dùng",
            o.dir.display()
        )),
        Err(Shut::Failed(why)) => Err(why),
    }
}

/// The check of a package for another program: the exit code tells the verdict, see `verdict`.
fn verify_json(args: &[&str]) -> ExitCode {
    let (path, trace) = match args {
        [path] => (path, None),
        [path, trace] => (path, Some(Path::new(trace))),
        _ => {
            eprintln!("Lỗi: cần đường dẫn tới gói .zip, và nhiều nhất một tệp trace");
            return ExitCode::from(2);
        }
    };
    ExitCode::from(terminal::verify_json(Path::new(path), trace))
}

/// What the program ends with.
fn run(args: &[String]) -> Result<u8, String> {
    let done = match args.first().map(String::as_str) {
        Some("--help" | "-h" | "help") => {
            print!("{HELP}");
            Ok(())
        }
        Some("--version" | "-V") => {
            println!(
                "plate-studio {} (springrep {} {})",
                env!("CARGO_PKG_VERSION"),
                springrep::VERSION,
                springrep::SOURCE
            );
            Ok(())
        }
        Some("demo") => terminal::demo(Path::new(args.get(1).map_or("demo-out", |s| s))),
        Some("verify") => match args.get(1) {
            Some(p) => return terminal::verify(Path::new(p), args.get(2).map(Path::new)),
            None => Err("cần đường dẫn tới gói .zip".into()),
        },
        Some("bench") => {
            let n = args.get(1).map_or(Ok(200), |s| s.parse());
            terminal::bench(n.map_err(|_| "số mẫu không hợp lệ")?)
        }
        _ => workbench(&options(args)?),
    };
    done.map(|()| 0)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "verify") && args.iter().any(|a| a == "--json") {
        let rest = args[1..].iter().map(String::as_str);
        return verify_json(&rest.filter(|a| *a != "--json").collect::<Vec<_>>());
    }
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("Lỗi: {e}\n\n{HELP}");
            ExitCode::FAILURE
        }
    }
}
