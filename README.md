# gonnhe — gọn nhẹ

Bỏ file vào thư mục `input/`, công cụ **tự phân loại** (ảnh, video, code, tài liệu…), **nén mỗi loại theo cách nhẹ nhất**, gom thành **một file `.gonnhe`**, rồi có thể **gửi đi luôn** bằng [croc](https://github.com/schollz/croc).

Viết bằng Rust: quét file và nén nhiều luồng cùng lúc, build ra một file chạy duy nhất.

## Vì sao nhẹ hơn ZIP/RAR?

ZIP/RAR nén mọi file theo cùng một cách. Với ảnh và video (vốn đã được nén) thì gần như không giảm được gì. gonnhe chọn cách riêng cho từng loại:

| Loại | Chế độ mặc định (nhẹ nhất) | Chế độ `--lossless` (giữ nguyên 100%) |
|---|---|---|
| Code, txt, csv, json… | Nén chung zstd mức 19 + long-range | như bên trái |
| Ảnh JPG/PNG/BMP/TIFF | Chuyển sang **AVIF** (nhẹ hơn 5–8 lần, mắt thường khó thấy khác) | JPG → JPEG XL không mất dữ liệu (nếu có `cjxl`), PNG → oxipng |
| PNG trong suốt | oxipng (không mất điểm ảnh nào) | oxipng |
| Video | Mã hoá lại **AV1** (svt-av1) → H.265 → H.264, tuỳ máy có gì | giữ nguyên |
| wav/flac | Opus 128 kbps | nén chung zstd |
| docx/xlsx/pptx | Bung lớp zip bên trong rồi nén chung zstd (khi giải nén sẽ dựng lại file office bình thường) | như bên trái |
| PDF | qpdf tối ưu (không mất dữ liệu) | như bên trái |
| zip, rar, mp3, webp… | Để nguyên (nén thêm vô ích) | như bên trái |

File nào chuyển xong mà **không nhẹ hơn** thì tự giữ bản gốc.

## Bắt đầu nhanh trên Windows + VS Code

1. **Cài Rust:** tải `rustup-init.exe` tại https://rustup.rs rồi chạy. Khi nó hỏi cài *Visual Studio C++ Build Tools*, chọn **có** (Rust cần bộ này để build trên Windows). Cài xong thì **khởi động lại máy** hoặc mở lại VS Code.
2. **Cài ffmpeg:** mở PowerShell, gõ `winget install Gyan.FFmpeg`.
3. **Mở VS Code:** File → Open Folder → chọn thư mục `gonnhe`. Khi VS Code gợi ý cài extension (rust-analyzer…), bấm **Install**.
4. **Chạy:** `Ctrl+Shift+P` → gõ `Run Task` → chọn lần lượt:
   - `1. Build (release)`: lần đầu mất vài phút để tải thư viện
   - `2. Kiểm tra công cụ`: xem đã nhận ffmpeg chưa
   - `3. Tạo dữ liệu thử vào input/`: tạo khoảng 200MB gồm video, ảnh, code, csv
   - `4. Nén input/ (nhẹ nhất)`
   - `5. Xem gói mới nhất`
   - `6. Giải nén gói mới nhất -> restored/`: mở thư mục `restored/` để so với bản gốc
5. Muốn nén file thật thì xoá `input/du_lieu_thu`, chép file của bạn vào `input/`, rồi chạy lại task 4.

Chạy test tự động: `cargo test --release`

**Chưa cài Rust mà vẫn muốn có file chạy?** Đẩy repo lên GitHub. GitHub Actions (`.github/workflows/build.yml`) sẽ tự build ra `gonnhe-windows-x64.exe`, bản macOS và bản Linux, nằm ở tab **Actions** → **Artifacts**.

## Cài đặt (chi tiết)

1. Cài Rust: https://rustup.rs
2. Cài **ffmpeg** (bắt buộc nếu muốn nén ảnh/video):
   - Windows: `winget install Gyan.FFmpeg`
   - macOS: `brew install ffmpeg`
   - Ubuntu: `sudo apt install ffmpeg`
3. Tuỳ chọn: `qpdf` (tối ưu PDF), `libjxl` (`cjxl`/`djxl`, nén JPG không mất dữ liệu), `croc` (gửi file).
4. Build:
   ```bash
   cargo build --release
   # file chạy: target/release/gonnhe  (Windows: target\release\gonnhe.exe)
   ```
5. Xem máy có những công cụ nào: `gonnhe tools`

## Dùng

```bash
# Bỏ file/thư mục vào input/, rồi:
gonnhe pack                 # nén -> output/input-<ngày-giờ>.gonnhe
gonnhe pack --lossless      # giữ nguyên chất lượng ảnh/video
gonnhe pack --send          # nén xong gửi luôn qua croc

gonnhe watch                # tự động: cứ bỏ file vào input/ là tự nén
gonnhe watch --send         # tự nén + tự gửi

gonnhe info  output/xxx.gonnhe          # xem trong gói có gì
gonnhe unpack output/xxx.gonnhe -t ra/  # giải nén
gonnhe send  output/xxx.gonnhe          # gửi; người nhận gõ: croc <mã>
```

Thư mục khác: `gonnhe pack -i D:\du_an -o D:\goi`

Người nhận cũng cần `gonnhe` để giải nén. Họ chỉ cần `djxl` nếu gói được nén ở chế độ `--lossless` và có ảnh JPG.

## Kết quả thử

Thư mục thử có 43 file: 1 video 20 giây 720p, ảnh, code, csv, docx, pdf, wav.

| Chế độ | Trước | Sau | Thời gian |
|---|---|---|---|
| mặc định | 217 MB | **9.5 MB** | ~50 giây (gần hết là mã hoá video) |
| `--lossless` | 217 MB | 207 MB | ~16 giây |

Lưu ý: video thử là video tổng hợp, bitrate rất cao nên giảm cực mạnh. **Video quay điện thoại thực tế thường chỉ giảm 30–70%.** Nếu video đã được nén sẵn kỹ, ở chế độ `--lossless` nó gần như không nhỏ đi. Không công cụ nào nén thêm được loại dữ liệu này mà vẫn giữ nguyên chất lượng.

## Cấu trúc file `.gonnhe`

Một file tar (không nén) gồm:
- `manifest.json`: danh sách file, cách nén, mã SHA-256 của bản gốc
- `solid.tar.zst`: code, chữ, tài liệu nén chung (càng nhiều file giống nhau càng nhẹ)
- `raw/000123`: ảnh, video, file đã nén sẵn

Khi giải nén, các file giữ nguyên byte (và JPG nén JPEG XL) được kiểm tra lại SHA-256. Đường dẫn lạ (`../`, đường dẫn tuyệt đối) bị từ chối, nên không thể ghi đè file ngoài thư mục đích.

## Chỉnh chất lượng

Các thông số nằm trong `src/process.rs`:
- Video: `-crf 35` (AV1). Số nhỏ hơn = đẹp hơn nhưng nặng hơn; 28–32 là đẹp, 35–40 là nhẹ.
- Ảnh AVIF: `-crf 30`. Thấp hơn = đẹp hơn.
- Âm thanh: `-b:a 128k`.

## Ý tưởng làm tiếp

- Chỉ gửi phần thay đổi so với lần gửi trước (so mã hash từng file), lợi nhất khi gửi đi gửi lại.
- Gửi trong mạng LAN không qua relay (giao thức LocalSend).
- Giao diện kéo thả (Tauri).
- Thêm tuỳ chọn `--quality` thay vì sửa code.
