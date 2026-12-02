#!/bin/sh
# 麒麟 V4 专属启动器：使用随包自带的 bionic 运行库（GTK 3.22 + WebKitGTK 2.28 + glibc 2.27）
# 安装位置：/usr/bin/fuly-burn
set -e

RT=/opt/fuly-burn/runtime
BIN=/opt/fuly-burn/bin/fuly-burn

export LD_LIBRARY_PATH="$RT/usr/lib/aarch64-linux-gnu:$RT/lib/aarch64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export GSETTINGS_SCHEMA_DIR="$RT/usr/share/glib-2.0/schemas"
export GDK_PIXBUF_MODULE_FILE="$RT/usr/lib/aarch64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache"
export WEBKIT_EXEC_PATH="$RT/usr/lib/aarch64-linux-gnu/webkit2gtk-4.0"
export WEBKIT_INJECTED_BUNDLE_PATH="$RT/usr/lib/aarch64-linux-gnu/webkit2gtk-4.0/injected-bundle"

# 老内核/老显卡上 WebKit 沙箱与合成器容易导致白屏
export WEBKIT_FORCE_SANDBOX=0
export WEBKIT_DISABLE_COMPOSITING_MODE=1
# 关掉 GTK 3.22 的 GL 渲染，走 cairo，避免旧显卡/驱动不匹配
export GDK_GL=disable

export GDK_BACKEND=x11
export GTK_IM_MODULE=
export LANG="${LANG:-C.UTF-8}"

XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/tmp/fuly-runtime-$(id -u)}"
mkdir -p "$XDG_RUNTIME_DIR" 2>/dev/null || true
chmod 700 "$XDG_RUNTIME_DIR" 2>/dev/null || true
export XDG_RUNTIME_DIR

exec "$RT/lib/aarch64-linux-gnu/ld-linux-aarch64.so.1" \
  --library-path "$LD_LIBRARY_PATH" \
  "$BIN" "$@"
