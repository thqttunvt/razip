mod archive;
mod classify;
mod process;
mod tools;

use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use tools::Tools;

#[derive(Parser)]
#[command(
    name = "gonnhe",
    version,
    about = "Bỏ file vào thư mục input/ -> tự phân loại, nén nhẹ nhất, rồi gửi đi nhanh"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Args, Clone)]
struct PackArgs {
    /// Thư mục cần nén
    #[arg(short, long, default_value = "input")]
    input: PathBuf,
    /// Nơi lưu file .gonnhe
    #[arg(short, long, default_value = "output")]
    output: PathBuf,
    /// Giữ nguyên 100% chất lượng ảnh/video/âm thanh (nhẹ ít hơn)
    #[arg(long)]
    lossless: bool,
    /// Mức nén zstd cho code/tài liệu (1-22, càng cao càng nhẹ nhưng chậm)
    #[arg(long, default_value_t = 19)]
    level: i32,
    /// Nén xong thì gửi luôn bằng croc
    #[arg(long)]
    send: bool,
}

#[derive(Subcommand)]
enum Cmd {
    /// Nén một lần
    Pack(PackArgs),
    /// Theo dõi thư mục: có file mới bỏ vào là tự nén
    Watch {
        #[command(flatten)]
        pack: PackArgs,
        /// Số giây giữa mỗi lần kiểm tra
        #[arg(long, default_value_t = 3)]
        interval: u64,
    },
    /// Giải nén file .gonnhe
    Unpack {
        /// Bỏ trống = lấy file .gonnhe mới nhất trong output/
        file: Option<PathBuf>,
        #[arg(short, long, default_value = "restored")]
        to: PathBuf,
    },
    /// Xem trong file .gonnhe có gì
    Info {
        /// Bỏ trống = file mới nhất trong output/
        file: Option<PathBuf>,
    },
    /// Gửi file qua croc (người nhận gõ: croc <mã>)
    Send {
        /// Bỏ trống = file mới nhất trong output/
        file: Option<PathBuf>,
    },
    /// Xem máy đang có những công cụ nén nào
    Tools,
}

fn main() {
    if let Err(e) = real_main() {
        eprintln!("Lỗi: {e:#}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<()> {
    let cli = Cli::parse();
    let tools = Tools::detect();
    match cli.cmd {
        Cmd::Pack(a) => {
            let out = do_pack(&a, &tools)?;
            if a.send {
                send(&out, &tools)?;
            }
        }
        Cmd::Watch { pack, interval } => watch(&pack, interval, &tools)?,
        Cmd::Unpack { file, to } => archive::unpack(&pick(file)?, &to, &tools)?,
        Cmd::Info { file } => archive::info(&pick(file)?)?,
        Cmd::Send { file } => send(&pick(file)?, &tools)?,
        Cmd::Tools => tools.print(),
    }
    Ok(())
}

/// Không chỉ định file thì lấy file .gonnhe mới nhất trong output/
fn pick(file: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(f) = file {
        return Ok(f);
    }
    let newest = std::fs::read_dir("output")
        .map_err(|_| anyhow::anyhow!("không thấy thư mục output/ — hãy chỉ rõ file .gonnhe"))?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "gonnhe"))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
    match newest {
        Some(e) => {
            println!("Dùng file mới nhất: {}", e.path().display());
            Ok(e.path())
        }
        None => anyhow::bail!("output/ chưa có file .gonnhe nào — chạy `gonnhe pack` trước"),
    }
}

fn do_pack(a: &PackArgs, tools: &Tools) -> Result<PathBuf> {
    archive::pack(
        &a.input,
        &a.output,
        &archive::PackOpts {
            lossless: a.lossless,
            level: a.level.clamp(1, 22),
        },
        tools,
    )
}

fn send(file: &Path, tools: &Tools) -> Result<()> {
    if !tools.croc {
        anyhow::bail!(
            "chưa cài croc. Cài tại https://github.com/schollz/croc/releases (Windows: scoop install croc / winget install schollz.croc)"
        );
    }
    println!(
        "Đang gửi {} — đưa mã bên dưới cho người nhận:",
        file.display()
    );
    let st = Command::new("croc").arg("send").arg(file).status()?;
    if !st.success() {
        anyhow::bail!("croc gửi thất bại");
    }
    Ok(())
}

type Snapshot = BTreeMap<String, (u64, Option<SystemTime>)>;

fn snapshot(dir: &Path) -> Snapshot {
    archive::list_files(dir)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(abs, rel)| {
            let m = std::fs::metadata(&abs).ok()?;
            Some((rel, (m.len(), m.modified().ok())))
        })
        .collect()
}

/// Chờ thư mục "đứng yên" (không đổi giữa 2 lần kiểm tra = đã chép xong) rồi mới nén.
fn watch(a: &PackArgs, interval: u64, tools: &Tools) -> Result<()> {
    std::fs::create_dir_all(&a.input)?;
    println!(
        "Đang theo dõi {} — bỏ file vào là tự nén. Ctrl+C để dừng.",
        a.input.display()
    );
    let mut prev = Snapshot::new();
    // Rỗng lúc đầu: nếu thư mục có sẵn file thì vẫn nén lần đầu
    let mut last_packed = Snapshot::new();
    loop {
        let now = snapshot(&a.input);
        if !now.is_empty() && now == prev && now != last_packed {
            match do_pack(a, tools) {
                Ok(out) => {
                    if a.send {
                        if let Err(e) = send(&out, tools) {
                            eprintln!("Lỗi gửi: {e:#}");
                        }
                    }
                }
                Err(e) => eprintln!("Lỗi nén: {e:#}"),
            }
            last_packed = now.clone();
            println!("\nĐang theo dõi tiếp...");
        }
        prev = now;
        std::thread::sleep(Duration::from_secs(interval.max(1)));
    }
}
