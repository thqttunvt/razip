//! Đóng gói / giải nén file .gonnhe
//!
//! Cấu trúc file .gonnhe (là một file tar không nén):
//!   manifest.json    — danh sách file, cách nén, mã SHA-256 gốc
//!   solid.tar.zst    — code, chữ, tài liệu... nén chung bằng zstd (mạnh nhất)
//!   raw/000123       — ảnh, video, file đã nén sẵn (nén thêm vô ích nên để nguyên)

use crate::classify::{classify, Kind};
use crate::process::{office_restore, prepare, sha256_file, Ctx, Entry, Part, Prepared, Transform};
use crate::tools::{run, Tools};
use anyhow::{bail, Context, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read};
use std::path::{Component, Path, PathBuf};
use std::time::Instant;
use walkdir::WalkDir;

#[derive(Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub created: String,
    pub lossless: bool,
    pub entries: Vec<Entry>,
}

pub struct PackOpts {
    pub lossless: bool,
    pub level: i32,
}

/// Mô tả cách nén để in ra màn hình
pub fn how(e: &Entry) -> &'static str {
    if e.transform == Transform::None && e.part == Part::Solid {
        "nén chung zstd"
    } else {
        e.transform.label()
    }
}

pub fn human(n: u64) -> String {
    let f = n as f64;
    if f >= 1e9 {
        format!("{:.2} GB", f / 1e9)
    } else if f >= 1e6 {
        format!("{:.1} MB", f / 1e6)
    } else if f >= 1e3 {
        format!("{:.1} KB", f / 1e3)
    } else {
        format!("{n} B")
    }
}

/// Danh sách file trong thư mục (bỏ qua .gitkeep), kèm đường dẫn tương đối dạng a/b/c.
pub fn list_files(input: &Path) -> Result<Vec<(PathBuf, String)>> {
    let mut v = Vec::new();
    for e in WalkDir::new(input).follow_links(false) {
        let e = e?;
        if !e.file_type().is_file() || e.file_name() == ".gitkeep" {
            continue;
        }
        let rel = e.path().strip_prefix(input)?;
        let rel = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        v.push((e.path().to_path_buf(), rel));
    }
    v.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(v)
}

pub fn pack(input: &Path, out_dir: &Path, o: &PackOpts, tools: &Tools) -> Result<PathBuf> {
    let start = Instant::now();
    let files = list_files(input)?;
    if files.is_empty() {
        bail!("thư mục {} đang trống", input.display());
    }
    fs::create_dir_all(out_dir)?;
    let work = tempfile::Builder::new()
        .prefix(".gonnhe-tmp-")
        .tempdir_in(out_dir)?;
    let ctx = Ctx {
        tools,
        work: work.path(),
        lossless: o.lossless,
    };

    println!(
        "Đang nén {} file từ {} (chế độ: {})",
        files.len(),
        input.display(),
        if o.lossless {
            "giữ nguyên chất lượng"
        } else {
            "nhẹ nhất"
        }
    );

    // Video tự dùng nhiều luồng trong ffmpeg -> xử lý lần lượt; các file khác chạy song song.
    let (videos, others): (Vec<_>, Vec<_>) = files
        .iter()
        .enumerate()
        .partition(|(_, (abs, _))| classify(abs) == Kind::Video);

    let show = |p: &Prepared| {
        let e = &p.entry;
        // Code/chữ thường rất nhiều file -> chỉ hiện trong bảng tổng kết
        if matches!(e.kind, Kind::Text | Kind::Binary) {
            return;
        }
        println!(
            "  [{:<8}] {}  {} -> {}  ({})",
            e.kind.label(),
            e.path,
            human(e.orig_size),
            human(e.out_size),
            how(e)
        );
    };

    let mut prepared: Vec<Prepared> = others
        .par_iter()
        .map(|(i, (abs, rel))| {
            let p = prepare(*i, abs, rel, &ctx).with_context(|| rel.clone())?;
            show(&p);
            Ok(p)
        })
        .collect::<Result<_>>()?;
    for (i, (abs, rel)) in videos {
        if !o.lossless && tools.video_encoder.is_some() {
            println!("  [video   ] {rel}  đang mã hoá lại (file lớn sẽ mất vài phút)...");
        }
        let p = prepare(i, abs, rel, &ctx).with_context(|| rel.clone())?;
        show(&p);
        prepared.push(p);
    }
    prepared.sort_by(|a, b| a.entry.stored.cmp(&b.entry.stored));

    // --- Phần solid: nén chung bằng zstd. Xếp theo đuôi file để các file giống nhau nằm cạnh nhau.
    let mut solids: Vec<&Prepared> = prepared
        .iter()
        .filter(|p| p.entry.part == Part::Solid)
        .collect();
    solids.sort_by_key(|p| {
        let ext = p
            .entry
            .path
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        (ext, p.entry.path.clone())
    });
    let solid_path = work.path().join("solid.tar.zst");
    if !solids.is_empty() {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1);
        let mut enc = zstd::Encoder::new(BufWriter::new(File::create(&solid_path)?), o.level)?;
        enc.multithread(threads)?;
        enc.long_distance_matching(true)?;
        enc.window_log(27)?;
        let mut tb = tar::Builder::new(enc);
        for p in &solids {
            tb.append_path_with_name(&p.src, &p.entry.stored)?;
        }
        tb.into_inner()?.finish()?;
    }

    // --- File .gonnhe cuối cùng
    let base = input
        .canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "goi".into());
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let out_path = out_dir.join(format!("{base}-{stamp}.gonnhe"));

    let manifest = Manifest {
        format: 1,
        created: chrono::Local::now().to_rfc3339(),
        lossless: o.lossless,
        entries: prepared.iter().map(|p| p.entry.clone()).collect(),
    };
    let mjson = serde_json::to_vec(&manifest)?;

    let partial = out_path.with_extension("gonnhe.part");
    {
        let mut tb = tar::Builder::new(BufWriter::new(File::create(&partial)?));
        let mut h = tar::Header::new_gnu();
        h.set_size(mjson.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        tb.append_data(&mut h, "manifest.json", mjson.as_slice())?;
        if !solids.is_empty() {
            tb.append_path_with_name(&solid_path, "solid.tar.zst")?;
        }
        for p in prepared.iter().filter(|p| p.entry.part == Part::Raw) {
            tb.append_path_with_name(&p.src, format!("raw/{}", p.entry.stored))?;
        }
        tb.into_inner()?
            .into_inner()
            .map_err(|e| e.into_error())?
            .sync_all()?;
    }
    fs::rename(&partial, &out_path)?;

    let orig: u64 = manifest.entries.iter().map(|e| e.orig_size).sum();
    let packed = fs::metadata(&out_path)?.len();
    let mut by_kind: std::collections::BTreeMap<&str, (usize, u64)> = Default::default();
    for e in &manifest.entries {
        let k = by_kind.entry(e.kind.label()).or_default();
        k.0 += 1;
        k.1 += e.orig_size;
    }
    println!();
    println!("Theo loại:");
    for (k, (n, sz)) in &by_kind {
        println!("  {k:<9} {n:>6} file  {:>10}", human(*sz));
    }
    println!();
    println!(
        "Xong trong {:.1}s: {}",
        start.elapsed().as_secs_f64(),
        out_path.display()
    );
    println!(
        "  {} -> {}  (còn {:.1}%, giảm {})",
        human(orig),
        human(packed),
        packed as f64 * 100.0 / orig.max(1) as f64,
        human(orig.saturating_sub(packed))
    );
    Ok(out_path)
}

