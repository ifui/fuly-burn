#!/usr/bin/env bash
# 【专属适配线 · 非长期支持】
# 仅用于银河麒麟 V4 / 统信 UOS 等 glibc 2.23 + GTK 3.18 + webkit2gtk 2.20 的目标机。
# 主构建线（ubuntu 18.04 / 20.04）不执行本脚本，也不引用 kylin-v4/ 下的补丁。
#
# 在 ubuntu:16.04 容器内执行（amd64 / arm64 通用）：
#   - 容器里的系统库与目标机同代，产物不会引用更高的 glibc / GTK 符号
#   - 为了不污染主 Cargo.toml，把 src-tauri 复制到 /tmp 后再追加 vendor 补丁
set -euo pipefail

WORK=/work
SRC="$WORK/src-tauri"
BUILD=/tmp/build-kylin
TARGET_DIR="$SRC/target-kylin"

# 容器里以 root 写文件，退出时把挂载目录交还 runner，
# 否则下次 actions/cache 还原、清理工作区都会因权限失败（失败退出时也要执行）
owner="$(stat -c %u:%g "$WORK")"
trap 'chown -R "$owner" /root/.cargo /root/.rustup "$TARGET_DIR" "$WORK/dist-artifacts" 2>/dev/null || true' EXIT

# 16.04 已 EOL：x86 的包仍在 archive.ubuntu.com，arm64 在 ports.ubuntu.com，
# 两个归档目前都还在提供（含安全更新），不要切到 old-releases（那边没有这套索引）。
arch="$(dpkg --print-architecture)"
if [ "$arch" = "arm64" ]; then
  mirror="http://ports.ubuntu.com/ubuntu-ports"
else
  mirror="http://archive.ubuntu.com/ubuntu"
fi
cat > /etc/apt/sources.list <<EOF
deb $mirror xenial main restricted universe multiverse
deb $mirror xenial-updates main restricted universe multiverse
deb $mirror xenial-security main restricted universe multiverse
EOF

export DEBIAN_FRONTEND=noninteractive
apt-get update
apt-get install -y --no-install-recommends \
  build-essential pkg-config ca-certificates curl file git \
  libgtk-3-dev libwebkit2gtk-4.0-dev

# tauri v1 的依赖在编译期硬性要求 GTK 3.22 / gdk-pixbuf 2.36.8 / webkit2gtk 2.22，
# 而这三者在 16.04（以及麒麟 V4）上分别是 3.18 / 2.32 / 2.20。
# 这里只把 pkg-config 的版本号改成要求值，链接时用的仍是系统真实库：
# 一旦代码里用到更高版本才有的符号，链接会直接失败，而不是留到目标机上崩溃。
# 对应的高版本 API 调用已在 kylin-v4/vendor 下换成同代等价接口。
# javascriptcore-rs 0.16 的元数据写的是 JSC 2.24，但实际用到的只有 2.0 时代就有的接口。
# soup2 的 default 特性是 v2_62（要求 libsoup 2.62），wry 只用到很老的 MessageHeaders。
pcdir="/usr/lib/$(gcc -print-multiarch)/pkgconfig"
sed -i 's/^Version:.*/Version: 3.22.30/' "$pcdir/gtk+-3.0.pc" "$pcdir/gdk-3.0.pc"
sed -i 's/^Version:.*/Version: 2.36.8/' "$pcdir/gdk-pixbuf-2.0.pc"
sed -i 's/^Version:.*/Version: 2.22.0/' "$pcdir/webkit2gtk-4.0.pc"
sed -i 's/^Version:.*/Version: 2.24.0/' "$pcdir/javascriptcoregtk-4.0.pc"
sed -i 's/^Version:.*/Version: 2.62.0/' "$pcdir/libsoup-2.4.pc"

# 1.77.2：与 Cargo.lock 兼容；rustc 自身只要求 glibc 2.17，能在 16.04 里运行
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
  | sh -s -- -y --profile minimal --default-toolchain 1.77.2
. "$HOME/.cargo/env"

