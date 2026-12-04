# Tạo thư mục thử input/du_lieu_thu có đủ: video, ảnh, âm thanh, code, tài liệu
# Cần ffmpeg trong PATH (winget install Gyan.FFmpeg)
$ErrorActionPreference = "Stop"
$T = "input/du_lieu_thu"
New-Item -ItemType Directory -Force -Path "$T/video", "$T/anh", "$T/code", "$T/tailieu" | Out-Null

if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) {
    Write-Host "Chưa có ffmpeg. Cài bằng: winget install Gyan.FFmpeg  (rồi mở lại VS Code)" -ForegroundColor Red
    exit 1
}

Write-Host "Tạo video 20 giây 720p..."
ffmpeg -loglevel error -y -f lavfi -i "testsrc2=size=1280x720:rate=30,noise=alls=12:allf=t" -f lavfi -i "sine=frequency=440" -t 20 -c:v libx264 -crf 18 -preset fast -c:a aac "$T/video/clip.mp4"

Write-Host "Tạo âm thanh wav..."
ffmpeg -loglevel error -y -f lavfi -i "sine=frequency=300" -t 30 "$T/video/thu_am.wav"

Write-Host "Tạo ảnh jpg/png..."
for ($i = 0; $i -lt 4; $i++) {
    ffmpeg -loglevel error -y -f lavfi -i "mandelbrot=size=2400x1600:start_scale=$(3 - $i*0.5)" -frames:v 1 -q:v 2 "$T/anh/hinh_$i.jpg"
}
ffmpeg -loglevel error -y -f lavfi -i "mandelbrot=size=1600x1000" -frames:v 1 "$T/anh/chup_man_hinh.png"

Write-Host "Chép code mẫu (chính source của dự án)..."
Copy-Item -Recurse -Force "src" "$T/code/src"
Copy-Item -Force "Cargo.lock", "README.md" "$T/code/"

Write-Host "Tạo file csv lớn..."
$sb = New-Object System.Text.StringBuilder
for ($i = 0; $i -lt 100000; $i++) { [void]$sb.AppendLine("$i,khach_hang_$i,$(Get-Random -Maximum 1000000),Ha Noi") }
[IO.File]::WriteAllText("$PWD/$T/tailieu/du_lieu.csv", $sb.ToString())

Write-Host "Xong! Bây giờ chạy task '4. Nén input/ (nhẹ nhất)'" -ForegroundColor Green
Get-ChildItem -Recurse $T | Measure-Object -Property Length -Sum | ForEach-Object { "Tổng: {0:N1} MB, {1} file" -f ($_.Sum / 1MB), $_.Count }
