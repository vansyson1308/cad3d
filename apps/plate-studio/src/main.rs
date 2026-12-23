//! The program: the workbench in a browser, and the same work from a terminal.

#![forbid(unsafe_code)]

mod terminal;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::Arc;

use plate_studio::http::Door;
use plate_studio::kernel::Springrep;
use plate_studio::server::{App, serve};
use plate_studio::store::{RealDisk, Store};

const PORT: u16 = 7413;

const HELP: &str = "\
Plate Studio: soát hình học danh nghĩa của tấm chuyển gá, chạy trên máy này.

  plate-studio [--port N] [--data-dir THƯ_MỤC] [--no-open] [--web THƯ_MỤC]
      Mở bàn làm việc trong trình duyệt. --web đọc giao diện từ đĩa khi đang sửa nó.
  plate-studio demo [THƯ_MỤC]
      Chạy kịch bản mẫu bằng kernel thật, ghi gói R2 và báo cáo lỗi vào thư mục.
  plate-studio verify GÓI.zip
      Mở một gói đã gửi: đối chiếu checksum, mã phiên bản, tọa độ và khối STEP.
  plate-studio bench [SỐ_MẪU]
      Đo thời gian soát, dựng và đóng gói trên máy này.
";

/// Where projects are kept unless the user says otherwise.
fn default_dir() -> PathBuf {
    let var = |n: &str| {
        std::env::var_os(n)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
    };
    base.unwrap_or_else(|| PathBuf::from("."))
        .join("plate-studio")
}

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

/// The asked port, or the usual one and the next few where it is taken.
fn listen(port: Option<u16>) -> Result<Door, String> {
    let tries: Vec<u16> = port.map_or_else(|| (PORT..PORT + 10).collect(), |p| vec![p]);
    let mut why = String::new();
    for p in tries {
        match Door::open(p) {
            Ok(s) => return Ok(s),
            Err(e) => why = format!("không mở được cổng {p}: {e}"),
        }
    }
    Err(why)
}

fn workbench(o: &Options) -> Result<(), String> {
    let noted = o.dir.join("app.port");
    let store = match Store::open(&o.dir, Box::new(RealDisk)) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
            // It is already running here: show that one.
            let url = std::fs::read_to_string(&noted).unwrap_or_default();
            println!("{e}. Địa chỉ đang chạy: {url}");
            if o.open && url.starts_with("http://127.0.0.1:") {
                open_browser(url.trim());
            }
            return Ok(());
        }
        Err(e) => return Err(format!("không mở được thư mục {}: {e}", o.dir.display())),
    };
    let app = App::new(store, Arc::new(Springrep), o.web.clone());
    app.start().map_err(|e| e.to_string())?;
    let door = listen(o.port)?;
    let url = format!("http://127.0.0.1:{}/", door.port());
    let _ = std::fs::write(&noted, &url);
    println!("Plate Studio đang chạy tại {url}");
    println!("Dữ liệu ở {}. Nhấn Ctrl+C để dừng.", o.dir.display());
    if o.open {
        open_browser(&url);
    }
    serve(&app, &door);
    Ok(())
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
