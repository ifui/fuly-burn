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
cp tauri.conf.json /tmp/tauri.conf.json.bak
cp "$SRC/dist/index.html" src/asset.html
restore_src() {
  cp -f /tmp/main.rs.bak src/main.rs 2>/dev/null || true
  cp -f /tmp/tauri.conf.json.bak tauri.conf.json 2>/dev/null || true
  rm -f src/asset.html
}
trap restore_src EXIT

# 页面不再走 tauri:// 自定义协议：改为内置 127.0.0.1 静态服务，
# 与 x64 专属线一致（wry 的自定义协议在这些 WebKit 版本上不导航，页面完全空白）
sed -i 's#"devPath": *"[^"]*"#"devPath": "http://127.0.0.1:39001/"#' tauri.conf.json
grep -q '127.0.0.1:39001' tauri.conf.json

sed -i 's#^fn main() {#fn main() {\n    eprintln!("[fuly] start");#' src/main.rs
sed -i 's#^    tauri::Builder::default()#    spawn_asset_server();\n\n    tauri::Builder::default()\n        .on_page_load(|_w, p| eprintln!("[fuly] page load: {}", p.url()))#' src/main.rs
grep -q 'spawn_asset_server();' src/main.rs
grep -q 'on_page_load' src/main.rs

cat >> src/main.rs <<'EOF'

const ASSET_HTML: &str = include_str!("asset.html");

// 内置本地静态服务：把单文件前端通过 http://127.0.0.1:39001/ 提供给 WebView
fn spawn_asset_server() {
    std::thread::spawn(|| {
        let listener = match std::net::TcpListener::bind("127.0.0.1:39001") {
            Ok(l) => l,
            Err(e) => {
                eprintln!("[fuly] asset server bind failed: {}", e);
                return;
            }
        };
        eprintln!("[fuly] asset server on 127.0.0.1:39001");
        for stream in listener.incoming() {
            let mut stream = match stream {
                Ok(s) => s,
                Err(_) => continue,
            };
            std::thread::spawn(move || {
                let mut buf = [0u8; 8192];
                let n = std::io::Read::read(&mut stream, &mut buf).unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]);
                eprintln!("[fuly] asset request: {}", head.lines().next().unwrap_or("<empty>"));
                let body = ASSET_HTML.as_bytes();
                let mut resp = Vec::with_capacity(body.len() + 160);
                resp.extend_from_slice(b"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n");
                resp.extend_from_slice(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes());
                resp.extend_from_slice(body);
                let _ = std::io::Write::write_all(&mut stream, &resp);
            });
        }
    });
}
EOF

# 不带 custom-protocol：Tauri 按 devPath（127.0.0.1:39001）加载页面
CARGO_TARGET_DIR="$SRC/src-tauri/target-kylin" cargo build --release
# 光盘探测逻辑的单元测试：样本全部来自麒麟 V4 真机输出，不需要光驱
CARGO_TARGET_DIR="$SRC/src-tauri/target-kylin" cargo test --release --bin fuly-burn

R=/tmp/pkg
rm -rf "$R"
mkdir -p "$R/DEBIAN" "$R/opt/fuly-burn/bin" "$R$RT" "$R/usr/bin" \
  "$R/usr/share/applications" \
  "$R/usr/share/icons/hicolor/32x32/apps" \
  "$R/usr/share/icons/hicolor/128x128/apps" \
  "$R/usr/share/icons/hicolor/256x256/apps" \
  "$R/usr/share/pixmaps" \
  "$R/lib/udev/rules.d" \
  "$R/etc/sudoers.d" \
  "$R/usr/lib/fuly-burn"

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

# WebKit 子进程（WebKitNetworkProcess / WebKitWebProcess）的路径是编译期常量，
# 发行版的 WebKit 没开 DEVELOPER_MODE，WEBKIT_EXEC_PATH 环境变量根本不生效，
# 默认固定为 /usr/lib/aarch64-linux-gnu/webkit2gtk-4.0；目标机上没有这个目录，
# 启动时就会 "Unable to fork a new child process"。
# 这里在库里做「等长」字符串替换，指向自带运行库里的同名目录：
# 等长才能连同 injected-bundle 这类共享前缀的长字符串一起正确改写。
WK_OLD="/usr/lib/aarch64-linux-gnu/webkit2gtk-4.0"
WK_NEW="$RT/usr/webkitgtk-exec"
[ "${#WK_OLD}" -eq "${#WK_NEW}" ]
test -x "$R$RT/usr/lib/aarch64-linux-gnu/webkit2gtk-4.0/WebKitNetworkProcess"
test -x "$R$RT/usr/lib/aarch64-linux-gnu/webkit2gtk-4.0/WebKitWebProcess"
ln -sfn "lib/aarch64-linux-gnu/webkit2gtk-4.0" "$R$RT/usr/webkitgtk-exec"
WK_LIB="$R$RT/usr/lib/aarch64-linux-gnu/libwebkit2gtk-4.0.so.37"
OLD="$WK_OLD" NEW="$WK_NEW" perl -0777 -pi -e '
  BEGIN {
    $o = $ENV{OLD};
    $n = $ENV{NEW};
    die "替换路径长度必须一致\n" unless length($o) == length($n);
  }
  s/\Q$o\E/$n/g;
