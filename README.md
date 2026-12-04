<div align="center">

# 🗜️ razip

**Bỏ cả thư mục vào là nén: tự nhận ra đâu là ảnh, video, âm thanh, code hay tài liệu, nén mỗi loại theo cách nhẹ nhất, rồi gửi đi ngay.**

![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)
![Platform](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-lightgrey)
![License](https://img.shields.io/badge/license-MIT-blue)

`181.9 MB → 18.9 MB` trong 33 giây · một file `.razip` duy nhất · gửi bằng một mã ngắn

</div>

---

## ✨ Vì sao không dùng ZIP/RAR?

ZIP/RAR nén mọi file theo **cùng một cách**. Ảnh, video và nhạc vốn đã được nén sẵn, nên ZIP gần như không làm chúng nhỏ đi.

**razip** xử lý **từng loại file theo cách hợp với nó**, rồi gom tất cả vào một file `.razip`:

| Loại file | Mặc định (nhẹ nhất) | `--lossless` (giữ nguyên 100%) |
|---|---|---|
| 📝 Code, txt, csv, json… | zstd mức 19, nén chung tất cả | như bên trái |
| 🖼️ Ảnh JPG / PNG / BMP / TIFF | **AVIF**, nhẹ hơn 5–8 lần | JPG → **JPEG XL** không mất dữ liệu · PNG → oxipng |
| 🎬 Video | Mã hoá lại **AV1** (hoặc H.265 / H.264, tuỳ máy có bộ mã hoá nào) | giữ nguyên |
| 🎵 WAV / FLAC | **Opus** 128 kbps | zstd |
| 📄 DOCX / XLSX / PPTX | Bung lớp zip bên trong rồi nén chung | như bên trái |
| 📕 PDF | Tối ưu bằng qpdf (không mất dữ liệu) | như bên trái |
| 📦 zip, rar, mp3, webp… | Giữ nguyên, vì nén thêm cũng không nhỏ đi | như bên trái |

> File nào chuyển xong mà **không nhẹ hơn** thì razip tự giữ bản gốc.

> [!NOTE]
> Ở chế độ mặc định, ảnh, video và âm thanh được **nén có giảm chất lượng** (thường mắt và tai khó nhận ra), và khi giải nén chúng **đổi định dạng**: `.jpg` → `.avif`, `.wav` → `.opus`. Muốn nhận lại đúng từng byte như bản gốc thì dùng `--lossless`.

## 📊 Kết quả thử

Thư mục thử gồm 15 file: 1 video 720p dài 20 giây, 1 file WAV, 5 ảnh, code và một file CSV 100.000 dòng. Máy chạy thử là laptop Windows 11.

| | Trước | Sau | Thời gian |
|---|---:|---:|---:|
| **Mặc định** | 181.9 MB | **18.9 MB** (10.4%) | 32.6 s |
| `--lossless` | 181.9 MB | 175.1 MB (96.3%) | 9.5 s |

Chi tiết ở chế độ mặc định:

```text
[âm thanh] thu_am.wav          2.6 MB  ->  609.3 KB  (Opus)
[ảnh     ] chup_man_hinh.png 747.2 KB  ->   43.6 KB  (AVIF)
[ảnh     ] hinh_3.jpg          1.0 MB  ->  188.0 KB  (AVIF)
[video   ] clip.mp4          171.5 MB  ->   17.1 MB  (video mã hoá lại)
```

> [!TIP]
> Video thử là video tổng hợp có bitrate rất cao, nên giảm rất mạnh. **Video quay bằng điện thoại thường chỉ giảm khoảng 30–70%.**

## 🚀 Cài đặt

### Tải bản build sẵn

Mỗi lần có code mới, GitHub Actions tự build file chạy cho **Windows, macOS và Linux**:

- **Bản phát hành:** tab [Releases](https://github.com/thqttunvt/razip/releases) (có khi repo được gắn tag `v*`)
- **Bản mới nhất:** tab [Actions](https://github.com/thqttunvt/razip/actions) → lần chạy mới nhất → mục **Artifacts** (cần đăng nhập GitHub)

Sau khi tải về, cài thêm ffmpeg (và tuỳ chọn libjxl, qpdf, croc) như hướng dẫn bên dưới để razip nén được ảnh, video và âm thanh.

### Build từ mã nguồn trên Windows

```powershell
# 1. Rust + bộ build C++ (Rust cần bộ này trên Windows)
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"

# 2. Công cụ nén (cần ffmpeg để nén ảnh, video, âm thanh)
winget install Gyan.FFmpeg
winget install libjxl.libjxl   # JPG -> JPEG XL khi dùng --lossless
winget install QPDF.QPDF       # tối ưu PDF (nhớ thêm C:\Program Files\qpdf <phiên bản>\bin vào PATH)
winget install schollz.croc    # gửi file

# 3. Build
git clone https://github.com/thqttunvt/razip.git
cd razip
cargo build --release          # -> target\release\razip.exe
```

### Build từ mã nguồn trên macOS / Linux

```bash
# Rust: https://rustup.rs
brew install ffmpeg jpeg-xl qpdf croc          # macOS
sudo apt install ffmpeg libjxl-tools qpdf      # Ubuntu (croc: curl https://getcroc.schollz.com | bash)

git clone https://github.com/thqttunvt/razip.git && cd razip
cargo build --release                          # -> target/release/razip
```

Kiểm tra máy đã có những công cụ nào:

```text
$ razip tools
Công cụ phát hiện được:
  ffmpeg        : có
  mã hoá video  : libsvtav1
  ảnh AVIF      : có
  âm thanh Opus : có
  cjxl / djxl   : có / có  (nén JPG không mất dữ liệu)
  qpdf          : có  (tối ưu PDF)
  croc          : có  (gửi file)
```

Thiếu công cụ nào thì razip vẫn chạy bình thường. Loại file cần công cụ đó sẽ được giữ nguyên hoặc chỉ nén bằng zstd.

## 🧰 Cách dùng

```bash
# Bỏ file / thư mục vào input/, rồi:
razip pack                    # nén -> output/input-<ngày-giờ>.razip
razip pack --lossless         # giữ nguyên chất lượng ảnh, video, âm thanh
razip pack --send             # nén xong gửi luôn qua croc
razip pack -i D:\du_an -o D:\goi   # dùng thư mục khác

razip watch                   # tự động: cứ bỏ file vào input/ là tự nén
razip watch --send            # tự nén + tự gửi

razip info                    # xem gói mới nhất có gì
razip unpack                  # giải nén gói mới nhất -> restored/
razip unpack goi.razip -t ra/ # giải nén một gói cụ thể
razip send                    # gửi gói mới nhất
```

**Gửi và nhận:** lệnh `razip send` in ra một mã, ví dụ `tux-ruby-drone`. Người nhận gõ `croc tux-ruby-drone` là tải được file về, rồi chạy `razip unpack` để giải nén.

> Người nhận cũng cần `razip` để giải nén. Nếu gói được nén bằng `--lossless` và có ảnh JPG thì họ cần thêm `djxl`.

### Dùng trong VS Code

Mở thư mục dự án, nhấn `Ctrl+Shift+P` → **Run Task**. Các task được đánh số theo thứ tự nên chạy:

| Task | Làm gì |
|---|---|
| `1. Build (release)` | Build file chạy (lần đầu mất vài phút) |
| `2. Kiểm tra công cụ` | Xem máy đã có ffmpeg, qpdf, croc… chưa |
| `3. Tạo dữ liệu thử vào input/` | Tạo khoảng 170 MB video, ảnh, code, csv (cần ffmpeg) |
| `4. Nén input/ (nhẹ nhất)` / `4b. … (giữ nguyên chất lượng)` | Nén |
| `5. Xem gói mới nhất` | `razip info` |
| `6. Giải nén gói mới nhất -> restored/` | Mở `restored/` để so với bản gốc |
| `7. Theo dõi input/` | `razip watch` |
| `8. Gửi gói mới nhất qua croc` | `razip send` |

## 🔒 An toàn dữ liệu

- File `.razip` là một file tar gồm `manifest.json` (danh sách file, cách nén, SHA-256 của bản gốc), `solid.tar.zst` (code và tài liệu nén chung) và `raw/` (ảnh, video, file đã nén sẵn).
- Khi giải nén, razip **kiểm tra lại SHA-256** của mọi file được khôi phục đúng từng byte.
- Đường dẫn lạ (`../`, đường dẫn tuyệt đối) bị từ chối, nên một gói `.razip` không thể ghi file ra ngoài thư mục giải nén.
- Gói `.razip` được ghi ra dưới tên `.part` trước, ghi xong mới đổi tên, nên nếu bị ngắt giữa chừng thì không để lại gói hỏng.

## 🎛️ Chỉnh chất lượng

Các thông số nằm trong [`src/process.rs`](src/process.rs):

| Thông số | Mặc định | Ghi chú |
|---|---|---|
| Video AV1 `-crf` | `35` | Thấp hơn thì đẹp hơn nhưng nặng hơn: 28–32 đẹp, 35–40 nhẹ |
| Ảnh AVIF `-crf` | `30` | Thấp hơn thì đẹp hơn |
| Âm thanh `-b:a` | `128k` | |
| Mức zstd | `19` | Đổi bằng `--level 1..22` |

## 🗺️ Dự định

- [ ] Tuỳ chọn `--quality` để khỏi phải sửa code
- [ ] Chỉ gửi phần thay đổi so với lần gửi trước
- [ ] Gửi trong mạng LAN không qua relay
- [ ] Giao diện kéo thả (Tauri)

## 🧪 Phát triển

```bash
cargo test --release
```

---

<div align="center">
Viết bằng 🦀 Rust · MIT License
</div>
