//! Xử lý từng file theo loại: chọn cách nén nhẹ nhất có thể.

use crate::classify::{classify, Kind};
use crate::tools::{run, Tools};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Transform {
    /// Giữ nguyên byte
    None,
    /// JPG -> JPEG XL không mất dữ liệu (giải nén ra đúng file JPG gốc)
    Jxl,
    /// PNG tối ưu lại bằng oxipng (không mất điểm ảnh nào)
    PngOpt,
    /// Ảnh -> AVIF (có mất chút chất lượng)
    Avif,
    /// Video mã hoá lại AV1/H.265 (có mất chút chất lượng)
    Video,
    /// Âm thanh -> Opus (có mất chút chất lượng)
    Opus,
    /// docx/xlsx/pptx: bung lớp nén bên trong để nén chung cho mạnh hơn
    OfficeStored,
    /// PDF tối ưu bằng qpdf (không mất dữ liệu)
    PdfOpt,
}

impl Transform {
    pub fn label(self) -> &'static str {
        match self {
            Transform::None => "giữ nguyên",
            Transform::Jxl => "JPEG XL (không mất)",
            Transform::PngOpt => "PNG tối ưu (không mất)",
            Transform::Avif => "AVIF",
            Transform::Video => "video mã hoá lại",
            Transform::Opus => "Opus",
            Transform::OfficeStored => "office bung nén",
            Transform::PdfOpt => "PDF tối ưu (không mất)",
        }
    }
}

/// Phần nào trong gói: Solid = nén zstd chung, Raw = để nguyên (đã nén sẵn)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Part {
    Solid,
    Raw,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    /// Đường dẫn gốc (dùng dấu /)
    pub path: String,
    /// Đường dẫn khi giải nén (đổi đuôi nếu đã đổi định dạng)
    pub restore_path: String,
    pub kind: Kind,
    pub transform: Transform,
    pub part: Part,
    /// Tên bên trong gói
    pub stored: String,
    pub orig_size: u64,
    pub out_size: u64,
    pub sha256: String,
    /// true nếu giải nén ra đúng từng byte như gốc
    pub exact: bool,
}

pub struct Prepared {
    pub entry: Entry,
    /// File thực sự đưa vào gói
    pub src: PathBuf,
}

pub struct Ctx<'a> {
    pub tools: &'a Tools,
    pub work: &'a Path,
    pub lossless: bool,
}

pub fn sha256_file(p: &Path) -> Result<String> {
    let mut h = Sha256::new();
    io::copy(&mut File::open(p)?, &mut h)?;
    Ok(hex::encode(h.finalize()))
}

fn with_ext(rel: &str, ext: &str) -> String {
    match rel.rfind('.') {
        Some(i) if !rel[i..].contains('/') => format!("{}.{}", &rel[..i], ext),
        _ => format!("{rel}.{ext}"),
    }
}

fn default_part(kind: Kind) -> Part {
    match kind {
        Kind::Video | Kind::Jpeg | Kind::Png | Kind::Compressed => Part::Raw,
        _ => Part::Solid,
    }
}

fn part_for(t: Transform) -> Part {
    match t {
        Transform::OfficeStored | Transform::PdfOpt => Part::Solid,
        _ => Part::Raw,
    }
}

