#!/usr/bin/env bash
# 在 arm64 的 ubuntu:18.04 容器内编译 app，并把「app + 自带运行库 + 启动器」打成 deb
# 挂载约定：
#   /src       仓库根目录（需要 dist/ 前端产物）
#   /out       build-runtime.sh 的产物（v4-runtime.tar.gz、loaders.cache）
#   /artifacts deb 输出目录
# 环境变量：APP_VERSION
set -euxo pipefail
export DEBIAN_FRONTEND=noninteractive

# bionic 已 EOL，切到 old-releases
sed -i 's/archive.ubuntu.com/old-releases.ubuntu.com/g; s/security.ubuntu.com/old-releases.ubuntu.com/g' /etc/apt/sources.list

apt-get update
apt-get install -y --no-install-recommends \
  ca-certificates build-essential curl git pkg-config libssl-dev \
  libgtk-3-dev libwebkit2gtk-4.0-dev librsvg2-dev patchelf file
update-ca-certificates

if [ ! -x /root/.cargo/bin/cargo ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --default-toolchain 1.77.2 --profile minimal
fi
. /root/.cargo/env

SRC=/src
RT=/opt/fuly-burn/runtime
APP_VERSION="${APP_VERSION:?APP_VERSION required}"

cd "$SRC/src-tauri"

# 仅供 CI 冒烟测试判断页面是否真正加载，构建后还原（不改业务逻辑）
cp src/main.rs /tmp/main.rs.bak
sed -i 's#^fn main() {#fn main() {\n    eprintln!("[fuly] start");#' src/main.rs
sed -i 's#^    tauri::Builder::default()#    tauri::Builder::default()\n        .on_page_load(|_w, p| eprintln!("[fuly] page load: {}", p.url()))#' src/main.rs
grep -q 'on_page_load' src/main.rs

CARGO_TARGET_DIR="$SRC/src-tauri/target-kylin" cargo build --release --features custom-protocol

R=/tmp/pkg
rm -rf "$R"
mkdir -p "$R/DEBIAN" "$R/opt/fuly-burn/bin" "$R$RT" "$R/usr/bin" "$R/usr/share/applications"

install -m0755 "$SRC/src-tauri/target-kylin/release/fuly-burn" "$R/opt/fuly-burn/bin/fuly-burn"

tar -xzf /out/v4-runtime.tar.gz -C "$R$RT"
install -m0644 /out/loaders.cache \
  "$R$RT/usr/lib/aarch64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders.cache"

# 运行库里存在指向 /lib、/usr/lib 的绝对符号链接；安装到 /opt 后必须改成带前缀的路径，
# 否则会指回目标机系统库（glibc 2.23 / GTK 3.18），导致符号版本不匹配
find "$R$RT" -type l | while IFS= read -r link; do
  target="$(readlink "$link")"
  case "$target" in
    /*) ln -sfn "$RT$target" "$link" ;;
  esac
done

# app 与 WebKit 子进程都必须用自带 loader 启动，不能落到目标机 glibc 2.23 上
INTERP="$RT/lib/aarch64-linux-gnu/ld-linux-aarch64.so.1"
patchelf --set-interpreter "$INTERP" "$R/opt/fuly-burn/bin/fuly-burn"
for exe in WebKitWebProcess WebKitNetworkProcess WebKitPluginProcess; do
  f="$R$RT/usr/lib/aarch64-linux-gnu/webkit2gtk-4.0/$exe"
  if [ -f "$f" ]; then
    patchelf --set-interpreter "$INTERP" "$f"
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

mkdir -p /artifacts
dpkg-deb --build "$R" "/artifacts/FulyBurn_${APP_VERSION}_linux-arm64-kylin-v4.deb"
ls -lh /artifacts

mv /tmp/main.rs.bak "$SRC/src-tauri/src/main.rs"