# ---------------- 准备隔离的构建目录 ----------------
# 复制一份源码（不带 target），再追加 vendor 补丁，
# 这样仓库里的 src-tauri/Cargo.toml 与 Cargo.lock 保持主线的干净状态。
rm -rf "$BUILD"
mkdir -p "$BUILD"
tar -C "$SRC" --exclude=./target --exclude=./target-kylin -cf - . | tar -C "$BUILD" -xf -
cat "$SRC/kylin-v4/Cargo.patch.toml" >> "$BUILD/Cargo.toml"

# tauri.conf.json 的 distDir 是 "../dist"，对应复制出来的 /tmp/dist
rm -rf /tmp/dist
cp -a "$WORK/dist" /tmp/dist

# 白屏诊断（只在专属线、只改临时副本）：
# 1) 启动即打印标记，确认跑的是带诊断的产物；
# 2) 额外弹一个探针窗口：GTK 标签 + 独立 WebKitWebView 加载 data: 页面，
#    用来区分「GTK 渲染问题」/「WebKit 渲染问题」/「JS 引擎问题」；
# 3) 若 2.5 秒后 #app 仍为空，直接在页面上显示 JS 错误/状态，避免只有一片空白；
# 4) 同时通过 debug_report 命令把诊断信息打到终端；
# 5) 把 webview 的页面加载地址打到 stderr，判断自定义协议有没有开始加载。
sed -i '/^\[dependencies\]$/a gtk = "0.15"\nwebkit2gtk = "0.18"' "$BUILD/Cargo.toml"
sed -i "/<meta charset/r $SRC/kylin-v4/diag-inject.html" /tmp/dist/index.html
sed -i 's#    tauri::Builder::default()#    tauri::Builder::default()\n        .setup(|_app| { let probe = std::env::var("FULY_PROBE").is_ok(); eprintln!("[fuly] setup probe={}", probe); if let Some(w) = tauri::Manager::get_window(_app, "main") { eprintln!("[fuly] window visible={:?} size={:?}", w.is_visible(), w.inner_size()); } force_load(_app); if probe { spawn_probe_window(); } Ok(()) })\n        .on_page_load(|_window, payload| eprintln!("[fuly] page load: {}", payload.url()))#' "$BUILD/src/main.rs"

# WebKitGTK 2.20 下 tauri:// 自定义协议无法加载（页面根本不导航，纯白屏），
# 改为自带一个本地 HTTP 服务，前端走 http://127.0.0.1:39001/。
# 同时不再启用 custom-protocol，让 Tauri 按 devPath 作为页面基地址。
cp /tmp/dist/index.html "$BUILD/src/asset.html"
sed -i 's#"devPath": *"[^"]*"#"devPath": "http://127.0.0.1:39001/"#' "$BUILD/tauri.conf.json"
grep -q '127.0.0.1:39001' "$BUILD/tauri.conf.json" || { echo "devPath 注入失败"; exit 1; }

cat > /tmp/dbg-fn.rs <<'EOF'
#[tauri::command]
fn debug_report(msg: String) {
    eprintln!("[fuly][js] {}", msg);
}

const ASSET_HTML: &str = include_str!("asset.html");

// 本地 HTTP 服务：把单文件前端通过 http://127.0.0.1:39001/ 提供给 WebView，
// 绕开 WebKitGTK 2.20 上无法工作的 tauri:// 自定义协议。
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
                eprintln!(
                    "[fuly] asset request: {}",
                    head.lines().next().unwrap_or("<empty>")
                );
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

// 直接找到窗口里的 WebKitWebView 强制导航，绕过 Tauri 的 URL 解析。
fn find_webview(w: &gtk::Widget) -> Option<webkit2gtk::WebView> {
    use gtk::prelude::*;
    if let Some(v) = w.downcast_ref::<webkit2gtk::WebView>() {
        return Some(v.clone());
    }
    if let Some(c) = w.downcast_ref::<gtk::Container>() {
        for ch in c.children() {
            if let Some(v) = find_webview(&ch) {
                return Some(v);
            }
        }
    }
    None
}