fn read_manifest_from<R: Read>(ar: &mut tar::Archive<R>) -> Result<Manifest> {
    for e in ar.entries()? {
        let mut e = e?;
        if e.path()?.as_ref() == Path::new("manifest.json") {
            let mut s = String::new();
            e.read_to_string(&mut s)?;
            return Ok(serde_json::from_str(&s)?);
        }
    }
    bail!("không phải file .gonnhe (thiếu manifest.json)")
}

/// Chỉ chấp nhận đường dẫn tương đối "sạch" (không có .., không tuyệt đối).
fn safe_rel(p: &str) -> Result<PathBuf> {
    let path = Path::new(p);
    if p.is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_))) {
        bail!("đường dẫn không an toàn trong gói: {p}");
    }
    Ok(path.to_path_buf())
}

pub fn info(file: &Path) -> Result<()> {
    let m = read_manifest_from(&mut tar::Archive::new(BufReader::new(File::open(file)?)))?;
    let orig: u64 = m.entries.iter().map(|e| e.orig_size).sum();
    println!(
        "{}  —  {} file, tạo lúc {}",
        file.display(),
        m.entries.len(),
        m.created
    );
    for e in &m.entries {
        println!(
            "  [{:<8}] {}  {} -> {}  ({}){}",
            e.kind.label(),
            e.restore_path,
            human(e.orig_size),
            human(e.out_size),
            how(e),
            if e.restore_path != e.path {
                format!("  [gốc: {}]", e.path)
            } else {
                String::new()
            }
        );
    }
    println!(
        "Tổng gốc {}  ->  gói {}",
        human(orig),
        human(fs::metadata(file)?.len())
    );
    Ok(())
}

