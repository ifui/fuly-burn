#!/usr/bin/env bash
# 在 arm64 的 ubuntu:18.04 容器内编译 app，并把「app + 自带运行库 + 启动器」打成 deb
# 依赖：/src 为仓库、/out 含 v4-runtime.tar.gz 与 loaders.cache、环境变量 APP_VERSION
set -euxo pipefail
export DEBIAN_FRONTEND=noninteractive

sed -i 's/archive.ubuntu.com/old-releases.ubuntu.com/g; s/security.ubuntu.com/old-releases.ubuntu.com/g' /etc/apt/sources.list

apt-get update
apt-get install -y --no-install-recommends \
  ca-certificates build-essential curl git pkg-config libssl-dev \
  libgtk-3-dev libwebkit2gtk-4.0-dev librsvg2-dev patchelf file
update-ca-certificates

curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
  | sh -s -- -y --default-toolchain 1.77.2 --profile minimal
. /root/.cargo/env

SRC=/src
RT=/opt/fuly-burn/runtime
APP_VERSION="${APP_VERSION:?APP_VERSION required}"

cd "$SRC/src-tauri"

# 只注入两行诊断日志，用于 CI 冒烟测试判断页面是否真正加载（不改业务逻辑）
cp src/main.rs /tmp/main.rs.bak
sed -i 's#^fn main() {#fn main() {\n    eprintln!("[fuly] start");#' src/main.rs
sed -i 's#    tauri::Builder::default()#    tauri::Builder::default()\n        .on_page_load(|_w, p| eprintln!("[fuly] page load: {}", p.url()))#' src/main.rs
grep -q 'on_page_load' src/main.rs

CARGO_TARGET_DIR=/tmp/target cargo build --release --features custom-protocol

R=/tmp/pkg
rm -rf "$R"
mkdir -p "$R/DEBIAN" "$R/opt/fuly-burn/bin" "$R/opt/fuly-burn/runtime" \
  "$R/usr/bin" "$R/usr/share/applications"

install -m0755 /tmp/target/release/fuly-burn "$R/opt/fuly-burn/bin/fuly-burn"

tar -xzf /out/v4-runtime.tar.gz -C "$R$RT"
install -m0644 /out/loaders.cache \
  "$R$RT/usr/lib/aarch64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache"

# WebKit 子进程是独立可执行文件，必须把解释器指到自带 loader，否则会用系统的 glibc 2.23 启动失败
for exe in WebKitWebProcess WebKitNetworkProcess; do
  f="$R$RT/usr/lib/aarch64-linux-gnu/webkit2gtk-4.0/$exe"
  if [ -f "$f" ]; then
    patchelf --set-interpreter "$RT/lib/aarch64-linux-gnu/ld-linux-aarch64.so.1" "$f"
  fi
done

install -m0755 "$SRC/src-tauri/kylin-v4/runtime/launcher.sh" "$R/usr/bin/fuly-burn"

cat > "$R/usr/share/applications/fuly-burn.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Fuly Burn
Comment=刻录工具
Exec=fuly-burn
Terminal=false
Categories=Utility;
EOF

cat > "$R/DEBIAN/control" <<EOF
Package: fuly-burn
Version: ${APP_VERSION}
Architecture: arm64
Maintainer: ifui <ifui@foxmail.com>
Depends: libc6
Section: utils
Priority: optional
Description: Fuly Burn (Kylin V4 runtime bundled)
 自带 GTK 3.22 + WebKitGTK 2.28 运行库的刻录工具，适配 glibc 2.23 的麒麟 V4。
EOF

dpkg-deb --build "$R" "/out/FulyBurn_${APP_VERSION}_linux-arm64-kylin-v4.deb"
ls -lh /out

# 恢复正常源码
mv /tmp/main.rs.bak "$SRC/src-tauri/src/main.rs"