fn force_load(app: &tauri::App) {
    use gtk::prelude::*;
    let win = match tauri::Manager::get_window(app, "main") {
        Some(w) => w,
        None => {
            eprintln!("[fuly] main window missing");
            return;
        }
    };
    let gwin = match win.gtk_window() {
        Ok(g) => g,
        Err(e) => {
            eprintln!("[fuly] gtk_window err: {}", e);
            return;
        }
    };
    let widget = gwin.upcast_ref::<gtk::Widget>();
    match find_webview(widget) {
        Some(wv) => {
            eprintln!("[fuly] force load_html ({} bytes)", ASSET_HTML.len());
            {
                use webkit2gtk::WebViewExt;
                wv.connect_load_failed(|_, _ev, uri, err| {
                    eprintln!("[fuly] load failed: uri={} err={}", uri, err);
                    false
                });
                wv.connect_web_process_crashed(|_| {
                    eprintln!("[fuly] web process crashed");
                    false
                });
            }
            webkit2gtk::WebViewExt::load_html(&wv, ASSET_HTML, Some("http://127.0.0.1:39001/"));
            eprintln!(
                "[fuly] after load_html: uri={:?} loading={}",
                webkit2gtk::WebViewExt::uri(&wv),
                webkit2gtk::WebViewExt::is_loading(&wv)
            );
            // 8 秒后回报一次状态：能看出是加载成功还是卡住
            let wv2 = wv.clone();
            gtk::glib::timeout_add_seconds_local(8, move || {
                eprintln!(
                    "[fuly] watchdog: uri={:?} loading={}",
                    webkit2gtk::WebViewExt::uri(&wv2),
                    webkit2gtk::WebViewExt::is_loading(&wv2)
                );
                gtk::glib::Continue(false)
            });
        }
        None => eprintln!("[fuly] webview widget not found"),
    }
}

// 探针窗口：不经过 Tauri 的自定义协议，直接让 GTK + WebKit 显示内容。
fn spawn_probe_window() {
    use gtk::prelude::*;
    use webkit2gtk::WebViewExt;

    // 打印实际加载的 WebKit/JSC 库路径，确认运行时版本
    if let Ok(maps) = std::fs::read_to_string("/proc/self/maps") {
        let mut libs = std::collections::BTreeSet::new();
        for line in maps.lines() {
            if let Some(path) = line.split_whitespace().last() {
                if path.contains("libwebkit2gtk") || path.contains("libjavascriptcoregtk") {
                    libs.insert(path.to_string());
                }
            }
        }
        for p in libs {
            eprintln!("[fuly] runtime lib: {}", p);
        }
    }

    if gtk::init().is_err() {
        eprintln!("[fuly] gtk init failed");
        return;
    }

    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_title("fuly GTK/WebKit 探针");
    win.set_default_size(720, 420);

    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let label = gtk::Label::new(Some("GTK 渲染正常：能看到这行字说明 GTK 没问题"));
    vbox.pack_start(&label, false, false, 0);

    let wv = webkit2gtk::WebView::new();
    wv.connect_load_changed(|_wv, event| eprintln!("[fuly] probe load-changed: {:?}", event));
    wv.connect_title_notify(|wv| eprintln!("[fuly] probe title: {:?}", wv.title()));
    wv.load_html(
        "<body><h1 style='color:green'>WEBKIT_OK</h1><script>document.title='JS_OK';document.write('<p>JS_OK</p>')</script></body>",
        None,
    );
    vbox.pack_start(&wv, true, true, 0);

    win.add(&vbox);
    win.show_all();
    eprintln!("[fuly] probe window shown");
}
EOF
awk 'FNR==NR { dbg = dbg $0 "\n"; next }
     /^fn main\(\) \{/ && !done {
       printf "%s", dbg
       print
       print "    eprintln!(\"[fuly] start diag-20261202\");"
       print "    spawn_asset_server();"
       done = 1
       next
     }
     { print }' /tmp/dbg-fn.rs "$BUILD/src/main.rs" > /tmp/main.rs.new
mv /tmp/main.rs.new "$BUILD/src/main.rs"
sed -i 's/^            cancel_burn/            cancel_burn, debug_report/' "$BUILD/src/main.rs"

# 注入失败就直接让构建失败，避免又发出一个没有诊断的包
grep -q 'fn debug_report' "$BUILD/src/main.rs" || { echo "诊断注入失败: debug_report"; exit 1; }
grep -q 'spawn_probe_window' "$BUILD/src/main.rs" || { echo "诊断注入失败: 探针窗口"; exit 1; }
grep -q 'start diag-20261202' "$BUILD/src/main.rs" || { echo "诊断注入失败: 启动标记"; exit 1; }
grep -q 'on_page_load' "$BUILD/src/main.rs" || { echo "诊断注入失败: on_page_load"; exit 1; }
grep -q 'spawn_asset_server' "$BUILD/src/main.rs" || { echo "诊断注入失败: 本地 HTTP 服务"; exit 1; }
grep -q 'ASSET_HTML' "$BUILD/src/main.rs" || { echo "诊断注入失败: 前端资源"; exit 1; }
grep -q 'force_load' "$BUILD/src/main.rs" || { echo "诊断注入失败: 强制导航"; exit 1; }
grep -q 'find_webview' "$BUILD/src/main.rs" || { echo "诊断注入失败: webview 查找"; exit 1; }
grep -q 'after load_html' "$BUILD/src/main.rs" || { echo "诊断注入失败: 加载状态"; exit 1; }
test -f "$BUILD/src/asset.html" || { echo "诊断注入失败: asset.html"; exit 1; }
grep -q '^gtk = "0.15"' "$BUILD/Cargo.toml" || { echo "诊断注入失败: gtk 依赖"; exit 1; }
grep -q '白屏诊断' /tmp/dist/index.html || { echo "诊断注入失败: index.html"; exit 1; }

# 直接 cargo build，不装 tauri-cli：省掉一套 CLI 的编译时间。
# 不启用 custom-protocol：页面改由内置的 127.0.0.1:39001 提供，
# 避免 WebKitGTK 2.20 下 tauri:// 无法加载。
cd "$BUILD"
CARGO_TARGET_DIR="$TARGET_DIR" cargo build --release
BIN="$TARGET_DIR/release/fuly-burn"

# 产物只能引用 glibc 2.23 及以下的符号（麒麟 V4 上限），顺带打印出来核对
echo "== 最高 glibc 符号版本 =="
objdump -T "$BIN" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -3 || true

version="$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$BUILD/tauri.conf.json" | head -1)"
tag="${DEB_TAG:-linux-${arch}}"
mkdir -p "$WORK/dist-artifacts"