/// Kết quả thử nén: (cách nén, file kết quả, đuôi mới nếu đổi định dạng)
type Attempt = (Transform, PathBuf, Option<&'static str>);

pub fn prepare(id: usize, abs: &Path, rel: &str, ctx: &Ctx) -> Result<Prepared> {
    let kind = classify(abs);
    let orig_size = fs::metadata(abs)?.len();
    let sha256 = sha256_file(abs)?;
    let tmp = ctx.work.join(format!("w{id:06}"));

    let attempt = try_transform(kind, abs, &tmp, ctx);
    let chosen = match attempt {
        Ok(Some((t, p, ext))) => {
            let size = fs::metadata(&p)?.len();
            // Office bung nén luôn to hơn, nhưng nén chung sẽ nhỏ hơn nhiều -> luôn nhận
            if t == Transform::OfficeStored || size < orig_size {
                Some((t, p, ext))
            } else {
                let _ = fs::remove_file(&p);
                None
            }
        }
        Ok(None) => None,
        Err(e) => {
            eprintln!("  ! {rel}: {e} -> giữ nguyên");
            None
        }
    };

    let (transform, src, restore_path) = match chosen {
        Some((t, p, ext)) => (
            t,
            p,
            ext.map(|e| with_ext(rel, e))
                .unwrap_or_else(|| rel.to_string()),
        ),
        None => (Transform::None, abs.to_path_buf(), rel.to_string()),
    };
    let part = if transform == Transform::None {
        default_part(kind)
    } else {
        part_for(transform)
    };
    let out_size = fs::metadata(&src)?.len();
    Ok(Prepared {
        entry: Entry {
            path: rel.to_string(),
            restore_path,
            kind,
            transform,
            part,
            stored: format!("{id:06}"),
            orig_size,
            out_size,
            sha256,
            exact: matches!(transform, Transform::None | Transform::Jxl),
        },
        src,
    })
}

fn try_transform(kind: Kind, abs: &Path, tmp: &Path, ctx: &Ctx) -> Result<Option<Attempt>> {
    let t = ctx.tools;
    let lossy = !ctx.lossless;
    Ok(match kind {
        Kind::Jpeg if lossy && t.avif => Some(to_avif(abs, tmp)?),
        Kind::Jpeg if t.cjxl => {
            let out = tmp.with_extension("jxl");
            run(
                "cjxl",
                [
                    abs.as_os_str(),
                    out.as_os_str(),
                    "--lossless_jpeg=1".as_ref(),
                    "--quiet".as_ref(),
                ],
            )?;
            Some((Transform::Jxl, out, None))
        }
        Kind::Png => {
            // Ảnh trong suốt không làm AVIF được -> tối ưu PNG không mất dữ liệu
            if lossy && t.avif {
                match to_avif(abs, tmp) {
                    Ok(a) => return Ok(Some(a)),
                    Err(_) => {}
                }
            }
            Some(png_opt(abs, tmp)?)
        }
        Kind::Bitmap if lossy && t.avif => Some(to_avif(abs, tmp)?),
        Kind::Video if lossy => match t.video_encoder {
            Some(enc) => Some(video(abs, tmp, enc)?),
            None => None,
        },
        Kind::AudioLossless if lossy && t.opus => {
            let out = tmp.with_extension("opus");
            run(
                "ffmpeg",
                ffargs(abs, &out, &["-vn", "-c:a", "libopus", "-b:a", "128k"]),
            )?;
            Some((Transform::Opus, out, Some("opus")))
        }
        Kind::Office => {
            let out = tmp.with_extension("zip");
            office_store(abs, &out)?;
            Some((Transform::OfficeStored, out, None))
        }
        Kind::Pdf if t.qpdf => {
            let out = tmp.with_extension("pdf");
            run(
                "qpdf",
                [
                    "--object-streams=generate".as_ref(),
                    "--recompress-flate".as_ref(),
                    "--compression-level=9".as_ref(),
                    abs.as_os_str(),
                    out.as_os_str(),
                ],
            )?;
            Some((Transform::PdfOpt, out, None))
        }
        _ => None,
    })
}

fn ffargs(input: &Path, output: &Path, mid: &[&str]) -> Vec<std::ffi::OsString> {
    let mut v: Vec<std::ffi::OsString> = vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        input.into(),
    ];
    v.extend(mid.iter().map(|s| (*s).into()));
    v.push(output.into());
    v
}

