//! Phân loại file theo đuôi (và nội dung nếu không rõ đuôi).

use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Code, văn bản, dữ liệu dạng chữ
    Text,
    Video,
    /// wav, flac, aiff...
    AudioLossless,
    Jpeg,
    Png,
    /// bmp, tif — ảnh chưa nén hoặc nén kém
    Bitmap,
    /// docx, xlsx, pptx, odt... (bên trong là zip)
    Office,
    Pdf,
    /// Đã nén sẵn: zip, rar, mp3, webp, heic... — không nén thêm được
    Compressed,
    /// Nhị phân khác
    Binary,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Text => "code/chữ",
            Kind::Video => "video",
            Kind::AudioLossless => "âm thanh",
            Kind::Jpeg | Kind::Png | Kind::Bitmap => "ảnh",
            Kind::Office => "office",
            Kind::Pdf => "pdf",
            Kind::Compressed => "đã nén",
            Kind::Binary => "nhị phân",
        }
    }
}

const VIDEO: &[&str] = &[
    "mp4", "mov", "mkv", "avi", "webm", "flv", "wmv", "m4v", "3gp", "ts", "mts", "m2ts", "mpg",
    "mpeg",
];
const AUDIO_LOSSLESS: &[&str] = &["wav", "flac", "aif", "aiff"];
const BITMAP: &[&str] = &["bmp", "tif", "tiff"];
const OFFICE: &[&str] = &[
    "docx", "xlsx", "pptx", "odt", "ods", "odp", "docm", "xlsm", "pptm",
];
const COMPRESSED: &[&str] = &[
    "zip", "rar", "7z", "gz", "tgz", "bz2", "xz", "zst", "lz4", "br", "jar", "apk", "aab", "ipa",
    "mp3", "m4a", "aac", "ogg", "opus", "wma", "webp", "avif", "heic", "heif", "jxl", "gif",
    "gonnhe",
];
const TEXT: &[&str] = &[
    "txt",
    "md",
    "rst",
    "csv",
    "tsv",
    "json",
    "jsonl",
    "xml",
    "yaml",
    "yml",
    "toml",
    "ini",
    "cfg",
    "conf",
    "log",
    "html",
    "htm",
    "css",
    "scss",
    "sass",
    "less",
    "js",
    "mjs",
    "cjs",
    "jsx",
    "ts",
    "tsx",
    "vue",
    "svelte",
    "py",
    "rb",
    "php",
    "java",
    "kt",
    "kts",
    "scala",
    "go",
    "rs",
    "c",
    "h",
    "cc",
    "cpp",
    "hpp",
    "cs",
    "swift",
    "m",
    "mm",
    "dart",
    "lua",
    "pl",
    "r",
    "sql",
    "sh",
    "bash",
    "zsh",
    "ps1",
    "bat",
    "cmd",
    "gradle",
    "lock",
    "svg",
    "tex",
    "rtf",
    "env",
    "gitignore",
    "dockerfile",
    "makefile",
    "proto",
    "graphql",
];

pub fn classify(path: &Path) -> Kind {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    let e = ext.as_str();
    // .ts vừa là TypeScript vừa là video MPEG-TS: xem nội dung
    if e == "ts" {
        return if looks_like_text(path) {
            Kind::Text
        } else {
            Kind::Video
        };
    }
    if VIDEO.contains(&e) {
        Kind::Video
    } else if e == "jpg" || e == "jpeg" {
        Kind::Jpeg
    } else if e == "png" {
        Kind::Png
    } else if BITMAP.contains(&e) {
        Kind::Bitmap
    } else if AUDIO_LOSSLESS.contains(&e) {
        Kind::AudioLossless
    } else if OFFICE.contains(&e) {
        Kind::Office
    } else if e == "pdf" {
        Kind::Pdf
    } else if COMPRESSED.contains(&e) {
        Kind::Compressed
    } else if TEXT.contains(&e) || looks_like_text(path) {
        Kind::Text
    } else {
        Kind::Binary
    }
}

/// Đọc 8KB đầu: không có byte 0 thì coi là chữ.
fn looks_like_text(path: &Path) -> bool {
    let mut buf = [0u8; 8192];
    match std::fs::File::open(path).and_then(|mut f| f.read(&mut buf)) {
        Ok(n) => !buf[..n].contains(&0),
        Err(_) => false,
    }
}