# ---------------- 打 deb ----------------
root=/tmp/deb-root
rm -rf "$root"
mkdir -p "$root/DEBIAN" \
  "$root/usr/bin" \
  "$root/usr/lib/fuly-burn" \
  "$root/usr/share/applications" \
  "$root/usr/share/icons/hicolor/128x128/apps" \
  "$root/lib/udev/rules.d" \
  "$root/etc/sudoers.d"

install -m 0755 "$BIN" "$root/usr/lib/fuly-burn/fuly-burn"
# 麒麟 V4 的 WebKitGTK 2.20 在部分显卡/虚拟机上开启合成器会白屏，关闭合成模式即可；
# 通过入口脚本设置，避免用户手动加环境变量。
cat > "$root/usr/bin/fuly-burn" <<'EOF'
#!/bin/sh
export WEBKIT_DISABLE_COMPOSITING_MODE="${WEBKIT_DISABLE_COMPOSITING_MODE:-1}"
export WEBKIT_FORCE_SANDBOX="${WEBKIT_FORCE_SANDBOX:-0}"
export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"
export GDK_GL="${GDK_GL:-disable}"
# 飞腾/鲲鹏等 ARM 服务器 CPU 上，老版 JavaScriptCore 的 JIT 会出现非法指令/崩溃，
# 关掉 JIT 走解释器即可（本应用不依赖 JS 性能）。
export JSC_useJIT="${JSC_useJIT:-0}"
exec /usr/lib/fuly-burn/fuly-burn "$@"
EOF
chmod 0755 "$root/usr/bin/fuly-burn"

install -m 0644 "$SRC/icons/128x128.png" \
  "$root/usr/share/icons/hicolor/128x128/apps/fuly-burn.png"
