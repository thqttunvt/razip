#!/usr/bin/env bash
# Tạo thư mục thử input/du_lieu_thu có đủ: video, ảnh, âm thanh, code, tài liệu
# Cần ffmpeg (macOS: brew install ffmpeg, Ubuntu: sudo apt install ffmpeg)
set -e
T=input/du_lieu_thu
mkdir -p "$T/video" "$T/anh" "$T/code" "$T/tailieu"
command -v ffmpeg >/dev/null || { echo "Chưa có ffmpeg"; exit 1; }

echo "Tạo video 20 giây 720p..."
ffmpeg -loglevel error -y -f lavfi -i "testsrc2=size=1280x720:rate=30,noise=alls=12:allf=t" -f lavfi -i "sine=frequency=440" -t 20 -c:v libx264 -crf 18 -preset fast -c:a aac "$T/video/clip.mp4"
echo "Tạo âm thanh wav..."
ffmpeg -loglevel error -y -f lavfi -i "sine=frequency=300" -t 30 "$T/video/thu_am.wav"
echo "Tạo ảnh jpg/png..."
for i in 0 1 2 3; do
  ffmpeg -loglevel error -y -f lavfi -i "mandelbrot=size=2400x1600:start_scale=$(awk "BEGIN{print 3 - $i*0.5}")" -frames:v 1 -q:v 2 "$T/anh/hinh_$i.jpg"
done
ffmpeg -loglevel error -y -f lavfi -i "mandelbrot=size=1600x1000" -frames:v 1 "$T/anh/chup_man_hinh.png"
echo "Chép code mẫu..."
cp -r src "$T/code/src"; cp Cargo.lock README.md "$T/code/"
echo "Tạo file csv lớn..."
for i in $(seq 0 99999); do echo "$i,khach_hang_$i,$RANDOM$RANDOM,Ha Noi"; done > "$T/tailieu/du_lieu.csv"
echo "Xong! Chạy: cargo run --release -- pack"
du -sh "$T"