/// Ảnh -> AVIF. Xoay ảnh theo EXIF trước khi nén. Ảnh có vùng trong suốt thì báo lỗi.
fn to_avif(abs: &Path, tmp: &Path) -> Result<Attempt> {
    use image::{DynamicImage, ImageDecoder, ImageReader};
    let mut dec = ImageReader::open(abs)?
        .with_guessed_format()?
        .into_decoder()?;
    let orient = dec.orientation()?;
    let mut img = DynamicImage::from_decoder(dec)?;
    img.apply_orientation(orient);
    if img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p[3] != 255) {
        bail!("ảnh có vùng trong suốt");
    }
    let png = tmp.with_extension("src.png");
    img.to_rgb8().save(&png)?;
    let out = tmp.with_extension("avif");
    let r = run(
        "ffmpeg",
        ffargs(
            &png,
            &out,
            &[
                "-frames:v",
                "1",
                "-c:v",
                "libaom-av1",
                "-still-picture",
                "1",
                "-crf",
                "30",
                "-cpu-used",
                "6",
                "-row-mt",
                "1",
                "-pix_fmt",
                "yuv420p",
            ],
        ),
    );
    let _ = fs::remove_file(&png);
    r?;
    Ok((Transform::Avif, out, Some("avif")))
}

fn png_opt(abs: &Path, tmp: &Path) -> Result<Attempt> {
    let data = fs::read(abs)?;
    let opts = oxipng::Options::from_preset(3);
    let out_data =
        oxipng::optimize_from_memory(&data, &opts).map_err(|e| anyhow!("oxipng: {e}"))?;
    let out = tmp.with_extension("png");
    fs::write(&out, out_data)?;
    Ok((Transform::PngOpt, out, None))
}

fn video(abs: &Path, tmp: &Path, enc: &str) -> Result<Attempt> {
    let out = tmp.with_extension("mp4");
    let vopts: &[&str] = match enc {
        "libsvtav1" => &["-c:v", "libsvtav1", "-preset", "8", "-crf", "35"],
        "libx265" => &[
            "-c:v", "libx265", "-preset", "medium", "-crf", "28", "-tag:v", "hvc1",
        ],
        _ => &["-c:v", "libx264", "-preset", "slow", "-crf", "26"],
    };
    let mut mid = vec!["-map", "0:v:0", "-map", "0:a?"];
    mid.extend_from_slice(vopts);
    mid.extend_from_slice(&[
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "128k",
        "-movflags",
        "+faststart",
    ]);
    run("ffmpeg", ffargs(abs, &out, &mid))?;
    Ok((Transform::Video, out, Some("mp4")))
}

/// Viết lại file office với các phần bên trong để "Stored" (không nén) — zstd nén chung sẽ tốt hơn.
fn office_store(src: &Path, dst: &Path) -> Result<()> {
    rezip(src, dst, zip::CompressionMethod::Stored)
}

/// Dựng lại file office bình thường (nén deflate) khi giải nén.
pub fn office_restore(src: &Path, dst: &Path) -> Result<()> {
    rezip(src, dst, zip::CompressionMethod::Deflated)
}

fn rezip(src: &Path, dst: &Path, method: zip::CompressionMethod) -> Result<()> {
    use zip::write::SimpleFileOptions;
    let mut za = zip::ZipArchive::new(File::open(src)?)?;
    let mut zw = zip::ZipWriter::new(File::create(dst)?);
    for i in 0..za.len() {
        let mut e = za.by_index(i)?;
        let name = e.name().to_string();
        // "mimetype" của file ODF bắt buộc không nén
        let m = if name == "mimetype" {
            zip::CompressionMethod::Stored
        } else {
            method
        };
        let opt = SimpleFileOptions::default()
            .compression_method(m)
            .large_file(e.size() > u32::MAX as u64);
        if e.is_dir() {
            zw.add_directory(name, opt)?;
        } else {
            zw.start_file(name, opt)?;
            io::copy(&mut e, &mut zw)?;
        }
    }
    zw.finish()?;
    Ok(())
}
