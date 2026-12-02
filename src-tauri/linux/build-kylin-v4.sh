#!/usr/bin/env bash
# 在 centos:7 aarch64 容器里执行：装依赖 → 编译应用 → 组装 AppDir。
#
# 这里故意不装 tauri-cli：它依赖的 ring 0.17 用了 ARMv8 加密扩展汇编，
# C7 的 binutils 2.27 不认这些指令；而应用本体的依赖里没有需要 C 编译的
# crate（cc 只被 Windows 构建链用到），所以 cargo build 可以直接出二进制。
# deb 和 AppImage 的组装放在宿主机做（见 package-kylin-v4.sh）。
set -euo pipefail

# CentOS 7 已 EOL，arm64 走 altarch 归档，官方 mirrorlist 已下线
rm -f /etc/yum.repos.d/CentOS-*.repo
cat > /etc/yum.repos.d/vault.repo <<'EOF'
[base]
name=CentOS-7 - Base
baseurl=https://mirrors.aliyun.com/centos-altarch/7.9.2009/os/$basearch/
gpgcheck=0
[updates]
name=CentOS-7 - Updates
baseurl=https://mirrors.aliyun.com/centos-altarch/7.9.2009/updates/$basearch/
gpgcheck=0
[extras]
name=CentOS-7 - Extras
baseurl=https://mirrors.aliyun.com/centos-altarch/7.9.2009/extras/$basearch/
gpgcheck=0
EOF
yum clean all
yum install -y \
  gtk3-devel webkitgtk4-devel libsoup-devel librsvg2-devel openssl-devel \
  pkgconfig gcc gcc-c++ make curl wget file git tar

# 1.77.2 与产物 glibc 要求对齐（C7 是 2.17，麒麟 V4 是 2.23）
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
  | sh -s -- -y --profile minimal --default-toolchain 1.77.2
. "$HOME/.cargo/env"

# custom-protocol：把 ../dist 的前端产物内嵌进二进制（而不是连 devServer）
cd /work/src-tauri
cargo build --release --features custom-protocol

APP=/work/pkg/FulyBurn.AppDir
rm -rf /work/pkg
mkdir -p "$APP/usr/bin" "$APP/usr/lib" \
  "$APP/usr/share/applications" \
  "$APP/usr/share/icons/hicolor/128x128/apps" \
  "$APP/usr/share/glib-2.0/schemas"

install -m 0755 target/release/fuly-burn "$APP/usr/bin/fuly-burn"

# 麒麟 V4 只有 GTK 3.18 / glib 2.48 / gdk-pixbuf 2.32，而 tauri v1 的 gtk-rs 0.15
# 按 GTK 3.22 + gdk-pixbuf 2.36.8 编译，所以把 C7 这一套 GTK 依赖闭包一起打包，
# 运行时用 LD_LIBRARY_PATH 顶替系统库。
# 不打包：glibc、X11/xcb、GL/EGL/DRM（和显示驱动强耦合）、字体（用系统字体）、
# gdk-pixbuf（它的图片加载器路径是编译期写死的，换版本后系统 loaders.cache 会失配；
# 系统 2.32 已满足 GTK 3.22 的 2.30 下限和 gtk-rs 的 2.32 基线），
# 以及系统自带的 webkit 栈（麒麟 V4 的 2.20.5 与系统辅助进程配套，不能换）。
SKIP='^(ld-linux|libc\.so|libc-|libm\.so|libdl\.so|libpthread|libthread_db|librt\.so|libresolv|libnsl|libcrypt|libutil|libgcc_s|libstdc\+\+|libatomic|libgomp|libX|libxcb|libXau|libXdmcp|libSM\.so|libICE\.so|libXtst|libdrm|libgbm|libGL|libEGL|libGLX|libGLdispatch|libOpenGL|libfontconfig|libfreetype|libgdk_pixbuf|libexpat|libz\.so|libffi|libpcre2|libpsl|libidn2|libunistring|libtasn1|libnettle|libhogweed|libgnutls|libgmp|libp11-kit|libelf|libdw|libcap|libacl|libattr|libbrotli|liblzma|liblz4|libzstd|libssl|libcrypto|libsystemd|libudev|libmount|libblkid|libselinux|libuuid|libdbus-1|libgudev|libwebkit|libjavascriptcore|libsoup|libicu|libxml2|libxslt|libsqlite3|libgst|libsecret|libgcrypt|libgpg-error|libjson-glib|librest|libnotify|libwebp|libwoff|libharfbuzz-icu|libenchant|libhyphen|libpulse|libasound|libogg|libvorbis|libflac|libspeex|libopus|libsndfile|libwebrtc|libnice)'

collect() {
  ldd "$1" 2>/dev/null | sed -n 's/.*=> \(\/[^ ]*\).*/\1/p' | while read -r lib; do
    base=$(basename "$lib")
    if [[ "$base" =~ $SKIP ]]; then continue; fi
    case "$lib" in
      /usr/lib64/*|/lib64/*) ;;
      *) continue ;;
    esac
    if [ ! -e "$APP/usr/lib/$base" ]; then
      cp -L "$lib" "$APP/usr/lib/$base"
      collect "$APP/usr/lib/$base"
    fi
  done
}

collect "$APP/usr/bin/fuly-burn"

# GTK 3.22 自己的 gsettings schema（系统 3.18 的 schema 缺键）
cp /usr/share/glib-2.0/schemas/*.gschema.xml "$APP/usr/share/glib-2.0/schemas/" 2>/dev/null || true
glib-compile-schemas "$APP/usr/share/glib-2.0/schemas"

# 桌面入口按 src-tauri/linux/app.desktop 模板渲染
sed -e 's/{{categories}}/Utility;/' \
    -e 's/{{exec}}/fuly-burn/' \
    -e 's/{{icon}}/fuly-burn/' \
    -e '/{{#if comment}}/d' \
    -e '/{{\/if}}/d' \
    -e 's/{{comment}}/跨平台 CD\/DVD\/蓝光数据光盘刻录工具/' \
    /work/src-tauri/linux/app.desktop > "$APP/usr/share/applications/fuly-burn.desktop"
install -m 0644 /work/src-tauri/icons/128x128.png \
  "$APP/usr/share/icons/hicolor/128x128/apps/fuly-burn.png"

# 列出二进制引用的 webkit 符号，方便排查麒麟 V4（webkit 2.20）是否还缺新符号
echo "== undefined webkit symbols =="
readelf -sW "$APP/usr/bin/fuly-burn" | awk '$7 == "UND" && $8 ~ /^webkit/ {print $8}' | sort -u || true

# 缓存目录交还 runner，否则下次 actions/cache 还原会没权限
chown -R "$(stat -c %u:%g /work)" /root/.cargo /root/.rustup /work/src-tauri/target /work/pkg