pub fn unpack(file: &Path, to: &Path, tools: &Tools) -> Result<()> {
    let start = Instant::now();
    fs::create_dir_all(to)?;
    let work = tempfile::Builder::new()
        .prefix(".gonnhe-tmp-")
        .tempdir_in(to)?;
    let w = work.path();
    fs::create_dir_all(w.join("raw"))?;

    // 1) Bung lớp ngoài (chỉ nhận đúng các tên mình tạo ra)
    let mut ar = tar::Archive::new(BufReader::new(File::open(file)?));
    for e in ar.entries()? {
        let mut e = e?;
        let name = e.path()?.to_string_lossy().into_owned();
        let ok = name == "manifest.json"
            || name == "solid.tar.zst"
            || name
                .strip_prefix("raw/")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
        if !ok {
            bail!("mục lạ trong gói: {name}");
        }
        e.unpack(w.join(&name))?;
    }
    let m: Manifest = serde_json::from_slice(&fs::read(w.join("manifest.json"))?)?;

    // 2) Bung phần solid
    let solid = w.join("solid.tar.zst");
    if solid.exists() {
        let mut dec = zstd::Decoder::new(File::open(&solid)?)?;
        dec.window_log_max(31)?;
        tar::Archive::new(dec).unpack(w.join("solid"))?;
    }

    // 3) Trả từng file về đúng chỗ
    let mut bad = 0;
    for e in &m.entries {
        if !e.stored.bytes().all(|b| b.is_ascii_digit()) {
            bail!("tên lưu trữ không hợp lệ: {}", e.stored);
        }
        let src = match e.part {
            Part::Solid => w.join("solid").join(&e.stored),
            Part::Raw => w.join("raw").join(&e.stored),
        };
        let dest = to.join(safe_rel(&e.restore_path)?);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        match e.transform {
            Transform::Jxl => {
                if !tools.djxl {
                    bail!("cần cài djxl (gói libjxl) để giải nén ảnh JPG: {}", e.path);
                }
                run(
                    "djxl",
                    [src.as_os_str(), dest.as_os_str(), "--quiet".as_ref()],
                )?;
            }
            Transform::OfficeStored => office_restore(&src, &dest)?,
            _ => {
                if fs::rename(&src, &dest).is_err() {
                    fs::copy(&src, &dest)?;
                }
            }
        }
        if e.exact && sha256_file(&dest)? != e.sha256 {
            eprintln!("  ! sai mã kiểm tra: {}", e.restore_path);
            bad += 1;
        }
    }
    println!(
        "Đã giải nén {} file vào {} trong {:.1}s{}",
        m.entries.len(),
        to.display(),
        start.elapsed().as_secs_f64(),
        if bad == 0 {
            String::from(" — kiểm tra SHA-256 OK")
        } else {
            format!(" — {bad} file lỗi kiểm tra!")
        }
    );
    let changed: Vec<_> = m
        .entries
        .iter()
        .filter(|e| e.restore_path != e.path)
        .collect();
    if !changed.is_empty() {
        println!(
            "  Lưu ý: {} file đã đổi định dạng để nhẹ hơn (vd. {} -> {})",
            changed.len(),
            changed[0].path,
            changed[0].restore_path
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nén rồi giải nén: code/chữ phải giống hệt từng byte, docx phải mở lại được.
    #[test]
    fn nen_roi_giai_nen_giong_het() -> Result<()> {
        let root = tempfile::tempdir()?;
        let input = root.path().join("input");
        fs::create_dir_all(input.join("thu_muc/con"))?;
        fs::write(input.join("a.txt"), "xin chào ".repeat(10_000))?;
        fs::write(
            input.join("thu_muc/con/b.rs"),
            "fn main() { println!(\"hi\"); }\n".repeat(500),
        )?;
        fs::write(
            input.join("du_lieu.bin"),
            (0..50_000u32)
                .map(|i| (i * 7 % 251) as u8)
                .collect::<Vec<_>>(),
        )?;
        {
            use std::io::Write;
            let mut z = zip::ZipWriter::new(File::create(input.join("tai_lieu.docx"))?);
            z.start_file(
                "word/document.xml",
                zip::write::SimpleFileOptions::default(),
            )?;
            z.write_all("<w:p>nội dung</w:p>".repeat(2000).as_bytes())?;
            z.finish()?;
        }

        let tools = Tools::default(); // không cần ffmpeg cho test này
        let out = pack(
            &input,
            &root.path().join("output"),
            &PackOpts {
                lossless: true,
                level: 3,
            },
            &tools,
        )?;
        assert!(fs::metadata(&out)?.len() < 200_000);

        let restored = root.path().join("restored");
        unpack(&out, &restored, &tools)?;
        for f in ["a.txt", "thu_muc/con/b.rs", "du_lieu.bin"] {
            assert_eq!(
                fs::read(input.join(f))?,
                fs::read(restored.join(f))?,
                "{f} khác bản gốc"
            );
        }
        let mut z = zip::ZipArchive::new(File::open(restored.join("tai_lieu.docx"))?)?;
        let mut s = String::new();
        z.by_name("word/document.xml")?.read_to_string(&mut s)?;
        assert!(s.starts_with("<w:p>nội dung"));
        Ok(())
    }

    #[test]
    fn chan_duong_dan_nguy_hiem() {
        assert!(safe_rel("../x").is_err());
        assert!(safe_rel("/etc/passwd").is_err());
        assert!(safe_rel("a/../../b").is_err());
        assert!(safe_rel("").is_err());
        assert!(safe_rel("a/b/c.txt").is_ok());
    }
}