install -m 0644 "$SRC/linux/70-fuly-burn.rules" "$root/lib/udev/rules.d/70-fuly-burn.rules"
install -m 0440 "$SRC/linux/sudoers-fuly-burn" "$root/etc/sudoers.d/50-fuly-burn"
install -m 0755 "$SRC/linux/fuly-helper" "$root/usr/lib/fuly-burn/fuly-helper"

sed -e 's/{{categories}}/Utility;/' \
  -e 's/{{exec}}/fuly-burn/' \
  -e 's/{{icon}}/fuly-burn/' \
  -e '/{{#if comment}}/d' \
  -e '/{{\/if}}/d' \
  -e 's/{{comment}}/跨平台 CD\/DVD\/蓝光数据光盘刻录工具/' \
  "$SRC/linux/app.desktop" > "$root/usr/share/applications/fuly-burn.desktop"
chmod 0644 "$root/usr/share/applications/fuly-burn.desktop"

cat > "$root/DEBIAN/control" <<EOF
Package: fuly-burn
Version: ${version}
Architecture: ${arch}
Maintainer: xiaofu <ifui@foxmail.com>
Section: utils
Priority: optional
Depends: libgtk-3-0 (>= 3.18), libwebkit2gtk-4.0-37 (>= 2.20)
Recommends: dvd+rw-tools, xorriso, genisoimage
Description: fuly刻录 - CD/DVD/蓝光数据光盘刻录工具
 跨平台 CD/DVD/蓝光数据光盘刻录工具，支持续录与全新刻录。
EOF
chmod 0644 "$root/DEBIAN/control"

# 16.04 系的 udev 只读 /lib/udev/rules.d；不 reload 的话规则要等重启才生效
install -m 0755 "$SRC/linux/postinst" "$root/DEBIAN/postinst"
install -m 0755 "$SRC/linux/postrm" "$root/DEBIAN/postrm"

# 容器内是 root，文件属主本来就是 root:root；
# 16.04 的 dpkg-deb 1.18 还不支持 --root-owner-group，这里不能加。
dpkg-deb --build "$root" "$WORK/dist-artifacts/FulyBurn_${version}_${tag}.deb"
rm -rf "$root"

# ---------------- AppImage（尽力而为，失败不影响 deb） ----------------
build_appimage() {
  local bin="$1" out="$2" name
  case "$arch" in
    arm64) name=aarch64 ;;
    *) name=x86_64 ;;
  esac
  curl -fL --retry 3 --connect-timeout 20 -o /tmp/appimagetool \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${name}.AppImage" \
    || return 1
  chmod +x /tmp/appimagetool

  local appdir=/tmp/FulyBurn.AppDir
  rm -rf "$appdir"
  mkdir -p "$appdir/usr/bin"
  install -m 0755 "$bin" "$appdir/usr/bin/fuly-burn"
  cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
export WEBKIT_DISABLE_COMPOSITING_MODE="${WEBKIT_DISABLE_COMPOSITING_MODE:-1}"
exec "$APPDIR/usr/bin/fuly-burn" "$@"
EOF
  chmod +x "$appdir/AppRun"
  cp "$SRC/icons/128x128.png" "$appdir/fuly-burn.png"
  cat > "$appdir/fuly-burn.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=fuly刻录
Comment=CD/DVD/蓝光数据光盘刻录工具
Exec=fuly-burn
Icon=fuly-burn
Categories=Utility;
Terminal=false
EOF

  # 容器内没有 FUSE，用 extract-and-run 直接执行 appimagetool
  ARCH="$name" APPIMAGE_EXTRACT_AND_RUN=1 /tmp/appimagetool --no-appstream "$appdir" "$out"
}

if build_appimage "$BIN" "$WORK/dist-artifacts/FulyBurn_${version}_${tag}.AppImage"; then
  echo "AppImage 打包完成"
else
  rm -f "$WORK/dist-artifacts/FulyBurn_${version}_${tag}.AppImage"
  echo "::warning::AppImage 打包失败，已跳过（deb 不受影响）"
fi

ls -lh "$WORK/dist-artifacts"
