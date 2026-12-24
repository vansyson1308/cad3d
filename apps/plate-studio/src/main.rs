//! The program: the workbench in a browser, and the same work from a terminal.

#![forbid(unsafe_code)]

mod terminal;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use plate_studio::place::{Host, Shut, default_dir, owner, url};

const HELP: &str = "\
Plate Studio: soát hình học danh nghĩa của tấm chuyển gá, chạy trên máy này.

  plate-studio [--port N] [--data-dir THƯ_MỤC] [--no-open] [--web THƯ_MỤC]
      Mở bàn làm việc trong trình duyệt. --web đọc giao diện từ đĩa khi đang sửa nó.
  plate-studio demo [THƯ_MỤC]
      Chạy kịch bản mẫu bằng kernel thật, ghi gói R2 và báo cáo lỗi vào thư mục.
  plate-studio verify GÓI.zip
      Mở một gói đã gửi: đối chiếu checksum, mã phiên bản, tọa độ, khối STEP và bản vẽ DXF.
  plate-studio bench [SỐ_MẪU]
      Đo thời gian soát, dựng và đóng gói trên máy này.
";

fn open_browser(url: &str) {
    let mut c = if cfg!(windows) {
        let mut c = Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(url);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    // The address is printed too, so a machine without a browser loses nothing.
    let _ = c.spawn();
}

struct Options {
    port: Option<u16>,
    dir: PathBuf,
    open: bool,
    web: Option<PathBuf>,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        port: None,
        dir: default_dir(),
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
            "--data-dir" => o.dir = PathBuf::from(value()?),
            "--web" => o.web = Some(PathBuf::from(value()?)),
            "--no-open" => o.open = false,
            _ => return Err(format!("không hiểu “{a}”")),
        }
    }
    Ok(o)
}

fn workbench(o: &Options) -> Result<(), String> {
    let here = |port: u16| {
        let url = url(port);
        if o.open {
            open_browser(&url);
        }
        url
    };
    match Host::open(&o.dir, o.port, o.web.clone()) {
        Ok(host) => {
            println!("Plate Studio đang chạy tại {}", here(host.port()));
            println!("Dữ liệu ở {}. Nhấn Ctrl+C để dừng.", o.dir.display());
            host.wait();
            Ok(())
        }
        // It is already running here: show that one.
        Err(Shut::Taken) => match owner(&o.dir)? {
            Some(port) => {
                println!("Plate Studio đã chạy sẵn tại {}", here(port));
                Ok(())
            }
            None => Err(format!(
                "thư mục {} đang được một chương trình khác dùng",
                o.dir.display()
            )),
        },
        Err(Shut::Failed(why)) => Err(why),
    }
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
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
            Some(p) => terminal::verify(Path::new(p)),
            None => Err("cần đường dẫn tới gói .zip".into()),
        },
        Some("bench") => {
            let n = args.get(1).map_or(Ok(200), |s| s.parse());
            terminal::bench(n.map_err(|_| "số mẫu không hợp lệ")?)
        }
        _ => workbench(&options(args)?),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Lỗi: {e}\n\n{HELP}");
            ExitCode::FAILURE
        }
    }
}
