#!/bin/sh
# 麒麟 V4 专属启动器：使用随包自带的 bionic 运行库（GTK 3.22 + WebKitGTK 2.28 + glibc 2.27）
# 安装位置：/usr/bin/fuly-burn
set -e

RT=/opt/fuly-burn/runtime
BIN=/opt/fuly-burn/bin/fuly-burn

# 只用自带库；不追加系统路径，避免目标机 GTK 3.18 混进来
export LD_LIBRARY_PATH="$RT/usr/lib/aarch64-linux-gnu:$RT/lib/aarch64-linux-gnu"
export GSETTINGS_SCHEMA_DIR="$RT/usr/share/glib-2.0/schemas"
export GDK_PIXBUF_MODULE_FILE="$RT/usr/lib/aarch64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache"
export WEBKIT_EXEC_PATH="$RT/usr/lib/aarch64-linux-gnu/webkit2gtk-4.0"
export WEBKIT_INJECTED_BUNDLE_PATH="$RT/usr/lib/aarch64-linux-gnu/webkit2gtk-4.0/injected-bundle"
export XDG_DATA_DIRS="$RT/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"

# 发行版 WebKit 的这两个变量只在 DEVELOPER_MODE 下生效；真正的子进程路径已由
# build-app.sh 在 libwebkit2gtk 里改写为自带运行库路径，这里保留仅为兼容其他构建。
# 老内核/受限环境里 WebKit 沙箱会直接杀掉 Web 进程；合成器和 GL 在老显卡上会白屏
export WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1
export WEBKIT_DISABLE_COMPOSITING_MODE=1
export GDK_GL=disable
export GDK_BACKEND=x11
export GTK_IM_MODULE=
# 飞腾/鲲鹏等 ARM 服务器 CPU 上老版 JavaScriptCore 的 JIT 可能触发非法指令
export JSC_useJIT="${JSC_useJIT:-0}"
export LANG="${LANG:-zh_CN.UTF-8}"

XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/tmp/fuly-runtime-$(id -u)}"
mkdir -p "$XDG_RUNTIME_DIR" 2>/dev/null || true
chmod 700 "$XDG_RUNTIME_DIR" 2>/dev/null || true
export XDG_RUNTIME_DIR

exec "$BIN" "$@"