' "$WK_LIB"
chmod 0644 "$WK_LIB"
grep -aq "$WK_NEW" "$WK_LIB"
if grep -aq "$WK_OLD" "$WK_LIB"; then
  echo "libwebkit2gtk 里仍残留 $WK_OLD，子进程会找不到自带运行库"
  exit 1
fi

# app 与 WebKit 子进程都必须用自带 loader 启动，不能落到目标机 glibc 2.23 上；
# 同时显式写 rpath，避免子进程按镜像自带的旧搜索路径拿到目标机库
INTERP="$RT/lib/aarch64-linux-gnu/ld-linux-aarch64.so.1"
RPATH="$RT/usr/lib/aarch64-linux-gnu:$RT/lib/aarch64-linux-gnu"
patchelf --set-interpreter "$INTERP" --set-rpath "$RPATH" "$R/opt/fuly-burn/bin/fuly-burn"
for exe in WebKitWebProcess WebKitNetworkProcess WebKitPluginProcess; do
  f="$R$RT/usr/lib/aarch64-linux-gnu/webkit2gtk-4.0/$exe"
  if [ -f "$f" ]; then
    patchelf --set-interpreter "$INTERP" --set-rpath "$RPATH" "$f"
  fi
done

install -m0755 "$SRC/src-tauri/kylin-v4/runtime/launcher.sh" "$R/usr/bin/fuly-burn"

# 桌面入口与图标：UKUI 只认 Icon= 名字，且必须能在 hicolor 里找到
install -m0644 "$SRC/src-tauri/icons/32x32.png" \
  "$R/usr/share/icons/hicolor/32x32/apps/fuly-burn.png"
install -m0644 "$SRC/src-tauri/icons/128x128.png" \
  "$R/usr/share/icons/hicolor/128x128/apps/fuly-burn.png"
install -m0644 "$SRC/src-tauri/icons/128x128@2x.png" \
  "$R/usr/share/icons/hicolor/256x256/apps/fuly-burn.png"
install -m0644 "$SRC/src-tauri/icons/128x128.png" "$R/usr/share/pixmaps/fuly-burn.png"

cat > "$R/usr/share/applications/fuly-burn.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=fuly刻录
GenericName=光盘刻录
Comment=跨平台 CD/DVD/蓝光数据光盘刻录工具
Exec=fuly-burn
Icon=fuly-burn
Terminal=false
Categories=Utility;
EOF
chmod 0644 "$R/usr/share/applications/fuly-burn.desktop"

# 设备权限 + 免密提权白名单：16.04 系的 udev 只读 /lib/udev/rules.d，
# 写到 /usr/lib 在麒麟 V4 上完全不生效（新版系统 /lib 是 /usr/lib 的软链，不影响）
install -m0644 "$SRC/src-tauri/linux/70-fuly-burn.rules" \
  "$R/lib/udev/rules.d/70-fuly-burn.rules"
install -m0440 "$SRC/src-tauri/linux/sudoers-fuly-burn" \
  "$R/etc/sudoers.d/50-fuly-burn"
install -m0755 "$SRC/src-tauri/linux/fuly-helper" \
  "$R/usr/lib/fuly-burn/fuly-helper"

# 安装即生效：否则规则要等重启、图标要等缓存刷新
install -m0755 "$SRC/src-tauri/linux/postinst" "$R/DEBIAN/postinst"
install -m0755 "$SRC/src-tauri/linux/postrm" "$R/DEBIAN/postrm"

cat > "$R/DEBIAN/control" <<EOF
Package: fuly-burn
Version: ${APP_VERSION}
Architecture: arm64
Maintainer: ifui <ifui@foxmail.com>
Depends: libc6
Recommends: dvd+rw-tools, xorriso, genisoimage, cdrkit, eject, udisks2
Section: utils
Priority: optional
Description: Fuly Burn (Kylin V4 runtime bundled)
 自带 GTK 3.22 + WebKitGTK 2.28 运行库的刻录工具，适配 glibc 2.23 的麒麟 V4。
EOF

mkdir -p /artifacts
dpkg-deb --build "$R" "/artifacts/FulyBurn_${APP_VERSION}_linux-arm64-kylin-v4.deb"
ls -lh /artifacts
