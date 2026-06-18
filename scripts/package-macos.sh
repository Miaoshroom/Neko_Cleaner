#!/usr/bin/env bash
set -euo pipefail

# 项目根目录从脚本自身位置推导，保证在任意目录执行脚本都能找到资源
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_NAME="Neko Cleaner"
BUNDLE_ID="dev.neko.neko-cleaner"
BINARY_NAME="neko_cleaner"
PROFILE="${1:-release}"
ICON_PNG="$ROOT_DIR/resources/icon.png"

# 默认构建发布版本，传入其他参数时构建调试版本方便快速验证
if [[ "$PROFILE" == "release" ]]; then
  cargo build --manifest-path "$ROOT_DIR/Cargo.toml" --release
  BINARY_PATH="$ROOT_DIR/target/release/$BINARY_NAME"
else
  cargo build --manifest-path "$ROOT_DIR/Cargo.toml"
  BINARY_PATH="$ROOT_DIR/target/debug/$BINARY_NAME"
fi

APP_DIR="$ROOT_DIR/target/macos/$APP_NAME.app"
CONTENTS_DIR="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"
RESOURCES_DIR="$CONTENTS_DIR/Resources"
ICONSET_DIR="$ROOT_DIR/target/macos/AppIcon.iconset"
ICON_WORK_DIR="$ROOT_DIR/target/macos/AppIcon.work"
ICON_MASTER="$ICON_WORK_DIR/AppIcon-1024.png"
ICNS_PATH="$RESOURCES_DIR/AppIcon.icns"

# 每次重新生成完整应用包，避免旧资源残留影响验证
rm -rf "$APP_DIR"
mkdir -p "$MACOS_DIR" "$RESOURCES_DIR"
cp "$BINARY_PATH" "$MACOS_DIR/$BINARY_NAME"

# 资源同时复制进应用包，和 Slint 编译嵌入形成双保险
cp -R "$ROOT_DIR/resources/." "$RESOURCES_DIR/"

if [[ -f "$ICON_PNG" ]]; then
  # 先清理图标工作目录，确保本次图标完全来自当前资源文件
  rm -rf "$ICONSET_DIR"
  rm -rf "$ICON_WORK_DIR"
  mkdir -p "$ICONSET_DIR" "$ICON_WORK_DIR"

  # 先生成标准方形母版，非正方形图标也能被 macOS 图标流程接受
  /usr/bin/sips -Z 1024 "$ICON_PNG" --out "$ICON_MASTER" >/dev/null
  /usr/bin/sips --padToHeightWidth 1024 1024 --padColor FFFFFF "$ICON_MASTER" --out "$ICON_MASTER" >/dev/null 2>&1

  # iconset 需要多个固定尺寸，包含普通倍率和高分屏倍率
  for size in 16 32 128 256 512; do
    /usr/bin/sips -z "$size" "$size" "$ICON_MASTER" --out "$ICONSET_DIR/icon_${size}x${size}.png" >/dev/null
    double_size=$((size * 2))
    /usr/bin/sips -z "$double_size" "$double_size" "$ICON_MASTER" --out "$ICONSET_DIR/icon_${size}x${size}@2x.png" >/dev/null
  done

  # 优先使用系统工具生成 icns，失败时用备用写入器保持打包不中断
  if ! /usr/bin/iconutil -c icns -o "$ICNS_PATH" "$ICONSET_DIR" 2>/dev/null; then
    /usr/bin/python3 - "$ICNS_PATH" \
      icp4 "$ICONSET_DIR/icon_16x16.png" \
      icp5 "$ICONSET_DIR/icon_32x32.png" \
      icp6 "$ICONSET_DIR/icon_32x32@2x.png" \
      ic07 "$ICONSET_DIR/icon_128x128.png" \
      ic08 "$ICONSET_DIR/icon_256x256.png" \
      ic09 "$ICONSET_DIR/icon_512x512.png" \
      ic10 "$ICONSET_DIR/icon_512x512@2x.png" <<'PY'
import pathlib
import struct
import sys

# 备用写入器只负责把 PNG 块封装成 icns 容器，适合系统工具拒绝 iconset 时兜底
out_path = pathlib.Path(sys.argv[1])
entries = []
for index in range(2, len(sys.argv), 2):
    # 参数按图标类型和图片路径成对传入，顺序会保留在最终容器中
    icon_type = sys.argv[index].encode("ascii")
    png_path = pathlib.Path(sys.argv[index + 1])
    data = png_path.read_bytes()
    entries.append((icon_type, data))

# icns 文件头需要记录总长度，每个条目也需要自己的长度字段
total_len = 8 + sum(8 + len(data) for _, data in entries)
with out_path.open("wb") as out:
    out.write(b"icns")
    out.write(struct.pack(">I", total_len))
    for icon_type, data in entries:
        out.write(icon_type)
        out.write(struct.pack(">I", 8 + len(data)))
        out.write(data)
PY
  fi
fi

# 直接写入最小 plist，包含可执行文件名 图标名 和 Finder 自动化权限说明
cat > "$CONTENTS_DIR/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>zh_CN</string>
  <key>CFBundleExecutable</key>
  <string>$BINARY_NAME</string>
  <key>CFBundleIdentifier</key>
  <string>$BUNDLE_ID</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>$APP_NAME</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundleShortVersionString</key>
  <string>0.1.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSAppleEventsUsageDescription</key>
  <string>Neko Cleaner 需要控制 Finder 来移动和恢复桌面图标位置。</string>
</dict>
</plist>
PLIST

# 打包结束前校验 plist 并做临时代码签名，确保本地可以直接启动
/usr/bin/plutil -lint "$CONTENTS_DIR/Info.plist"
/usr/bin/codesign --force --deep --sign - "$APP_DIR"

# 输出应用包路径，方便命令行或上层工具继续处理
echo "$APP_DIR"
