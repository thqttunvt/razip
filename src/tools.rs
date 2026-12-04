//! Phát hiện các công cụ ngoài (ffmpeg, cjxl, qpdf, croc...) và chạy chúng.

use anyhow::{bail, Result};
use std::ffi::OsStr;
use std::process::{Command, Stdio};

#[derive(Clone, Debug, Default)]
pub struct Tools {
    pub ffmpeg: bool,
    /// Bộ mã hoá video tốt nhất có sẵn: libsvtav1 > libx265 > libx264
    pub video_encoder: Option<&'static str>,
    /// ffmpeg có libaom-av1 để làm ảnh AVIF
    pub avif: bool,
    /// ffmpeg có libopus để nén âm thanh
    pub opus: bool,
    pub cjxl: bool,
    pub djxl: bool,
    pub qpdf: bool,
    pub croc: bool,
}

fn exists(cmd: &str, arg: &str) -> bool {
    Command::new(cmd)
        .arg(arg)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

impl Tools {
    pub fn detect() -> Self {
        let mut t = Tools {
            ffmpeg: exists("ffmpeg", "-version"),
            cjxl: exists("cjxl", "--version"),
            djxl: exists("djxl", "--version"),
            qpdf: exists("qpdf", "--version"),
            croc: exists("croc", "--version"),
            ..Default::default()
        };
        if t.ffmpeg {
            if let Ok(o) = Command::new("ffmpeg")
                .args(["-hide_banner", "-encoders"])
                .output()
            {
                let s = String::from_utf8_lossy(&o.stdout);
                t.video_encoder = ["libsvtav1", "libx265", "libx264"]
                    .into_iter()
                    .find(|e| s.contains(&format!(" {e} ")));
                t.avif = s.contains(" libaom-av1 ");
                t.opus = s.contains(" libopus ");
            }
        }
        t
    }

    pub fn print(&self) {
        let yn = |b: bool| if b { "có" } else { "KHÔNG" };
        println!("Công cụ phát hiện được:");
        println!("  ffmpeg        : {}", yn(self.ffmpeg));
        println!(
            "  mã hoá video  : {}",
            self.video_encoder.unwrap_or("KHÔNG (video giữ nguyên)")
        );
        println!("  ảnh AVIF      : {}", yn(self.avif));
        println!("  âm thanh Opus : {}", yn(self.opus));
        println!(
            "  cjxl / djxl   : {} / {}  (nén JPG không mất dữ liệu)",
            yn(self.cjxl),
            yn(self.djxl)
        );
        println!("  qpdf          : {}  (tối ưu PDF)", yn(self.qpdf));
        println!("  croc          : {}  (gửi file)", yn(self.croc));
    }
}

/// Chạy lệnh, báo lỗi kèm dòng cuối của stderr nếu thất bại.
pub fn run<I, S>(cmd: &str, args: I) -> Result<()>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let out = Command::new(cmd).args(args).stdin(Stdio::null()).output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let last = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        bail!("{cmd} lỗi: {last}");
    }
    Ok(())
}
