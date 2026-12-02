#!/usr/bin/env bash
# 在 ubuntu:16.04 容器内执行（amd64 / arm64 通用）：
# 装依赖 -> 编译 -> 打 deb。
#
# 目标机器（银河麒麟 V4 arm64）的系统库是 glibc 2.23 / GTK 3.18.9 / webkit2gtk 2.20，
# 和 Ubuntu 16.04 完全一致。直接在这套库上编译，产物就只依赖目标机已有的库，
# 不需要再自带 GTK 运行库，也不会引入更高的 glibc 符号。
set -euo pipefail

# 容器里以 root 写文件，退出时把挂载目录交还 runner，
# 否则下次 actions/cache 还原、清理工作区都会因权限失败（失败退出时也要执行）
owner="$(stat -c %u:%g /work)"
trap 'chown -R "$owner" /root/.cargo /root/.rustup /work/src-tauri/target /work/dist-artifacts 2>/dev/null || true' EXIT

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

# tauri v1 的构建脚本在编译期硬性要求 GTK 3.22 / gdk-pixbuf 2.36.8 / webkit2gtk 2.22，
# 而这三者在 16.04（以及麒麟 V4）上分别是 3.18 / 2.32 / 2.20。
# 这里只把 pkg-config 的版本号改成要求值，链接时用的仍是系统真实库：
# 一旦代码里用到更高版本才有的符号，链接会直接失败，而不是留到目标机上崩溃。
# tao / wry 中少数几处高版本 API 已在 src-tauri/vendor 下改掉。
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

# 直接 cargo build，不装 tauri-cli：省掉一套 CLI 的编译时间，
# custom-protocol 会把 /work/dist 的前端产物内嵌进二进制
cd /work/src-tauri
cargo build --release --features custom-protocol

# 产物只能引用 glibc 2.23 及以下的符号（麒麟 V4 上限），顺带打印出来核对
echo "== 最高 glibc 符号版本 =="
objdump -T target/release/fuly-burn | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -3 || true

# ---------------- 打 deb ----------------
version="$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' tauri.conf.json | head -1)"
root=/tmp/deb-root
rm -rf "$root"
mkdir -p "$root/DEBIAN" \
  "$root/usr/bin" \
  "$root/usr/share/applications" \
  "$root/usr/share/icons/hicolor/128x128/apps" \
  "$root/usr/lib/udev/rules.d" \
  "$root/etc/sudoers.d"

install -m 0755 target/release/fuly-burn "$root/usr/bin/fuly-burn"
install -m 0644 icons/128x128.png \
  "$root/usr/share/icons/hicolor/128x128/apps/fuly-burn.png"
install -m 0644 linux/70-fuly-burn.rules "$root/usr/lib/udev/rules.d/70-fuly-burn.rules"
install -m 0440 linux/sudoers-fuly-burn "$root/etc/sudoers.d/50-fuly-burn"

sed -e 's/{{categories}}/Utility;/' \
  -e 's/{{exec}}/fuly-burn/' \
  -e 's/{{icon}}/fuly-burn/' \
  -e '/{{#if comment}}/d' \
  -e '/{{\/if}}/d' \
  -e 's/{{comment}}/跨平台 CD\/DVD\/蓝光数据光盘刻录工具/' \
  linux/app.desktop > "$root/usr/share/applications/fuly-burn.desktop"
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

tag="${DEB_TAG:-linux-${arch}}"
mkdir -p /work/dist-artifacts
# 容器内是 root，文件属主本来就是 root:root；
# 16.04 的 dpkg-deb 1.18 还不支持 --root-owner-group，这里不能加。
dpkg-deb --build "$root" "/work/dist-artifacts/FulyBurn_${version}_${tag}.deb"
rm -rf "$root"
